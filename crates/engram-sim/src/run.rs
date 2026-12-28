use std::time::Duration;

use acton_engram::{
    Activity, Change, Credit, Embedding, Engram, ExperienceId, MissedChance, NewExperience, Now,
    PieceId, Recalled,
};

use crate::error::SimError;
use crate::script::Script;
use crate::world::World;

/// Everything that happened in one simulated conversation.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    /// Every call to the memory, in order.
    pub steps: Vec<Step>,
    /// The pieces still alive at the end.
    pub alive: Vec<PieceId>,
}

/// One call to the memory.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    /// The simulated time and activity of the call.
    pub now: Now,
    /// What the memory was asked to do.
    pub action: Action,
    /// The changes it reported.
    pub changes: Vec<Change>,
}

/// What a memory was asked to do, and what a recall found.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Action {
    /// Remove what has faded.
    Fade,
    /// Find what a message needs.
    Recall {
        /// What the memory found.
        found: Vec<Recalled>,
    },
    /// Strengthen the pieces that helped.
    Reinforce {
        /// What each piece earned.
        credit: Vec<(PieceId, Credit)>,
    },
    /// Weaken the pieces that missed a chance to help.
    Weaken {
        /// What each piece missed.
        missed: Vec<(PieceId, MissedChance)>,
    },
    /// Remember something.
    Remember {
        /// The experience.
        new: NewExperience,
    },
    /// Remove an experience.
    Forget {
        /// The experience.
        id: ExperienceId,
    },
}

impl Run {
    /// Lists every change, in order.
    pub fn changes(&self) -> impl Iterator<Item = &Change> {
        self.steps.iter().flat_map(|step| &step.changes)
    }

    /// Lists what each recall found, in order.
    pub fn recalls(&self) -> impl Iterator<Item = &[Recalled]> {
        self.steps.iter().filter_map(|step| match &step.action {
            Action::Recall { found } => Some(found.as_slice()),
            _ => None,
        })
    }
}

/// Plays one conversation from a seed.
///
/// Each message recalls, gives credit for what it recalled, weakens what missed
/// its chance, and may remember something new. Now and then an experience is replaced or forgotten.
///
/// # Errors
///
/// Returns [`SimError`] if the memory refuses a call.
pub fn play(seed: u64, script: &Script) -> Result<Run, SimError> {
    let mut player = Player {
        memory: Engram::new(script.rules.clone()),
        world: World::new(seed, script),
        now: Now::new(script.starts_at, Activity::NONE),
        steps: Vec::new(),
    };
    let ends_at = script.starts_at.after(script.lasts);
    while player.now.time < ends_at {
        let wait = player.world.wait(script.longest_wait);
        player.wait(wait, script.heartbeat)?;
        player.message(script)?;
    }
    Ok(Run {
        alive: player.memory.pieces().collect(),
        steps: player.steps,
    })
}

struct Player {
    memory: Engram,
    world: World,
    now: Now,
    steps: Vec<Step>,
}

impl Player {
    fn wait(&mut self, wait: Duration, heartbeat: Option<Duration>) -> Result<(), SimError> {
        let until = self.now.time.after(wait);
        if let Some(every) = heartbeat.filter(|every| !every.is_zero()) {
            while self.now.time.after(every) < until {
                self.now.time = self.now.time.after(every);
                let changes = self.memory.fade(self.now)?;
                self.record(Action::Fade, changes);
            }
        }
        self.now.time = until;
        Ok(())
    }

    fn message(&mut self, script: &Script) -> Result<(), SimError> {
        let tokens = self.world.message_tokens().min(script.counted_tokens);
        self.now.activity = self.now.activity.after(Activity::new(tokens.into())?);
        let topic = self.world.topic();
        let cue: Embedding = self.world.embedding(topic)?;
        let found = self.memory.recall(self.now, &cue, script.budget)?;
        let credit = self.world.credit(&found);
        let missed = self.world.missed(&found);
        self.record(Action::Recall { found }, Vec::new());

        let changes = self.memory.reinforce(self.now, &credit)?;
        self.record(Action::Reinforce { credit }, changes);

        let changes = self.memory.weaken(self.now, &missed)?;
        self.record(Action::Weaken { missed }, changes);

        if let Some(new) = self.world.experience(self.now.time, topic, script)? {
            let new = match self.pick(20) {
                Some(old) => new.replacing(old),
                None => new,
            };
            let random = self.world.random_bytes();
            let changes = self.memory.remember(self.now, random, new.clone())?;
            self.record(Action::Remember { new }, changes);
        }
        if let Some(id) = self.pick(50) {
            let changes = self.memory.forget(self.now, &id)?;
            self.record(Action::Forget { id }, changes);
        }
        Ok(())
    }

    fn pick(&mut self, one_in: u32) -> Option<ExperienceId> {
        let mut alive: Vec<_> = self
            .memory
            .pieces()
            .map(|piece| piece.experience().clone())
            .collect();
        alive.dedup();
        self.world.pick(&alive, one_in)
    }

    fn record(&mut self, action: Action, changes: Vec<Change>) {
        self.steps.push(Step {
            now: self.now,
            action,
            changes,
        });
    }
}
