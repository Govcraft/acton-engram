use std::time::Duration;

use acton_engram::{
    Activity, Change, Credit, Embedding, EngramId, Memory, MemoryId, MissedChance, NewEngram, Now,
    Probability, Settled, TraceId, Verdict,
};

use crate::error::SimError;
use crate::script::Script;
use crate::seen::Seen;
use crate::world::World;

/// Everything that happened in one simulated conversation.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    /// Every call to the memory, in order.
    pub steps: Vec<Step>,
    /// The traces that still have words at the end.
    pub alive: Vec<TraceId>,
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

/// What a memory was asked to do, and what it showed.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Action {
    /// Carry out the fading so far.
    Fade,
    /// Wake what a message needs.
    Wake {
        /// The message.
        cue: Embedding,
        /// What woke.
        seen: Seen,
    },
    /// Settle what woke.
    Settle {
        /// What was going on, which is usually the message that woke it.
        situation: Embedding,
        /// What each woken trace turned out to be worth.
        judged: Vec<Judged>,
    },
    /// Form an engram.
    Form {
        /// The engram, without what it was to be associated with.
        new: Box<NewEngram>,
        /// What that was, and how much each trace had
        /// helped.
        alongside: Vec<(TraceId, Credit)>,
    },
    /// Set how much a trace matters in a situation.
    WeighSituation {
        /// The trace, which may be gone.
        trace: TraceId,
        /// The situation.
        situation: Embedding,
        /// How much.
        weight: Probability,
    },
    /// Remove an engram.
    Forget {
        /// The engram.
        id: EngramId,
    },
}

/// What a woken trace turned out to be worth.
#[derive(Debug, Clone, PartialEq)]
pub struct Judged {
    /// The trace.
    pub trace: TraceId,
    /// What it earned.
    pub credit: Credit,
    /// Whether anyone checked that. Only then does it learn.
    pub checked: bool,
    /// What it missed.
    pub missed: MissedChance,
}

impl Run {
    /// Lists every change, in order.
    pub fn changes(&self) -> impl Iterator<Item = &Change> {
        self.steps.iter().flat_map(|step| &step.changes)
    }

    /// Lists what woke each time, in order.
    pub fn wakings(&self) -> impl Iterator<Item = &Seen> {
        self.steps.iter().filter_map(|step| match &step.action {
            Action::Wake { seen, .. } => Some(seen),
            _ => None,
        })
    }
}

/// Plays one conversation from a seed.
///
/// Each message wakes what it needs, settles that with a verdict on each trace,
/// and may form a new engram, often associated with what was just used. Now and
/// then an engram is replaced or forgotten.
///
/// # Errors
///
/// Returns [`SimError`] if the memory refuses a call.
pub fn play(seed: u64, script: &Script) -> Result<Run, SimError> {
    let mut world = World::new(seed, script);
    let id = MemoryId::new(script.starts_at, world.random_bytes())?;
    let mut player = Player {
        memory: Memory::new(id, script.rules.clone()),
        world,
        now: Now::new(script.starts_at, Activity::NONE),
        reload: script.reload,
        found: Vec::new(),
        steps: Vec::new(),
    };
    let ends_at = script.starts_at.after(script.lasts);
    while player.now.time < ends_at {
        let wait = player.world.wait(script.longest_wait);
        player.wait(wait, script.heartbeat)?;
        player.message(script)?;
    }
    Ok(Run {
        alive: player.memory.traces().collect(),
        steps: player.steps,
    })
}

struct Player {
    memory: Memory,
    world: World,
    now: Now,
    reload: bool,
    /// The situations that looking back has found so far.
    found: Vec<(TraceId, Embedding)>,
    steps: Vec<Step>,
}

impl Player {
    fn wait(&mut self, wait: Duration, heartbeat: Option<Duration>) -> Result<(), SimError> {
        let until = self.now.time.after(wait);
        if let Some(every) = heartbeat.filter(|every| !every.is_zero()) {
            while self.now.time.after(every) < until {
                self.now.time = self.now.time.after(every);
                let changes = self.memory.fade(self.now)?;
                self.record(Action::Fade, changes)?;
            }
        }
        self.now.time = until;
        Ok(())
    }

    fn message(&mut self, script: &Script) -> Result<(), SimError> {
        let tokens = self.world.message_tokens().min(script.counted_tokens);
        self.now.activity = self.now.activity.after(Activity::new(tokens.into())?);
        let topic = self.world.topic();
        let settled = self.wake_and_settle(topic, script)?;
        if let Some(new) = self.world.engram(self.now.time, topic, script)? {
            self.form(new, &settled)?;
        }
        self.look_back()?;
        if let Some(id) = self.pick(50) {
            let changes = self.memory.forget(self.now, &id)?;
            self.record(Action::Forget { id }, changes)?;
        }
        Ok(())
    }

    fn wake_and_settle(&mut self, topic: usize, script: &Script) -> Result<Settled, SimError> {
        let cue = self.world.embedding(topic)?;
        let mut woken = self.memory.wake(self.now, &cue, script.budget)?;
        let seen = Seen::from(&woken);
        self.steps.push(Step {
            now: self.now,
            action: Action::Wake {
                cue: cue.clone(),
                seen,
            },
            changes: Vec::new(),
        });
        if self.reload {
            let saved = self.memory.save_with(&[&woken], &[])?;
            let (memory, mut awake, _) = Memory::load_with(&saved)?;
            self.memory = memory;
            woken = awake.pop().ok_or(SimError::NotReloaded)?;
        }

        let mut judged = Vec::new();
        for trace in woken.traces_mut() {
            let verdict = self.world.verdict(trace.probability());
            trace.judge(verdict);
            let (credit, missed) = match verdict {
                Verdict::Unchecked => (Credit::from(trace.probability()), MissedChance::NONE),
                Verdict::Used(credit) => (credit, MissedChance::NONE),
                Verdict::Unused(missed) => (Credit::NONE, missed),
            };
            judged.push(Judged {
                trace: trace.id().clone(),
                credit,
                checked: verdict != Verdict::Unchecked,
                missed,
            });
        }
        let told_again = self.world.told_again(topic)?;
        let settled = match &told_again {
            Some(message) => self.memory.settle_in(self.now, woken, message),
            None => self.memory.settle(self.now, woken),
        };
        let settled = settled.map_err(|unsettled| unsettled.error().clone())?;
        self.steps.push(Step {
            now: self.now,
            action: Action::Settle {
                situation: told_again.unwrap_or(cue),
                judged,
            },
            changes: settled.changes().to_vec(),
        });
        if self.reload {
            let saved = self.memory.save_with(&[], &[&settled])?;
            let (memory, _, mut reloaded) = Memory::load_with(&saved)?;
            self.memory = memory;
            return reloaded.pop().ok_or(SimError::NotReloaded);
        }
        Ok(settled)
    }

    fn form(&mut self, new: NewEngram, settled: &Settled) -> Result<(), SimError> {
        let new = match self.pick(20) {
            Some(old) => new.replacing(old),
            None => new,
        };
        let recorded = Box::new(new.clone());
        let (new, alongside) = if self.world.is_alongside() {
            let used = settled
                .used()
                .map(|(trace, credit)| (trace.clone(), credit))
                .collect();
            (new.alongside(settled), used)
        } else {
            (new, Vec::new())
        };
        let random = self.world.random_bytes();
        let changes = self.memory.form(self.now, random, new)?;
        let new = recorded;
        self.record(Action::Form { new, alongside }, changes)?;
        Ok(())
    }

    fn look_back(&mut self) -> Result<(), SimError> {
        let alive = self.alive();
        let Some((trace, situation, weight)) = self.world.look_back(&alive, &self.found)? else {
            return Ok(());
        };
        let changes = self
            .memory
            .weigh_situation(self.now, &trace, &situation, weight)?;
        self.found.push((trace.clone(), situation.clone()));
        let action = Action::WeighSituation {
            trace,
            situation,
            weight,
        };
        self.record(action, changes)
    }

    fn pick(&mut self, one_in: u32) -> Option<EngramId> {
        let alive = self.alive();
        self.world.pick(&alive, one_in)
    }

    fn alive(&self) -> Vec<EngramId> {
        let mut alive: Vec<_> = self
            .memory
            .traces()
            .map(|trace| trace.engram().clone())
            .collect();
        alive.dedup();
        alive
    }

    fn record(&mut self, action: Action, changes: Vec<Change>) -> Result<(), SimError> {
        self.steps.push(Step {
            now: self.now,
            action,
            changes,
        });
        if self.reload {
            self.memory = Memory::load(&self.memory.save())?;
        }
        Ok(())
    }
}
