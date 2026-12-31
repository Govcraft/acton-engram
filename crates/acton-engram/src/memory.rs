use alloc::vec::Vec;
use core::fmt;

use crate::change::Change;
use crate::error::MemoryError;
use crate::new_engram::NewEngram;
use crate::now::Now;
use crate::rules::Rules;
use crate::saving::{InvalidSave, SavedMemory, impossible};
use crate::settled::{Settled, Used};
use crate::store::Store;
use crate::types::{
    Activity, Credit, Embedding, EngramId, MemoryId, MissedChance, Probability, RandomBytes, Time,
    TokenCount, TraceId, TraceNumber,
};
use crate::unsettled::Unsettled;
use crate::verdict::Verdict;
use crate::waking;
use crate::woken::{Woken, WokenTrace};

/// One memory: the engrams that are still alive, what associates them, and the
/// rules they wake and fade by.
///
/// Every call that depends on time takes [`Now`], the caller's real time and
/// activity. The same calls with the same arguments always give the same
/// results. A call that returns an error changes nothing.
///
/// Keep a separate `Memory` for each person or project whose memories must not
/// mix. A memory can move between threads but can't be copied, so it has one
/// owner. What it holds can only be read by [waking](Memory::wake) it: there is
/// no way to list its text, and printing it for debugging shows none.
#[derive(PartialEq)]
pub struct Memory {
    id: MemoryId,
    rules: Rules,
    latest: Option<Now>,
    store: Store,
}

impl fmt::Debug for Memory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Memory")
            .field("id", &self.id)
            .field("latest", &self.latest)
            .field("engrams", &self.store.engrams().count())
            .finish_non_exhaustive()
    }
}

impl Memory {
    /// Makes an empty memory.
    #[must_use]
    pub const fn new(id: MemoryId, rules: Rules) -> Self {
        Self {
            id,
            rules,
            latest: None,
            store: Store::new(),
        }
    }

    /// Returns the ID.
    #[must_use]
    pub const fn id(&self) -> &MemoryId {
        &self.id
    }

    /// Returns the rules that the memory was made with.
    #[must_use]
    pub const fn rules(&self) -> &Rules {
        &self.rules
    }

    /// Copies the whole memory into bytes, so that it can be
    /// [loaded](Memory::load) after a restart.
    ///
    /// The bytes hold text. See [`SavedMemory`] before you store them.
    ///
    /// What woke and isn't settled yet isn't part of a memory, so it isn't
    /// saved. [`Memory::save_with`] saves that too.
    #[must_use]
    pub fn save(&self) -> SavedMemory {
        self.seal(&[], &[])
    }

    /// Copies the whole memory into bytes, together with what is awake and what
    /// was settled and may still be used by
    /// [`NewEngram::alongside`](crate::NewEngram::alongside).
    ///
    /// The words of what is awake aren't saved again. They are the memory's own,
    /// and words that it has lost since then stay lost.
    ///
    /// # Errors
    ///
    /// Returns [`MemoryError::WrongMemory`] if any of them comes from another
    /// memory.
    pub fn save_with(
        &self,
        woken: &[&Woken],
        settled: &[&Settled],
    ) -> Result<SavedMemory, MemoryError> {
        let mut memories = woken
            .iter()
            .map(|woken| woken.memory())
            .chain(settled.iter().map(|settled| settled.memory()));
        if let Some(other) = memories.find(|memory| **memory != self.id) {
            return Err(MemoryError::WrongMemory {
                woke_in: other.clone(),
            });
        }
        Ok(self.seal(woken, settled))
    }

    fn seal(&self, woken: &[&Woken], settled: &[&Settled]) -> SavedMemory {
        SavedMemory::seal(|writer| {
            writer.text(self.id.as_str());
            self.rules.write(writer);
            writer.option(self.latest, |writer, latest| {
                writer.u64(latest.time.as_unix_millis());
                writer.f64(latest.activity.as_f64());
            });
            self.store.write(writer);
            writer.list(woken.iter(), |writer, woken| woken.write(writer));
            writer.list(settled.iter(), |writer, settled| settled.write(writer));
        })
    }

    /// Makes a memory again from what [`Memory::save`] returned. It behaves
    /// exactly as the saved one would have.
    ///
    /// A memory is meant to have one owner, and the compiler can't see to that
    /// here. Loading the same bytes twice, or loading them while the saved memory
    /// is still in use, gives two memories with one ID. What woke in one can then
    /// be settled in the other. Let go of the old one first.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidSave`] if another version of the crate saved the memory
    /// in a form that this one can't read, if the bytes are damaged or describe
    /// something that can't be a memory, or if something awake was saved with it.
    pub fn load(saved: &SavedMemory) -> Result<Self, InvalidSave> {
        let (memory, woken, settled) = Self::load_with(saved)?;
        if woken.is_empty() && settled.is_empty() {
            Ok(memory)
        } else {
            Err(InvalidSave::Awake)
        }
    }

    /// Makes a memory again from what [`Memory::save_with`] returned, together
    /// with what was awake and what was settled.
    ///
    /// **Both lists are in the order in which they were given to
    /// [`Memory::save_with`].** What was awake has its verdicts, and settles as it
    /// would have. Two things come back changed:
    ///
    /// - A trace whose words the memory had lost by then says `[forgotten]`.
    ///   Settling skips it, as it always does.
    /// - [`Settled::changes`] is empty.
    ///
    /// The warning about two owners at [`Memory::load`] holds here too. Within the
    /// memory that comes back, each waking can still be settled only once.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidSave`] if another version of the crate saved the memory
    /// in a form that this one can't read, or if the bytes are damaged or
    /// describe something that can't be a memory.
    pub fn load_with(saved: &SavedMemory) -> Result<(Self, Vec<Woken>, Vec<Settled>), InvalidSave> {
        let mut reader = saved.open()?;
        let id = MemoryId::parse(reader.text()?)
            .map_err(|_| impossible("the memory has no valid ID"))?;
        let rules = Rules::read(&mut reader)?;
        let latest = reader.option(|reader| {
            let time = Time::from_unix_millis(reader.u64()?);
            let activity = Activity::new(reader.f64()?);
            match (time, activity) {
                (Ok(time), Ok(activity)) => Ok(Now::new(time, activity)),
                _ => Err(impossible("the moment of the last change is out of range")),
            }
        })?;
        // Without a last change there is nothing in the store, and the start of
        // both clocks makes that so.
        let reached = latest.unwrap_or(Now::new(Time::START, Activity::NONE));
        let store = Store::read(&mut reader, reached, &rules)?;
        if latest.is_none() && store.engrams().next().is_some() {
            return Err(impossible("it holds engrams that never formed"));
        }
        let woken = reader.list(|reader| Woken::read(reader, &id, &rules, &store, reached.time))?;
        let settled = reader.list(|reader| Settled::read(reader, &id))?;
        reader.finish()?;
        let memory = Self {
            id,
            rules,
            latest,
            store,
        };
        Ok((memory, woken, settled))
    }

    /// Forms an engram, removes the one it replaces, and associates it with
    /// what was just used.
    ///
    /// If the replaced engram has already faded, the new one just forms. So
    /// does one that was to be associated with traces that are gone.
    ///
    /// # Errors
    ///
    /// Returns [`MemoryError`] if either clock went back, an embedding has the
    /// wrong length, a detail's end date isn't after `now`, `random` repeats
    /// the ID of an engram that is still alive, or the engram is to be
    /// associated with something from another memory.
    pub fn form(
        &mut self,
        now: Now,
        random: RandomBytes,
        new: NewEngram,
    ) -> Result<Vec<Change>, MemoryError> {
        self.check_clocks(now)?;
        self.check_new(now, &new)?;
        let id = EngramId::new(now.time, random)?;
        if self.store.contains(&id) {
            return Err(MemoryError::DuplicateId { id });
        }

        let mut changes = self.fade(now)?;
        changes.push(Change::Formed {
            id: id.clone(),
            details: u16::try_from(new.details().len()).unwrap_or(u16::MAX),
        });
        if let Some(old) = new.replaces().filter(|old| self.store.remove(old)) {
            changes.push(Change::Superseded {
                old: old.clone(),
                by: id.clone(),
            });
        }
        let gist = Used {
            trace: TraceId::new(id.clone(), TraceNumber::GIST),
            credit: Credit::FULL,
            viscosity: new.gist().viscosity(),
        };
        let used: Vec<_> = new
            .settled()
            .map_or_else(Vec::new, |settled| settled.used_traces().to_vec());
        self.store.insert(id, new, now, &self.rules);
        for used in used {
            if self.store.vitality(&used.trace).is_some() {
                changes.extend(self.store.join(now.activity, &gist, &used, &self.rules));
            }
        }
        Ok(changes)
    }

    /// Wakes the traces most likely to be needed for `cue`.
    ///
    /// A trace can wake because the cue matches it, or because the cue matches
    /// something it is associated with. Details are then chosen by their
    /// probability and their tokens. Gists get the tokens that details leave, but
    /// a gist whose details are all silent is chosen like a detail. A gist that
    /// costs no tokens always wakes with its details, so it can hold what a reader
    /// needs with any of them, such as who said it. The text
    /// together never costs more than `budget`, and part of it stays unspent when
    /// nothing else is likely enough.
    ///
    /// Waking changes nothing. To make what helped last longer, pass the result
    /// to [`Memory::settle`].
    ///
    /// # Errors
    ///
    /// Returns [`MemoryError`] if either clock went back, or `cue` has the wrong
    /// length.
    pub fn wake(
        &self,
        now: Now,
        cue: &Embedding,
        budget: TokenCount,
    ) -> Result<Woken, MemoryError> {
        self.check_clocks(now)?;
        self.check_length(cue)?;
        let engrams = waking::wake(&self.store, now, cue, budget, &self.rules);
        Ok(Woken::new(self.id.clone(), cue.clone(), engrams))
    }

    /// Lets what woke go dormant again, changed by its use.
    ///
    /// Each trace is strengthened or weakened by its
    /// [verdict](crate::Verdict), and traces that earned credit together become
    /// associated, or more strongly so. A trace that was checked and helped also
    /// learns the cue, as a [situation](Self::weigh_situation) in which it
    /// matters. One that nobody checked learns nothing, or whatever woke would
    /// keep waking because it had woken. Traces that fell silent since they woke
    /// are skipped. A trace that a missed chance makes too faint falls silent at
    /// once.
    ///
    /// # Errors
    ///
    /// Returns [`Unsettled`], which gives `woken` back, if either clock went
    /// back or `woken` comes from another memory.
    pub fn settle(&mut self, now: Now, woken: Woken) -> Result<Settled, Unsettled> {
        let cue = woken.cue().clone();
        self.settle_in(now, woken, &cue)
    }

    /// Settles what woke, like [`Memory::settle`], but what helped learns
    /// `situation` instead of the cue that woke it.
    ///
    /// It is for something that is told again. Before forming an engram, wake
    /// the memory with the cue of each new detail. If a trace that wakes says the
    /// same, judge it as [used](Verdict::Used) and the others as unused, and
    /// settle them in the situation in which it was told again, which is usually
    /// the embedding of the whole message. Then leave the detail out of the new
    /// engram. The old trace grows stronger and keeps all it has learned. A
    /// second copy would start with nothing, and cost its tokens again.
    ///
    /// # Errors
    ///
    /// Returns [`Unsettled`], which gives `woken` back, if either clock went
    /// back, `woken` comes from another memory, or `situation` has the wrong
    /// length.
    pub fn settle_in(
        &mut self,
        now: Now,
        woken: Woken,
        situation: &Embedding,
    ) -> Result<Settled, Unsettled> {
        if *woken.memory() != self.id {
            let error = MemoryError::WrongMemory {
                woke_in: woken.memory().clone(),
            };
            return Err(Unsettled::new(error, woken));
        }
        if let Err(error) = self.check_length(situation) {
            return Err(Unsettled::new(error, woken));
        }
        let mut changes = match self.fade(now) {
            Ok(changes) => changes,
            Err(error) => return Err(Unsettled::new(error, woken)),
        };
        let used = self.credit(now.activity, &woken, situation, &mut changes);
        self.join(now.activity, &used, &mut changes);
        self.wear(now, &woken, &mut changes);
        Ok(Settled::new(self.id.clone(), changes, used))
    }

    /// Sets how much a trace matters in a situation, after it formed.
    ///
    /// Something outside the crate, such as a model that looks back over the
    /// memory, decides which situations those are. `weight` is the chance that the
    /// trace is needed when the situation comes up. The same situation again
    /// changes its weight, and a weight of 0 removes it. The words, the strength
    /// and the age of the trace stay as they are.
    ///
    /// A silent detail can be given situations too, because its cues can still
    /// wake the rest of its engram. If the engram is gone, only the fading is
    /// reported. That isn't an error, because it may have faded since the caller
    /// last saw it.
    ///
    /// # Errors
    ///
    /// Returns [`MemoryError`] if either clock went back, or `situation` has the
    /// wrong length.
    pub fn weigh_situation(
        &mut self,
        now: Now,
        trace: &TraceId,
        situation: &Embedding,
        weight: Probability,
    ) -> Result<Vec<Change>, MemoryError> {
        self.check_clocks(now)?;
        self.check_length(situation)?;
        let mut changes = self.fade(now)?;
        changes.extend(self.store.weigh(trace, situation, weight));
        Ok(changes)
    }

    /// Removes a whole engram, however strong it is.
    ///
    /// Forgetting an engram that is already gone isn't an error, because it may
    /// have faded since the caller last saw it.
    ///
    /// # Errors
    ///
    /// Returns [`MemoryError::TimeWentBack`] or
    /// [`MemoryError::ActivityWentBack`] if either clock went back.
    pub fn forget(&mut self, now: Now, id: &EngramId) -> Result<Vec<Change>, MemoryError> {
        let mut changes = self.fade(now)?;
        if self.store.remove(id) {
            changes.push(Change::Forgotten { id: id.clone() });
        }
        Ok(changes)
    }

    /// Carries out the fading up to `now`.
    ///
    /// Everything is reported with when it faded, not when it was noticed. End
    /// dates come first, by time, and then what became too faint, by activity.
    /// The other calls that change a memory do this first, so calling it is only
    /// needed to learn about fading as it happens. Calling it more often never
    /// changes what is left.
    ///
    /// # Errors
    ///
    /// Returns [`MemoryError::TimeWentBack`] or
    /// [`MemoryError::ActivityWentBack`] if either clock went back.
    pub fn fade(&mut self, now: Now) -> Result<Vec<Change>, MemoryError> {
        self.check_clocks(now)?;
        let before = self.latest.map_or(Activity::NONE, |latest| latest.activity);
        self.latest = Some(now);
        Ok(self.store.fade(before, now))
    }

    /// Carries out the fading up to `now`, and then forgets more until the words
    /// that are left cost no more than `room`.
    ///
    /// Details go one by one, the one that would become too faint first before
    /// the others. That depends on how long ago it was formed or used, and on its
    /// [viscosity](crate::Viscosity). A silent detail keeps its cues, as after any
    /// fading. A gist goes after the last of its details, and its engram ends with
    /// it. Nothing here looks at how much a detail costs, so a long one can go
    /// where a short one would have been enough.
    ///
    /// **What goes matters more than how much.** With equal viscosities, the
    /// oldest details that nobody used go first. In our tests with a model, a
    /// memory that dropped half of its words at random answered no better in small
    /// pieces than in whole messages. It answered much better when the pieces with
    /// the most common words went first. A caller gets that by giving a detail a
    /// higher viscosity, the rarer its words are, which is what
    /// [`Vocabulary`](crate::Vocabulary) does.
    ///
    /// Let details fade slowly for that, over at least eight times as many
    /// tokens of conversation as there is room for. With faster fading, age
    /// decides what goes, and most of the advantage is lost.
    ///
    /// # Errors
    ///
    /// Returns [`MemoryError::TimeWentBack`] or
    /// [`MemoryError::ActivityWentBack`] if either clock went back.
    pub fn make_room(&mut self, now: Now, room: TokenCount) -> Result<Vec<Change>, MemoryError> {
        let mut changes = self.fade(now)?;
        changes.extend(self.store.make_room(now.activity, room));
        Ok(changes)
    }

    /// Returns what all the words cost together as of the last change, gists
    /// included.
    #[must_use]
    pub fn tokens(&self) -> TokenCount {
        self.store.tokens()
    }

    /// Returns the next end date, or `None` if no detail with words has one.
    ///
    /// A caller that wants to act on it can sleep until then.
    #[must_use]
    pub fn next_end_date(&self) -> Option<Time> {
        self.store.next_end_date()
    }

    /// Returns the activity at which the next trace or association will be too
    /// faint, or `None` if nothing is left to fade.
    ///
    /// An end date can silence a detail sooner. A gist that is too faint stays
    /// for as long as a detail does.
    #[must_use]
    pub fn next_faint(&self) -> Option<Activity> {
        let now = self.latest.map_or(Activity::NONE, |latest| latest.activity);
        self.store.next_faint(now)
    }

    /// Lists the traces that have words as of the last change, oldest first.
    pub fn traces(&self) -> impl Iterator<Item = TraceId> {
        self.store.traces()
    }

    fn credit(
        &mut self,
        now: Activity,
        woken: &Woken,
        situation: &Embedding,
        changes: &mut Vec<Change>,
    ) -> Vec<Used> {
        let mut used = Vec::new();
        for trace in woken.traces() {
            let credit = trace.verdict().credit(trace.probability());
            let Some(viscosity) = self
                .store
                .vitality(trace.id())
                .map(crate::vitality::Vitality::viscosity)
                .filter(|_| credit > Credit::NONE)
            else {
                continue;
            };
            changes.extend(self.store.strengthen(now, trace.id(), credit, &self.rules));
            if let Verdict::Used(credit) = trace.verdict() {
                changes.extend(self.store.learn(trace.id(), situation, credit, &self.rules));
            }
            used.push(Used {
                trace: trace.id().clone(),
                credit,
                viscosity,
            });
        }
        used
    }

    fn join(&mut self, now: Activity, used: &[Used], changes: &mut Vec<Change>) {
        for (place, a) in used.iter().enumerate() {
            for b in used.iter().skip(place + 1) {
                changes.extend(self.store.join(now, a, b, &self.rules));
            }
        }
    }

    fn wear(&mut self, now: Now, woken: &Woken, changes: &mut Vec<Change>) {
        if self.rules.waking().missed_chance == Activity::NONE {
            return;
        }
        let missed = |trace: &WokenTrace| trace.verdict().missed();
        for trace in woken
            .traces()
            .filter(|trace| missed(trace) > MissedChance::NONE)
        {
            changes.extend(
                self.store
                    .weaken(now.activity, trace.id(), missed(trace), &self.rules),
            );
        }
        changes.extend(self.store.fade(now.activity, now));
    }

    fn check_clocks(&self, now: Now) -> Result<(), MemoryError> {
        match self.latest {
            Some(latest) if now.time < latest.time => Err(MemoryError::TimeWentBack {
                latest: latest.time,
                given: now.time,
            }),
            Some(latest) if now.activity < latest.activity => Err(MemoryError::ActivityWentBack {
                latest: latest.activity,
                given: now.activity,
            }),
            _ => Ok(()),
        }
    }

    fn check_new(&self, now: Now, new: &NewEngram) -> Result<(), MemoryError> {
        for trace in new.traces() {
            self.check_length(trace.cue())?;
            for (situation, _) in trace.situations() {
                self.check_length(situation)?;
            }
        }
        for (detail, number) in new.details().iter().zip(1..=u16::MAX) {
            if let Some(ends_at) = detail.ends_at().filter(|ends_at| *ends_at <= now.time) {
                return Err(MemoryError::AlreadyEnded {
                    detail: TraceNumber::new(number),
                    ends_at,
                    now: now.time,
                });
            }
        }
        match new.settled() {
            Some(settled) if *settled.memory() != self.id => Err(MemoryError::WrongMemory {
                woke_in: settled.memory().clone(),
            }),
            _ => Ok(()),
        }
    }

    fn check_length(&self, embedding: &Embedding) -> Result<(), MemoryError> {
        let expected = self.rules.waking().embedding_length;
        let actual = embedding.length();
        if actual == expected {
            Ok(())
        } else {
            Err(MemoryError::WrongEmbeddingLength { expected, actual })
        }
    }
}
