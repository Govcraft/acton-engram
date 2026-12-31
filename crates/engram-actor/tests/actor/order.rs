use std::fs;

use acton_engram::{Activity, Now, RandomBytes, Time, TokenCount};
use acton_reactive::prelude::*;
use acton_test::prelude::acton_test;
use engram_actor::{Advance, AwakeTrace, Forget, Form, Settle, Wake, replay};

use crate::common::{Failure, Place, START, TestResult, cue, dinner, settings, tell};

/// One caller among several: it wakes, settles, forms and now and then forgets.
async fn converse(actor: ActorHandle, caller: u8) -> TestResult {
    for turn in 0..12_u8 {
        let slant = f32::from(caller) + f32::from(turn) / 12.0;
        tell(
            &actor,
            Advance {
                by: Activity::new(f64::from(caller) / 8.0)?,
            },
        )
        .await?;
        let wake = Wake {
            cue: cue(1.0, slant / 8.0)?,
            budget: TokenCount::new(60),
        };
        let ticket = tell(&actor, wake).await?.ticket;
        tell(&actor, Settle::unchecked(ticket.clone())).await?;
        let form = Form::new(dinner()?)?.alongside(ticket);
        let id = tell(&actor, form).await?.id;
        if turn % 4 == 0 {
            tell(&actor, Forget { id }).await?;
        }
    }
    Ok(())
}

#[acton_test(worker_threads = 4)]
async fn callers_that_all_send_at_once_leave_a_journal_that_replays() -> TestResult {
    let place = Place::new(settings(64)?)?;
    let mut app = ActonApp::launch_async().await;
    let actor = place.start(&mut app).await;

    let callers: Vec<_> = (0..8)
        .map(|caller| runtime::spawn(converse(actor.clone(), caller)))
        .collect();
    for caller in callers {
        caller.await??;
    }

    // The journal is read by the crate alone, with no actor.
    let budget = TokenCount::new(10_000);
    let memory = replay(place.path())?;
    let total = (0..8).map(f64::from).sum::<f64>() / 8.0 * 12.0;
    // The clock stands still, and each of 96 engrams takes the next millisecond.
    let now = Now::new(Time::from_unix_millis(START + 95)?, Activity::new(total)?);
    let expected = memory.wake(now, &cue(1.0, 0.0)?, budget)?;
    let awake = tell(
        &actor,
        Wake {
            cue: cue(1.0, 0.0)?,
            budget,
        },
    )
    .await?;
    let expected: Vec<_> = expected.traces().map(AwakeTrace::from).collect();
    assert!(expected.len() > 20, "too little is left to compare");
    assert_eq!(awake.traces().cloned().collect::<Vec<_>>(), expected);
    Ok(app.shutdown_all().await?)
}

/// Plays a conversation to one memory by itself, and returns its journal.
async fn alone(caller: u8) -> Result<Vec<u8>, Failure> {
    let place = Place::new(settings(8)?)?;
    let mut app = ActonApp::launch_async().await;
    converse(place.start(&mut app).await, caller).await?;
    app.shutdown_all().await?;
    Ok(fs::read(place.path())?)
}

#[acton_test(worker_threads = 4)]
async fn memories_side_by_side_are_the_same_as_each_alone() -> TestResult {
    let places: Vec<_> = (0..32)
        .map(|_| Place::new(settings(8)?))
        .collect::<Result<_, _>>()?;
    let mut app = ActonApp::launch_async().await;
    let mut talks = Vec::new();
    for (place, caller) in places.iter().zip((0..4).cycle()) {
        let actor = place.start(&mut app).await;
        talks.push(runtime::spawn(converse(actor, caller)));
    }
    for talk in talks {
        talk.await??;
    }
    app.shutdown_all().await?;

    for caller in 0..4 {
        let expected = alone(caller).await?;
        for place in places.iter().skip(caller.into()).step_by(4) {
            assert_eq!(fs::read(place.path())?, expected);
        }
    }
    Ok(())
}

#[acton_test]
async fn engrams_of_the_same_millisecond_stay_in_the_order_they_formed() -> TestResult {
    let place = Place::new(settings(8)?)?;
    let mut app = ActonApp::launch_async().await;
    let actor = place.start(&mut app).await;
    let mut ids = Vec::new();
    for byte in [3, 2, 1] {
        place.bytes.choose(RandomBytes::new([byte; 10]));
        ids.push(tell(&actor, Form::new(dinner()?)?).await?.id);
    }
    assert!(ids.is_sorted(), "{ids:?}");
    Ok(app.shutdown_all().await?)
}
