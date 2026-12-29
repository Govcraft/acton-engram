use std::collections::VecDeque;
use std::num::NonZeroUsize;

use acton_engram::{Memory, MemoryError, SavedMemory, Settled, TraceId, Unsettled, Verdict, Woken};

use crate::error::Refused;
use crate::types::Ticket;

/// What the newest tickets stand for, oldest first.
#[derive(Debug, PartialEq)]
pub struct Tickets {
    kept: VecDeque<(Ticket, Stands)>,
    most: NonZeroUsize,
}

#[derive(Debug, PartialEq)]
enum Stands {
    Open(Woken),
    Settled(Settled),
}

impl Tickets {
    pub const fn new(most: NonZeroUsize) -> Self {
        Self {
            kept: VecDeque::new(),
            most,
        }
    }

    /// Saves what the tickets stand for, together with their memory.
    pub fn save(&self, memory: &Memory) -> Result<SavedMemory, MemoryError> {
        let (mut woken, mut settled) = (Vec::new(), Vec::new());
        for (_, stands) in &self.kept {
            match stands {
                Stands::Open(open) => woken.push(open),
                Stands::Settled(done) => settled.push(done),
            }
        }
        memory.save_with(&woken, &settled)
    }

    /// Lists the tickets, oldest first, and whether each has been settled.
    pub fn list(&self) -> impl Iterator<Item = (&Ticket, bool)> {
        self.kept
            .iter()
            .map(|(ticket, stands)| (ticket, matches!(stands, Stands::Settled(_))))
    }

    /// Puts together what [`Tickets::list`] and [`Tickets::save`] took apart.
    /// Returns `None` if they don't belong together.
    pub fn restore(
        most: NonZeroUsize,
        tickets: Vec<(Ticket, bool)>,
        woken: Vec<Woken>,
        settled: Vec<Settled>,
    ) -> Option<Self> {
        let (mut woken, mut settled) = (woken.into_iter(), settled.into_iter());
        let kept: VecDeque<_> = tickets
            .into_iter()
            .map(|(ticket, is_settled)| {
                let stands = if is_settled {
                    Stands::Settled(settled.next()?)
                } else {
                    Stands::Open(woken.next()?)
                };
                Some((ticket, stands))
            })
            .collect::<Option<_>>()?;
        let nothing_left = woken.next().is_none() && settled.next().is_none();
        (nothing_left && kept.len() <= most.get()).then_some(Self { kept, most })
    }

    pub fn keep(&mut self, ticket: Ticket, woken: Woken) {
        while self.kept.len() >= self.most.get() {
            self.kept.pop_front();
        }
        self.kept.push_back((ticket, Stands::Open(woken)));
    }

    /// Judges what woke and settles it with `settle`. If anything goes wrong,
    /// the ticket stays open.
    pub fn settle(
        &mut self,
        ticket: &Ticket,
        verdicts: &[(TraceId, Verdict)],
        settle: impl FnOnce(Woken) -> Result<Settled, Unsettled>,
    ) -> Result<&Settled, Refused> {
        let place = self.place(ticket)?;
        if let Some((_, Stands::Open(woken))) = self.kept.get_mut(place) {
            judge(woken, verdicts)?;
        }
        let gone = || Refused::NoSuchTicket {
            ticket: ticket.clone(),
        };
        let (stands, refused) = match self.kept.remove(place).ok_or_else(gone)?.1 {
            Stands::Open(woken) => match settle(woken) {
                Ok(settled) => (Stands::Settled(settled), None),
                Err(unsettled) => {
                    let refused = Refused::Memory(unsettled.error().clone());
                    (Stands::Open(unsettled.into_woken()), Some(refused))
                }
            },
            settled @ Stands::Settled(_) => (
                settled,
                Some(Refused::AlreadySettled {
                    ticket: ticket.clone(),
                }),
            ),
        };
        self.kept.insert(place, (ticket.clone(), stands));
        refused.map_or_else(|| self.settled(ticket), Err)
    }

    pub fn settled(&self, ticket: &Ticket) -> Result<&Settled, Refused> {
        match self.kept.get(self.place(ticket)?) {
            Some((_, Stands::Settled(settled))) => Ok(settled),
            _ => Err(Refused::NotSettled {
                ticket: ticket.clone(),
            }),
        }
    }

    fn place(&self, ticket: &Ticket) -> Result<usize, Refused> {
        self.kept
            .iter()
            .position(|(kept, _)| kept == ticket)
            .ok_or_else(|| Refused::NoSuchTicket {
                ticket: ticket.clone(),
            })
    }
}

fn judge(woken: &mut Woken, verdicts: &[(TraceId, Verdict)]) -> Result<(), Refused> {
    if let Some((trace, _)) = verdicts
        .iter()
        .find(|(judged, _)| !woken.traces().any(|trace| trace.id() == judged))
    {
        return Err(Refused::DidNotWake {
            trace: trace.clone(),
        });
    }
    for trace in woken.traces_mut() {
        if let Some((_, verdict)) = verdicts.iter().rfind(|(judged, _)| judged == trace.id()) {
            trace.judge(*verdict);
        }
    }
    Ok(())
}
