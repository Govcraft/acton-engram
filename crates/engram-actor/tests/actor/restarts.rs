use std::fs;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use acton_engram::{Activity, RandomBytes, TokenCount};
use acton_reactive::prelude::*;
use acton_test::prelude::acton_test;
use engram_actor::{
    Advance, Forget, Form, Home, JournalError, MemoryActor, NoRandomness, Randomness, Refused,
    Settle, Wake,
};

use crate::common::{
    Failure, Place, START, TestResult, cue, dinner, newest, refused, settings, start, tell,
};

const PATIENCE: Duration = Duration::from_secs(10);

#[acton_actor]
struct Household;

fn booking() -> Result<Wake, Failure> {
    Ok(Wake {
        cue: cue(1.0, 0.0)?,
        budget: TokenCount::new(100),
    })
}

#[acton_test]
async fn supervised_memory_comes_back_with_its_open_tickets() -> TestResult {
    let place = Place::new(settings(8)?)?;
    let mut app = ActonApp::launch_async().await;
    let parent = app
        .new_supervisor::<Household>(SupervisionStrategy::OneForOne)
        .start()
        .await;
    let config = ActorConfig::for_supervised_child("ana", parent.clone(), Some(app.broker()))?;
    let mut child = parent
        .supervise_with::<MemoryActor, _>(&app, config, MemoryActor::blueprint(place.home()))
        .await?;

    let actor = child.wait_running().await?;
    tell(&actor, Form::new(dinner()?)?).await?;
    tell(
        &actor,
        Advance {
            by: Activity::new(5.0)?,
        },
    )
    .await?;
    let before = tell(&actor, booking()?).await?;

    let next = child.status().generation().next();
    actor.stop().await?;
    let actor = runtime::time::timeout(PATIENCE, child.wait_generation(next)).await??;

    let after = tell(&actor, booking()?).await?;
    assert_eq!(after.engrams, before.engrams);
    let settlement = tell(&actor, Settle::unchecked(before.ticket.clone())).await?;
    assert_eq!(settlement.used.len(), before.traces().count());
    Ok(app.shutdown_all().await?)
}

#[acton_test]
async fn detail_that_woke_without_its_gist_is_settled_the_same_after_a_restart() -> TestResult {
    let mut seen = Vec::new();
    for restart in [false, true] {
        for settings in [settings(8)?, newest(8, 1)?] {
            let place = Place::new(settings)?;
            let mut app = ActonApp::launch_async().await;
            let mut actor = place.start(&mut app).await;
            tell(&actor, Form::new(dinner()?)?).await?;
            let health = Wake {
                cue: cue(0.1, 1.0)?,
                budget: TokenCount::new(6),
            };
            let awake = tell(&actor, health).await?;
            let [allergy] = &awake.engrams[..] else {
                return Err("expected one engram".into());
            };
            assert_eq!((&allergy.gist, allergy.details.len()), (&None, 1));
            if restart {
                app.shutdown_all().await?;
                app = ActonApp::launch_async().await;
                actor = place.start(&mut app).await;
            }
            let settlement = tell(&actor, Settle::unchecked(awake.ticket)).await?;
            let later = tell(&actor, booking()?).await?;
            seen.push((settlement.used, settlement.changes, later.engrams));
            app.shutdown_all().await?;
        }
    }
    assert!(seen.windows(2).all(|pair| pair[0] == pair[1]), "{seen:?}");
    Ok(())
}

/// Random bytes that panic when a test says so.
#[derive(Debug, Clone, Default)]
struct Faulty {
    broken: Arc<AtomicBool>,
}

impl Randomness for Faulty {
    fn draw(&self) -> Result<RandomBytes, NoRandomness> {
        assert!(
            !self.broken.swap(false, Ordering::SeqCst),
            "broken on purpose"
        );
        Ok(RandomBytes::new([3; RandomBytes::LEN]))
    }
}

#[acton_test(allow_panics)]
async fn memory_is_read_again_after_a_panic() -> TestResult {
    let place = Place::new(settings(8)?)?;
    let faulty = Faulty::default();
    let home = place.home().with_randomness(faulty.clone());
    let mut app = ActonApp::launch_async().await;
    let actor = start(&mut app, home).await;
    let id = tell(&actor, Form::new(dinner()?)?).await?.id;

    faulty.broken.store(true, Ordering::SeqCst);
    assert_eq!(refused(&actor, booking()?).await?, Refused::Crashed);

    let awake = tell(&actor, booking()?).await?;
    assert_eq!(awake.engrams[0].id, id);
    Ok(app.shutdown_all().await?)
}

#[acton_test]
async fn journal_that_could_not_be_opened_is_tried_again() -> TestResult {
    let place = Place::new(settings(8)?)?;
    let folder = place.path().with_file_name("later");
    let home = Home::new(folder.join("memory.jsonl"), place.settings.clone());
    let mut app = ActonApp::launch_async().await;
    let actor = start(&mut app, home).await;

    let missing = refused(&actor, booking()?).await?;
    assert!(
        matches!(
            missing,
            Refused::Journal(JournalError::File {
                kind: std::io::ErrorKind::NotFound,
                ..
            })
        ),
        "{missing:?}"
    );
    fs::create_dir(&folder)?;
    tell(&actor, Form::new(dinner()?)?).await?;
    assert_eq!(tell(&actor, booking()?).await?.engrams.len(), 1);
    Ok(app.shutdown_all().await?)
}

#[acton_test]
async fn memory_is_read_again_after_a_write_that_failed() -> TestResult {
    let place = Place::new(settings(8)?)?;
    let (here, away) = (
        place.path().with_file_name("here"),
        place.path().with_file_name("away"),
    );
    fs::create_dir(&here)?;
    let home = Home::new(here.join("memory.jsonl"), place.settings.clone());
    let mut app = ActonApp::launch_async().await;
    let actor = start(&mut app, home).await;
    let id = tell(&actor, Form::new(dinner()?)?).await?.id;

    // The call is written, and then the words can't be removed.
    fs::rename(&here, &away)?;
    let failed = refused(&actor, Forget { id }).await?;
    assert!(matches!(failed, Refused::Journal(_)), "{failed:?}");
    // Nothing is answered from a memory whose journal is gone.
    let failed = refused(&actor, booking()?).await?;
    assert!(matches!(failed, Refused::Journal(_)), "{failed:?}");

    fs::rename(&away, &here)?;
    assert_eq!(tell(&actor, booking()?).await?.engrams, []);
    let journal = fs::read_to_string(here.join("memory.jsonl"))?;
    assert!(!journal.contains("peanuts"));
    Ok(app.shutdown_all().await?)
}

#[acton_test]
async fn clock_that_goes_back_does_not_stop_the_memory() -> TestResult {
    let place = Place::new(settings(8)?)?;
    let mut app = ActonApp::launch_async().await;
    let actor = place.start(&mut app).await;
    place.clock.set(START + 60_000);
    tell(&actor, Form::new(dinner()?)?).await?;

    place.clock.set(START);
    let formed = tell(&actor, Form::new(dinner()?)?).await?;
    let awake = tell(&actor, booking()?).await?;
    let second = awake.engrams.iter().find(|engram| engram.id == formed.id);
    let formed_at = second.map(|engram| engram.formed_at.as_unix_millis());
    // Later than the first, so that the two stay in order.
    assert_eq!(formed_at, Some(START + 60_001));
    Ok(app.shutdown_all().await?)
}
