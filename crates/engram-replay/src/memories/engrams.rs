use std::collections::{BTreeMap, BTreeSet};

use acton_engram::{
    Activity, Change, Credit, CreditTotal, Curve, Embedding, EmbeddingLength, FadeSettings, Hops,
    Matching, Memory as Engram, MemoryId, MemoryText, NewEngram, NewTrace, Now, Probability,
    RandomBytes, Rivals, Rules, Settled, Strength, Time, TokenCount, TraceId, TraceNumber, Verdict,
    Viscosity, WakeSettings, Woken,
};

use super::{Memory, Woke};
use crate::error::ReplayError;
use crate::recording::{Piece, Recording, Step};
use crate::version::{Kind, Version};

/// 1 January 2027. Real time only decides the order of the IDs here.
const START: u64 = 1_798_761_600_000;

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
}

impl<'recording> Engrams<'recording> {
    pub fn new(recording: &'recording Recording, version: &Version) -> Result<Self, ReplayError> {
        let id = MemoryId::new(Time::from_unix_millis(START)?, RandomBytes::new([0; 10]))?;
        Ok(Self {
            recording,
            memory: Engram::new(id, rules(version, recording.length())?),
            full_credit: matches!(
                version.kind,
                Kind::Engram {
                    full_credit: true,
                    ..
                }
            ),
            formed: 0,
            places: BTreeMap::new(),
            woken: None,
            settled: None,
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
            Viscosity::NORMAL,
        ))
    }

    fn drop_silent(&mut self, changes: &[Change]) {
        for change in changes {
            if let Change::Silenced { trace, .. } = change {
                self.places.remove(trace);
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

    fn form(
        &mut self,
        step: &Step,
        gist: Piece,
        details: &[(usize, Piece)],
    ) -> Result<(), ReplayError> {
        let Some(((_, first), rest)) = details.split_first() else {
            return Ok(());
        };
        let mut new = NewEngram::new(self.trace(gist)?, self.trace(*first)?);
        for (_, piece) in rest {
            new = new.with(self.trace(*piece)?)?;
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
        Ok(())
    }

    fn held(&self) -> usize {
        self.places.len()
    }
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
