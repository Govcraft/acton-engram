//! Plays whole simulated conversations through the actor, and compares them
//! with what `acton-engram` did when the simulation called it directly.

use std::num::NonZeroUsize;

use acton_engram::{Activity, Change, Credit, EngramId, NewEngram, RandomBytes, Verdict};
use acton_reactive::prelude::*;
use acton_test::prelude::acton_test;
use engram_actor::{
    Advance, Forget, Form, History, Settings, Settle, Ticket, Wake, WeighSituation, replay,
};
use engram_sim::{Action, Judged, Script, SeenEngram, Step, play};

use crate::common::{Failure, Place, TestResult, tell};

/// Finds the random bytes that an ID was made from. An ID replaces six of their
/// bits, and replaces them the same way when it is made again.
fn drawn(id: &EngramId) -> Result<RandomBytes, Failure> {
    let uuid = id.as_ref().suffix().to_uuid();
    let (_, random) = uuid.as_bytes().split_at(16 - RandomBytes::LEN);
    Ok(RandomBytes::new(random.try_into()?))
}

fn verdict(judged: &Judged) -> Verdict {
    if !judged.checked {
        return Verdict::Unchecked;
    }
    if judged.credit > Credit::NONE {
        Verdict::Used(judged.credit)
    } else {
        Verdict::Unused(judged.missed)
    }
}

/// Repeats one step of a simulation.
async fn repeat(
    place: &Place,
    actor: &ActorHandle,
    step: &Step,
    budget: acton_engram::TokenCount,
    ticket: &mut Option<Ticket>,
) -> Result<Vec<Change>, Failure> {
    let settled = || ticket.clone().ok_or("nothing has woken yet");
    Ok(match &step.action {
        Action::Fade => tell(actor, Advance { by: Activity::NONE }).await?,
        Action::Wake { cue, seen } => {
            let cue = cue.clone();
            let awake = tell(actor, Wake { cue, budget }).await?;
            let seen: Vec<_> = seen
                .engrams
                .iter()
                .flat_map(SeenEngram::traces)
                .map(|trace| (&trace.id, trace.probability, trace.strength))
                .collect();
            let woke: Vec<_> = awake
                .traces()
                .map(|trace| (&trace.id, trace.probability, trace.strength))
                .collect();
            assert_eq!(woke, seen);
            *ticket = Some(awake.ticket);
            Vec::new()
        }
        Action::Settle { situation, judged } => {
            let settle = Settle {
                ticket: settled()?,
                verdicts: judged
                    .iter()
                    .map(|judged| (judged.trace.clone(), verdict(judged)))
                    .collect(),
                situation: Some(situation.clone()),
            };
            tell(actor, settle).await?.changes
        }
        Action::Form { new, alongside } => {
            let formed = step.changes.iter().find_map(|change| match change {
                Change::Formed { id, .. } => Some(id),
                _ => None,
            });
            place
                .bytes
                .choose(drawn(formed.ok_or("no engram formed")?)?);
            let form = Form::new(NewEngram::clone(new))?;
            let form = if alongside.is_empty() {
                form
            } else {
                form.alongside(settled()?)
            };
            tell(actor, form).await?.changes
        }
        Action::WeighSituation {
            trace,
            situation,
            weight,
        } => {
            let weigh = WeighSituation {
                trace: trace.clone(),
                situation: situation.clone(),
                weight: *weight,
            };
            tell(actor, weigh).await?
        }
        Action::Forget { id } => tell(actor, Forget { id: id.clone() }).await?,
        other => return Err(format!("this test doesn't know {other:?}").into()),
    })
}

/// Plays a seed, and stops and starts the actor every so many steps.
async fn check(seed: u64, days: u32, restart_every: usize, history: History) -> TestResult {
    let script = Script::standard(days)?;
    let run = play(seed, &script)?;
    let place = Place::new(Settings {
        rules: script.rules.clone(),
        most_tickets: NonZeroUsize::MIN,
        history,
    })?;
    place.clock.set(script.starts_at.as_unix_millis());

    let mut app = ActonApp::launch_async().await;
    let mut actor = place.start(&mut app).await;
    let (mut changes, mut ticket, mut activity) = (Vec::new(), None, Activity::NONE);
    for (number, step) in run.steps.iter().enumerate() {
        if number % restart_every == restart_every - 1 {
            actor.stop().await?;
            actor = place.start(&mut app).await;
        }
        place.clock.set(step.now.time.as_unix_millis());
        if step.now.activity > activity {
            let by = step.now.activity.since(activity);
            changes.extend(tell(&actor, Advance { by }).await?);
            activity = step.now.activity;
        }
        changes.extend(repeat(&place, &actor, step, script.budget, &mut ticket).await?);
    }
    app.shutdown_all().await?;

    let expected: Vec<_> = run.changes().cloned().collect();
    assert!(expected.len() > 100, "seed {seed} is too quiet to say much");
    assert!(changes == expected, "seed {seed} gave other changes");
    let alive: Vec<_> = replay(place.path())?.traces().collect();
    assert_eq!(alive, run.alive, "seed {seed}");
    Ok(())
}

#[acton_test(worker_threads = 4)]
async fn actor_gives_the_same_changes_as_the_crate_called_directly() -> TestResult {
    let newest = |calls| History::Newest { calls };
    let histories = [
        History::Everything,
        newest(NonZeroUsize::MIN),
        newest(NonZeroUsize::MIN.saturating_add(6)),
        newest(NonZeroUsize::MIN.saturating_add(99)),
    ];
    let seeds: Vec<_> = (0..16)
        .zip(histories.into_iter().cycle())
        .map(|(seed, history)| runtime::spawn(check(seed, 20, 41, history)))
        .collect();
    for seed in seeds {
        seed.await??;
    }
    Ok(())
}
