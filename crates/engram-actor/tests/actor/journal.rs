use std::fs;

use acton_engram::{
    Activity, Credit, MissedChance, Probability, TokenCount, TraceId, TraceNumber, Verdict,
};
use acton_reactive::prelude::*;
use acton_test::prelude::acton_test;
use engram_actor::{
    Advance, Forget, Form, JournalError, MakeRoom, Refused, Settings, Settle, Wake, WeighSituation,
    replay,
};

use crate::common::{
    Failure, Place, START, TestResult, cue, dinner, newest, refused, settings, tell, trace,
};

fn booking() -> Result<Wake, Failure> {
    Ok(Wake {
        cue: cue(1.0, 0.0)?,
        budget: TokenCount::new(100),
    })
}

#[acton_test]
async fn words_of_a_forgotten_engram_leave_the_disk_at_once() -> TestResult {
    let place = Place::new(settings(8)?)?;
    let mut app = ActonApp::launch_async().await;
    let actor = place.start(&mut app).await;
    let first = tell(&actor, Form::new(dinner()?)?).await?.id;
    let kept = tell(&actor, Form::new(dinner()?)?).await?.id;
    assert_eq!(place.journal()?.matches("peanuts").count(), 2);

    tell(&actor, Forget { id: first }).await?;
    assert_eq!(place.journal()?.matches("peanuts").count(), 1);

    // The rewritten journal still leads to the same memory, and grows on.
    let awake = tell(&actor, booking()?).await?;
    let ids: Vec<_> = awake.engrams.iter().map(|engram| &engram.id).collect();
    assert_eq!(ids, [&kept]);
    actor.stop().await?;
    let actor = place.start(&mut app).await;
    assert_eq!(tell(&actor, booking()?).await?.engrams, awake.engrams);
    Ok(app.shutdown_all().await?)
}

#[acton_test]
async fn words_that_faded_leave_the_disk_when_the_journal_is_next_opened() -> TestResult {
    let place = Place::new(settings(8)?)?;
    let mut app = ActonApp::launch_async().await;
    let actor = place.start(&mut app).await;
    tell(&actor, Form::new(dinner()?)?).await?;
    tell(
        &actor,
        Advance {
            by: Activity::new(20.0)?,
        },
    )
    .await?;
    let before = tell(&actor, booking()?).await?;
    assert_eq!(before.engrams[0].silent, 1);
    actor.stop().await?;
    assert!(place.journal()?.contains("it rained"));

    let actor = place.start(&mut app).await;
    let after = tell(&actor, booking()?).await?;
    assert_eq!(after.engrams, before.engrams);
    assert!(!place.journal()?.contains("it rained"));
    assert!(place.journal()?.contains("peanuts"));
    Ok(app.shutdown_all().await?)
}

#[acton_test]
async fn journal_can_only_be_open_once() -> TestResult {
    let place = Place::new(settings(8)?)?;
    let mut app = ActonApp::launch_async().await;
    let first = place.start(&mut app).await;
    let second = place.start(&mut app).await;
    tell(&first, Form::new(dinner()?)?).await?;

    let in_use = Refused::Journal(JournalError::InUse { path: place.path() });
    assert_eq!(refused(&second, booking()?).await?, in_use);
    // Reading alone needs no lock.
    assert_eq!(replay(place.path())?.traces().count(), 3);

    first.stop().await?;
    assert_eq!(tell(&second, booking()?).await?.engrams.len(), 1);
    Ok(app.shutdown_all().await?)
}

#[acton_test]
async fn journal_is_not_opened_with_other_settings() -> TestResult {
    let mut place = Place::new(settings(8)?)?;
    let mut app = ActonApp::launch_async().await;
    let actor = place.start(&mut app).await;
    tell(&actor, Form::new(dinner()?)?).await?;
    actor.stop().await?;

    let made_with = std::mem::replace(&mut place.settings, settings(9)?);
    let other = Refused::Journal(JournalError::OtherSettings { path: place.path() });
    let actor = place.start(&mut app).await;
    assert_eq!(refused(&actor, booking()?).await?, other);
    actor.stop().await?;

    place.settings = made_with;
    let actor = place.start(&mut app).await;
    assert_eq!(tell(&actor, booking()?).await?.engrams.len(), 1);
    Ok(app.shutdown_all().await?)
}

/// Plays every kind of call, with every kind of value in them.
async fn everything(place: &Place) -> TestResult {
    let mut app = ActonApp::launch_async().await;
    let actor = place.start(&mut app).await;
    let first = tell(&actor, Form::new(dinner()?)?).await?.id;
    place.clock.set(START + 1_000);
    tell(
        &actor,
        Advance {
            by: Activity::new(0.1)?,
        },
    )
    .await?;

    let awake = tell(&actor, booking()?).await?;
    let verdicts = awake.traces().map(|trace| trace.id.clone()).zip([
        Verdict::Used(Credit::new(0.3)?),
        Verdict::Unused(MissedChance::new(0.7)?),
        Verdict::Unchecked,
    ]);
    let settle = Settle {
        ticket: awake.ticket.clone(),
        verdicts: verdicts.collect(),
        situation: Some(cue(0.6, -0.3)?),
    };
    tell(&actor, settle).await?;

    let nuts = trace("Ana carries an \"EpiPen\" 💉", cue(0.2, 0.9)?, 3.3)?
        .also_woken_by(cue(-0.4, 1.0e-7)?, Probability::new(0.6)?);
    let until = acton_engram::Time::from_unix_millis(START + 9_000)?;
    let lunch = acton_engram::NewEngram::new(trace("Lunch", cue(0.9, 0.3)?, 2.0)?, nuts)
        .with(trace("the table is booked", cue(0.8, 0.1)?, 1.0)?.until(until))?
        .replacing(first);
    let form = Form::new(lunch)?.alongside(awake.ticket);
    let second = tell(&actor, form).await?.id;
    let weigh = WeighSituation {
        trace: TraceId::new(second.clone(), TraceNumber::new(2)),
        situation: cue(-0.3, 0.5)?,
        weight: Probability::new(0.8)?,
    };
    tell(&actor, weigh).await?;

    place.clock.set(START + 10_000);
    tell(&actor, Advance { by: Activity::NONE }).await?;
    let third = tell(&actor, Form::new(dinner()?)?).await?.id;
    let room = TokenCount::new(24);
    let made = tell(&actor, MakeRoom { room }).await?;
    assert_eq!(made.len(), 1, "one detail goes: {made:?}");
    tell(&actor, Forget { id: second }).await?;
    assert_eq!(tell(&actor, booking()?).await?.engrams[0].id, third);
    Ok(app.shutdown_all().await?)
}

/// The recorded files are in the repository. If this test fails on one kind of
/// machine only, the two would remember different things. If it fails on all of
/// them, journals from before can't be opened any more: raise the format's
/// number, and record again by copying the new files over the old ones.
#[acton_test]
async fn journal_recorded_on_another_machine_is_written_and_read_the_same() -> TestResult {
    let every_call = include_str!("../recorded/every-call.jsonl");
    let newest_calls = include_str!("../recorded/newest-calls.jsonl");
    for (name, settings, recorded) in [
        ("every-call", settings(8)?, every_call),
        ("newest-calls", newest(8, 4)?, newest_calls),
    ] {
        let place = Place::new(settings)?;
        everything(&place).await?;
        let written = format!("{}/{name}.jsonl", env!("CARGO_TARGET_TMPDIR"));
        fs::write(&written, place.journal()?)?;
        assert!(place.journal()? == recorded, "compare it with {written}");
        assert_eq!(replay(&written)?.traces().count(), 2);
    }
    Ok(())
}

#[acton_test]
async fn journal_that_was_changed_by_hand_is_not_believed() -> TestResult {
    let place = Place::new(settings(8)?)?;
    everything(&place).await?;
    let journal = place.journal()?;

    let edited = journal.replace(r#"{"used":0.3}"#, r#"{"used":0.4}"#);
    assert_ne!(edited, journal);
    fs::write(place.path(), &edited)?;
    let settled = journal.lines().position(|line| line.contains("settle"));
    let line = settled.ok_or("nothing was settled")? + 2;
    let path = place.path();
    assert_eq!(
        replay(&path).err(),
        Some(JournalError::Diverged {
            path: path.clone(),
            line
        })
    );

    fs::write(&path, journal.replace("advance", "retreat"))?;
    assert!(matches!(
        replay(&path),
        Err(JournalError::Unreadable { line: 3, .. })
    ));
    Ok(())
}

/// The settings of an older journal may lack some that are needed now. The
/// number still has to be what the error is about.
#[acton_test]
async fn journal_from_an_older_version_is_refused_for_its_number() -> TestResult {
    let place = Place::new(settings(8)?)?;
    everything(&place).await?;
    let journal = place.journal()?;
    let mut older = journal.replacen(r#""format":11"#, r#""format":10"#, 1);
    let start = older.find(r#","rivals":{"#).ok_or("no rivals")?;
    let end = older[start..].find('}').ok_or("no end")? + start + 1;
    older.replace_range(start..end, "");
    fs::write(place.path(), older)?;

    let Err(error) = replay(place.path()) else {
        return Err("an older journal was read".into());
    };
    let error = error.to_string();
    assert!(
        error.contains("it has format 10, and this version reads format 11"),
        "{error}"
    );
    Ok(())
}

/// Returns the fingerprint that begins every line but the first.
fn fingerprint(line: &str) -> Option<&str> {
    line.strip_prefix(r#"{"after":""#)?.get(..16)
}

#[acton_test]
async fn journal_cut_off_at_any_byte_holds_exactly_the_calls_that_were_written() -> TestResult {
    // The second one begins with a saved memory.
    for settings in [settings(8)?, newest(8, 40)?] {
        cut_off_at_any_byte(settings).await?;
    }
    Ok(())
}

async fn cut_off_at_any_byte(settings: Settings) -> TestResult {
    let place = Place::new(settings)?;
    everything(&place).await?;
    let journal = fs::read(place.path())?;
    let text = String::from_utf8(journal.clone())?;
    let settings_end = text.find('\n').ok_or("no settings")? + 1;

    let mut app = ActonApp::launch_async().await;
    for cut in settings_end..journal.len() {
        fs::write(place.path(), &journal[..cut])?;
        let actor = place.start(&mut app).await;
        tell(&actor, Advance { by: Activity::NONE }).await?;
        actor.stop().await?;

        // The new call follows the same results as the call that was cut off.
        let whole = String::from_utf8_lossy(&journal[..cut])
            .matches('\n')
            .count();
        let again = place.journal()?;
        assert_eq!(again.lines().count(), whole + 1, "cut at byte {cut}");
        assert_eq!(
            again.lines().last().and_then(fingerprint),
            text.lines().nth(whole).and_then(fingerprint),
            "cut at byte {cut}"
        );
    }

    // Without its settings a journal can't be used, and isn't written over.
    for cut in [0, 1, settings_end - 1] {
        fs::write(place.path(), &journal[..cut])?;
        let actor = place.start(&mut app).await;
        assert!(matches!(
            refused(&actor, booking()?).await?,
            Refused::Journal(JournalError::Unreadable { line: 1, .. })
        ));
        assert_eq!(fs::read(place.path())?, &journal[..cut]);
        actor.stop().await?;
    }
    Ok(app.shutdown_all().await?)
}

#[cfg(unix)]
#[acton_test]
async fn only_the_owner_can_read_the_journal() -> TestResult {
    use std::os::unix::fs::PermissionsExt;

    let place = Place::new(settings(8)?)?;
    everything(&place).await?;
    let mode = fs::metadata(place.path())?.permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    Ok(())
}
