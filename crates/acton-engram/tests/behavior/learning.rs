use core::error::Error;

use acton_engram::{
    Change, Credit, Embedding, Memory, MemoryError, MissedChance, NewTrace, Probability, Rivals,
    Rules, TraceId, TraceNumber, Verdict, WakeSettings, Woken,
};

use crate::common::{
    PLENTY, TestResult, day, embedding, empty, engram_about, fixed_associations, form, matching,
    memory_with, trace_towards, traces,
};

const ANA: [f32; 2] = [1.0, 0.0];
/// Halfway between Ana and the booking, so both can wake with it.
const BETWEEN: [f32; 2] = [1.0, 1.0];
const BOOKING: [f32; 2] = [0.0, 1.0];
const FULL: Verdict = Verdict::Used(Credit::FULL);

/// Rules under which a full credit teaches half of what is left to learn.
fn rules() -> Result<Rules, Box<dyn Error>> {
    rules_with(WakeSettings {
        learned_from_use: Probability::new(0.5)?,
        ..matching()?
    })
}

fn rules_with(waking: WakeSettings) -> Result<Rules, Box<dyn Error>> {
    Ok(Rules::new(traces()?, fixed_associations()?, waking)?)
}

fn peanuts() -> Result<NewTrace, Box<dyn Error>> {
    trace_towards("Ana is allergic to peanuts", 4.0, ANA)
}

/// A memory of one engram, whose only detail is about peanuts.
fn memory(rules: Rules) -> Result<(Memory, TraceId), Box<dyn Error>> {
    let gist = trace_towards("About Ana", 4.0, ANA)?;
    let (memory, id) = memory_with(rules, engram_about(gist, [peanuts()?])?)?;
    Ok((memory, TraceId::new(id, TraceNumber::new(1))))
}

fn wake(memory: &Memory, cue: [f32; 2]) -> Result<Woken, Box<dyn Error>> {
    Ok(memory.wake(day(0)?, &embedding(cue)?, PLENTY)?)
}

/// Returns how likely the detail is to be needed, or 0 if it stays asleep.
fn likely(memory: &Memory, cue: [f32; 2]) -> Result<f64, Box<dyn Error>> {
    Ok(wake(memory, cue)?
        .traces()
        .find(|trace| trace.id().number() == TraceNumber::new(1))
        .map_or(0.0, |trace| trace.probability().as_f64()))
}

/// Wakes the detail with a cue, settles it with a verdict, and returns the
/// weights that the cue had for it before and after.
fn learn(
    memory: &mut Memory,
    trace: &TraceId,
    cue: [f32; 2],
    verdict: Verdict,
) -> Result<Vec<(f64, f64)>, Box<dyn Error>> {
    let mut woken = wake(memory, cue)?;
    for woke in woken.traces_mut() {
        woke.judge(if woke.id() == trace {
            verdict
        } else {
            Verdict::Used(Credit::NONE)
        });
    }
    let settled = memory.settle(day(0)?, woken)?;
    let weights = settled.changes().iter().filter_map(|change| match change {
        Change::SituationWeighed {
            trace: learned,
            before,
            after,
        } if learned == trace => Some((before.as_f64(), after.as_f64())),
        _ => None,
    });
    Ok(weights.collect())
}

#[test]
fn trace_learns_the_cue_it_was_used_for() -> TestResult {
    let (mut memory, peanuts) = memory(rules()?)?;
    let before = likely(&memory, BETWEEN)?;

    let weights = learn(&mut memory, &peanuts, BETWEEN, FULL)?;

    assert_eq!(weights, [(0.0, 0.5)]);
    let after = likely(&memory, BETWEEN)?;
    // The cue is as close as can be to what was learned, and that is half a
    // reason to wake.
    assert!(after > 0.45_f64.mul_add(1.0 - before, before), "{after}");
    Ok(())
}

/// This is what no fixed cue can do: something that doesn't sound like the
/// booking wakes for it, because it helped with something in between.
#[test]
fn trace_wakes_for_what_is_like_a_cue_it_was_used_for() -> TestResult {
    let (mut memory, peanuts) = memory(rules()?)?;
    let near_booking = [0.5, 1.0];
    let before = likely(&memory, near_booking)?;

    learn(&mut memory, &peanuts, BETWEEN, FULL)?;

    assert!(likely(&memory, near_booking)? > before + 0.3);
    Ok(())
}

#[test]
fn each_use_for_the_same_cue_teaches_half_of_what_is_left() -> TestResult {
    let (mut memory, peanuts) = memory(rules()?)?;
    let mut learned = Vec::new();
    for _ in 0..3 {
        learned.extend(learn(&mut memory, &peanuts, BETWEEN, FULL)?);
    }
    assert_eq!(learned, [(0.0, 0.5), (0.5, 0.75), (0.75, 0.875)]);
    Ok(())
}

#[test]
fn less_credit_teaches_less() -> TestResult {
    for (verdict, expected) in [
        (Verdict::Used(Credit::new(0.5)?), vec![(0.0, 0.25)]),
        (Verdict::Used(Credit::NONE), vec![]),
        (Verdict::Unused(MissedChance::NONE), vec![]),
    ] {
        let (mut memory, peanuts) = memory(rules()?)?;
        let learned = learn(&mut memory, &peanuts, BETWEEN, verdict)?;
        assert_eq!(learned, expected);
    }
    Ok(())
}

/// It grows stronger by its probability, but if it learned too, whatever woke
/// for a cue would keep waking for it because it had woken before.
#[test]
fn what_nobody_checked_learns_nothing() -> TestResult {
    let (mut memory, peanuts) = memory(rules()?)?;
    assert_eq!(learn(&mut memory, &peanuts, ANA, Verdict::Unchecked)?, []);
    Ok(())
}

/// Ana's allergy comes up again while a booking is discussed. The memory finds
/// the trace by what it says, and the trace learns the booking.
#[test]
fn trace_that_is_told_again_learns_where_that_was() -> TestResult {
    let (mut memory, peanuts) = memory(rules()?)?;
    assert!(likely(&memory, BOOKING)? < 1e-9);

    let mut woken = wake(&memory, ANA)?;
    for trace in woken.traces_mut() {
        let same = *trace.id() == peanuts;
        trace.judge(Verdict::Used(if same {
            Credit::FULL
        } else {
            Credit::NONE
        }));
    }
    memory.settle_in(day(0)?, woken, &embedding(BOOKING)?)?;

    assert!(likely(&memory, BOOKING)? > 0.45);
    Ok(())
}

#[test]
fn situation_of_the_wrong_length_is_refused_and_what_woke_comes_back() -> TestResult {
    let (mut memory, _) = memory(rules()?)?;
    let untouched = memory.save();
    let woken = wake(&memory, ANA)?;
    let too_long = Embedding::new(vec![1.0, 0.0, 0.0])?;
    let Err(unsettled) = memory.settle_in(day(0)?, woken, &too_long) else {
        return Err("it was settled".into());
    };
    assert!(matches!(
        unsettled.error(),
        MemoryError::WrongEmbeddingLength { .. }
    ));
    assert_eq!(memory.save(), untouched);
    memory.settle(day(0)?, unsettled.into_woken())?;
    Ok(())
}

#[test]
fn rules_can_turn_learning_off() -> TestResult {
    let (mut memory, peanuts) = memory(rules_with(matching()?)?)?;
    let before = likely(&memory, BETWEEN)?;
    assert_eq!(learn(&mut memory, &peanuts, BETWEEN, FULL)?, []);
    assert!((likely(&memory, BETWEEN)? - before).abs() < 1e-12);
    Ok(())
}

/// Traces that are used together learn the same situation. Were it counted once
/// for each, it would be its own rival.
#[test]
fn situation_that_many_traces_learned_counts_once() -> TestResult {
    let against_rivals = WakeSettings {
        situations: acton_engram::Matching {
            slope: 4.0,
            middle: 1.0,
            rivals: Rivals {
                most: 4,
                usual: 0.0,
                usual_spread: 0.5,
            },
        },
        ..matching()?
    };
    let situation = embedding(BOOKING)?;
    let half = Probability::new(0.5)?;
    let mut found = Vec::new();
    for many in [1, 4] {
        let gist = trace_towards("About Ana", 4.0, ANA)?;
        let details: Result<Vec<_>, Box<dyn Error>> = (0..many)
            .map(|_| Ok(peanuts()?.also_woken_by(situation.clone(), half)))
            .collect();
        let mut memory = empty(rules_with(against_rivals.clone())?)?;
        form(&mut memory, day(0)?, 1, engram_about(gist, details?)?)?;
        found.push(likely(&memory, BOOKING)?);
    }
    assert!(
        found[0] > 0.1 && (found[0] - found[1]).abs() < 1e-12,
        "{found:?}"
    );
    Ok(())
}

/// Nothing of a cue may stay behind when nothing matters in it any more.
#[test]
fn learned_cue_goes_when_the_last_trace_that_learned_it_does() -> TestResult {
    let (mut memory, peanuts) = memory(rules()?)?;
    let (mut never_learned, _) = self::memory(rules()?)?;
    learn(&mut memory, &peanuts, BETWEEN, FULL)?;
    for memory in [&mut memory, &mut never_learned] {
        memory.forget(day(1)?, peanuts.engram())?;
    }
    assert_eq!(memory.save(), never_learned.save());
    Ok(())
}

/// What is awake can be saved and settled later, and must teach the same.
#[test]
fn trace_learns_the_same_after_a_restart() -> TestResult {
    let (mut memory, _) = memory(rules()?)?;
    let mut woken = wake(&memory, BETWEEN)?;
    for trace in woken.traces_mut() {
        trace.judge(FULL);
    }
    let saved = memory.save_with(&[&woken], &[])?;
    let (mut loaded, mut awake, _) = Memory::load_with(&saved)?;
    memory.settle(day(0)?, woken)?;
    loaded.settle(day(0)?, awake.pop().ok_or("nothing awake")?)?;
    assert_eq!(loaded.save(), memory.save());
    Ok(())
}
