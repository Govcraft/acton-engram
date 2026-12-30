use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use crate::associations::{Associations, Joined};
use crate::change::Change;
use crate::cues::Cues;
use crate::engram::Engram;
use crate::fade_reason::FadeReason;
use crate::new_engram::NewEngram;
use crate::now::Now;
use crate::rules::Rules;
use crate::saving::{InvalidSave, Reader, Writer, impossible};
use crate::settled::Used;
use crate::situations::{SituationNumber, Situations};
use crate::types::{
    Activity, Credit, Embedding, EngramId, MissedChance, Pair, Probability, Strength, Time,
    TokenCount, TraceId, TraceNumber, Viscosity,
};
use crate::vitality::{Moved, Vitality};

/// Every engram that is still alive, and the associations between them.
///
/// Every association leads to traces that are here: when an engram goes, so do
/// the associations that lead to it, and the situations that only it mattered
/// in.
#[derive(Debug, Clone, PartialEq)]
pub struct Store {
    engrams: BTreeMap<EngramId, Engram>,
    across: Associations<TraceId>,
    situations: Situations,
}

/// Something that can fade, in the order in which things that fade at the same
/// moment are handled.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Fading {
    Association(Pair<TraceId>),
    Detail(TraceId),
    Gist(EngramId),
}

impl Store {
    pub const fn new() -> Self {
        Self {
            engrams: BTreeMap::new(),
            across: Associations::new(),
            situations: Situations::new(),
        }
    }

    pub fn write(&self, writer: &mut Writer) {
        self.situations.write(writer);
        writer.list(self.engrams.iter(), |writer, (id, engram)| {
            writer.text(id.as_str());
            engram.write(writer);
        });
        // There are many more associations than engrams, so an association names
        // an engram by its place above. Both of its ends are in the store.
        let places: BTreeMap<_, _> = self.engrams.keys().zip(0..).collect();
        self.across.write(writer, |writer, trace| {
            writer.u64(places.get(trace.engram()).copied().unwrap_or(u64::MAX));
            writer.u16(trace.number().as_u16());
        });
    }

    /// Reads what [`Store::write`] wrote. `latest` is the moment of the last
    /// change to the memory.
    pub fn read(reader: &mut Reader<'_>, latest: Now, rules: &Rules) -> Result<Self, InvalidSave> {
        let situations = Situations::read(reader, rules.waking().embedding_length)?;
        let engrams = reader.list(|reader| {
            let id = EngramId::parse(reader.text()?)
                .map_err(|_| impossible("an engram has no valid ID"))?;
            Ok((id, Engram::read(reader, latest, rules, &situations)?))
        })?;
        if !engrams.is_sorted_by(|(a, _), (b, _)| a < b) {
            return Err(impossible("engrams are out of order"));
        }
        let across = Associations::read(reader, latest.activity, rules.associations(), |reader| {
            let place = reader.count()?;
            let number = TraceNumber::new(reader.u16()?);
            let (id, engram) = engrams
                .get(place)
                .ok_or_else(|| impossible("an association leads to an engram that isn't there"))?;
            if engram.has(number) {
                Ok(TraceId::new(id.clone(), number))
            } else {
                Err(impossible(
                    "an association leads to a trace that isn't there",
                ))
            }
        })?;
        if across.iter().any(|(pair, _)| inside(pair).is_some()) {
            return Err(impossible("an engram's own association is kept outside it"));
        }
        let store = Self {
            engrams: engrams.into_iter().collect(),
            across,
            situations,
        };
        if store.situations.are(&mattered_in(store.engrams.values())) {
            Ok(store)
        } else {
            Err(impossible("a situation is kept that no trace matters in"))
        }
    }

    pub fn contains(&self, id: &EngramId) -> bool {
        self.engrams.contains_key(id)
    }

    pub fn engrams(&self) -> impl Iterator<Item = (&EngramId, &Engram)> {
        self.engrams.iter()
    }

    pub fn engram(&self, id: &EngramId) -> Option<&Engram> {
        self.engrams.get(id)
    }

    pub const fn across(&self) -> &Associations<TraceId> {
        &self.across
    }

    pub fn insert(&mut self, id: EngramId, new: NewEngram, now: Now, rules: &Rules) {
        let situations: Vec<_> = (0..)
            .zip(new.traces())
            .flat_map(|(number, trace)| {
                let trace_id = TraceId::new(id.clone(), TraceNumber::new(number));
                let situations = trace.situations().iter().cloned();
                situations.map(move |(situation, weight)| (trace_id.clone(), situation, weight))
            })
            .collect();
        self.engrams.insert(id, Engram::form(new, now, rules));
        for (trace, situation, weight) in situations {
            self.weigh(&trace, &situation, weight);
        }
    }

    /// Removes an engram and the associations that lead to it. Returns whether
    /// it was there.
    pub fn remove(&mut self, id: &EngramId) -> bool {
        self.across.remove_touching(|end| end.engram() == id);
        let Some(removed) = self.engrams.remove(id) else {
            return false;
        };
        self.let_go(mattered_in([&removed]));
        true
    }

    /// Drops those of `situations` that no trace matters in any more.
    fn let_go(&mut self, mut situations: BTreeSet<SituationNumber>) {
        for cues in self.engrams.values().flat_map(Engram::cues) {
            if situations.is_empty() {
                return;
            }
            situations.retain(|situation| cues.weight(*situation) == Probability::ZERO);
        }
        self.situations.remove(&situations);
    }

    pub const fn situations(&self) -> &Situations {
        &self.situations
    }

    /// Sets how much a trace matters in a situation, a silent trace included.
    /// Returns nothing if that is how it was, or if the trace is gone.
    pub fn weigh(
        &mut self,
        trace: &TraceId,
        situation: &Embedding,
        weight: Probability,
    ) -> Option<Change> {
        let known = self.situations.find(situation);
        let cues = self
            .engrams
            .get_mut(trace.engram())?
            .cues_mut(trace.number())?;
        let before = known.map_or(Probability::ZERO, |known| cues.weight(known));
        if before == weight {
            return None;
        }
        let situation = known.unwrap_or_else(|| self.situations.add(situation));
        cues.weigh(situation, weight);
        if weight == Probability::ZERO {
            self.let_go(BTreeSet::from([situation]));
        }
        Some(Change::SituationWeighed {
            trace: trace.clone(),
            before,
            after: weight,
        })
    }

    /// Associates a trace with the situation that it was just used in, or
    /// strengthens that association. The weight goes part of the way to 1, and
    /// how much of it depends on the credit.
    pub fn learn(
        &mut self,
        trace: &TraceId,
        situation: &Embedding,
        credit: Credit,
        rules: &Rules,
    ) -> Option<Change> {
        let learned = rules.waking().learned_from_use.as_f64() * credit.as_f64();
        if learned <= 0.0 {
            return None;
        }
        let known = self.situations.find(situation);
        let before = known.map_or(Probability::ZERO, |known| {
            self.engrams
                .get(trace.engram())
                .and_then(|engram| engram.cues().nth(usize::from(trace.number().as_u16())))
                .map_or(Probability::ZERO, |cues| cues.weight(known))
        });
        self.weigh(trace, situation, before.or(learned))
    }

    /// Returns how alive a trace is, or `None` if it is silent or gone.
    pub fn vitality(&self, trace: &TraceId) -> Option<&Vitality> {
        self.engrams.get(trace.engram())?.vitality(trace.number())
    }

    fn vitality_mut(&mut self, trace: &TraceId) -> Option<&mut Vitality> {
        self.engrams
            .get_mut(trace.engram())?
            .vitality_mut(trace.number())
    }

    pub fn strengthen(
        &mut self,
        now: Activity,
        trace: &TraceId,
        credit: Credit,
        rules: &Rules,
    ) -> Option<Change> {
        let moved = self
            .vitality_mut(trace)?
            .strengthen(now, credit, rules.traces());
        Some(Change::Strengthened {
            trace: trace.clone(),
            before: moved.before,
            after: moved.after,
            faint_at: moved.faint_at,
        })
    }

    pub fn weaken(
        &mut self,
        now: Activity,
        trace: &TraceId,
        missed: MissedChance,
        rules: &Rules,
    ) -> Option<Change> {
        let extra = rules.waking().missed_chance.times(missed.as_f64());
        let moved = self.vitality_mut(trace)?.weaken(now, extra, rules.traces());
        Some(Change::Weakened {
            trace: trace.clone(),
            before: moved.before,
            after: moved.after,
            faint_at: moved.faint_at,
        })
    }

    /// Associates two traces that earned credit together, or strengthens their
    /// association.
    pub fn join(&mut self, now: Activity, a: &Used, b: &Used, rules: &Rules) -> Option<Change> {
        let pair = Pair::new(a.trace.clone(), b.trace.clone())?;
        let credit = a.credit.jointly(b.credit);
        let viscosity = a.viscosity.thicker(b.viscosity);
        let joined = self.join_pair(now, &pair, viscosity, credit, rules)?;
        let between = pair.into_ends();
        Some(match joined {
            Joined::Formed(Moved {
                after, faint_at, ..
            }) => Change::Associated {
                between,
                strength: after,
                faint_at,
            },
            Joined::Strengthened(Moved {
                before,
                after,
                faint_at,
            }) => Change::Reassociated {
                between,
                before,
                after,
                faint_at,
            },
        })
    }

    fn join_pair(
        &mut self,
        now: Activity,
        pair: &Pair<TraceId>,
        viscosity: Viscosity,
        credit: Credit,
        rules: &Rules,
    ) -> Option<Joined> {
        let rules = rules.associations();
        if rules.boost <= Strength::NONE {
            return None;
        }
        match inside(pair) {
            Some((id, numbers)) => self
                .engrams
                .get_mut(id)?
                .within_mut()
                .join(numbers, viscosity, now, credit, rules),
            None => self
                .across
                .join(pair.clone(), viscosity, now, credit, rules),
        }
    }

    /// Carries out all the fading up to `now`, in the order in which it
    /// happened. `before` is the activity of the call before this one.
    pub fn fade(&mut self, before: Activity, now: Now) -> Vec<Change> {
        let mut due = self.due(now);
        due.sort_unstable();
        due.into_iter()
            .flat_map(|(reason, what)| {
                // Time is taken to pass before activity goes up.
                let reached = match reason {
                    FadeReason::EndDate { .. } => before,
                    FadeReason::TooFaint { at } | FadeReason::NoRoom { at } => at,
                };
                self.carry_out(reason, reached, what)
            })
            .collect()
    }

    /// Counts the tokens of every trace that has words as of the last change.
    pub fn tokens(&self) -> TokenCount {
        self.engrams
            .values()
            .flat_map(Engram::lasting)
            .fold(TokenCount::ZERO, |total, (_, tokens, _)| {
                total.saturating_add(tokens)
            })
    }

    /// Takes words away until what is left costs no more than `room`. The trace
    /// that would become too faint first goes first, and a gist goes after the
    /// last of its details.
    pub fn make_room(&mut self, now: Activity, room: TokenCount) -> Vec<Change> {
        let mut weakest: Vec<_> = self
            .engrams
            .iter()
            .flat_map(|(id, engram)| {
                engram.lasting().map(move |(number, tokens, faint_at)| {
                    let gist = number == TraceNumber::GIST;
                    (faint_at, gist, TraceId::new(id.clone(), number), tokens)
                })
            })
            .collect();
        weakest.sort_unstable();
        // Counted in a wider type, because the total can be more than a count holds.
        let mut left: u64 = weakest
            .iter()
            .map(|(_, _, _, tokens)| u64::from(tokens.as_u32()))
            .sum();
        let mut changes = Vec::new();
        for (_, gist, trace, tokens) in weakest {
            if left <= u64::from(room.as_u32()) {
                break;
            }
            left -= u64::from(tokens.as_u32());
            if gist {
                let id = trace.engram().clone();
                self.remove(&id);
                changes.push(Change::Ended { id });
            } else if let Some(engram) = self.engrams.get_mut(trace.engram()) {
                engram.silence(trace.number());
                let reason = FadeReason::NoRoom { at: now };
                changes.push(Change::Silenced { trace, reason });
            }
        }
        changes
    }

    fn due(&self, now: Now) -> Vec<(FadeReason, Fading)> {
        let faint = |at: Activity| (at <= now.activity).then_some(FadeReason::TooFaint { at });
        let across = self.across.iter().filter_map(|(pair, link)| {
            Some((faint(link.faint_at())?, Fading::Association(pair.clone())))
        });
        let inside = self.engrams.iter().flat_map(|(id, engram)| {
            let links = engram.within().iter().filter_map(|(numbers, link)| {
                let ends = Pair::new(
                    TraceId::new(id.clone(), *numbers.first()),
                    TraceId::new(id.clone(), *numbers.second()),
                )?;
                Some((faint(link.faint_at())?, Fading::Association(ends)))
            });
            let details = engram.silences(now).map(|(number, reason)| {
                let detail = TraceId::new(id.clone(), number);
                (reason, Fading::Detail(detail))
            });
            let gist = faint(engram.gist_faint_at()).map(|at| (at, Fading::Gist(id.clone())));
            links.chain(details).chain(gist)
        });
        across.chain(inside).collect()
    }

    fn carry_out(
        &mut self,
        reason: FadeReason,
        reached: Activity,
        what: Fading,
    ) -> impl Iterator<Item = Change> + use<> {
        let (gone, touched) = match what {
            Fading::Association(pair) => {
                let gone = self.dissociate(&pair).then(|| Change::Dissociated {
                    between: pair.into_ends(),
                    at: reached,
                });
                (gone, None)
            }
            Fading::Detail(trace) => {
                let id = trace.engram().clone();
                let gone = self
                    .engrams
                    .get_mut(&id)
                    .is_some_and(|engram| engram.silence(trace.number()))
                    .then_some(Change::Silenced { trace, reason });
                (gone, Some(id))
            }
            Fading::Gist(id) => (None, Some(id)),
        };
        let ended = touched
            .filter(|id| self.is_over(id, reached) && self.remove(id))
            .map(|id| Change::Ended { id });
        gone.into_iter().chain(ended)
    }

    fn is_over(&self, id: &EngramId, reached: Activity) -> bool {
        self.engrams
            .get(id)
            .is_some_and(|engram| engram.is_over(reached))
    }

    fn dissociate(&mut self, pair: &Pair<TraceId>) -> bool {
        match inside(pair) {
            Some((id, numbers)) => self
                .engrams
                .get_mut(id)
                .is_some_and(|engram| engram.within_mut().remove(&numbers)),
            None => self.across.remove(pair),
        }
    }

    /// Lists the traces that have words as of the last change, oldest first.
    pub fn traces(&self) -> impl Iterator<Item = TraceId> {
        self.engrams.iter().flat_map(|(id, engram)| {
            engram
                .numbers()
                .map(|number| TraceId::new(id.clone(), number))
        })
    }

    pub fn next_end_date(&self) -> Option<Time> {
        self.engrams.values().flat_map(Engram::end_dates).min()
    }

    /// Returns when something will next be too faint after `now`. A gist that
    /// is too faint already is only waiting for its details.
    pub fn next_faint(&self, now: Activity) -> Option<Activity> {
        self.engrams
            .values()
            .flat_map(Engram::faint_moments)
            .chain(self.across.iter().map(|(_, link)| link.faint_at()))
            .filter(|at| *at > now)
            .min()
    }
}

/// Returns the situations in which the traces of some engrams matter.
fn mattered_in<'memory>(
    engrams: impl IntoIterator<Item = &'memory Engram>,
) -> BTreeSet<SituationNumber> {
    engrams
        .into_iter()
        .flat_map(Engram::cues)
        .flat_map(Cues::situations)
        .map(|(situation, _)| situation)
        .collect()
}

/// Returns the engram and the numbers of a pair that is all in one engram.
fn inside(pair: &Pair<TraceId>) -> Option<(&EngramId, Pair<TraceNumber>)> {
    let (a, b) = (pair.first(), pair.second());
    let numbers = Pair::new(a.number(), b.number())?;
    (a.engram() == b.engram()).then_some((a.engram(), numbers))
}
