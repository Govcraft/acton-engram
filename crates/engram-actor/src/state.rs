use std::fmt;

use acton_engram::{
    Embedding, EngramId, Memory, MemoryId, NewEngram, Now, Probability, RandomBytes, TokenCount,
    TraceId,
};

use crate::command::Command;
use crate::digest::Digest;
use crate::error::Refused;
use crate::home::Settings;
use crate::messages::Settle;
use crate::replies::{Awake, Changes, Formed, Settlement};
use crate::tickets::Tickets;
use crate::types::Ticket;

/// Everything that follows from the calls so far.
///
/// Live calls and replayed ones both go through these functions, and every
/// input is an argument, so a journal always leads back to the same state.
#[derive(PartialEq)]
pub struct State {
    memory: Memory,
    tickets: Tickets,
    latest: Option<Now>,
    digest: Digest,
}

impl fmt::Debug for State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("State")
            .field("memory", &self.memory)
            .field("latest", &self.latest)
            .field("digest", &self.digest)
            .finish_non_exhaustive()
    }
}

impl State {
    pub const fn new(id: MemoryId, settings: Settings) -> Self {
        Self {
            memory: Memory::new(id, settings.rules),
            tickets: Tickets::new(settings.most_tickets),
            latest: None,
            digest: Digest::START,
        }
    }

    /// Goes on from a memory and its tickets, as they were after `latest`.
    pub const fn restore(memory: Memory, tickets: Tickets, latest: Now, digest: Digest) -> Self {
        Self {
            memory,
            tickets,
            latest: Some(latest),
            digest,
        }
    }

    pub const fn tickets(&self) -> &Tickets {
        &self.tickets
    }

    pub const fn memory(&self) -> &Memory {
        &self.memory
    }

    pub fn into_memory(self) -> Memory {
        self.memory
    }

    /// Returns the moment of the last call.
    pub const fn latest(&self) -> Option<Now> {
        self.latest
    }

    /// Returns a fingerprint of the results of every call so far.
    pub const fn digest(&self) -> Digest {
        self.digest
    }

    /// Carries out a recorded call. Whoever made it has had the answer.
    pub fn replay(&mut self, now: Now, command: Command) {
        match command {
            Command::Wake {
                ticket,
                cue,
                budget,
            } => drop(self.wake(now, ticket, &cue, budget)),
            Command::Settle(settle) => drop(self.settle(now, &settle)),
            Command::Form {
                random,
                engram,
                alongside,
            } => drop(self.form(now, random, *engram, alongside.as_ref())),
            Command::WeighSituation {
                trace,
                situation,
                weight,
            } => drop(self.weigh_situation(now, &trace, &situation, weight)),
            Command::Forget { id } => drop(self.forget(now, &id)),
            Command::MakeRoom { room } => drop(self.make_room(now, room)),
            Command::Advance => drop(self.advance(now)),
        }
    }

    pub fn wake(
        &mut self,
        now: Now,
        ticket: Ticket,
        cue: &Embedding,
        budget: TokenCount,
    ) -> Result<Awake, Refused> {
        self.latest = Some(now);
        let result = self
            .memory
            .wake(now, cue, budget)
            .map(|woken| {
                let awake = Awake::new(ticket.clone(), &woken);
                self.tickets.keep(ticket, woken);
                awake
            })
            .map_err(Refused::from);
        self.digest.add_awake(&result);
        result
    }

    pub fn settle(&mut self, now: Now, settle: &Settle) -> Result<Settlement, Refused> {
        self.latest = Some(now);
        let memory = &mut self.memory;
        let result = self
            .tickets
            .settle(&settle.ticket, &settle.verdicts, |woken| {
                match &settle.situation {
                    Some(situation) => memory.settle_in(now, woken, situation),
                    None => memory.settle(now, woken),
                }
            })
            .map(Settlement::from);
        self.digest
            .add_changes(result.as_ref().map(|settlement| &settlement.changes));
        result
    }

    pub fn form(
        &mut self,
        now: Now,
        random: RandomBytes,
        engram: NewEngram,
        alongside: Option<&Ticket>,
    ) -> Result<Formed, Refused> {
        self.latest = Some(now);
        let result = self.try_form(now, random, engram, alongside);
        self.digest
            .add_changes(result.as_ref().map(|formed| &formed.changes));
        result
    }

    fn try_form(
        &mut self,
        now: Now,
        random: RandomBytes,
        engram: NewEngram,
        alongside: Option<&Ticket>,
    ) -> Result<Formed, Refused> {
        let engram = match alongside {
            Some(ticket) => engram.alongside(self.tickets.settled(ticket)?),
            None => engram,
        };
        let id = EngramId::new(now.time, random).map_err(acton_engram::MemoryError::from)?;
        let changes = self.memory.form(now, random, engram)?;
        Ok(Formed { id, changes })
    }

    pub fn weigh_situation(
        &mut self,
        now: Now,
        trace: &TraceId,
        situation: &Embedding,
        weight: Probability,
    ) -> Result<Changes, Refused> {
        self.latest = Some(now);
        let result = self
            .memory
            .weigh_situation(now, trace, situation, weight)
            .map_err(Refused::from);
        self.digest.add_changes(result.as_ref());
        result
    }

    pub fn forget(&mut self, now: Now, id: &EngramId) -> Result<Changes, Refused> {
        self.latest = Some(now);
        let result = self.memory.forget(now, id).map_err(Refused::from);
        self.digest.add_changes(result.as_ref());
        result
    }

    pub fn make_room(&mut self, now: Now, room: TokenCount) -> Result<Changes, Refused> {
        self.latest = Some(now);
        let result = self.memory.make_room(now, room).map_err(Refused::from);
        self.digest.add_changes(result.as_ref());
        result
    }

    pub fn advance(&mut self, now: Now) -> Result<Changes, Refused> {
        self.latest = Some(now);
        let result = self.memory.fade(now).map_err(Refused::from);
        self.digest.add_changes(result.as_ref());
        result
    }
}
