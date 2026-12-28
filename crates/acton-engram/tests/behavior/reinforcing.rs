use acton_engram::{Activity, Change, Credit, Engram, Now, Rules};

use crate::common::{
    TestResult, alive, date, day, dinner, experience, memory_of, memory_with, piece, piece_id,
    random, rules, rules_with_curve,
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
        ends.push(memory.next_faint());
    }
    assert!(ends.is_sorted_by(|a, b| a < b), "{ends:?}");
    Ok(())
}

#[test]
fn repeated_credit_adds_less_each_time_and_never_passes_the_ceiling() -> TestResult {
    let (mut memory, id) = memory_of(dinner()?)?;
    let credit = vec![(piece_id(id, 0), Credit::FULL); 100];

    let strengths: Vec<_> = memory
        .reinforce(day(0)?, &credit)?
        .into_iter()
        .filter_map(|change| match change {
            Change::Reinforced { before, after, .. } => Some((before.as_f64(), after.as_f64())),
            _ => None,
        })
        .collect();

    let added: Vec<_> = strengths
        .iter()
        .map(|(before, after)| after - before)
        .collect();
    assert_eq!(added.len(), 100);
    assert!(added.is_sorted_by(|a, b| a > b), "{added:?}");
    assert!(strengths.iter().all(|(_, after)| *after <= 1.5));
    Ok(())
}

#[test]
fn rest_brings_the_whole_boost_back() -> TestResult {
    let added_after = |uses: usize, rest: u32| -> Result<f64, Box<dyn std::error::Error>> {
        let (mut memory, id) = memory_of(dinner()?)?;
        let allergy = piece_id(id, 0);
        memory.reinforce(day(0)?, &vec![(allergy.clone(), Credit::FULL); uses])?;
        match memory
            .reinforce(day(rest)?, &[(allergy, Credit::FULL)])?
            .last()
        {
            // The share of the room below the ceiling that was filled.
            Some(Change::Reinforced { before, after, .. }) => {
                Ok((after.as_f64() - before.as_f64()) / (1.5 - before.as_f64()))
            }
            other => Err(format!("the piece wasn't strengthened: {other:?}").into()),
        }
    };
    let fresh = added_after(0, 100)?;
    let (tired, rested) = (added_after(20, 0)?, added_after(20, 250)?);
    assert!(tired < fresh / 4.0, "{tired} of {fresh}");
    assert!(rested > fresh * 0.8, "{rested} of {fresh}");
    Ok(())
}

/// Boosts that shrank too much with use would let the pieces needed most fade
/// while they are needed.
#[test]
fn piece_in_constant_use_never_fades() -> TestResult {
    for curve in [0.5, 0.8, 1.0, 1.2, 2.0] {
        for uses_per_unit in [1, 10, 100] {
            let one = experience("One", vec![piece("detail", 1.0)?])?;
            let (mut memory, id) = memory_with(rules_with_curve(curve)?, one)?;
            let used = [(piece_id(id, 0), Credit::FULL)];
            for step in 1..=60 * uses_per_unit {
                let activity = Activity::new(f64::from(step) / f64::from(uses_per_unit))?;
                memory.reinforce(Now::new(date(0)?, activity), &used)?;
            }
            assert_eq!(
                alive(&memory),
                vec![0],
                "curve {curve}, {uses_per_unit} uses"
            );
        }
    }
    Ok(())
}

/// Credit moves a piece back along the curve. It doesn't restart the curve,
/// which would make a tiny credit count for a lot.
#[test]
fn tiny_credit_barely_changes_the_end_on_any_curve() -> TestResult {
    for curve in [0.5, 1.0, 2.0] {
        let one = experience("One", vec![piece("detail", 1.0)?])?;
        let (mut memory, id) = memory_with(rules_with_curve(curve)?, one)?;
        let end = memory.next_faint().ok_or("nothing is due to fade")?;
        let halfway = Now::new(date(0)?, Activity::new(end.as_f64() / 2.0)?);

        memory.reinforce(halfway, &[(piece_id(id, 0), Credit::new(1e-9)?)])?;

        let later = memory.next_faint().ok_or("nothing is due to fade")?;
        let moved = later.as_f64() - end.as_f64();
        assert!((0.0..1e-6).contains(&moved), "curve {curve}: {moved}");
    }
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

/// Rounding moves the end of a piece a little each time it is worked out, and
/// it must only ever move it back.
#[test]
fn tiny_credit_never_brings_the_end_closer() -> TestResult {
    let mut fading = rules()?.fading().clone();
    fading.fade_activity = Activity::new(5_000.0)?;
    let rules = Rules::new(fading, rules()?.matching().clone())?;
    let credit = Credit::new(1e-18)?;
    for number in 0..100 {
        let mut memory = Engram::new(rules.clone());
        let detail = piece("detail", 1.0 + f64::from(number) / 100.0)?;
        memory.remember(day(0)?, random(1), experience("One", vec![detail])?)?;
        let detail = memory.pieces().next().ok_or("nothing formed")?;
        let mut end = memory.next_faint();
        for step in 1..200 {
            let now = Now::new(date(0)?, Activity::new(f64::from(step) / 3.0)?);
            memory.reinforce(now, &[(detail.clone(), credit)])?;
            assert!(memory.next_faint() >= end, "piece {number}, step {step}");
            end = memory.next_faint();
        }
    }
    Ok(())
}

#[test]
fn credit_cannot_move_a_piece_past_its_end_date() -> TestResult {
    let closed = piece("the office is closed until Friday", 16.0)?.ending_at(date(3)?);
    let (mut memory, id) = memory_of(experience("Office", vec![closed])?)?;

    memory.reinforce(day(2)?, &[(piece_id(id, 0), Credit::FULL)])?;

    memory.fade(day(3)?)?;
    assert_eq!(alive(&memory), Vec::<u16>::new());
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
