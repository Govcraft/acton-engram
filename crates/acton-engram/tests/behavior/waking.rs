use acton_engram::{
    Activity, Embedding, MemoryError, MemoryText, NewTrace, Now, Probability, Rules, TokenCount,
    Viscosity, WakeSettings, Woken,
};

use crate::common::{
    ALONG, PLENTY, TestResult, date, day, dinner, embedding, empty, engram, engram_about,
    fixed_associations, form, matching, memory_of, memory_with, rules, trace, trace_towards,
    traces,
};

fn texts(woken: &Woken) -> Vec<&str> {
    woken
        .engrams()
        .iter()
        .flat_map(|engram| &engram.details)
        .map(|trace| trace.text().as_str())
        .collect()
}

#[test]
fn old_engram_costs_fewer_tokens_and_says_how_much_is_silent() -> TestResult {
    let (memory, _) = memory_of(dinner()?)?;
    let mut seen = Vec::new();
    for days in [0, 20, 45, 100] {
        let woken = memory.wake(day(days)?, &embedding(ALONG)?, PLENTY)?;
        let [dinner] = woken.engrams() else {
            return Err(format!("expected one engram on day {days}").into());
        };
        let gist = dinner.gist.as_ref().map(|gist| gist.text().as_str());
        assert_eq!(gist, Some("Dinner with Ana"));
        assert_eq!(dinner.formed_at, date(0)?);
        assert_eq!(dinner.tokens, woken.tokens());
        seen.push((dinner.tokens.as_u32(), dinner.silent));
    }
    // The gist costs 4 tokens and each detail costs 10.
    assert_eq!(seen, vec![(44, 0), (34, 1), (24, 2), (14, 3)]);
    let gone = memory.wake(day(240)?, &embedding(ALONG)?, PLENTY)?;
    assert_eq!(gone.engrams(), []);
    Ok(())
}

#[test]
fn a_free_gist_comes_with_every_detail() -> TestResult {
    // The gist points away from the cue, so it never wakes for its own sake.
    let gist = |tokens| {
        Ok::<_, Box<dyn std::error::Error>>(NewTrace::new(
            MemoryText::new("Ana")?,
            embedding([0.0, 1.0])?,
            TokenCount::new(tokens),
            Viscosity::NORMAL,
        ))
    };
    for (tokens, comes) in [(0, true), (1, false)] {
        let new = engram_about(gist(tokens)?, vec![trace("a hat", 1.0)?])?;
        let (memory, _) = memory_of(new)?;
        let woken = memory.wake(day(0)?, &embedding(ALONG)?, PLENTY)?;
        assert_eq!(texts(&woken), ["a hat"]);
        assert_eq!(woken.engrams()[0].gist.is_some(), comes, "{tokens} tokens");
    }
    Ok(())
}

#[test]
fn waking_stays_within_budget_and_says_what_it_left_out() -> TestResult {
    let (memory, _) = memory_of(dinner()?)?;
    // How many details woke, and whether the gist did. It gets what they leave.
    let counts = [
        (3, None),
        (4, Some((0, true))),
        (9, Some((0, true))),
        (10, Some((1, false))),
        (14, Some((1, true))),
        (20, Some((2, false))),
        (40, Some((4, false))),
        (44, Some((4, true))),
    ];
    for (budget, expected) in counts {
        let budget = TokenCount::new(budget);
        let woken = memory.wake(day(0)?, &embedding(ALONG)?, budget)?;
        let engram = woken.engrams().first();
        let seen = engram.map(|engram| (engram.details.len(), engram.gist.is_some()));
        assert_eq!(seen, expected, "with {budget}");
        if let Some(engram) = engram {
            assert_eq!(engram.details.len() + usize::from(engram.left_out), 4);
        }
        assert!(woken.tokens() <= budget);
    }
    Ok(())
}

/// Nothing else is left of the old engram, so its gist is worth as much as a
/// detail that matches less.
#[test]
fn gist_with_only_silent_details_does_not_wait() -> TestResult {
    let mut memory = empty(rules()?)?;
    let old = engram_about(trace("old", 16.0)?, [trace("soon silent", 1.0)?])?;
    form(&mut memory, day(0)?, 1, old)?;
    let further = trace_towards("further", 1.0, [1.0, 0.5])?;
    let gist = trace_towards("new", 1.0, [1.0, 0.5])?;
    form(&mut memory, day(20)?, 2, engram_about(gist, [further])?)?;

    let woken = memory.wake(day(20)?, &embedding(ALONG)?, TokenCount::new(10))?;

    let texts: Vec<_> = woken.traces().map(|trace| trace.text().as_str()).collect();
    assert_eq!(texts, vec!["old"]);
    Ok(())
}

#[test]
fn only_traces_likely_to_be_needed_wake() -> TestResult {
    let details = [
        trace_towards("opposite", 1.0, [-1.0, 0.0])?,
        trace_towards("close", 1.0, [1.0, 0.5])?,
        trace_towards("unrelated", 1.0, [0.0, 1.0])?,
        trace_towards("same", 1.0, [1.0, 0.0])?,
    ];
    let (memory, _) = memory_of(engram("Mixed", details)?)?;

    let woken = memory.wake(day(0)?, &embedding(ALONG)?, PLENTY)?;

    assert_eq!(texts(&woken), vec!["close", "same"]);
    let [mixed] = woken.engrams() else {
        return Err("expected one engram".into());
    };
    assert!(
        mixed
            .details
            .is_sorted_by_key(acton_engram::WokenTrace::probability)
    );
    assert_eq!((mixed.silent, mixed.left_out), (0, 2));
    Ok(())
}

#[test]
fn detail_wakes_without_a_gist_that_the_cue_does_not_match() -> TestResult {
    let gist = trace_towards("Dinner with Ana", 1.0, [0.0, 1.0])?;
    let (memory, _) = memory_of(engram_about(gist, [trace("peanuts", 1.0)?])?)?;

    for budget in [PLENTY, TokenCount::new(10)] {
        let woken = memory.wake(day(0)?, &embedding(ALONG)?, budget)?;
        assert_eq!(texts(&woken), vec!["peanuts"]);
        assert_eq!(
            woken.tokens(),
            TokenCount::new(10),
            "nobody pays for the gist"
        );
        assert!(woken.engrams().iter().all(|engram| engram.gist.is_none()));
    }
    let too_small = memory.wake(day(0)?, &embedding(ALONG)?, TokenCount::new(9))?;
    assert_eq!(too_small.engrams(), []);
    Ok(())
}

#[test]
fn gist_wakes_without_details_that_the_cue_does_not_match() -> TestResult {
    let detail = trace_towards("peanuts", 1.0, [0.0, 1.0])?;
    let (memory, _) = memory_of(engram_about(trace("Dinner with Ana", 1.0)?, [detail])?)?;
    let woken = memory.wake(day(0)?, &embedding(ALONG)?, PLENTY)?;
    let [dinner] = woken.engrams() else {
        return Err("expected one engram".into());
    };
    assert!(dinner.gist.is_some());
    assert_eq!((dinner.details.len(), dinner.left_out), (0, 1));
    Ok(())
}

#[test]
fn any_of_its_cues_can_wake_a_trace() -> TestResult {
    let peanuts = trace_towards("Ana is allergic to peanuts", 1.0, [0.0, 1.0])?;
    let restaurant = embedding(ALONG)?;
    for (detail, expected) in [
        (peanuts.clone(), 0),
        (
            peanuts.also_woken_by(restaurant.clone(), Probability::new(1.0)?),
            1,
        ),
    ] {
        let gist = trace_towards("About Ana", 1.0, [0.0, 1.0])?;
        let (memory, _) = memory_of(engram_about(gist, [detail])?)?;
        let woken = memory.wake(day(0)?, &restaurant, PLENTY)?;
        assert_eq!(texts(&woken).len(), expected);
    }
    Ok(())
}

#[test]
fn tight_budget_goes_to_the_better_match() -> TestResult {
    let mut memory = empty(rules()?)?;
    for (days, text, direction) in [(0, "further", [1.0, 0.5]), (1, "closer", ALONG)] {
        let detail = trace_towards(text, 1.0, direction)?;
        let gist = trace_towards(text, 1.0, direction)?;
        form(&mut memory, day(days)?, 1, engram_about(gist, [detail])?)?;
    }
    let woken = memory.wake(day(1)?, &embedding(ALONG)?, TokenCount::new(10))?;
    assert_eq!(texts(&woken), vec!["closer"]);
    Ok(())
}

/// The likelier detail costs 20 tokens and the other 10, so which is worth more
/// depends on whether tokens count.
#[test]
fn thrift_decides_how_much_tokens_count() -> TestResult {
    let close = trace_towards("close and long", 1.0, ALONG)?;
    let close = NewTrace::new(
        close.text().clone(),
        embedding(ALONG)?,
        TokenCount::new(20),
        close.viscosity(),
    );
    let near = trace_towards("near and short", 1.0, [1.0, 0.7])?;
    let new = engram("Two", [close, near])?;
    let chosen = |thrift| -> Result<_, Box<dyn core::error::Error>> {
        let waking = WakeSettings {
            thrift,
            ..matching()?
        };
        let rules = Rules::new(traces()?, fixed_associations()?, waking)?;
        let (memory, _) = memory_with(rules, new.clone())?;
        let woken = memory.wake(day(0)?, &embedding(ALONG)?, TokenCount::new(24))?;
        Ok(texts(&woken).join(", "))
    };
    assert_eq!(chosen(0.0)?, "close and long");
    assert_eq!(chosen(1.0)?, "near and short");
    Ok(())
}

#[test]
fn equal_matches_go_to_the_oldest_engram() -> TestResult {
    let mut memory = empty(rules()?)?;
    for (days, text) in [(0, "first"), (1, "second"), (2, "third")] {
        let new = engram_about(trace(text, 1.0)?, [trace(text, 1.0)?])?;
        form(&mut memory, day(days)?, 9, new)?;
    }
    let woken = memory.wake(day(2)?, &embedding(ALONG)?, TokenCount::new(20))?;
    assert_eq!(texts(&woken), vec!["first", "second"]);
    Ok(())
}

#[test]
fn strength_matters_to_waking_as_much_as_the_rules_say() -> TestResult {
    let probabilities = |ease: f64| -> Result<_, Box<dyn core::error::Error>> {
        let waking = acton_engram::WakeSettings {
            ease,
            ..matching()?
        };
        let associations = crate::common::fixed_associations()?;
        let rules = acton_engram::Rules::new(traces()?, associations, waking)?;
        let (memory, _) = memory_with(rules, engram("One", [trace("detail", 1.0)?])?)?;
        let mut seen = Vec::new();
        for days in [0, 5] {
            let woken = memory.wake(day(days)?, &embedding(ALONG)?, PLENTY)?;
            let detail = woken.traces().last().ok_or("nothing woke")?;
            seen.push((detail.probability().as_f64(), detail.strength().as_f64()));
        }
        let [(fresh, _), (faint, strength)] = seen[..] else {
            return Err("expected two looks".into());
        };
        Ok((fresh, faint, strength))
    };
    let (fresh, faint, strength) = probabilities(0.0)?;
    assert!((fresh - faint).abs() < 1e-12);
    assert!(strength < 0.4);

    let (fresh, faint, strength) = probabilities(1.0)?;
    let odds = |probability: f64| probability / (1.0 - probability);
    assert!((odds(faint) / odds(fresh) - strength).abs() < 1e-9);
    Ok(())
}

#[test]
fn detail_wakes_until_the_moment_it_fades() -> TestResult {
    let (memory, _) = memory_of(dinner()?)?;
    let at = memory.next_faint().ok_or("nothing is due to fade")?;
    let just_before = Activity::new(at.as_f64().next_down())?;
    for (activity, details) in [(just_before, 4), (at, 3)] {
        let now = Now::new(date(0)?, activity);
        let woken = memory.wake(now, &embedding(ALONG)?, PLENTY)?;
        assert_eq!(texts(&woken).len(), details, "at activity {activity}");
    }
    Ok(())
}

#[test]
fn waking_can_look_ahead_but_not_back() -> TestResult {
    let (mut memory, _) = memory_of(dinner()?)?;
    let cue = embedding(ALONG)?;
    let _ = memory.wake(day(100)?, &cue, PLENTY)?;
    assert_eq!(memory.fade(day(1)?), Ok(vec![]), "waking moved time on");
    assert_eq!(
        memory.wake(day(0)?, &cue, PLENTY),
        Err(MemoryError::TimeWentBack {
            latest: date(1)?,
            given: date(0)?,
        })
    );
    Ok(())
}

#[test]
fn cue_from_another_embedding_model_is_refused() -> TestResult {
    let (memory, _) = memory_of(dinner()?)?;
    let cue = Embedding::new(vec![1.0; 3])?;
    assert!(matches!(
        memory.wake(day(0)?, &cue, PLENTY),
        Err(MemoryError::WrongEmbeddingLength { .. })
    ));
    Ok(())
}

/// What is dormant can't be read, not even by printing the memory.
#[test]
fn printing_a_memory_shows_none_of_its_text() -> TestResult {
    let (memory, id) = memory_of(dinner()?)?;
    let printed = format!("{memory:?}");
    assert!(printed.contains(memory.id().as_str()), "{printed}");
    assert!(!printed.contains("Ana"), "{printed}");
    assert!(!printed.contains(id.as_str()), "{printed}");
    Ok(())
}
