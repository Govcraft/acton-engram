use acton_engram::{Activity, Change, Engram, FadeReason, Now};

use crate::common::{
    TestResult, alive, date, day, dinner, experience, memory_of, piece, piece_id, random, rules,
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
fn piece_fades_at_exactly_the_activity_next_faint_names() -> TestResult {
    let (mut memory, id) = memory_of(dinner()?)?;
    let at = memory.next_faint().ok_or("nothing is due to fade")?;
    let just_before = Activity::new(at.as_f64().next_down())?;

    assert_eq!(memory.fade(Now::new(date(0)?, just_before))?, vec![]);
    assert_eq!(
        memory.fade(Now::new(date(0)?, at))?,
        vec![Change::PieceFaded {
            piece: piece_id(id, 3),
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
    assert_eq!(alive(&memory), vec![0, 1, 2, 3]);
    Ok(())
}

#[test]
fn late_look_reports_when_each_piece_faded_and_not_when_it_was_noticed() -> TestResult {
    let (mut watched, _) = memory_of(dinner()?)?;
    let mut unwatched = watched.clone();

    let mut seen = Vec::new();
    while let Some(at) = watched.next_faint() {
        let changes = watched.fade(Now::new(date(0)?, at))?;
        assert!(!changes.is_empty(), "nothing faded at activity {at}");
        seen.extend(changes);
    }

    assert_eq!(unwatched.fade(day(1_000)?)?, seen);
    assert_eq!(seen.len(), 5, "four pieces and the end of the experience");
    Ok(())
}

#[test]
fn experience_ends_with_its_last_piece() -> TestResult {
    let (mut memory, id) = memory_of(experience("Lunch", vec![piece("soup", 1.0)?])?)?;

    let changes = memory.fade(day(15)?)?;

    assert_eq!(changes.last(), Some(&Change::Ended { id }));
    assert_eq!(memory.next_faint(), None);
    Ok(())
}

#[test]
fn end_date_removes_a_piece_that_is_still_strong() -> TestResult {
    let closed = piece("the office is closed until Friday", 16.0)?.ending_at(date(3)?);
    let (mut memory, id) = memory_of(experience("Office", vec![piece("on 5th", 16.0)?, closed])?)?;

    assert_eq!(memory.next_end_date(), Some(date(3)?));
    assert_eq!(
        memory.fade(Now::new(date(3)?, Activity::NONE))?,
        vec![Change::PieceFaded {
            piece: piece_id(id, 1),
            reason: FadeReason::EndDate { at: date(3)? },
        }]
    );
    Ok(())
}

#[test]
fn end_date_does_not_keep_a_faint_piece() -> TestResult {
    let piece = piece("a sale runs all year", 1.0)?.ending_at(date(300)?);
    let (mut memory, _) = memory_of(experience("Shop", vec![piece])?)?;
    memory.fade(day(15)?)?;
    assert_eq!(alive(&memory), Vec::<u16>::new());
    Ok(())
}

#[test]
fn pieces_that_fade_together_are_reported_oldest_experience_first() -> TestResult {
    let mut memory = Engram::new(rules()?);
    for seed in [2, 1] {
        let piece = piece("same moment", 1.0)?.ending_at(date(1)?);
        memory.remember(day(0)?, random(seed), experience("Twin", vec![piece])?)?;
    }

    let ended: Vec<_> = memory
        .fade(day(1)?)?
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
fn end_dates_are_reported_before_pieces_that_became_faint() -> TestResult {
    let sale = piece("the sale ends on day 40", 16.0)?.ending_at(date(40)?);
    let (mut memory, _) = memory_of(experience("Shop", vec![piece("on 5th", 1.0)?, sale])?)?;

    let numbers: Vec<_> = memory
        .fade(day(100)?)?
        .into_iter()
        .filter_map(|change| match change {
            Change::PieceFaded { piece, .. } => Some(piece.number().as_u16()),
            _ => None,
        })
        .collect();

    assert_eq!(numbers, vec![1, 0]);
    Ok(())
}

#[test]
fn piece_that_is_both_faint_and_past_its_end_date_went_by_the_date() -> TestResult {
    let coat = piece("the coat is at the cleaner", 1.0)?.ending_at(date(20)?);
    let (mut memory, id) = memory_of(experience("Errands", vec![coat])?)?;

    let changes = memory.fade(day(100)?)?;

    assert_eq!(
        changes.first(),
        Some(&Change::PieceFaded {
            piece: piece_id(id, 0),
            reason: FadeReason::EndDate { at: date(20)? },
        })
    );
    Ok(())
}
