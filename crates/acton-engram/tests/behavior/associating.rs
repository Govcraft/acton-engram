use core::error::Error;

use acton_engram::{
    Activity, Change, Credit, Curve, EngramId, FadeSettings, Hops, Memory, NewEngram, Now,
    Probability, Rules, Strength, TokenCount, TraceId, Verdict, WakeSettings, Woken,
};

use crate::common::{
    PLENTY, TestResult, date, day, details, embedding, empty, engram_about, fixed_associations,
    form, matching, memory_with, random, trace_id, trace_towards, traces,
};

const FULL: Verdict = Verdict::Used(Credit::FULL);

/// Directions that don't match each other at all.
const PEOPLE: [f32; 2] = [0.0, 1.0];
const PLACES: [f32; 2] = [1.0, 0.0];

/// Rules under which waking spreads, and use makes associations that last about
/// 12 units.
fn associative(hops: u8) -> Result<Rules, Box<dyn Error>> {
    let associations = FadeSettings {
        fade_activity: Activity::new(5.0)?,
        curve: Curve::EXPONENTIAL,
        formed: Strength::new(0.5)?,
        boost: Strength::new(0.5)?,
        ceiling: Strength::ONE,
        ..traces()?
    };
    let waking = WakeSettings {
        hops: Hops::new(hops)?,
        passed_on: Probability::new(1.0)?,
        ..matching()?
    };
    Ok(Rules::new(traces()?, associations, waking)?)
}

fn about(
    text: &str,
    detail: &str,
    direction: [f32; 2],
    viscosity: f64,
) -> Result<NewEngram, Box<dyn Error>> {
    engram_about(
        trace_towards(text, viscosity, direction)?,
        [trace_towards(detail, viscosity, direction)?],
    )
}

fn wake(memory: &Memory, now: Now, direction: [f32; 2]) -> Result<Woken, Box<dyn Error>> {
    Ok(memory.wake(now, &embedding(direction)?, PLENTY)?)
}

fn ids(woken: &Woken) -> Vec<EngramId> {
    woken
        .engrams()
        .iter()
        .map(|engram| engram.id.clone())
        .collect()
}

/// Wakes one trace from each engram, and settles them as used together.
fn use_together(memory: &mut Memory, now: Now, traces: &[TraceId]) -> TestResult {
    // The cue lies between the two directions, so it matches both a little.
    let mut woken = wake(memory, now, [1.0, 1.0])?;
    for trace in woken.traces_mut() {
        let used = traces.contains(trace.id());
        trace.judge(if used {
            FULL
        } else {
            Verdict::Used(Credit::NONE)
        });
    }
    memory.settle(now, woken)?;
    Ok(())
}

/// The case that similarity alone can't solve: nothing about booking a table
/// sounds like an allergy.
#[test]
fn restaurant_brings_the_allergy_back_through_the_dinner() -> TestResult {
    let dinner = || {
        engram_about(
            trace_towards("Dinner at the Thai place on 5th", 16.0, PLACES)?,
            [trace_towards("Ana is allergic to peanuts", 16.0, PEOPLE)?],
        )
    };
    let booking = |hops| -> Result<_, Box<dyn Error>> {
        let (memory, _) = memory_with(associative(hops)?, dinner()?)?;
        let woken = wake(&memory, day(1)?, PLACES)?;
        Ok(woken
            .traces()
            .any(|trace| trace.text().as_str().contains("peanuts")))
    };
    assert!(!booking(0)?, "the cue matched the allergy by itself");
    assert!(booking(1)?);
    Ok(())
}

#[test]
fn association_passes_on_waking_in_proportion_to_its_strength() -> TestResult {
    let new = engram_about(
        trace_towards("place", 1.0, PLACES)?,
        [trace_towards("person", 1.0, PEOPLE)?],
    )?;
    let (memory, _) = memory_with(associative(1)?, new)?;
    // What each trace would do alone, at a similarity of 1 and of 0.
    let rules = matching()?.traces;
    let alone = |similarity: f64| 1.0 / (1.0 + (-rules.slope * (similarity - rules.middle)).exp());
    // Everything here fades to e^-1 of its strength in 5 units.
    for (days, strength) in [(0, 0.5), (5, 0.5 * (-1.0_f64).exp())] {
        let woken = wake(&memory, day(days)?, PLACES)?;
        let probabilities: Vec<_> = woken
            .traces()
            .map(|trace| trace.probability().as_f64())
            .collect();
        let [gist, detail] = probabilities[..] else {
            return Err(format!("expected both traces on day {days}").into());
        };
        // Each is a reason for the other, besides its own match.
        let both = |own: f64, other: f64| (own - 1.0).mul_add((-other).mul_add(strength, 1.0), 1.0);
        let (near, far) = (alone(1.0), alone(0.0));
        assert!((gist - both(near, far)).abs() < 1e-9, "on day {days}");
        assert!((detail - both(far, near)).abs() < 1e-9, "on day {days}");
    }
    Ok(())
}

#[test]
fn use_together_associates_engrams_that_do_not_sound_alike() -> TestResult {
    let mut memory = empty(associative(1)?)?;
    let person = form(
        &mut memory,
        day(0)?,
        1,
        about("Ana", "peanuts", PEOPLE, 16.0)?,
    )?;
    let place = form(&mut memory, day(0)?, 2, about("5th", "Thai", PLACES, 16.0)?)?;
    assert_eq!(ids(&wake(&memory, day(0)?, PLACES)?), vec![place.clone()]);

    use_together(
        &mut memory,
        day(0)?,
        &[trace_id(person.clone(), 1), trace_id(place.clone(), 1)],
    )?;

    assert_eq!(ids(&wake(&memory, day(0)?, PLACES)?), vec![person, place]);
    Ok(())
}

#[test]
fn associations_form_strengthen_and_fade_by_name() -> TestResult {
    let mut memory = empty(associative(1)?)?;
    let person = form(
        &mut memory,
        day(0)?,
        1,
        about("Ana", "peanuts", PEOPLE, 1.0)?,
    )?;
    let place = form(&mut memory, day(0)?, 2, about("5th", "Thai", PLACES, 1.0)?)?;
    let between = (trace_id(person, 1), trace_id(place, 1));

    let mut seen = Vec::new();
    for _ in 0..2 {
        let mut woken = wake(&memory, day(0)?, [1.0, 1.0])?;
        for trace in woken.traces_mut() {
            let detail = trace.id().number().as_u16() == 1;
            trace.judge(if detail {
                FULL
            } else {
                Verdict::Used(Credit::NONE)
            });
        }
        let settled = memory.settle(day(0)?, woken)?;
        seen.extend(settled.changes().last().cloned());
    }

    let [
        Change::Associated {
            between: first,
            strength,
            ..
        },
        Change::Reassociated {
            between: second,
            before,
            after,
            faint_at,
        },
    ] = seen.as_slice()
    else {
        return Err(format!("unexpected changes {seen:?}").into());
    };
    assert_eq!((first, second), (&between, &between));
    assert!((strength.as_f64() - 0.5).abs() < 1e-12, "the whole boost");
    assert_eq!(strength, before);
    // Half the boost, because it is halfway to its ceiling, and a sixth less
    // because of the credit it has just had.
    let expected = 0.5_f64.mul_add(0.5 / 1.2, 0.5);
    assert!((after.as_f64() - expected).abs() < 1e-12, "{after:?}");
    let gone = memory.fade(Now::new(date(0)?, *faint_at))?;
    let at = *faint_at;
    assert!(gone.contains(&Change::Dissociated { between, at }));
    Ok(())
}

/// The way to a trace isn't lost before the trace is.
#[test]
fn association_lasts_as_long_as_its_thicker_end_deserves() -> TestResult {
    let ends = |thin: f64, thick: f64| -> Result<_, Box<dyn Error>> {
        let new = engram_about(
            trace_towards("gist", thin, PLACES)?,
            [trace_towards("detail", thick, PEOPLE)?],
        )?;
        let (mut memory, _) = memory_with(associative(1)?, new)?;
        memory
            .fade(day(5_000)?)?
            .into_iter()
            .find_map(|change| match change {
                Change::Dissociated { at, .. } => Some(at.as_f64()),
                _ => None,
            })
            .ok_or_else(|| "nothing was dissociated".into())
    };
    let thin = ends(1.0, 1.0)?;
    let thick = ends(1.0, 4.0)?;
    assert!((thick / thin - 4.0).abs() < 1e-9, "{thick} and {thin}");
    Ok(())
}

#[test]
fn credit_too_small_to_last_associates_nothing() -> TestResult {
    let mut memory = empty(associative(1)?)?;
    form(
        &mut memory,
        day(0)?,
        1,
        about("Ana", "peanuts", PEOPLE, 1.0)?,
    )?;
    form(&mut memory, day(0)?, 2, about("5th", "Thai", PLACES, 1.0)?)?;
    let mut woken = wake(&memory, day(0)?, [1.0, 1.0])?;
    for trace in woken.traces_mut() {
        // Joint credit of 0.09, so the association would start at 0.045.
        trace.judge(Verdict::Used(Credit::new(0.3)?));
    }
    let settled = memory.settle(day(0)?, woken)?;
    assert_eq!(settled.used().count(), 4);
    assert!(
        !settled
            .changes()
            .iter()
            .any(|change| matches!(change, Change::Associated { .. }))
    );
    Ok(())
}

/// A detail that has lost its words can still be recognized, and what it was
/// part of comes back.
#[test]
fn silent_detail_still_wakes_the_rest_of_its_engram() -> TestResult {
    let rules = Rules::new(
        traces()?,
        fixed_associations()?,
        WakeSettings {
            hops: Hops::new(1)?,
            ..matching()?
        },
    )?;
    let new = engram_about(
        trace_towards("Dinner with Ana", 16.0, PEOPLE)?,
        [trace_towards("it was the Thai place on 5th", 1.0, PLACES)?],
    )?;
    let (mut memory, id) = memory_with(rules, new)?;
    memory.fade(day(20)?)?;
    assert_eq!(details(&memory), Vec::<u16>::new());

    let woken = wake(&memory, day(20)?, PLACES)?;

    let [dinner] = woken.engrams() else {
        return Err("expected the dinner to wake".into());
    };
    assert_eq!((&dinner.id, dinner.silent), (&id, 1));
    assert_eq!(dinner.details, []);
    let gist = dinner.gist.as_ref().map(|gist| gist.text().as_str());
    assert_eq!(gist, Some("Dinner with Ana"));
    Ok(())
}

#[test]
fn waking_crosses_as_many_associations_as_the_rules_allow() -> TestResult {
    let reached = |hops| -> Result<_, Box<dyn Error>> {
        let mut memory = empty(associative(hops)?)?;
        let person = form(
            &mut memory,
            day(0)?,
            1,
            about("Ana", "peanuts", PEOPLE, 16.0)?,
        )?;
        let place = form(&mut memory, day(0)?, 2, about("5th", "Thai", PLACES, 16.0)?)?;
        // Only the details become associated, so Ana's gist is one step further.
        use_together(
            &mut memory,
            day(0)?,
            &[trace_id(person.clone(), 1), trace_id(place, 1)],
        )?;
        let woken = wake(&memory, day(0)?, PLACES)?;
        let person = woken.engrams().iter().find(|engram| engram.id == person);
        Ok(person.map(|engram| (engram.gist.is_some(), engram.details.len())))
    };
    assert_eq!(reached(0)?, None);
    assert_eq!(reached(1)?, Some((false, 1)), "one hop reaches the detail");
    assert_eq!(reached(2)?, Some((true, 1)), "two hops reach her gist too");
    Ok(())
}

#[test]
fn new_engram_is_associated_with_what_was_just_used() -> TestResult {
    let mut memory = empty(associative(1)?)?;
    let person = form(
        &mut memory,
        day(0)?,
        1,
        about("Ana", "peanuts", PEOPLE, 16.0)?,
    )?;
    let mut woken = wake(&memory, day(1)?, PEOPLE)?;
    for trace in woken.traces_mut() {
        trace.judge(FULL);
    }
    let settled = memory.settle(day(1)?, woken)?;

    let new = about("5th", "Thai", PLACES, 16.0)?.alongside(&settled);
    let changes = memory.form(day(1)?, random(2), new)?;

    let associated = changes
        .iter()
        .filter(|change| matches!(change, Change::Associated { .. }))
        .count();
    assert_eq!(associated, 2, "Ana's gist and her detail");
    assert!(ids(&wake(&memory, day(1)?, PLACES)?).contains(&person));
    Ok(())
}

#[test]
fn replaced_or_forgotten_engram_takes_its_associations_with_it() -> TestResult {
    let mut memory = empty(associative(1)?)?;
    let person = form(
        &mut memory,
        day(0)?,
        1,
        about("Ana", "peanuts", PEOPLE, 16.0)?,
    )?;
    let settled = {
        let woken = wake(&memory, day(1)?, PEOPLE)?;
        memory.settle(day(1)?, woken)?
    };
    let new = about("5th", "Thai", PLACES, 16.0)?
        .alongside(&settled)
        .replacing(person);
    let changes = memory.form(day(1)?, random(2), new)?;
    assert!(
        matches!(
            changes.as_slice(),
            [Change::Formed { .. }, Change::Superseded { .. }]
        ),
        "{changes:?}"
    );

    let third = form(
        &mut memory,
        day(1)?,
        3,
        about("Ana", "sesame", PEOPLE, 16.0)?,
    )?;
    let place = ids(&wake(&memory, day(1)?, PLACES)?);
    let [place] = place.as_slice() else {
        return Err("expected one place".into());
    };
    use_together(
        &mut memory,
        day(1)?,
        &[trace_id(third.clone(), 1), trace_id(place.clone(), 1)],
    )?;
    memory.forget(day(1)?, &third)?;
    let faded = memory.fade(day(5_000)?)?;
    assert_eq!(
        faded
            .iter()
            .filter(|change| mentions(change, &third))
            .count(),
        0
    );
    Ok(())
}

fn mentions(change: &Change, id: &EngramId) -> bool {
    match change {
        Change::Dissociated { between, .. } => between.0.engram() == id || between.1.engram() == id,
        _ => false,
    }
}

/// Associations only add routes, so they can't hide what matches by itself, but
/// what they bring in competes for the same tokens.
#[test]
fn associated_trace_competes_for_tokens_with_the_better_matches() -> TestResult {
    let new = engram_about(
        trace_towards("5th", 1.0, PLACES)?,
        [
            trace_towards("peanuts", 1.0, PEOPLE)?,
            trace_towards("Thai", 1.0, PLACES)?,
        ],
    )?;
    let (memory, _) = memory_with(associative(1)?, new)?;
    let woken = memory.wake(day(0)?, &embedding(PLACES)?, TokenCount::new(10))?;
    let texts: Vec<_> = woken.traces().map(|trace| trace.text().as_str()).collect();
    assert_eq!(texts, vec!["Thai"]);
    Ok(())
}
