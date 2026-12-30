use std::collections::{BTreeMap, BTreeSet};

use acton_engram::{
    Activity, Change, Credit, CreditTotal, Curve, Embedding, EmbeddingLength, FadeSettings, Hops,
    Matching, Memory as Engram, MemoryId, MemoryText, NewEngram, NewTrace, Now, Probability,
    RandomBytes, Rivals, Rules, Settled, Strength, Time, TokenCount, TraceId, TraceNumber, Verdict,
    Viscosity, WakeSettings, Woken,
};

use super::{Memory, Woke};
use crate::error::ReplayError;
use crate::recording::{Case, Piece, Recording, Step};
use crate::version::{Kind, Version};

/// 1 January 2027. Real time only decides the order of the IDs here.
const START: u64 = 1_798_761_600_000;

/// The most tokens to look through for a detail that is told again. No model
/// reads them.
const RECOGNIZE: u32 = 2_000;

/// The `acton-engram` crate.
pub struct Engrams<'recording> {
    recording: &'recording Recording,
    memory: Engram,
    full_credit: bool,
    formed: u64,
    /// The details that still have their words.
    places: BTreeMap<TraceId, usize>,
    woken: Option<Woken>,
    settled: Option<Settled>,
    /// The latest message, and how much a new detail matters for it.
    cue: Option<Embedding>,
    matters: Probability,
    /// The most that all the words may cost together.
    room: Option<TokenCount>,
}

impl<'recording> Engrams<'recording> {
    pub fn new(
        recording: &'recording Recording,
        case: &Case,
        version: &Version,
    ) -> Result<Self, ReplayError> {
        let Kind::Engram {
            full_credit,
            formed,
            room,
            ..
        } = version.kind
        else {
            return Err(ReplayError::NotAnEngram);
        };
        let id = MemoryId::new(Time::from_unix_millis(START)?, RandomBytes::new([0; 10]))?;
        Ok(Self {
            recording,
            memory: Engram::new(id, rules(version, recording.length())?),
            full_credit,
            formed: 0,
            places: BTreeMap::new(),
            woken: None,
            settled: None,
            cue: None,
            matters: Probability::new(formed)?,
            room: room.map(|share| share_of(case, share)),
        })
    }

    fn now(&self, step: &Step) -> Result<Now, ReplayError> {
        let time = Time::from_unix_millis(START + self.formed)?;
        Ok(Now::new(time, Activity::new(step.activity)?))
    }

    fn trace(&self, piece: Piece) -> Result<NewTrace, ReplayError> {
        Ok(NewTrace::new(
            MemoryText::new(format!("text {}", piece.text))?,
            Embedding::new(self.recording.vector(piece.text).to_vec())?,
            TokenCount::new(piece.tokens),
            Viscosity::new(piece.viscosity)?,
        ))
    }

    fn drop_silent(&mut self, changes: &[Change]) {
        for change in changes {
            match change {
                Change::Silenced { trace, .. } => drop(self.places.remove(trace)),
                Change::Ended { id } => self.places.retain(|trace, _| trace.engram() != id),
                _ => {}
            }
        }
    }
}

impl Memory for Engrams<'_> {
    fn fade(&mut self, step: &Step) -> Result<(), ReplayError> {
        let changes = self.memory.fade(self.now(step)?)?;
        self.drop_silent(&changes);
        Ok(())
    }

    fn wake(&mut self, step: &Step, cue: usize, budget: u32) -> Result<Woke, ReplayError> {
        let cue = Embedding::new(self.recording.vector(cue).to_vec())?;
        let woken = self
            .memory
            .wake(self.now(step)?, &cue, TokenCount::new(budget))?;
        let woke = Woke {
            places: woken
                .traces()
                .filter_map(|trace| self.places.get(trace.id()).copied())
                .collect(),
            tokens: woken.tokens().as_u32(),
        };
        self.woken = Some(woken);
        self.cue = Some(cue);
        Ok(woke)
    }

    fn settle(&mut self, step: &Step, needed: &BTreeSet<usize>) -> Result<(), ReplayError> {
        let Some(mut woken) = self.woken.take() else {
            return Ok(());
        };
        for trace in woken.traces_mut() {
            let place = self.places.get(trace.id());
            if self.full_credit || place.is_some_and(|place| needed.contains(place)) {
                trace.judge(Verdict::Used(Credit::FULL));
            }
        }
        let settled = self.memory.settle(self.now(step)?, woken)?;
        self.drop_silent(settled.changes());
        self.settled = Some(settled);
        Ok(())
    }

    fn recognize(
        &mut self,
        step: &Step,
        cue: usize,
        place: usize,
        piece: Piece,
    ) -> Result<bool, ReplayError> {
        let own = Embedding::new(self.recording.vector(piece.text).to_vec())?;
        let message = Embedding::new(self.recording.vector(cue).to_vec())?;
        let now = self.now(step)?;
        let mut woken = self.memory.wake(now, &own, TokenCount::new(RECOGNIZE))?;
        let mut known = false;
        for trace in woken.traces_mut() {
            let same = !known && self.places.get(trace.id()) == Some(&place);
            known |= same;
            trace.judge(Verdict::Used(if same {
                Credit::FULL
            } else {
                Credit::NONE
            }));
        }
        if known {
            let settled = self.memory.settle_in(now, woken, &message)?;
            self.drop_silent(settled.changes());
        }
        Ok(known)
    }

    fn form(
        &mut self,
        step: &Step,
        gist: Piece,
        details: &[(usize, Piece)],
    ) -> Result<(), ReplayError> {
        let Some(((_, first), rest)) = details.split_first() else {
            return Ok(());
        };
        let cue = self.cue.take();
        let detail = |piece| {
            let trace = self.trace(piece)?;
            Ok::<_, ReplayError>(match &cue {
                Some(cue) => trace.also_woken_by(cue.clone(), self.matters),
                None => trace,
            })
        };
        let mut new = NewEngram::new(self.trace(gist)?, detail(*first)?);
        for (_, piece) in rest {
            new = new.with(detail(*piece)?)?;
        }
        if let Some(settled) = self.settled.take() {
            new = new.alongside(&settled);
        }
        self.formed += 1;
        let changes = self
            .memory
            .form(self.now(step)?, RandomBytes::new([0; 10]), new)?;
        self.drop_silent(&changes);
        for change in &changes {
            if let Change::Formed { id, .. } = change {
                for (number, (place, _)) in (1..).zip(details) {
                    let trace = TraceId::new(id.clone(), TraceNumber::new(number));
                    self.places.insert(trace, *place);
                }
            }
        }
        if let Some(room) = self.room {
            let changes = self.memory.make_room(self.now(step)?, room)?;
            self.drop_silent(&changes);
        }
        Ok(())
    }

    fn held(&self) -> usize {
        self.places.len()
    }
}

/// This share of what the details of a conversation cost.
fn share_of(case: &Case, share: f64) -> TokenCount {
    let details = case.steps.iter().flat_map(|step| &step.fresh);
    let all: f64 = details.map(|(_, piece)| f64::from(piece.tokens)).sum();
    // A number that is too large becomes the largest count, and a negative one 0.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the cast does what this needs, and the share is a setting"
    )]
    TokenCount::new((all * share) as u32)
}

/// The settings that the plan doesn't vary are those of the simulator.
fn rules(version: &Version, length: usize) -> Result<Rules, ReplayError> {
    let Kind::Engram {
        hops,
        passed_on,
        link,
        boost,
        ease,
        trace_fade,
        link_fade,
        rivals: (most, usual, usual_spread),
        situations,
        learned,
        ..
    } = version.kind
    else {
        return Err(ReplayError::NotAnEngram);
    };
    let lasting = |fade: Option<f64>| fade.map_or(Ok(Activity::MAX), Activity::new);
    let fading = FadeSettings {
        fade_activity: lasting(trace_fade)?,
        curve: Curve::EXPONENTIAL,
        formed: Strength::ONE,
        floor: Strength::new(0.05)?,
        boost: Strength::new(0.5)?,
        boost_halves_at: CreditTotal::new(5.0)?,
        ceiling: Strength::new(1.5)?,
    };
    let associations = FadeSettings {
        fade_activity: lasting(link_fade)?,
        formed: Strength::new(link)?,
        boost: Strength::new(boost)?,
        ceiling: Strength::ONE,
        ..fading
    };
    let traces = Matching {
        slope: version.slope,
        middle: version.middle,
        rivals: Rivals {
            most,
            usual,
            usual_spread,
        },
    };
    let waking = WakeSettings {
        traces,
        situations: Matching {
            slope: situations.0,
            middle: situations.1,
            ..traces
        },
        learned_from_use: Probability::new(learned)?,
        hops: Hops::new(hops)?,
        passed_on: Probability::new(passed_on)?,
        ease,
        thrift: version.thrift,
        least_probability: Probability::new(version.least)?,
        missed_chance: Activity::NONE,
        embedding_length: EmbeddingLength::new(length)?,
    };
    Ok(Rules::new(fading, associations, waking)?)
}
