use acton_engram::{Activity, MemoryId, NewEngram, Now};

use crate::command::Command;
use crate::error::Refused;
use crate::home::Home;
use crate::journal::Journal;
use crate::messages::{Advance, Forget, Form, MakeRoom, Settle, Wake, WeighSituation};
use crate::replies::{Awake, Changes, Formed, Settlement};
use crate::state::State;
use crate::types::Ticket;

/// A memory, its journal, and the clock and randomness it lives by.
///
/// It knows nothing of actors. Each call is written down first and carried out
/// second.
#[derive(Debug)]
pub struct Keeper {
    home: Home,
    journal: Journal,
    state: State,
}

impl Keeper {
    pub fn open(home: Home) -> Result<Self, Refused> {
        let (journal, state) = Journal::open(home.path(), home.settings(), || {
            let random = home.randomness().draw()?;
            MemoryId::new(home.clock().time(), random)
                .map_err(|error| Refused::Memory(error.into()))
        })?;
        Ok(Self {
            home,
            journal,
            state,
        })
    }

    pub fn wake(&mut self, message: &Wake) -> Result<Awake, Refused> {
        let now = self.now(Activity::NONE);
        let ticket = Ticket::new(now.time, self.home.randomness().draw()?)?;
        // Waking changes nothing, so there is no need to wait for the disk. If
        // the machine loses power, only the ticket is lost.
        self.write(
            now,
            &Command::Wake {
                ticket: ticket.clone(),
                cue: message.cue.clone(),
                budget: message.budget,
            },
        )?;
        self.state.wake(now, ticket, &message.cue, message.budget)
    }

    pub fn settle(&mut self, message: &Settle) -> Result<Settlement, Refused> {
        let now = self.now(Activity::NONE);
        self.save(now, &Command::Settle(message.clone()))?;
        self.state.settle(now, message)
    }

    pub fn form(&mut self, message: &Form) -> Result<Formed, Refused> {
        let now = self.now(Activity::NONE);
        let random = self.home.randomness().draw()?;
        self.save(
            now,
            &Command::Form {
                random,
                engram: message.engram.clone(),
                alongside: message.alongside.clone(),
            },
        )?;
        let engram = NewEngram::clone(&message.engram);
        self.state
            .form(now, random, engram, message.alongside.as_ref())
    }

    pub fn weigh_situation(&mut self, message: &WeighSituation) -> Result<Changes, Refused> {
        let now = self.now(Activity::NONE);
        self.save(
            now,
            &Command::WeighSituation {
                trace: message.trace.clone(),
                situation: message.situation.clone(),
                weight: message.weight,
            },
        )?;
        self.state
            .weigh_situation(now, &message.trace, &message.situation, message.weight)
    }

    pub fn forget(&mut self, message: &Forget) -> Result<Changes, Refused> {
        let now = self.now(Activity::NONE);
        self.save(
            now,
            &Command::Forget {
                id: message.id.clone(),
            },
        )?;
        let changes = self.state.forget(now, &message.id)?;
        self.journal.forget(self.home.settings(), &self.state)?;
        Ok(changes)
    }

    pub fn make_room(&mut self, message: &MakeRoom) -> Result<Changes, Refused> {
        let now = self.now(Activity::NONE);
        self.save(now, &Command::MakeRoom { room: message.room })?;
        self.state.make_room(now, message.room)
    }

    pub fn advance(&mut self, message: &Advance) -> Result<Changes, Refused> {
        let now = self.now(message.by);
        self.save(now, &Command::Advance)?;
        self.state.advance(now)
    }

    /// Reads the clock. If it went back, time stands still until it catches up.
    fn now(&self, more: Activity) -> Now {
        let time = self.home.clock().time();
        self.state.latest().map_or_else(
            || Now::new(time, more),
            |latest| Now::new(time.max(latest.time), latest.activity.after(more)),
        )
    }

    fn write(&mut self, now: Now, command: &Command) -> Result<(), Refused> {
        // This comes first, so that a problem with it is known before the call
        // has changed anything.
        self.journal.make_room(self.home.settings(), &self.state)?;
        Ok(self.journal.append(self.state.digest(), now, command)?)
    }

    fn save(&mut self, now: Now, command: &Command) -> Result<(), Refused> {
        self.write(now, command)?;
        Ok(self.journal.sync()?)
    }
}
