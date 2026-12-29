//! Situations in which a trace matters without sounding like them, such as
//! "booking a restaurant" for a peanut allergy.

use core::error::Error;

use acton_engram::{
    Change, Embedding, EngramId, Hops, Matching, Memory, MemoryError, Probability, Rivals, Rules,
    TraceId, TraceNumber, WakeSettings,
};

use crate::common::{
    ALONG, PLENTY, TestResult, date, day, embedding, empty, engram_about, fixed_associations, form,
    matching, memory_of, random, trace_towards, traces,
};

/// Every trace here points this way, and the restaurant the other.
const ANA: [f32; 2] = [0.0, 1.0];

fn restaurant() -> Result<Embedding, Box<dyn Error>> {
    embedding(ALONG)
}

fn weight(value: f64) -> Result<Probability, Box<dyn Error>> {
    Ok(Probability::new(value)?)
}

/// A memory of one engram, whose only detail is about peanuts.
fn peanuts() -> Result<(Memory, TraceId), Box<dyn Error>> {
    let gist = trace_towards("About Ana", 16.0, ANA)?;
    let detail = trace_towards("Ana is allergic to peanuts", 1.0, ANA)?;
    let (memory, id) = memory_of(engram_about(gist, [detail])?)?;
    Ok((memory, TraceId::new(id, TraceNumber::new(1))))
}

/// Returns how likely the detail is to be needed, or `None` if it stays asleep.
fn likely(memory: &Memory, cue: &Embedding) -> Result<Option<f64>, Box<dyn Error>> {
    let woken = memory.wake(day(0)?, cue, PLENTY)?;
    let detail = woken
        .traces()
        .find(|trace| trace.id().number() == TraceNumber::new(1))
        .map(|trace| trace.probability().as_f64());
    Ok(detail)
}

#[test]
fn trace_wakes_in_its_situation_in_proportion_to_the_weight() -> TestResult {
    let (mut memory, peanuts) = peanuts()?;
    assert_eq!(likely(&memory, &restaurant()?)?, None);

    let mut previous = weight(0.0)?;
    for next in [1.0, 0.5, 0.25] {
        let next = weight(next)?;
        assert_eq!(
            memory.weigh_situation(day(0)?, &peanuts, &restaurant()?, next)?,
            [Change::SituationWeighed {
                trace: peanuts.clone(),
                before: previous,
                after: next,
            }]
        );
        let same = likely(&memory, &embedding(ANA)?)?.ok_or("its own cue wakes it")?;
        let found = likely(&memory, &restaurant()?)?.ok_or("the situation wakes it")?;
        // Both cues are a perfect match, but the situation counts by weight.
        let expected = next.as_f64() * same;
        assert!((found - expected).abs() < 1e-3, "{found}");
        previous = next;
    }
    Ok(())
}

/// A phrase about a situation reads unlike a memory, so the same similarity can
/// mean something else for it.
#[test]
fn situations_are_judged_on_a_scale_of_their_own() -> TestResult {
    let traces_only = matching()?;
    let strict = WakeSettings {
        situations: Matching {
            middle: 1.0,
            ..traces_only.situations
        },
        ..traces_only
    };
    let rules = Rules::new(traces()?, fixed_associations()?, strict)?;
    let gist = trace_towards("About Ana", 16.0, ANA)?;
    let detail = trace_towards("Ana is allergic to peanuts", 1.0, ANA)?
        .also_woken_by(restaurant()?, weight(1.0)?);
    let mut memory = empty(rules)?;
    form(&mut memory, day(0)?, 1, engram_about(gist, [detail])?)?;
    let found = likely(&memory, &restaurant()?)?.ok_or("the situation wakes it")?;
    // The standing is 1, so this is an even chance.
    assert!((found - 0.5).abs() < 1e-3, "{found}");
    let own = likely(&memory, &embedding(ANA)?)?.ok_or("its own cue wakes it")?;
    assert!(own > 0.9, "{own}");
    Ok(())
}

#[test]
fn forming_with_a_situation_is_the_same_as_adding_it_later() -> TestResult {
    let gist = trace_towards("About Ana", 16.0, ANA)?;
    let detail = trace_towards("Ana is allergic to peanuts", 1.0, ANA)?
        .also_woken_by(restaurant()?, weight(0.9)?)
        .also_woken_by(restaurant()?, weight(0.4)?);
    let (at_once, _) = memory_of(engram_about(gist, [detail])?)?;
    let (mut later, peanuts) = peanuts()?;
    later.weigh_situation(day(0)?, &peanuts, &restaurant()?, weight(0.4)?)?;
    assert_eq!(at_once, later);
    Ok(())
}

#[test]
fn weight_of_0_removes_the_situation_and_nothing_else() -> TestResult {
    let (mut memory, trace) = peanuts()?;
    let (untouched, _) = peanuts()?;
    memory.weigh_situation(day(0)?, &trace, &restaurant()?, weight(0.5)?)?;
    let removed = memory.weigh_situation(day(0)?, &trace, &restaurant()?, weight(0.0)?)?;
    assert_eq!(
        removed,
        [Change::SituationWeighed {
            trace: trace.clone(),
            before: weight(0.5)?,
            after: weight(0.0)?,
        }]
    );
    assert_eq!(memory, untouched);

    // What the trace says isn't a situation, even when the numbers are equal.
    let own = embedding(ANA)?;
    let nothing = memory.weigh_situation(day(0)?, &trace, &own, weight(0.0)?)?;
    assert_eq!(nothing, []);
    assert_eq!(memory, untouched);

    let new = trace_towards("Ana", 1.0, ANA)?;
    assert_eq!(new.clone().also_woken_by(restaurant()?, weight(0.0)?), new);
    Ok(())
}

#[test]
fn same_weight_again_is_no_change() -> TestResult {
    let (mut memory, trace) = peanuts()?;
    let first = memory.weigh_situation(day(0)?, &trace, &restaurant()?, weight(0.5)?)?;
    let again = memory.weigh_situation(day(0)?, &trace, &restaurant()?, weight(0.5)?)?;
    assert_eq!((first.len(), again.len()), (1, 0));
    Ok(())
}

/// The detail lasts about 15 days here, and the gist much longer.
#[test]
fn situation_of_a_silent_detail_can_still_wake_the_rest() -> TestResult {
    let waking = WakeSettings {
        hops: Hops::new(1)?,
        ..matching()?
    };
    let rules = Rules::new(traces()?, fixed_associations()?, waking)?;
    let gist = trace_towards("About Ana", 16.0, ANA)?;
    let detail = trace_towards("Ana is allergic to peanuts", 1.0, ANA)?;
    let mut memory = empty(rules)?;
    let id = form(&mut memory, day(0)?, 1, engram_about(gist, [detail])?)?;
    let peanuts = TraceId::new(id, TraceNumber::new(1));

    let changes = memory.weigh_situation(day(20)?, &peanuts, &restaurant()?, weight(1.0)?)?;
    assert!(
        matches!(
            changes.as_slice(),
            [
                Change::Silenced { trace, .. },
                Change::SituationWeighed { .. }
            ] if *trace == peanuts
        ),
        "{changes:?}"
    );
    let woken = memory.wake(day(20)?, &restaurant()?, PLENTY)?;
    let numbers: Vec<_> = woken.traces().map(|trace| trace.id().number()).collect();
    assert_eq!(numbers, [TraceNumber::GIST]);
    Ok(())
}

#[test]
fn trace_that_is_gone_is_left_out_without_an_error() -> TestResult {
    let (mut memory, peanuts) = peanuts()?;
    let nobody = [
        TraceId::new(EngramId::new(date(1)?, random(9))?, TraceNumber::GIST),
        TraceId::new(peanuts.engram().clone(), TraceNumber::new(2)),
    ];
    for trace in nobody {
        let changes = memory.weigh_situation(day(0)?, &trace, &restaurant()?, weight(1.0)?)?;
        assert!(changes.is_empty(), "{changes:?}");
    }

    // The engram fades first, which the caller has to hear about.
    let changes = memory.weigh_situation(day(999)?, &peanuts, &restaurant()?, weight(1.0)?)?;
    assert!(
        matches!(changes.last(), Some(Change::Ended { id }) if id == peanuts.engram()),
        "{changes:?}"
    );
    Ok(())
}

#[test]
fn refused_situation_changes_nothing() -> TestResult {
    let (mut memory, trace) = peanuts()?;
    let (untouched, _) = peanuts()?;
    let too_long = Embedding::new(vec![1.0; 3])?;
    assert!(matches!(
        memory.weigh_situation(day(20)?, &trace, &too_long, weight(1.0)?),
        Err(MemoryError::WrongEmbeddingLength { .. })
    ));
    assert_eq!(memory, untouched);
    memory.fade(day(1)?)?;
    assert!(matches!(
        memory.weigh_situation(day(0)?, &trace, &restaurant()?, weight(1.0)?),
        Err(MemoryError::TimeWentBack { .. })
    ));
    Ok(())
}

/// What traces say never makes a situation look less likely, or the other way
/// round, because a phrase about a situation reads unlike a memory.
#[test]
fn situations_are_judged_only_against_each_other() -> TestResult {
    let against_rivals = Matching {
        slope: 4.0,
        middle: 1.0,
        rivals: Rivals {
            most: 4,
            usual: 0.0,
            usual_spread: 0.5,
        },
    };
    let waking = WakeSettings {
        traces: against_rivals,
        situations: against_rivals,
        ..matching()?
    };
    let rules = Rules::new(traces()?, fixed_associations()?, waking)?;
    let found = |others: u8| -> Result<_, Box<dyn Error>> {
        let mut memory = empty(rules.clone())?;
        let gist = trace_towards("About Ana", 16.0, [0.0, -1.0])?;
        let detail = trace_towards("Ana is allergic to peanuts", 1.0, [0.0, -1.0])?
            .also_woken_by(restaurant()?, weight(1.0)?);
        let id = form(&mut memory, day(0)?, 1, engram_about(gist, [detail])?)?;
        for other in 0..others {
            let gist = trace_towards("Restaurants", 16.0, ALONG)?;
            let detail = trace_towards("restaurants are noisy", 1.0, ALONG)?;
            form(
                &mut memory,
                day(0)?,
                2 + other,
                engram_about(gist, [detail])?,
            )?;
        }
        let woken = memory.wake(day(0)?, &restaurant()?, PLENTY)?;
        let detail = TraceId::new(id, TraceNumber::new(1));
        let probability = woken
            .traces()
            .find(|trace| *trace.id() == detail)
            .map(|trace| trace.probability().as_f64());
        probability.ok_or_else(|| "the situation wakes it".into())
    };
    let (alone, crowded) = (found(0)?, found(8)?);
    assert!((alone - crowded).abs() < 1e-3, "{alone} {crowded}");
    Ok(())
}
