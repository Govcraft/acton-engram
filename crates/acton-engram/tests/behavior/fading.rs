use acton_engram::{Activity, Change, FadeReason, Now};

use crate::common::{
    TestResult, date, day, details, dinner, empty, engram, engram_about, form, memory_of, rules,
    trace, trace_id,
};

#[test]
fn unused_details_fade_one_by_one_in_order_of_viscosity() -> TestResult {
    let (mut memory, _) = memory_of(dinner()?)?;
    let expected = [
        (14, vec![1, 2, 3, 4]),
        (15, vec![1, 2, 3]),
        (30, vec![1, 2]),
        (60, vec![1]),
        (239, vec![1]),
        (240, vec![]),
    ];
    for (days, left) in expected {
        memory.fade(day(days)?)?;
        assert_eq!(details(&memory), left, "on day {days}");
    }
    Ok(())
}

#[test]
fn detail_fades_at_exactly_the_activity_next_faint_names() -> TestResult {
    let (mut memory, id) = memory_of(dinner()?)?;
    let at = memory.next_faint().ok_or("nothing is due to fade")?;
    let just_before = Activity::new(at.as_f64().next_down())?;

    assert_eq!(memory.fade(Now::new(date(0)?, just_before))?, vec![]);
    assert_eq!(
        memory.fade(Now::new(date(0)?, at))?,
        vec![Change::Silenced {
            trace: trace_id(id, 4),
            reason: FadeReason::TooFaint { at },
        }]
    );
    Ok(())
}

#[test]
fn nothing_becomes_faint_while_nothing_happens() -> TestResult {
    let (mut memory, _) = memory_of(dinner()?)?;
    let years_later = Now::new(date(5_000)?, Activity::NONE);
    assert_eq!(memory.fade(years_later)?, vec![]);
    assert_eq!(details(&memory), vec![1, 2, 3, 4]);
    Ok(())
}

#[test]
fn late_look_reports_when_each_detail_faded_and_not_when_it_was_noticed() -> TestResult {
    let (mut watched, _) = memory_of(dinner()?)?;
    let (mut unwatched, _) = memory_of(dinner()?)?;

    let mut seen = Vec::new();
    while let Some(at) = watched.next_faint() {
        seen.extend(watched.fade(Now::new(date(0)?, at))?);
    }

    assert_eq!(unwatched.fade(day(1_000)?)?, seen);
    assert_eq!(seen.len(), 5, "four details and the end of the engram");
    Ok(())
}

#[test]
fn engram_ends_with_its_last_trace() -> TestResult {
    let (mut memory, id) = memory_of(engram("Lunch", [trace("soup", 1.0)?])?)?;

    let changes = memory.fade(day(15)?)?;

    assert_eq!(changes.last(), Some(&Change::Ended { id }));
    assert_eq!(memory.next_faint(), None);
    Ok(())
}

#[test]
fn end_date_silences_a_detail_that_is_still_strong() -> TestResult {
    let closed = trace("the office is closed until Friday", 16.0)?.until(date(3)?);
    let (mut memory, id) = memory_of(engram("Office", [trace("on 5th", 16.0)?.into(), closed])?)?;

    assert_eq!(memory.next_end_date(), Some(date(3)?));
    assert_eq!(
        memory.fade(Now::new(date(3)?, Activity::NONE))?,
        vec![Change::Silenced {
            trace: trace_id(id, 2),
            reason: FadeReason::EndDate { at: date(3)? },
        }]
    );
    Ok(())
}

#[test]
fn end_date_does_not_keep_a_faint_detail() -> TestResult {
    let sale = trace("a sale runs all year", 1.0)?.until(date(300)?);
    let (mut memory, _) = memory_of(engram("Shop", [sale])?)?;
    memory.fade(day(15)?)?;
    assert_eq!(details(&memory), Vec::<u16>::new());
    Ok(())
}

#[test]
fn engrams_that_end_together_are_reported_oldest_first() -> TestResult {
    let mut memory = empty(rules()?)?;
    for seed in [2, 1] {
        let new = engram("Twin", [trace("same moment", 1.0)?])?;
        form(&mut memory, day(0)?, seed, new)?;
    }

    let ended: Vec<_> = memory
        .fade(day(20)?)?
        .into_iter()
        .filter_map(|change| match change {
            Change::Ended { id, .. } => Some(id),
            _ => None,
        })
        .collect();

    assert_eq!(ended.len(), 2);
    assert!(ended.is_sorted());
    Ok(())
}

#[test]
fn end_dates_are_reported_before_details_that_became_faint() -> TestResult {
    let sale = trace("the sale ends on day 40", 16.0)?.until(date(40)?);
    let (mut memory, _) = memory_of(engram("Shop", [trace("on 5th", 1.0)?.into(), sale])?)?;

    let numbers: Vec<_> = memory
        .fade(day(100)?)?
        .into_iter()
        .filter_map(|change| match change {
            Change::Silenced { trace, .. } => Some(trace.number().as_u16()),
            _ => None,
        })
        .collect();

    assert_eq!(numbers, vec![2, 1]);
    Ok(())
}

#[test]
fn detail_that_is_both_faint_and_past_its_end_date_went_by_the_date() -> TestResult {
    let coat = trace("the coat is at the cleaner", 1.0)?.until(date(20)?);
    let (mut memory, id) = memory_of(engram("Errands", [coat])?)?;

    let changes = memory.fade(day(100)?)?;

    assert_eq!(
        changes.first(),
        Some(&Change::Silenced {
            trace: trace_id(id, 1),
            reason: FadeReason::EndDate { at: date(20)? },
        })
    );
    Ok(())
}

/// A gist that fades slowly is all that is left of the engram for a while, as
/// people remember that a dinner happened but not what was said.
#[test]
fn gist_can_outlive_every_detail() -> TestResult {
    let new = engram_about(trace("Dinner with Ana", 4.0)?, [trace("it rained", 1.0)?])?;
    let (mut memory, id) = memory_of(new)?;

    memory.fade(day(59)?)?;
    assert_eq!(details(&memory), Vec::<u16>::new());
    assert_eq!(memory.traces().count(), 1, "the gist");

    assert_eq!(memory.fade(day(60)?)?, vec![Change::Ended { id }]);
    assert_eq!(memory.traces().count(), 0);
    Ok(())
}

/// The gist would be too faint by itself long before.
#[test]
fn gist_stays_until_an_end_date_silences_the_last_detail() -> TestResult {
    let closed = trace("the office is closed until Friday", 16.0)?.until(date(40)?);
    let (mut memory, id) = memory_of(engram("Office", [closed])?)?;
    memory.fade(Now::new(date(39)?, Activity::new(39.0)?))?;
    assert_eq!(memory.traces().count(), 2);

    let changes = memory.fade(Now::new(date(40)?, Activity::new(39.0)?))?;

    assert_eq!(changes.last(), Some(&Change::Ended { id }));
    Ok(())
}

/// The end date comes first, but the gist is still strong enough then. It falls
/// silent when it becomes too faint, after the soup did.
#[test]
fn gist_left_by_an_end_date_ends_in_its_own_turn() -> TestResult {
    let closed = trace("the office is closed until Friday", 16.0)?.until(date(3)?);
    let (mut memory, office) = memory_of(engram("Office", [closed])?)?;
    let soup = engram("Lunch", [trace("soup", 0.5)?])?;
    let lunch = form(&mut memory, day(0)?, 2, soup)?;

    let changes = memory.fade(day(100)?)?;

    let order: Vec<_> = changes
        .iter()
        .map(|change| match change {
            Change::Silenced { trace, .. } => ("silenced", trace.engram().clone()),
            Change::Ended { id } => ("ended", id.clone()),
            _ => ("something else", office.clone()),
        })
        .collect();
    assert_eq!(
        order,
        vec![
            ("silenced", office.clone()),
            ("silenced", lunch.clone()),
            ("ended", office),
            ("ended", lunch),
        ]
    );
    Ok(())
}
