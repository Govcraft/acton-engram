use acton_engram::{
    Activity, Change, Credit, Probability, TokenCount, TraceId, TraceNumber, Verdict,
};
use acton_reactive::prelude::*;
use acton_test::prelude::acton_test;
use engram_actor::{Advance, Awake, Form, Refused, Settle, Wake, WeighSituation};

use crate::common::{Failure, Place, TestResult, cue, dinner, refused, settings, tell};

fn booking() -> Result<Wake, Failure> {
    Ok(Wake {
        cue: cue(1.0, 0.0)?,
        budget: TokenCount::new(100),
    })
}

/// Returns what a waking says, without its ticket.
fn strengths(awake: &Awake) -> Vec<(TraceId, f64)> {
    awake
        .traces()
        .map(|trace| (trace.id.clone(), trace.strength.as_f64()))
        .collect()
}

#[acton_test]
async fn cue_brings_back_what_does_not_sound_like_it() -> TestResult {
    let place = Place::new(settings(8)?)?;
    let mut app = ActonApp::launch_async().await;
    let actor = place.start(&mut app).await;

    let formed = tell(&actor, Form::new(dinner()?)?).await?;
    let awake = tell(&actor, booking()?).await?;

    let texts: Vec<_> = awake.traces().map(|trace| trace.text.as_str()).collect();
    assert_eq!(
        texts,
        [
            "Dinner at the Thai place on 5th",
            "Ana is allergic to peanuts",
            "it rained all evening"
        ]
    );
    assert_eq!(awake.engrams[0].id, formed.id);
    assert_eq!(awake.tokens, TokenCount::new(18));
    Ok(app.shutdown_all().await?)
}

#[acton_test]
async fn ticket_counts_once_however_many_copies_there_are() -> TestResult {
    let place = Place::new(settings(8)?)?;
    let mut app = ActonApp::launch_async().await;
    let actor = place.start(&mut app).await;
    tell(&actor, Form::new(dinner()?)?).await?;
    tell(
        &actor,
        Advance {
            by: Activity::new(5.0)?,
        },
    )
    .await?;

    let awake = tell(&actor, booking()?).await?;
    let ticket = awake.ticket.clone();
    let settlement = tell(&actor, Settle::unchecked(ticket.clone())).await?;
    assert_eq!(settlement.used.len(), awake.traces().count());
    let once = strengths(&tell(&actor, booking()?).await?);
    assert!(once[0].1 > strengths(&awake)[0].1, "settling did nothing");

    assert_eq!(
        refused(&actor, Settle::unchecked(ticket.clone())).await?,
        Refused::AlreadySettled { ticket }
    );
    assert_eq!(strengths(&tell(&actor, booking()?).await?), once);
    Ok(app.shutdown_all().await?)
}

#[acton_test]
async fn waking_that_is_never_settled_changes_nothing() -> TestResult {
    let place = Place::new(settings(8)?)?;
    let mut app = ActonApp::launch_async().await;
    let actor = place.start(&mut app).await;
    tell(&actor, Form::new(dinner()?)?).await?;

    let first = strengths(&tell(&actor, booking()?).await?);
    for _ in 0..20 {
        tell(&actor, booking()?).await?;
    }
    assert_eq!(strengths(&tell(&actor, booking()?).await?), first);
    Ok(app.shutdown_all().await?)
}

#[acton_test]
async fn oldest_ticket_is_dropped_when_there_are_too_many() -> TestResult {
    let place = Place::new(settings(2)?)?;
    let mut app = ActonApp::launch_async().await;
    let actor = place.start(&mut app).await;
    tell(&actor, Form::new(dinner()?)?).await?;

    let oldest = tell(&actor, booking()?).await?.ticket;
    let second = tell(&actor, booking()?).await?.ticket;
    tell(&actor, booking()?).await?;

    assert_eq!(
        refused(&actor, Settle::unchecked(oldest.clone())).await?,
        Refused::NoSuchTicket { ticket: oldest }
    );
    // Settling a ticket doesn't change its age.
    tell(&actor, Settle::unchecked(second.clone())).await?;
    let third = tell(&actor, booking()?).await?.ticket;
    let form = Form::new(dinner()?)?;
    assert_eq!(
        refused(&actor, form.clone().alongside(second.clone())).await?,
        Refused::NoSuchTicket { ticket: second }
    );
    tell(&actor, Settle::unchecked(third.clone())).await?;
    tell(&actor, booking()?).await?;
    tell(&actor, form.alongside(third)).await?;
    Ok(app.shutdown_all().await?)
}

#[acton_test]
async fn verdict_on_a_trace_that_did_not_wake_leaves_the_ticket_open() -> TestResult {
    let place = Place::new(settings(8)?)?;
    let mut app = ActonApp::launch_async().await;
    let actor = place.start(&mut app).await;
    let id = tell(&actor, Form::new(dinner()?)?).await?.id;
    let ticket = tell(&actor, booking()?).await?.ticket;

    let nothing = TraceId::new(id.clone(), TraceNumber::new(9));
    let gist = TraceId::new(id, TraceNumber::GIST);
    let full = Verdict::Used(Credit::FULL);
    let wrong = Settle {
        ticket: ticket.clone(),
        verdicts: vec![(gist.clone(), full), (nothing.clone(), full)],
        situation: None,
    };
    assert_eq!(
        refused(&actor, wrong).await?,
        Refused::DidNotWake { trace: nothing }
    );

    // The refused verdict on the gist doesn't count either.
    let right = Settle {
        ticket,
        verdicts: vec![(gist.clone(), Verdict::Used(Credit::NONE))],
        situation: None,
    };
    let settlement = tell(&actor, right).await?;
    assert_eq!(settlement.used.len(), 2);
    assert!(settlement.used.iter().all(|(trace, _)| *trace != gist));
    Ok(app.shutdown_all().await?)
}

#[acton_test]
async fn engram_can_only_form_alongside_what_was_settled() -> TestResult {
    let place = Place::new(settings(8)?)?;
    let mut app = ActonApp::launch_async().await;
    let actor = place.start(&mut app).await;
    tell(&actor, Form::new(dinner()?)?).await?;
    let ticket = tell(&actor, booking()?).await?.ticket;

    let form = Form::new(dinner()?)?.alongside(ticket.clone());
    assert_eq!(
        refused(&actor, form.clone()).await?,
        Refused::NotSettled {
            ticket: ticket.clone()
        }
    );
    let used = tell(&actor, Settle::unchecked(ticket)).await?.used.len();
    let formed = tell(&actor, form).await?;
    // The new gist is associated with each trace that helped.
    assert_eq!(formed.changes.len(), 1 + used);
    Ok(app.shutdown_all().await?)
}

/// Looking back over a memory happens in the background, between waking and
/// settling as well as at any other time.
#[acton_test]
async fn situation_found_while_a_ticket_is_open_survives_a_restart() -> TestResult {
    let place = Place::new(settings(8)?)?;
    let mut app = ActonApp::launch_async().await;
    let actor = place.start(&mut app).await;
    let id = tell(&actor, Form::new(dinner()?)?).await?.id;
    let elsewhere = Wake {
        cue: cue(-1.0, 0.0)?,
        budget: TokenCount::new(100),
    };
    let ticket = tell(&actor, booking()?).await?.ticket;
    assert_eq!(tell(&actor, elsewhere.clone()).await?.engrams, []);

    let peanuts = TraceId::new(id, TraceNumber::new(1));
    let weigh = WeighSituation {
        trace: peanuts.clone(),
        situation: elsewhere.cue.clone(),
        weight: Probability::new(0.9)?,
    };
    let changes = tell(&actor, weigh.clone()).await?;
    assert!(
        matches!(changes.as_slice(), [Change::SituationWeighed { trace, .. }] if *trace == peanuts),
        "{changes:?}"
    );
    actor.stop().await?;

    let actor = place.start(&mut app).await;
    assert_eq!(tell(&actor, weigh).await?, []);
    let used = tell(&actor, Settle::unchecked(ticket)).await?.used;
    assert!(used.iter().any(|(trace, _)| *trace == peanuts));
    let awake = tell(&actor, elsewhere).await?;
    assert!(awake.traces().any(|trace| trace.id == peanuts));
    Ok(app.shutdown_all().await?)
}
