use core::error::Error;

use acton_engram::{
    Activity, Change, Credit, FadeReason, MissedChance, Now, Rules, Verdict, WakeSettings,
};

use crate::common::{
    TestResult, date, day, details, engram, fixed_associations, judge, matching, memory_of,
    memory_with, rules_with_curve, trace, trace_id, traces,
};

const MISSED: Verdict = Verdict::Unused(MissedChance::FULL);

#[test]
fn detail_that_missed_its_chance_fades_before_its_neighbor() -> TestResult {
    let pair = [trace("shown and unused", 1.0)?, trace("never shown", 1.0)?];
    let (mut memory, _) = memory_of(engram("Pair", pair)?)?;

    judge(&mut memory, day(5)?, 1, MISSED)?;
    memory.fade(day(14)?)?;

    assert_eq!(details(&memory), vec![2]);
    Ok(())
}

/// A full missed chance counts as 2.5 units of activity in these rules.
#[test]
fn missed_chance_counts_as_extra_activity_on_every_curve() -> TestResult {
    for curve in [0.5, 1.0, 2.0] {
        for (missed, expected) in [(0.2, 0.5), (1.0, 2.5)] {
            let missed = Verdict::Unused(MissedChance::new(missed)?);
            let mut ends = Vec::new();
            for verdict in [Verdict::Unused(MissedChance::new(1e-12)?), missed] {
                let one = engram("One", [trace("detail", 4.0)?])?;
                let (mut memory, _) = memory_with(rules_with_curve(curve)?, one)?;
                match judge(&mut memory, day(3)?, 1, verdict)?.as_slice() {
                    [Change::Weakened { faint_at, .. }] => ends.push(faint_at.as_f64()),
                    other => return Err(format!("unexpected changes {other:?}").into()),
                }
            }
            let [end, sooner] = ends[..] else {
                return Err("expected two ends".into());
            };
            let moved = end - sooner;
            assert!((moved - expected).abs() < 1e-9, "curve {curve}: {moved}");
        }
    }
    Ok(())
}

#[test]
fn detail_that_becomes_too_faint_falls_silent_at_once() -> TestResult {
    let (mut memory, id) = memory_of(engram("One", [trace("detail", 1.0)?])?)?;
    let now = day(14)?;

    let changes = judge(&mut memory, now, 1, MISSED)?;

    let [Change::Weakened { before, after, .. }, rest @ ..] = changes.as_slice() else {
        return Err(format!("the detail wasn't weakened: {changes:?}").into());
    };
    assert!(after < before);
    let reason = FadeReason::TooFaint { at: now.activity };
    let trace = trace_id(id, 1);
    assert_eq!(rest, [Change::Silenced { trace, reason }]);
    Ok(())
}

#[test]
fn nothing_missed_leaves_the_memory_exactly_as_it_was() -> TestResult {
    let (mut memory, _) = memory_of(engram("One", [trace("detail", 1.0)?])?)?;
    let (mut twin, _) = memory_of(engram("One", [trace("detail", 1.0)?])?)?;
    twin.fade(day(4)?)?;

    let changes = judge(&mut memory, day(4)?, 1, Verdict::Unused(MissedChance::NONE))?;

    assert_eq!((changes, memory), (vec![], twin));
    Ok(())
}

#[test]
fn rules_can_turn_missed_chances_off() -> TestResult {
    let waking = WakeSettings {
        missed_chance: Activity::NONE,
        ..matching()?
    };
    let rules = Rules::new(traces()?, fixed_associations()?, waking)?;
    let one = engram("One", [trace("detail", 1.0)?])?;
    let (mut memory, _) = memory_with(rules.clone(), one.clone())?;
    let (mut twin, _) = memory_with(rules, one)?;
    twin.fade(day(4)?)?;

    let changes = judge(&mut memory, day(4)?, 1, MISSED)?;

    assert_eq!((changes, memory), (vec![], twin));
    Ok(())
}

/// Rounding moves the end of a trace a little each time it is worked out, and
/// a missed chance must only ever move it closer.
#[test]
fn tiny_missed_chance_never_moves_the_end_back() -> TestResult {
    let missed = Verdict::Unused(MissedChance::new(1e-18)?);
    for number in 0..100 {
        let detail = trace("detail", 1.0 + f64::from(number) / 100.0)?;
        let (mut memory, _) = memory_of(engram("One", [detail])?)?;
        let mut end = Activity::MAX;
        for step in 1..100 {
            let now = Now::new(date(0)?, Activity::new(f64::from(step) / 10.0)?);
            let changes = judge(&mut memory, now, 1, missed)?;
            let [Change::Weakened { faint_at, .. }] = changes.as_slice() else {
                return Err(format!("the detail wasn't weakened: {changes:?}").into());
            };
            assert!(*faint_at <= end, "detail {number}, step {step}");
            end = *faint_at;
        }
    }
    Ok(())
}

#[test]
fn missed_chance_leaves_the_next_boost_as_it_was() -> TestResult {
    let strength_after = |missed: f64| -> Result<f64, Box<dyn Error>> {
        let full = Verdict::Used(Credit::FULL);
        let (mut memory, _) = memory_of(engram("One", [trace("detail", 4.0)?])?)?;
        for _ in 0..10 {
            judge(&mut memory, day(0)?, 1, full)?;
        }
        let missed = Verdict::Unused(MissedChance::new(missed)?);
        judge(&mut memory, day(5)?, 1, missed)?;
        match judge(&mut memory, day(8)?, 1, full)?.last() {
            Some(Change::Strengthened { after, .. }) => Ok(after.as_f64()),
            other => Err(format!("the detail wasn't strengthened: {other:?}").into()),
        }
    };
    let difference = strength_after(0.0)? - strength_after(1e-9)?;
    assert!(difference.abs() < 1e-6, "{difference}");
    Ok(())
}
