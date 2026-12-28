use acton_engram::{Activity, Change, Credit, FadeReason, FadeSettings, MissedChance, Now, Rules};

use crate::common::{
    TestResult, alive, date, day, experience, memory_of, memory_with, piece, piece_id, rules,
    rules_with_curve,
};

#[test]
fn piece_that_missed_its_chance_fades_before_its_neighbor() -> TestResult {
    let pieces = vec![piece("shown and unused", 1.0)?, piece("never shown", 1.0)?];
    let (mut memory, id) = memory_of(experience("Pair", pieces)?)?;

    memory.weaken(day(5)?, &[(piece_id(id, 0), MissedChance::FULL)])?;
    memory.fade(day(14)?)?;

    assert_eq!(alive(&memory), vec![1]);
    Ok(())
}

/// A full missed chance counts as 2.5 units of activity in these rules.
#[test]
fn missed_chance_counts_as_extra_activity_on_every_curve() -> TestResult {
    for curve in [0.5, 1.0, 2.0] {
        for (missed, expected) in [(0.2, 0.5), (1.0, 2.5)] {
            let one = experience("One", vec![piece("detail", 4.0)?])?;
            let (mut memory, id) = memory_with(rules_with_curve(curve)?, one)?;
            let end = memory.next_faint().ok_or("nothing is due to fade")?;

            memory.weaken(day(3)?, &[(piece_id(id, 0), MissedChance::new(missed)?)])?;

            let sooner = memory.next_faint().ok_or("nothing is due to fade")?;
            let moved = end.as_f64() - sooner.as_f64();
            assert!((moved - expected).abs() < 1e-9, "curve {curve}: {moved}");
        }
    }
    Ok(())
}

#[test]
fn piece_that_becomes_too_faint_is_gone_at_once() -> TestResult {
    let (mut memory, id) = memory_of(experience("One", vec![piece("detail", 1.0)?])?)?;
    let detail = piece_id(id.clone(), 0);
    let now = day(14)?;

    let changes = memory.weaken(now, &[(detail.clone(), MissedChance::FULL)])?;

    let [Change::Weakened { before, after, .. }, rest @ ..] = changes.as_slice() else {
        return Err(format!("the piece wasn't weakened: {changes:?}").into());
    };
    assert!(after < before);
    let reason = FadeReason::TooFaint { at: now.activity };
    assert_eq!(
        rest,
        [
            Change::PieceFaded {
                piece: detail,
                reason
            },
            Change::Ended { id }
        ]
    );
    Ok(())
}

#[test]
fn nothing_missed_leaves_the_memory_exactly_as_it_was() -> TestResult {
    let (mut memory, id) = memory_of(experience("One", vec![piece("detail", 1.0)?])?)?;
    memory.fade(day(4)?)?;
    let before = memory.clone();

    let changes = memory.weaken(day(4)?, &[(piece_id(id, 0), MissedChance::NONE)])?;

    assert_eq!((changes, memory), (vec![], before));
    Ok(())
}

#[test]
fn rules_can_turn_missed_chances_off() -> TestResult {
    let fading = FadeSettings {
        missed_chance: Activity::NONE,
        ..rules()?.fading().clone()
    };
    let rules = Rules::new(fading, rules()?.matching().clone())?;
    let one = experience("One", vec![piece("detail", 1.0)?])?;
    let (mut memory, id) = memory_with(rules, one)?;
    memory.fade(day(4)?)?;
    let before = memory.clone();

    let changes = memory.weaken(day(4)?, &[(piece_id(id, 0), MissedChance::FULL)])?;

    assert_eq!((changes, memory), (vec![], before));
    Ok(())
}

/// Rounding moves the end of a piece a little each time it is worked out, and
/// a missed chance must only ever move it closer.
#[test]
fn tiny_missed_chance_never_moves_the_end_back() -> TestResult {
    for number in 0..100 {
        let detail = piece("detail", 1.0 + f64::from(number) / 100.0)?;
        let (mut memory, id) = memory_of(experience("One", vec![detail])?)?;
        let missed = [(piece_id(id, 0), MissedChance::new(1e-18)?)];
        let mut end = memory.next_faint();
        for step in 1..100 {
            let now = Now::new(date(0)?, Activity::new(f64::from(step) / 10.0)?);
            memory.weaken(now, &missed)?;
            assert!(memory.next_faint() <= end, "piece {number}, step {step}");
            end = memory.next_faint();
        }
    }
    Ok(())
}

#[test]
fn missed_chance_leaves_the_next_boost_as_it_was() -> TestResult {
    let strength_after = |missed: f64| -> Result<f64, Box<dyn std::error::Error>> {
        let (mut memory, id) = memory_of(experience("One", vec![piece("detail", 4.0)?])?)?;
        let detail = piece_id(id, 0);
        memory.reinforce(day(0)?, &vec![(detail.clone(), Credit::FULL); 10])?;
        memory.weaken(day(5)?, &[(detail.clone(), MissedChance::new(missed)?)])?;
        match memory.reinforce(day(8)?, &[(detail, Credit::FULL)])?.last() {
            Some(Change::Reinforced { after, .. }) => Ok(after.as_f64()),
            other => Err(format!("the piece wasn't strengthened: {other:?}").into()),
        }
    };
    let difference = strength_after(0.0)? - strength_after(1e-9)?;
    assert!(difference.abs() < 1e-6, "{difference}");
    Ok(())
}
