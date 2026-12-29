use core::error::Error;
use core::time::Duration;

use acton_engram::{
    Activity, Change, CreditTotal, Curve, Embedding, EmbeddingLength, EngramId, FadeSettings, Hops,
    Matching, Memory, MemoryId, MemoryText, NewDetail, NewEngram, NewTrace, Now, Probability,
    RandomBytes, Rivals, Rules, Settled, Strength, Time, TokenCount, TraceId, TraceNumber, Verdict,
    Viscosity, WakeSettings,
};

pub type TestResult = Result<(), Box<dyn Error>>;

/// 1 January 2027, when every test begins.
const START: u64 = 1_798_761_600_000;

pub const fn random(seed: u8) -> RandomBytes {
    RandomBytes::new([seed; RandomBytes::LEN])
}

pub fn date(days: u32) -> Result<Time, Box<dyn Error>> {
    Ok(Time::from_unix_millis(START)?.after(Duration::from_hours(24) * days))
}

/// A day on which the caller has counted one unit of activity for every day so
/// far.
pub fn day(days: u32) -> Result<Now, Box<dyn Error>> {
    Ok(Now::new(date(days)?, Activity::new(f64::from(days))?))
}

/// Settings under which a trace of viscosity 1 lasts about 15 units.
pub fn traces() -> Result<FadeSettings, Box<dyn Error>> {
    Ok(FadeSettings {
        fade_activity: Activity::new(5.0)?,
        curve: Curve::EXPONENTIAL,
        formed: Strength::ONE,
        floor: Strength::new(0.05)?,
        boost: Strength::new(0.5)?,
        boost_halves_at: CreditTotal::new(5.0)?,
        ceiling: Strength::new(1.5)?,
    })
}

/// Settings under which associations neither fade nor change.
pub fn fixed_associations() -> Result<FadeSettings, Box<dyn Error>> {
    Ok(FadeSettings {
        fade_activity: Activity::MAX,
        formed: Strength::new(0.5)?,
        boost: Strength::NONE,
        ceiling: Strength::ONE,
        ..traces()?
    })
}

/// Settings under which only a match with a trace's own cues wakes it.
pub fn matching() -> Result<WakeSettings, Box<dyn Error>> {
    let matching = Matching {
        slope: 12.0,
        middle: 0.7,
        rivals: Rivals::NONE,
    };
    Ok(WakeSettings {
        traces: matching,
        situations: matching,
        learned_from_use: Probability::ZERO,
        hops: Hops::NONE,
        passed_on: Probability::new(1.0)?,
        ease: 0.0,
        thrift: 1.0,
        least_probability: Probability::new(0.1)?,
        missed_chance: Activity::new(2.5)?,
        embedding_length: EmbeddingLength::new(2)?,
    })
}

/// Settings that leave associations out, for tests of everything else.
pub fn rules() -> Result<Rules, Box<dyn Error>> {
    Ok(Rules::new(traces()?, fixed_associations()?, matching()?)?)
}

/// The same settings with another curve.
pub fn rules_with_curve(curve: f64) -> Result<Rules, Box<dyn Error>> {
    let traces = FadeSettings {
        curve: Curve::new(curve)?,
        ..traces()?
    };
    Ok(Rules::new(traces, fixed_associations()?, matching()?)?)
}

/// The direction of the cue that most tests use.
pub const ALONG: [f32; 2] = [1.0, 0.0];

pub fn embedding(direction: [f32; 2]) -> Result<Embedding, Box<dyn Error>> {
    Ok(Embedding::new(direction.to_vec())?)
}

pub const PLENTY: TokenCount = TokenCount::new(10_000);

/// A trace that costs 10 tokens and points along the first axis.
pub fn trace(text: &str, viscosity: f64) -> Result<NewTrace, Box<dyn Error>> {
    trace_towards(text, viscosity, ALONG)
}

pub fn trace_towards(
    text: &str,
    viscosity: f64,
    direction: [f32; 2],
) -> Result<NewTrace, Box<dyn Error>> {
    Ok(NewTrace::new(
        MemoryText::new(text)?,
        embedding(direction)?,
        TokenCount::new(10),
        Viscosity::new(viscosity)?,
    ))
}

/// An engram whose gist costs 4 tokens, points along the first axis and is as
/// thin as a trace of viscosity 1.
pub fn engram<D: Into<NewDetail>>(
    gist: &str,
    details: impl IntoIterator<Item = D>,
) -> Result<NewEngram, Box<dyn Error>> {
    let gist = NewTrace::new(
        MemoryText::new(gist)?,
        embedding(ALONG)?,
        TokenCount::new(4),
        Viscosity::NORMAL,
    );
    engram_about(gist, details)
}

pub fn engram_about<D: Into<NewDetail>>(
    gist: NewTrace,
    details: impl IntoIterator<Item = D>,
) -> Result<NewEngram, Box<dyn Error>> {
    let mut details = details.into_iter();
    let first = details.next().ok_or("an engram needs a detail")?;
    details.try_fold(NewEngram::new(gist, first), |engram, detail| {
        Ok(engram.with(detail)?)
    })
}

/// Four details with viscosities 16, 4, 2 and 1, so the last fades first.
pub fn dinner() -> Result<NewEngram, Box<dyn Error>> {
    engram(
        "Dinner with Ana",
        [
            trace("Ana is allergic to peanuts", 16.0)?,
            trace("she is moving to Lisbon in March", 4.0)?,
            trace("we ate at the Thai place on 5th", 2.0)?,
            trace("it rained and we waited 20 minutes for a table", 1.0)?,
        ],
    )
}

pub fn empty(rules: Rules) -> Result<Memory, Box<dyn Error>> {
    Ok(Memory::new(MemoryId::new(date(0)?, random(0))?, rules))
}

/// A memory that formed one engram on day 0, and its ID.
pub fn memory_of(new: NewEngram) -> Result<(Memory, EngramId), Box<dyn Error>> {
    memory_with(rules()?, new)
}

pub fn memory_with(rules: Rules, new: NewEngram) -> Result<(Memory, EngramId), Box<dyn Error>> {
    let mut memory = empty(rules)?;
    let id = form(&mut memory, day(0)?, 1, new)?;
    Ok((memory, id))
}

/// Forms an engram and returns its ID.
pub fn form(
    memory: &mut Memory,
    now: Now,
    seed: u8,
    new: NewEngram,
) -> Result<EngramId, Box<dyn Error>> {
    memory
        .form(now, random(seed), new)?
        .into_iter()
        .find_map(|change| match change {
            Change::Formed { id, .. } => Some(id),
            _ => None,
        })
        .ok_or_else(|| "no engram formed".into())
}

pub const fn trace_id(id: EngramId, number: u16) -> TraceId {
    TraceId::new(id, TraceNumber::new(number))
}

/// Lists the numbers of the details that still have words.
pub fn details(memory: &Memory) -> Vec<u16> {
    memory
        .traces()
        .map(|trace| trace.number().as_u16())
        .filter(|number| *number > 0)
        .collect()
}

/// Wakes everything along the first axis and judges the traces that `verdict`
/// names. The others earn nothing and miss nothing.
pub fn settle(
    memory: &mut Memory,
    now: Now,
    verdict: impl Fn(&TraceId) -> Option<Verdict>,
) -> Result<Settled, Box<dyn Error>> {
    let mut woken = memory.wake(now, &embedding(ALONG)?, PLENTY)?;
    for trace in woken.traces_mut() {
        let verdict = verdict(trace.id());
        trace.judge(verdict.unwrap_or(Verdict::Used(acton_engram::Credit::NONE)));
    }
    Ok(memory.settle(now, woken)?)
}

/// Settles with one verdict for one detail, by its number.
pub fn judge(
    memory: &mut Memory,
    now: Now,
    detail: u16,
    verdict: Verdict,
) -> Result<Vec<Change>, Box<dyn Error>> {
    let settled = settle(memory, now, |trace| {
        (trace.number().as_u16() == detail).then_some(verdict)
    })?;
    Ok(settled.changes().to_vec())
}
