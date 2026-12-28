use core::time::Duration;

use acton_engram::{Change, Engram, FadeReason, Time};

use crate::common::{
    TestResult, alive, day, dinner, experience, memory_of, piece, piece_id, random, rules,
};

#[test]
fn unused_details_fade_one_by_one_in_order_of_viscosity() -> TestResult {
    let (mut memory, _) = memory_of(dinner()?)?;
    let expected = [
        (14, vec![0, 1, 2, 3]),
        (15, vec![0, 1, 2]),
        (30, vec![0, 1]),
        (60, vec![0]),
        (239, vec![0]),
        (240, vec![]),
    ];
    for (days, pieces) in expected {
        memory.fade(day(days)?)?;
        assert_eq!(alive(&memory), pieces, "on day {days}");
    }
    Ok(())
}

#[test]
fn piece_fades_at_exactly_the_moment_next_fade_names() -> TestResult {
    let (mut memory, id) = memory_of(dinner()?)?;
    let at = memory.next_fade().ok_or("nothing is due to fade")?;
    let just_before = Time::from_unix_millis(at.as_unix_millis() - 1)?;

    assert_eq!(memory.fade(just_before)?, vec![]);
    assert_eq!(
        memory.fade(at)?,
        vec![Change::PieceFaded {
            piece: piece_id(id, 3),
            at,
            reason: FadeReason::TooFaint,
        }]
    );
    Ok(())
}

#[test]
fn late_look_reports_when_each_piece_faded_and_not_when_it_was_noticed() -> TestResult {
    let (mut watched, _) = memory_of(dinner()?)?;
    let mut unwatched = watched.clone();

    let mut seen = Vec::new();
    while let Some(at) = watched.next_fade() {
        seen.extend(watched.fade(at)?);
    }

    assert_eq!(unwatched.fade(day(1_000)?)?, seen);
    assert_eq!(seen.len(), 5, "four pieces and the end of the experience");
    Ok(())
}

#[test]
fn experience_ends_with_its_last_piece() -> TestResult {
    let (mut memory, id) = memory_of(experience("Lunch", vec![piece("soup", 1.0)?])?)?;
    let at = memory.next_fade().ok_or("nothing is due to fade")?;

    let changes = memory.fade(at)?;

    assert_eq!(changes.last(), Some(&Change::Ended { id, at }));
    assert_eq!(memory.next_fade(), None);
    Ok(())
}

#[test]
fn end_date_removes_a_piece_that_is_still_strong() -> TestResult {
    let closed = piece("the office is closed until Friday", 16.0)?.ending_at(day(3)?);
    let (mut memory, id) = memory_of(experience("Office", vec![piece("on 5th", 16.0)?, closed])?)?;

    assert_eq!(memory.next_fade(), Some(day(3)?));
    assert_eq!(
        memory.fade(day(3)?)?,
        vec![Change::PieceFaded {
            piece: piece_id(id, 1),
            at: day(3)?,
            reason: FadeReason::EndDate,
        }]
    );
    Ok(())
}

#[test]
fn end_date_does_not_keep_a_faint_piece() -> TestResult {
    let piece = piece("a sale runs all year", 1.0)?.ending_at(day(300)?);
    let (mut memory, _) = memory_of(experience("Shop", vec![piece])?)?;
    memory.fade(day(15)?)?;
    assert_eq!(alive(&memory), Vec::<u16>::new());
    Ok(())
}

#[test]
fn pieces_that_fade_together_are_reported_oldest_experience_first() -> TestResult {
    let mut memory = Engram::new(rules()?);
    let start = day(0)?;
    let end = start.after(Duration::from_secs(1));
    for seed in [2, 1] {
        let piece = piece("same moment", 1.0)?.ending_at(end);
        memory.remember(start, random(seed), experience("Twin", vec![piece])?)?;
    }

    let ended: Vec<_> = memory
        .fade(end)?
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
