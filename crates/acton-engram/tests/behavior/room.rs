use acton_engram::{Activity, Change, FadeReason, Memory, Now, TokenCount};

use crate::common::{
    TestResult, day, details, dinner, empty, engram, form, memory_of, rules, trace, trace_id,
};

/// The dinner costs 44 tokens: 10 for each of its four details, and 4 for its gist.
const DINNER: u32 = 44;

#[test]
fn tokens_count_every_trace_that_has_words() -> TestResult {
    let (mut memory, _) = memory_of(dinner()?)?;
    assert_eq!(memory.tokens(), TokenCount::new(DINNER));
    memory.fade(day(15)?)?;
    assert_eq!(memory.tokens(), TokenCount::new(DINNER - 10));
    assert_eq!(empty(rules()?)?.tokens(), TokenCount::ZERO);
    Ok(())
}

#[test]
fn nothing_goes_while_there_is_room() -> TestResult {
    let (mut memory, _) = memory_of(dinner()?)?;
    let changes = memory.make_room(day(1)?, TokenCount::new(DINNER))?;
    assert_eq!(changes, vec![]);
    Ok(())
}

#[test]
fn what_would_fade_first_goes_first() -> TestResult {
    let (mut memory, id) = memory_of(dinner()?)?;
    let now = day(1)?;

    let changes = memory.make_room(now, TokenCount::new(DINNER - 11))?;

    let gone = |number| Change::Silenced {
        trace: trace_id(id.clone(), number),
        reason: FadeReason::NoRoom { at: now.activity },
    };
    assert_eq!(changes, vec![gone(4), gone(3)]);
    assert_eq!(details(&memory), vec![1, 2]);
    Ok(())
}

#[test]
fn older_detail_goes_before_a_newer_one_that_is_as_thick() -> TestResult {
    let (mut memory, old) = memory_of(engram("Lunch", [trace("soup", 4.0)?])?)?;
    let new = form(
        &mut memory,
        day(10)?,
        2,
        engram("Tea", [trace("cake", 4.0)?])?,
    )?;

    memory.make_room(day(10)?, TokenCount::new(14))?;

    let left: Vec<_> = memory.traces().collect();
    assert_eq!(left, vec![trace_id(new.clone(), 0), trace_id(new, 1)]);
    assert!(left.iter().all(|trace| *trace.engram() != old));
    Ok(())
}

#[test]
fn gist_goes_after_its_details_and_ends_the_engram() -> TestResult {
    let (mut memory, id) = memory_of(dinner()?)?;

    let some = memory.make_room(day(1)?, TokenCount::new(4))?;
    assert_eq!(some.len(), 4, "only the gist is left");
    assert_eq!(details(&memory), Vec::<u16>::new());

    let rest = memory.make_room(day(1)?, TokenCount::ZERO)?;
    assert_eq!(rest, vec![Change::Ended { id }]);
    assert_eq!(memory.tokens(), TokenCount::ZERO);
    assert_eq!(memory.next_faint(), None);
    Ok(())
}

#[test]
fn fading_that_was_due_is_reported_as_fading() -> TestResult {
    let (mut memory, _) = memory_of(dinner()?)?;
    let changes = memory.make_room(day(15)?, TokenCount::new(DINNER - 10))?;
    assert!(
        matches!(
            changes.as_slice(),
            [Change::Silenced {
                reason: FadeReason::TooFaint { .. },
                ..
            }]
        ),
        "{changes:?}"
    );
    Ok(())
}

#[test]
fn memory_with_less_room_can_be_saved_and_loaded() -> TestResult {
    let (mut memory, _) = memory_of(dinner()?)?;
    memory.make_room(day(1)?, TokenCount::new(20))?;
    assert_eq!(Memory::load(&memory.save())?, memory);
    Ok(())
}

#[test]
fn clock_that_goes_back_changes_nothing() -> TestResult {
    let (mut memory, _) = memory_of(dinner()?)?;
    memory.fade(day(2)?)?;
    let earlier = Now::new(day(2)?.time, Activity::NONE);
    assert!(memory.make_room(earlier, TokenCount::ZERO).is_err());
    assert_eq!(details(&memory), vec![1, 2, 3, 4]);
    Ok(())
}
