//! Plays seeds through the memory, and checks that the checks work.

use std::error::Error;
use std::time::Duration;

use acton_engram::{
    Activity, Change, Curve, FadeReason, Hops, Probability, Rules, TokenCount, TraceId,
    WakeSettings,
};
use engram_sim::shadow::{DisagreementKind, verify};
use engram_sim::{Action, Fingerprint, Run, Script, Seen, check_seed, play};
use rayon::prelude::*;

type TestResult = Result<(), Box<dyn Error + Send + Sync>>;

/// Looks for one kind of change.
type Wanted = fn(&Change) -> bool;

/// Changes something in a run, if it is there.
type Tamper = fn(&mut Run) -> Option<()>;

fn check_seeds(curve: f64) -> TestResult {
    let script = Script::standard(30)?.with_curve(Curve::new(curve)?)?;
    (0..20).into_par_iter().try_for_each(|seed| {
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
fn weighed(change: &Change, wanted: impl Fn(f64, f64) -> bool) -> bool {
    matches!(change, Change::SituationWeighed { before, after, .. }
        if wanted(before.as_f64(), after.as_f64()))
}

#[test]
fn script_covers_everything_a_memory_can_do() -> TestResult {
    let run = play(0, &Script::standard(60)?)?;
    let happened = |wanted: Wanted| run.changes().any(wanted);
    let seen: [(&str, Wanted); 14] = [
        ("faint", |change| {
            let Change::Silenced { reason, .. } = change else {
                return false;
            };
            matches!(reason, FadeReason::TooFaint { .. })
        }),
        ("end date", |change| {
            let Change::Silenced { reason, .. } = change else {
                return false;
            };
            matches!(reason, FadeReason::EndDate { .. })
        }),
        ("strengthened", |change| {
            matches!(change, Change::Strengthened { .. })
        }),
        ("weakened", |change| {
            matches!(change, Change::Weakened { .. })
        }),
        ("given a new situation", |change| {
            weighed(change, |before, after| before == 0.0 && after > 0.0)
        }),
        ("given another weight in a situation", |change| {
            weighed(change, |before, after| before > 0.0 && after > 0.0)
        }),
        ("taken out of a situation", |change| {
            weighed(change, |before, after| before > 0.0 && after == 0.0)
        }),
        (
            "associated in an engram again",
            |change| matches!(change, Change::Reassociated { between: (a, b), .. } if a.engram() == b.engram()),
        ),
        (
            "associated across engrams",
            |change| matches!(change, Change::Associated { between: (a, b), .. } if a.engram() != b.engram()),
        ),
        (
            "associated across engrams again",
            |change| matches!(change, Change::Reassociated { between: (a, b), .. } if a.engram() != b.engram()),
        ),
        ("dissociated", |change| {
            matches!(change, Change::Dissociated { .. })
        }),
        ("ended", |change| matches!(change, Change::Ended { .. })),
        ("superseded", |change| {
            matches!(change, Change::Superseded { .. })
        }),
        ("forgotten", |change| {
            matches!(change, Change::Forgotten { .. })
        }),
    ];
    for (name, wanted) in seen {
        assert!(happened(wanted), "nothing was {name}");
    }
    let mut engrams = run.wakings().flat_map(|seen| &seen.engrams);
    assert!(
        engrams.any(|engram| engram.silent > 0 && engram.left_out > 0),
        "nothing woke with details both silent and left out"
    );
    Ok(())
}

/// Spreading is only checked if it brings something back that the cue doesn't.
#[test]
fn associations_change_what_wakes() -> TestResult {
    let script = Script::standard(10)?;
    let mut alone = script.clone();
    alone.rules = Rules::new(
        script.rules.traces().clone(),
        script.rules.associations().clone(),
        WakeSettings {
            hops: Hops::NONE,
            ..script.rules.waking().clone()
        },
    )?;
    let first_waking_that_differs = play(1, &script)?
        .wakings()
        .zip(play(1, &alone)?.wakings())
        .position(|(with, without)| with != without);
    assert!(first_waking_that_differs.is_some());
    check_seed(1, &alone)?;
    Ok(())
}

/// This number was made on x86-64 Linux. Any machine that gets another one
/// disagrees about some strength, moment, choice or ID.
#[test]
fn every_machine_plays_the_same_run() -> TestResult {
    let run = play(2_027, &Script::standard(90)?)?;
    assert_eq!(Fingerprint::of(&run).to_string(), "88962de759e5090f");
    Ok(())
}

/// Other curves use a power function that the exponential one doesn't need.
#[test]
fn every_machine_plays_the_same_run_on_another_curve() -> TestResult {
    let script = Script::standard(90)?.with_curve(Curve::new(0.8)?)?;
    let run = play(2_027, &script)?;
    assert_eq!(Fingerprint::of(&run).to_string(), "8fdb312525d7c0ec");
    Ok(())
}

/// Plays a run, changes it with `tamper`, and returns what the second model
/// objects to.
fn objection(tamper: Tamper) -> Result<DisagreementKind, Box<dyn Error + Send + Sync>> {
    let script = Script::standard(60)?;
    let mut run = play(3, &script)?;
    verify(&script, &run)?;
    tamper(&mut run).ok_or("there was nothing to tamper with")?;
    match verify(&script, &run) {
        Ok(()) => Err("the second model didn't notice".into()),
        Err(disagreement) => Ok(disagreement.kind),
    }
}

fn faded(run: &mut Run) -> impl Iterator<Item = (&mut TraceId, &mut FadeReason)> {
    run.steps
        .iter_mut()
        .flat_map(|step| &mut step.changes)
        .filter_map(|change| match change {
            Change::Silenced { trace, reason } => Some((trace, reason)),
            _ => None,
        })
}

#[test]
fn second_model_notices_a_detail_that_fades_a_little_early() -> TestResult {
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
            .find(|step| matches!(step.changes.as_slice(), [Change::Silenced { .. }, ..]))?;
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

/// Removes the first change that `wanted` accepts.
fn hide(run: &mut Run, wanted: Wanted) -> Option<()> {
    run.steps.iter_mut().find_map(|step| {
        let place = step.changes.iter().position(wanted)?;
        step.changes.remove(place);
        Some(())
    })
}

#[test]
fn second_model_notices_what_was_not_strengthened_weakened_or_associated() -> TestResult {
    let hidden: [(&str, Tamper); 5] = [
        ("strengthened", |run| {
            hide(run, |change| matches!(change, Change::Strengthened { .. }))
        }),
        ("weakened", |run| {
            hide(run, |change| matches!(change, Change::Weakened { .. }))
        }),
        ("given a situation", |run| {
            hide(run, |change| {
                matches!(change, Change::SituationWeighed { .. })
            })
        }),
        ("associated", |run| {
            hide(run, |change| matches!(change, Change::Associated { .. }))
        }),
        ("associated again", |run| {
            hide(run, |change| matches!(change, Change::Reassociated { .. }))
        }),
    ];
    for (expected, tamper) in hidden {
        let kind = objection(tamper)?;
        let noticed = matches!(kind, DisagreementKind::Missing { what, .. } if what == expected);
        assert!(noticed, "{expected}: {kind:?}");
    }
    Ok(())
}

#[test]
fn second_model_notices_an_association_that_stays_too_long() -> TestResult {
    // In a step without a new association, or the same two traces could have been
    // associated afresh, and the model would object to that instead.
    let kind = objection(|run| {
        let new = |change: &Change| matches!(change, Change::Associated { .. });
        let gone = |change: &Change| matches!(change, Change::Dissociated { .. });
        run.steps
            .iter_mut()
            .filter(|step| !step.changes.iter().any(new))
            .find_map(|step| {
                let place = step.changes.iter().position(gone)?;
                step.changes.remove(place);
                Some(())
            })
    })?;
    assert!(matches!(kind, DisagreementKind::Overdue { .. }), "{kind:?}");
    Ok(())
}

fn first_waking(run: &mut Run) -> Option<&mut Seen> {
    run.steps
        .iter_mut()
        .filter_map(|step| match &mut step.action {
            Action::Wake { seen, .. } => Some(seen),
            _ => None,
        })
        .find(|seen| !seen.engrams.is_empty())
}

#[test]
fn second_model_notices_waking_that_hides_its_cost() -> TestResult {
    let kind = objection(|run| {
        first_waking(run)?.engrams.first_mut()?.tokens = TokenCount::new(1);
        Some(())
    })?;
    assert!(matches!(kind, DisagreementKind::WrongAccount { .. }));
    let kind = objection(|run| {
        first_waking(run)?.tokens = TokenCount::new(1);
        Some(())
    })?;
    assert!(matches!(kind, DisagreementKind::WrongTotal { .. }));
    Ok(())
}

#[test]
fn second_model_notices_a_wrong_probability() -> TestResult {
    let kind = objection(|run| {
        let gist = first_waking(run)?.engrams.first_mut()?.gist.as_mut()?;
        gist.probability = Probability::new(gist.probability.as_f64() * 0.999_999).ok()?;
        Some(())
    })?;
    assert!(
        matches!(kind, DisagreementKind::WrongNumber { what, .. } if what == "probability"),
        "{kind:?}"
    );
    Ok(())
}

#[test]
fn second_model_notices_an_engram_that_should_have_woken() -> TestResult {
    let kind = objection(|run| {
        let seen = first_waking(run)?;
        let hidden = seen.engrams.pop()?;
        seen.tokens = seen.tokens.checked_sub(hidden.tokens)?;
        Some(())
    })?;
    assert!(matches!(kind, DisagreementKind::LeftOut { .. }), "{kind:?}");
    Ok(())
}

#[test]
fn second_model_notices_a_survivor_that_should_be_gone() -> TestResult {
    let kind = objection(|run| {
        let (trace, _) = faded(run).next()?;
        let trace = trace.clone();
        run.alive.push(trace);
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
