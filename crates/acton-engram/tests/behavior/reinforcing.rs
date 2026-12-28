use core::time::Duration;

use acton_engram::{Change, Credit, Engram, Rules, Strength};

use crate::common::{
    TestResult, alive, day, dinner, experience, memory_of, piece, piece_id, random, rules,
};

#[test]
fn credited_piece_outlives_its_unused_neighbor() -> TestResult {
    let pieces = vec![piece("used", 2.0)?, piece("unused", 2.0)?];
    let (mut memory, id) = memory_of(experience("Pair", pieces)?)?;

    memory.reinforce(day(15)?, &[(piece_id(id, 0), Credit::FULL)])?;
    memory.fade(day(30)?)?;

    assert_eq!(alive(&memory), vec![0]);
    Ok(())
}

#[test]
fn more_credit_keeps_a_piece_longer() -> TestResult {
    let mut ends = Vec::new();
    for credit in [0.0, 0.25, 0.5, 1.0] {
        let (mut memory, id) = memory_of(experience("One", vec![piece("detail", 1.0)?])?)?;
        memory.reinforce(day(10)?, &[(piece_id(id, 0), Credit::new(credit)?)])?;
        ends.push(memory.next_fade());
    }
    assert!(ends.is_sorted_by(|a, b| a < b), "{ends:?}");
    Ok(())
}

#[test]
fn strength_never_passes_the_ceiling() -> TestResult {
    let (mut memory, id) = memory_of(dinner()?)?;
    let credit = vec![(piece_id(id, 0), Credit::FULL); 10];

    let changes = memory.reinforce(day(0)?, &credit)?;

    let Some(Change::Reinforced { after, .. }) = changes.last() else {
        return Err("the piece wasn't strengthened".into());
    };
    assert_eq!(*after, Strength::new(1.5)?);
    Ok(())
}

#[test]
fn no_credit_leaves_the_memory_exactly_as_it_was() -> TestResult {
    let (mut memory, id) = memory_of(dinner()?)?;
    memory.fade(day(10)?)?;
    let before = memory.clone();

    let changes = memory.reinforce(day(10)?, &[(piece_id(id, 0), Credit::NONE)])?;

    assert_eq!(changes, vec![]);
    assert_eq!(memory, before);
    Ok(())
}

/// Rounding moves the end of a long-lived piece by a few microseconds each time
/// it is worked out. With this many pieces, some end so close to a whole
/// millisecond that it would tip them into the one before.
#[test]
fn tiny_credit_never_brings_the_end_closer() -> TestResult {
    let mut fading = rules()?.fading().clone();
    fading.fade_time = Duration::from_hours(24) * 5_000;
    let rules = Rules::new(fading, rules()?.matching().clone())?;
    let credit = Credit::new(1e-18)?;
    for step in 0..1_000 {
        let mut memory = Engram::new(rules.clone());
        let detail = piece("detail", 1.0 + f64::from(step) / 1_000.0)?;
        memory.remember(day(0)?, random(1), experience("One", vec![detail])?)?;
        let detail = memory.pieces().next().ok_or("nothing formed")?;
        let mut end = memory.next_fade();
        for minutes in 1..200 {
            let now = day(0)?.after(Duration::from_mins(minutes));
            memory.reinforce(now, &[(detail.clone(), credit)])?;
            assert!(memory.next_fade() >= end, "step {step}, minute {minutes}");
            end = memory.next_fade();
        }
    }
    Ok(())
}

#[test]
fn credit_cannot_move_a_piece_past_its_end_date() -> TestResult {
    let closed = piece("the office is closed until Friday", 16.0)?.ending_at(day(3)?);
    let (mut memory, id) = memory_of(experience("Office", vec![closed])?)?;

    memory.reinforce(day(2)?, &[(piece_id(id, 0), Credit::FULL)])?;

    assert_eq!(memory.next_fade(), Some(day(3)?));
    Ok(())
}

#[test]
fn credit_for_a_piece_that_is_gone_is_skipped() -> TestResult {
    let (mut memory, id) = memory_of(dinner()?)?;
    memory.remember(
        day(16)?,
        random(2),
        experience("Lunch", vec![piece("soup", 1.0)?])?,
    )?;
    let gone = piece_id(id.clone(), 3);
    let never = piece_id(id, 9);

    let changes = memory.reinforce(day(16)?, &[(gone, Credit::FULL), (never, Credit::FULL)])?;

    assert_eq!(changes, vec![]);
    Ok(())
}
