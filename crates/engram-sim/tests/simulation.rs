//! Plays seeds through the memory, and checks that the checks work.

use std::error::Error;
use std::time::Duration;

use acton_engram::{Activity, Change, Curve, FadeReason, PieceId, TokenCount};
use engram_sim::shadow::{DisagreementKind, verify};
use engram_sim::{Action, Fingerprint, Run, Script, check_seed, play};
use rayon::prelude::*;

type TestResult = Result<(), Box<dyn Error + Send + Sync>>;

fn check_seeds(curve: f64) -> TestResult {
    let script = Script::standard(45)?.with_curve(Curve::new(curve)?)?;
    (0..100).into_par_iter().try_for_each(|seed| {
        check_seed(seed, &script)
            .map(|_| ())
            .map_err(|failure| format!("seed {seed}: {failure}").into())
    })
}

#[test]
fn every_seed_keeps_the_rules() -> TestResult {
    check_seeds(1.0)
}

#[test]
fn every_seed_keeps_the_rules_when_strength_levels_off() -> TestResult {
    check_seeds(0.7)
}

#[test]
fn every_seed_keeps_the_rules_when_strength_drops_late() -> TestResult {
    check_seeds(1.4)
}

#[test]
fn different_seeds_give_different_runs() -> TestResult {
    let script = Script::standard(10)?;
    assert_ne!(play(1, &script)?, play(2, &script)?);
    Ok(())
}

/// The runs are only worth checking if everything the memory can do happens.
#[test]
fn script_covers_every_kind_of_change() -> TestResult {
    let run = play(0, &Script::standard(90)?)?;
    let happened = |wanted: fn(&Change) -> bool| run.changes().any(wanted);
    assert!(happened(|change| matches!(
        change,
        Change::PieceFaded {
            reason: FadeReason::TooFaint { .. },
            ..
        }
    )));
    assert!(happened(|change| matches!(
        change,
        Change::PieceFaded {
            reason: FadeReason::EndDate { .. },
            ..
        }
    )));
    assert!(happened(|change| matches!(
        change,
        Change::Reinforced { .. }
    )));
    assert!(happened(|change| matches!(change, Change::Weakened { .. })));
    assert!(happened(|change| matches!(change, Change::Ended { .. })));
    assert!(happened(|change| matches!(
        change,
        Change::Superseded { .. }
    )));
    assert!(happened(|change| matches!(
        change,
        Change::Forgotten { .. }
    )));
    assert!(
        run.recalls()
            .flatten()
            .any(|recalled| recalled.faded > 0 && recalled.left_out > 0),
        "no recall found an experience with pieces both faded and left out"
    );
    Ok(())
}

/// This number was made on x86-64 Linux. Any machine that gets another one
/// disagrees about some strength, moment, choice or ID.
#[test]
fn every_machine_plays_the_same_run() -> TestResult {
    let run = play(2_027, &Script::standard(365)?)?;
    assert_eq!(Fingerprint::of(&run).to_string(), "865254f2c7d5a3cf");
    Ok(())
}

/// Other curves use a power function that the exponential one doesn't need.
#[test]
fn every_machine_plays_the_same_run_on_another_curve() -> TestResult {
    let script = Script::standard(365)?.with_curve(Curve::new(0.8)?)?;
    let run = play(2_027, &script)?;
    assert_eq!(Fingerprint::of(&run).to_string(), "5dd086a65421c1ba");
    Ok(())
}

/// Plays a run, changes it with `tamper`, and returns what the second model
/// objects to.
fn objection(
    tamper: fn(&mut Run) -> Option<()>,
) -> Result<DisagreementKind, Box<dyn Error + Send + Sync>> {
    let script = Script::standard(60)?;
    let mut run = play(3, &script)?;
    verify(&script, &run)?;
    tamper(&mut run).ok_or("there was nothing to tamper with")?;
    match verify(&script, &run) {
        Ok(()) => Err("the second model didn't notice".into()),
        Err(disagreement) => Ok(disagreement.kind),
    }
}

fn faded(run: &mut Run) -> impl Iterator<Item = (&mut PieceId, &mut FadeReason)> {
    run.steps
        .iter_mut()
        .flat_map(|step| &mut step.changes)
        .filter_map(|change| match change {
            Change::PieceFaded { piece, reason } => Some((piece, reason)),
            _ => None,
        })
}

#[test]
fn second_model_notices_a_piece_that_fades_a_little_early() -> TestResult {
    let kind = objection(|run| {
        let at = faded(run).find_map(|(_, reason)| match reason {
            FadeReason::TooFaint { at } => Some(at),
            _ => None,
        })?;
        *at = Activity::new(at.as_f64() - 0.001).ok()?;
        Some(())
    })?;
    assert!(matches!(kind, DisagreementKind::WrongFade { .. }));
    Ok(())
}

#[test]
fn second_model_notices_a_wrong_reason() -> TestResult {
    let kind = objection(|run| {
        let now = run.steps.last()?.now;
        let (_, reason) = faded(run).next()?;
        *reason = match reason {
            FadeReason::EndDate { .. } => FadeReason::TooFaint { at: now.activity },
            _ => FadeReason::EndDate { at: now.time },
        };
        Some(())
    })?;
    assert!(matches!(kind, DisagreementKind::WrongFade { .. }));
    Ok(())
}

#[test]
fn second_model_notices_an_unreported_fade() -> TestResult {
    let kind = objection(|run| {
        let step = run
            .steps
            .iter_mut()
            .find(|step| matches!(step.changes.as_slice(), [Change::PieceFaded { .. }, ..]))?;
        step.changes.remove(0);
        Some(())
    })?;
    assert!(
        matches!(
            kind,
            DisagreementKind::Overdue { .. } | DisagreementKind::WrongEnding { .. }
        ),
        "{kind:?}"
    );
    Ok(())
}

#[test]
fn second_model_notices_a_piece_that_was_not_strengthened() -> TestResult {
    let kind = objection(|run| {
        let changes = run
            .steps
            .iter_mut()
            .map(|step| &mut step.changes)
            .find(|changes| matches!(changes.last(), Some(Change::Reinforced { .. })))?;
        changes.pop().map(|_| ())
    })?;
    assert_eq!(kind, DisagreementKind::WrongPiecesStrengthened);
    Ok(())
}

#[test]
fn second_model_notices_a_missed_chance_that_did_nothing() -> TestResult {
    let kind = objection(|run| {
        let changes = run
            .steps
            .iter_mut()
            .map(|step| &mut step.changes)
            .find(|changes| matches!(changes.last(), Some(Change::Weakened { .. })))?;
        changes.pop().map(|_| ())
    })?;
    assert_eq!(kind, DisagreementKind::WrongPiecesWeakened);
    Ok(())
}

#[test]
fn second_model_notices_a_recall_that_hides_its_cost() -> TestResult {
    let kind = objection(|run| {
        let recalled = run
            .steps
            .iter_mut()
            .find_map(|step| match &mut step.action {
                Action::Recall { found } => found.first_mut(),
                _ => None,
            })?;
        recalled.tokens = TokenCount::new(1);
        Some(())
    })?;
    assert!(matches!(kind, DisagreementKind::WrongAccount { .. }));
    Ok(())
}

#[test]
fn second_model_notices_a_survivor_that_should_be_gone() -> TestResult {
    let kind = objection(|run| {
        let (piece, _) = faded(run).next()?;
        let piece = piece.clone();
        run.alive.push(piece);
        Some(())
    })?;
    assert_eq!(kind, DisagreementKind::WrongSurvivors);
    Ok(())
}

#[test]
fn heartbeats_are_really_played() -> TestResult {
    let script = Script::standard(5)?;
    let hourly = script.clone().with_heartbeat(Duration::from_hours(1));
    assert!(play(1, &hourly)?.steps.len() > play(1, &script)?.steps.len() + 50);
    Ok(())
}
