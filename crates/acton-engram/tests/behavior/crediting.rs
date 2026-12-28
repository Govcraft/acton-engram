use core::error::Error;

use acton_engram::{Activity, Change, Credit, FadeSettings, Now, Rules, Verdict};

use crate::common::{
    ALONG, PLENTY, TestResult, date, day, details, dinner, embedding, engram, fixed_associations,
    form, judge, matching, memory_of, memory_with, rules, rules_with_curve, settle, trace,
    trace_id, traces,
};

const FULL: Verdict = Verdict::Used(Credit::FULL);

#[test]
fn credited_detail_outlives_its_unused_neighbor() -> TestResult {
    let pair = [trace("used", 2.0)?, trace("unused", 2.0)?];
    let (mut memory, _) = memory_of(engram("Pair", pair)?)?;

    judge(&mut memory, day(15)?, 1, FULL)?;
    memory.fade(day(30)?)?;

    assert_eq!(details(&memory), vec![1]);
    Ok(())
}

#[test]
fn more_credit_keeps_a_detail_longer() -> TestResult {
    let mut ends = Vec::new();
    for credit in [0.0, 0.25, 0.5, 1.0] {
        let new = engram("One", [trace("detail", 0.9)?])?;
        let (mut memory, _) = memory_of(new)?;
        judge(
            &mut memory,
            day(10)?,
            1,
            Verdict::Used(Credit::new(credit)?),
        )?;
        ends.push(end_of(&mut memory)?);
    }
    assert!(ends.is_sorted_by(|a, b| a < b), "{ends:?}");
    Ok(())
}

/// Plays on until the detail falls silent, and says when it did.
fn end_of(memory: &mut acton_engram::Memory) -> Result<Activity, Box<dyn Error>> {
    while let Some(at) = memory.next_faint() {
        memory.fade(Now::new(date(5_000)?, at))?;
        if details(memory).is_empty() {
            return Ok(at);
        }
    }
    Err("nothing was due to fade".into())
}

/// Nobody has to check an answer for memories to be strengthened.
#[test]
fn unchecked_trace_earns_its_probability() -> TestResult {
    let (mut memory, _) = memory_of(dinner()?)?;
    let woken = memory.wake(day(0)?, &embedding(ALONG)?, PLENTY)?;
    let expected: Vec<_> = woken
        .traces()
        .map(|trace| (trace.id().clone(), Credit::from(trace.probability())))
        .collect();

    let settled = memory.settle(day(0)?, woken)?;

    let used: Vec<_> = settled
        .used()
        .map(|(trace, credit)| (trace.clone(), credit))
        .collect();
    assert_eq!(used, expected);
    assert_eq!(used.len(), 5);
    Ok(())
}

#[test]
fn repeated_credit_adds_less_each_time_and_never_passes_the_ceiling() -> TestResult {
    let (mut memory, _) = memory_of(dinner()?)?;
    let mut added = Vec::new();
    for _ in 0..100 {
        let changes = judge(&mut memory, day(0)?, 1, FULL)?;
        let [Change::Strengthened { before, after, .. }] = changes.as_slice() else {
            return Err(format!("the detail wasn't strengthened: {changes:?}").into());
        };
        assert!(after.as_f64() <= 1.5);
        added.push(after.as_f64() - before.as_f64());
    }
    assert!(added.is_sorted_by(|a, b| a > b), "{added:?}");
    Ok(())
}

#[test]
fn rest_brings_the_whole_boost_back() -> TestResult {
    let added_after = |uses: usize, rest: u32| -> Result<f64, Box<dyn Error>> {
        let (mut memory, _) = memory_of(dinner()?)?;
        for _ in 0..uses {
            judge(&mut memory, day(0)?, 1, FULL)?;
        }
        match judge(&mut memory, day(rest)?, 1, FULL)?.last() {
            // The share of the room below the ceiling that was filled.
            Some(Change::Strengthened { before, after, .. }) => {
                Ok((after.as_f64() - before.as_f64()) / (1.5 - before.as_f64()))
            }
            other => Err(format!("the detail wasn't strengthened: {other:?}").into()),
        }
    };
    let fresh = added_after(0, 100)?;
    let (tired, rested) = (added_after(20, 0)?, added_after(20, 250)?);
    assert!(tired < fresh / 4.0, "{tired} of {fresh}");
    assert!(rested > fresh * 0.8, "{rested} of {fresh}");
    Ok(())
}

/// Boosts that shrank too much with use would let the details needed most fade
/// while they are needed.
#[test]
fn detail_in_constant_use_never_fades() -> TestResult {
    for curve in [0.5, 0.8, 1.0, 1.2, 2.0] {
        for uses_per_unit in [1, 10, 100] {
            let one = engram("One", [trace("detail", 1.0)?])?;
            let (mut memory, _) = memory_with(rules_with_curve(curve)?, one)?;
            for step in 1..=60 * uses_per_unit {
                let activity = Activity::new(f64::from(step) / f64::from(uses_per_unit))?;
                judge(&mut memory, Now::new(date(0)?, activity), 1, FULL)?;
            }
            assert_eq!(
                details(&memory),
                vec![1],
                "curve {curve}, {uses_per_unit} uses"
            );
        }
    }
    Ok(())
}

/// Credit moves a trace back along the curve. It doesn't restart the curve,
/// which would make a tiny credit count for a lot.
#[test]
fn tiny_credit_barely_changes_the_end_on_any_curve() -> TestResult {
    for curve in [0.5, 1.0, 2.0] {
        let one = engram("One", [trace("detail", 1.0)?])?;
        let (mut memory, _) = memory_with(rules_with_curve(curve)?, one)?;
        let end = memory.next_faint().ok_or("nothing is due to fade")?;
        let halfway = Now::new(date(0)?, Activity::new(end.as_f64() / 2.0)?);

        let changes = judge(&mut memory, halfway, 1, Verdict::Used(Credit::new(1e-9)?))?;

        let [Change::Strengthened { faint_at, .. }] = changes.as_slice() else {
            return Err(format!("the detail wasn't strengthened: {changes:?}").into());
        };
        let moved = faint_at.as_f64() - end.as_f64();
        assert!((0.0..1e-6).contains(&moved), "curve {curve}: {moved}");
    }
    Ok(())
}

#[test]
fn no_credit_leaves_the_memory_exactly_as_it_was() -> TestResult {
    let (mut memory, _) = memory_of(dinner()?)?;
    let (mut twin, _) = memory_of(dinner()?)?;
    twin.fade(day(10)?)?;

    let settled = settle(&mut memory, day(10)?, |_| None)?;

    assert_eq!((settled.changes(), settled.used().count()), (&[][..], 0));
    assert_eq!(memory, twin);
    Ok(())
}

/// Rounding moves the end of a trace a little each time it is worked out, and
/// it must only ever move it back.
#[test]
fn tiny_credit_never_brings_the_end_closer() -> TestResult {
    let traces = FadeSettings {
        fade_activity: Activity::new(5_000.0)?,
        ..traces()?
    };
    let rules = Rules::new(traces, fixed_associations()?, matching()?)?;
    let credit = Verdict::Used(Credit::new(1e-18)?);
    for number in 0..100 {
        let detail = trace("detail", 1.0 + f64::from(number) / 100.0)?;
        let (mut memory, _) = memory_with(rules.clone(), engram("One", [detail])?)?;
        let mut end = Activity::NONE;
        for step in 1..200 {
            let now = Now::new(date(0)?, Activity::new(f64::from(step) / 3.0)?);
            let changes = judge(&mut memory, now, 1, credit)?;
            let [Change::Strengthened { faint_at, .. }] = changes.as_slice() else {
                return Err(format!("the detail wasn't strengthened: {changes:?}").into());
            };
            assert!(*faint_at >= end, "detail {number}, step {step}");
            end = *faint_at;
        }
    }
    Ok(())
}

#[test]
fn credit_cannot_move_a_detail_past_its_end_date() -> TestResult {
    let closed = trace("the office is closed until Friday", 16.0)?.until(date(3)?);
    let (mut memory, _) = memory_of(engram("Office", [closed])?)?;

    judge(&mut memory, day(2)?, 1, FULL)?;

    memory.fade(day(3)?)?;
    assert_eq!(details(&memory), Vec::<u16>::new());
    Ok(())
}

/// A trace can fall silent, or its whole engram can go, between waking and
/// settling.
#[test]
fn credit_for_a_trace_that_is_gone_is_skipped() -> TestResult {
    let mut memory = crate::common::empty(rules()?)?;
    let lasting = form(&mut memory, day(0)?, 1, dinner()?)?;
    let brief = form(
        &mut memory,
        day(0)?,
        2,
        engram("Lunch", [trace("soup", 1.0)?])?,
    )?;
    let woken = memory.wake(day(10)?, &embedding(ALONG)?, PLENTY)?;
    assert_eq!(woken.traces().count(), 7);
    let gone = memory.fade(day(16)?)?;
    assert!(gone.contains(&Change::Ended { id: brief }));

    let settled = memory.settle(day(16)?, woken)?;

    let used: Vec<_> = settled.used().map(|(trace, _)| trace.clone()).collect();
    let expected: Vec<_> = (0..=3)
        .map(|number| trace_id(lasting.clone(), number))
        .collect();
    assert_eq!(used, expected);
    Ok(())
}
