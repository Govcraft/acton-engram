//! A journal that only keeps the newest calls.

use std::fs;

use acton_engram::{Activity, TokenCount};
use acton_reactive::prelude::*;
use acton_test::prelude::acton_test;
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use engram_actor::{Advance, Forget, Form, JournalError, Refused, Settle, Wake, replay};

use crate::common::{
    Failure, Place, TestResult, cue, dinner, newest, refused, settings, tell, trace,
};

fn booking() -> Result<Wake, Failure> {
    Ok(Wake {
        cue: cue(1.0, 0.0)?,
        budget: TokenCount::new(100),
    })
}

const fn nothing() -> Advance {
    Advance { by: Activity::NONE }
}

/// Returns what the disk holds, as written and with the saved memory decoded.
fn on_disk(place: &Place) -> Result<Vec<u8>, Failure> {
    let journal = place.journal()?;
    let first = journal.lines().next().ok_or("the journal is empty")?;
    let header: serde_json::Value = serde_json::from_str(first)?;
    let memory = header["saved"]["memory"].as_str().unwrap_or_default();
    let mut bytes = BASE64_STANDARD.decode(memory)?;
    bytes.extend(journal.bytes());
    Ok(bytes)
}

fn holds(bytes: &[u8], wanted: &[u8]) -> bool {
    bytes.windows(wanted.len()).any(|window| window == wanted)
}

#[acton_test]
async fn journal_never_holds_more_calls_than_the_settings_say() -> TestResult {
    let place = Place::new(newest(4, 5)?)?;
    let mut app = ActonApp::launch_async().await;
    let actor = place.start(&mut app).await;
    let mut most = 0;
    for _ in 0..12 {
        tell(&actor, Form::new(dinner()?)?).await?;
        tell(&actor, booking()?).await?;
        let journal = place.journal()?;
        most = most.max(journal.lines().count());
        assert_eq!(replay(place.path())?.traces().count() % 3, 0);
    }
    // The settings, with the saved memory, take one more line.
    assert_eq!(most, 1 + 5);
    assert_eq!(replay(place.path())?.traces().count(), 36);
    Ok(app.shutdown_all().await?)
}

/// Every call here replaces the one before it by a new copy of the memory.
#[acton_test]
async fn tickets_outlive_the_calls_that_gave_them() -> TestResult {
    let place = Place::new(newest(3, 1)?)?;
    let mut app = ActonApp::launch_async().await;
    let actor = place.start(&mut app).await;
    tell(&actor, Form::new(dinner()?)?).await?;
    let dropped = tell(&actor, booking()?).await?.ticket;
    let settled = tell(&actor, booking()?).await?.ticket;
    let open = tell(&actor, booking()?).await?;
    let newer = tell(&actor, booking()?).await?.ticket;
    let settlement = tell(&actor, Settle::unchecked(settled.clone())).await?;
    assert_ne!(settlement.used, []);
    tell(&actor, nothing()).await?;
    assert!(!place.journal()?.contains("\"wake\""));
    actor.stop().await?;

    let actor = place.start(&mut app).await;
    let again = Settle::unchecked(settled.clone());
    let already = Refused::AlreadySettled {
        ticket: settled.clone(),
    };
    assert_eq!(refused(&actor, again).await?, already);
    let gone = Refused::NoSuchTicket {
        ticket: dropped.clone(),
    };
    assert_eq!(refused(&actor, Settle::unchecked(dropped)).await?, gone);

    let formed = tell(&actor, Form::new(dinner()?)?.alongside(settled)).await?;
    let across =
        |change: &acton_engram::Change| matches!(change, acton_engram::Change::Associated { .. });
    assert!(formed.changes.iter().any(across));
    let settlement = tell(&actor, Settle::unchecked(open.ticket.clone())).await?;
    assert_eq!(settlement.used.len(), open.traces().count());
    tell(&actor, Settle::unchecked(newer)).await?;
    Ok(app.shutdown_all().await?)
}

/// Unlike the full history, this forgets embeddings too.
#[acton_test]
async fn nothing_of_a_forgotten_engram_stays_on_the_disk() -> TestResult {
    let place = Place::new(newest(4, 100)?)?;
    let mut app = ActonApp::launch_async().await;
    let actor = place.start(&mut app).await;
    let own = cue(0.123_456_7, 0.765_432_1)?;
    let raw: Vec<u8> = own
        .as_slice()
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect();
    let written = BASE64_STANDARD.encode(&raw);
    let held = |bytes: &[u8]| {
        let there = [raw.as_slice(), written.as_bytes(), b"tattoo"];
        there.map(|wanted| holds(bytes, wanted))
    };

    let secret = dinner()?.with(trace("Ana hides a tattoo", own.clone(), 16.0)?)?;
    let id = tell(&actor, Form::new(secret)?).await?.id;
    let kept = tell(&actor, Form::new(dinner()?)?).await?.id;
    assert_eq!(held(&on_disk(&place)?), [false, true, true]);

    // Something of it is awake while it is forgotten.
    let wake = Wake {
        cue: cue(0.1, 1.0)?,
        budget: TokenCount::new(100),
    };
    let awake = tell(&actor, wake).await?;
    assert!(
        awake
            .traces()
            .any(|trace| trace.text.as_str().contains("tattoo"))
    );
    tell(&actor, Forget { id }).await?;
    assert_eq!(held(&on_disk(&place)?), [false; 3]);
    assert!(holds(&on_disk(&place)?, b"peanuts"));

    actor.stop().await?;
    let actor = place.start(&mut app).await;
    let settlement = tell(&actor, Settle::unchecked(awake.ticket)).await?;
    assert!(
        settlement
            .used
            .iter()
            .all(|(trace, _)| *trace.engram() == kept)
    );
    assert_eq!(held(&on_disk(&place)?), [false; 3]);
    Ok(app.shutdown_all().await?)
}

#[acton_test]
async fn words_that_faded_leave_the_saved_memory_when_the_journal_is_next_opened() -> TestResult {
    let place = Place::new(newest(4, 3)?)?;
    let mut app = ActonApp::launch_async().await;
    let actor = place.start(&mut app).await;
    tell(&actor, Form::new(dinner()?)?).await?;
    tell(&actor, booking()?).await?;
    tell(&actor, booking()?).await?;
    let by = Activity::new(20.0)?;
    tell(&actor, Advance { by }).await?;
    actor.stop().await?;
    assert!(!place.journal()?.contains("it rained"));
    assert!(holds(&on_disk(&place)?, b"it rained"));

    // Reading alone doesn't change the file. Opening it does, although there is
    // room for more calls.
    assert_eq!(replay(place.path())?.traces().count(), 2);
    assert!(holds(&on_disk(&place)?, b"it rained"));
    let actor = place.start(&mut app).await;
    tell(&actor, booking()?).await?;
    actor.stop().await?;
    assert!(!holds(&on_disk(&place)?, b"it rained"));
    assert!(holds(&on_disk(&place)?, b"peanuts"));
    Ok(app.shutdown_all().await?)
}

#[acton_test]
async fn call_is_refused_before_it_changes_anything_if_the_copy_fails() -> TestResult {
    let place = Place::new(newest(4, 2)?)?;
    let mut app = ActonApp::launch_async().await;
    let actor = place.start(&mut app).await;
    tell(&actor, Form::new(dinner()?)?).await?;
    tell(&actor, nothing()).await?;
    let before = place.journal()?;

    // The copy is written here first, so a folder in its place stops it.
    let new = place.path().with_file_name("memory.jsonl.new");
    fs::create_dir(&new)?;
    let failed = refused(&actor, Form::new(dinner()?)?).await?;
    assert!(
        matches!(failed, Refused::Journal(JournalError::File { .. })),
        "{failed:?}"
    );
    assert_eq!(place.journal()?, before);

    fs::remove_dir(&new)?;
    tell(&actor, Form::new(dinner()?)?).await?;
    assert_eq!(replay(place.path())?.traces().count(), 6);
    assert_eq!(place.journal()?.lines().count(), 2);
    Ok(app.shutdown_all().await?)
}

#[acton_test]
async fn saved_memory_that_was_damaged_is_not_believed() -> TestResult {
    let place = Place::new(newest(4, 1)?)?;
    let mut app = ActonApp::launch_async().await;
    let actor = place.start(&mut app).await;
    tell(&actor, Form::new(dinner()?)?).await?;
    tell(&actor, booking()?).await?;
    tell(&actor, nothing()).await?;
    app.shutdown_all().await?;
    let journal = place.journal()?;
    assert_eq!(replay(place.path())?.traces().count(), 3);

    let memory = journal.find("\"memory\":\"BwAA").ok_or("no saved memory")?;
    let mut damaged = journal.clone().into_bytes();
    damaged[memory + 40] ^= 1;
    let end = journal.find("],\"memory\"").ok_or("no tickets")?;
    let mut fewer = journal.clone();
    fewer.replace_range(journal.find("{\"ticket\"").ok_or("no tickets")?..end, "");
    let wrong = [
        ("the saved memory is cut off", String::from_utf8(damaged)?),
        ("the tickets aren't those", fewer),
        (
            "the tickets aren't those",
            journal.replace("\"settled\":false", "\"settled\":true"),
        ),
        (
            "isn't the one that the settings are for",
            journal.replacen("\"ease\":0.5", "\"ease\":0.6", 1),
        ),
    ];
    for (expected, wrong) in wrong {
        assert_ne!(wrong, journal, "{expected}");
        fs::write(place.path(), wrong)?;
        match replay(place.path()) {
            Err(JournalError::Unreadable {
                line: 1, detail, ..
            }) if detail.contains(expected) => {}
            other => return Err(format!("{expected}: {other:?}").into()),
        }
    }
    Ok(())
}

/// Otherwise a memory that promised to keep every call could lose some.
#[acton_test]
async fn how_much_history_is_kept_is_a_setting_like_the_others() -> TestResult {
    let mut place = Place::new(settings(4)?)?;
    let mut app = ActonApp::launch_async().await;
    let actor = place.start(&mut app).await;
    tell(&actor, nothing()).await?;
    actor.stop().await?;
    place.settings = newest(4, 1)?;
    let actor = place.start(&mut app).await;
    let other = Refused::Journal(JournalError::OtherSettings { path: place.path() });
    assert_eq!(refused(&actor, nothing()).await?, other);
    Ok(app.shutdown_all().await?)
}
