//! Each kind of memory, on conversations small enough to work out by hand.

use std::collections::BTreeSet;
use std::error::Error;

use engram_replay::{Recording, Reply, Waking, converse, play};

type TestResult = Result<(), Box<dyn Error>>;

/// Texts 0 and 1 are about restaurants and 2 and 3 about health. Text 4 is
/// like nothing else.
const VECTORS: [[f32; 3]; 5] = [
    [1.0, 0.0, 0.0],
    [1.0, 0.0, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, 0.0, 1.0],
];
const WORDS: &str = "0 1\n0 2\n3 4\n3 5\n6";
/// A match is almost certain, and anything else very unlikely.
const SHARP: &str = "slope=20 middle=0.6";

/// Plays one conversation and returns what came of each cue.
fn wakings(steps: &str, version: &str, budget: u32) -> Result<Vec<Waking>, Box<dyn Error>> {
    let recording = Recording::read(&format!("D 3\nU 0\n{steps}"), VECTORS.concat(), WORDS)?;
    let case = recording.cases.first().ok_or("no conversation")?;
    let version = format!("test {version} {SHARP}").parse()?;
    Ok(play(&recording, case, &version, budget)?)
}

fn found(steps: &str, version: &str) -> Result<Vec<u32>, Box<dyn Error>> {
    let wakings = wakings(steps, version, 100)?;
    Ok(wakings.iter().map(|waking| waking.found).collect())
}

/// A dinner with an allergy, and then a question about restaurants.
const DINNER: &str = "S 0 0\nG 4 1\nF 7 6 2\nQ 0\nN 7 0 0";

#[test]
fn only_associations_lead_from_the_restaurant_to_the_allergy() -> TestResult {
    assert_eq!(found(DINNER, "plain")?, [0]);
    assert_eq!(found(DINNER, "recipe")?, [1], "one of its 20 candidates");
    assert_eq!(found(DINNER, "engram")?, [0]);
    assert_eq!(found(DINNER, "engram hops=1 link=0.5")?, [1]);
    assert_eq!(found(DINNER, "graph go_on=0.5")?, [1]);
    Ok(())
}

#[test]
fn only_the_graph_always_pays_for_gists() -> TestResult {
    let steps = "S 0 0\nG 4 1\nF 7 6 2\nQ 3\nN 7 0 0";
    for (version, tokens) in [
        ("plain", 6),
        ("engram", 6),
        ("engram free_gists=1", 6),
        ("graph go_on=0.5", 10),
        ("graph go_on=0.5 free_gists=1", 6),
    ] {
        let [waking] = wakings(steps, version, 10)?[..] else {
            return Err("expected one waking".into());
        };
        assert_eq!((waking.found, waking.tokens), (1, tokens), "{version}");
    }
    Ok(())
}

#[test]
fn detail_that_did_not_wake_is_stored_again() -> TestResult {
    // The allergy is needed for a restaurant and can't be found, so it becomes
    // part of a new engram. Then a question about health finds it twice.
    let steps = "S 0 0\nG 4 4\nF 7 6 2\nM 1 1 0\nG 4 1\nN 7 6 3\nQ 2";
    for version in ["plain", "engram"] {
        let wakings = wakings(steps, version, 100)?;
        let seen: Vec<_> = wakings.iter().map(|w| (w.found, w.held, w.wrong)).collect();
        assert_eq!(seen, [(0, 1, 0), (0, 2, 2)], "{version}");
    }
    Ok(())
}

#[test]
fn whole_message_is_found_by_itself_and_costs_all_its_details() -> TestResult {
    // The message is about restaurants, and one of its details is an allergy.
    let steps = "M 0 0 0\nG 4 1\nF 7 6 2\nF 8 5 4\nQ 1\nN 7 0 0";
    for version in ["plain whole=1", "recipe whole=1"] {
        let [_, waking] = wakings(steps, version, 11)?[..] else {
            return Err("expected two wakings".into());
        };
        let seen = (waking.found, waking.wrong, waking.tokens, waking.held);
        assert_eq!(seen, (1, 1, 11, 2), "{version}");
        assert_eq!(wakings(steps, version, 10)?[1].found, 0, "{version}");
        // A message that repeats an allergy the memory just found has it too.
        let again = "S 0 0\nG 4 4\nF 7 6 2\nM 1 1 3\nG 4 1\nN 7 6 2\nF 8 5 0\nQ 0";
        let held = wakings(again, version, 100)?[1].held;
        assert_eq!(held, 3, "{version}");
    }
    Ok(())
}

#[test]
fn use_together_links_details_from_different_engrams() -> TestResult {
    // A cue halfway between both isn't there, so the first message is about
    // health and wakes the allergy. The new engram is about restaurants.
    let steps = "S 0 0\nG 4 4\nF 7 6 2\nM 1 1 3\nG 4 1\nN 7 6 3\nF 8 5 0\nQ 0\nN 7 0 0";
    let used = "engram hops=2 link=0.5";
    assert_eq!(found(steps, used)?, [1, 0]);
    assert_eq!(found(steps, &format!("{used} boost=0.5"))?, [1, 1]);
    assert_eq!(found(steps, "graph go_on=0.5")?, [1, 1]);
    Ok(())
}

#[test]
fn recipe_deletes_what_goes_unused_for_long_enough() -> TestResult {
    // From 0.6, strength falls below 0.05 after 3.6 half-lives.
    let steps = |days: u32| {
        format!(
            "S 0 0\nG 4 1\nF 7 6 2\nM 0 {days} 3\nN 7 6 2\nG 4 1\nM 0 {} 3\nN 7 6 2",
            days + 35
        )
    };
    let recipe = "recipe half_life=10";
    assert_eq!(
        found(&steps(35), recipe)?,
        [1, 1],
        "use starts the time again"
    );
    assert_eq!(
        found(&steps(36), recipe)?,
        [0, 1],
        "and it was stored again"
    );
    assert_eq!(found(&steps(3600), "recipe")?, [1, 1]);
    Ok(())
}

#[test]
fn engrams_fade_with_activity() -> TestResult {
    let steps = |activity: u32| format!("S 0 0\nG 4 1\nF 7 6 2\nM {activity} 0 3\nN 7 6 2");
    let fading = "engram trace_fade=10";
    assert_eq!(found(&steps(29), fading)?, [1]);
    assert_eq!(found(&steps(30), fading)?, [0]);
    assert_eq!(found(&steps(30), "engram")?, [1]);
    Ok(())
}

#[test]
fn bad_line_is_named() -> TestResult {
    let read = |events: &str| Recording::read(events, VECTORS.concat(), WORDS);
    let Err(error) = read("D 3\nU 0\nQ 5") else {
        return Err("text 5 doesn't exist".into());
    };
    assert_eq!(error.line, 3);
    assert!(read("D 3\nQ 0").is_err(), "a step before any conversation");
    Ok(())
}

#[test]
fn whoever_answers_says_what_was_used_and_can_ask_for_less() -> TestResult {
    // A restaurant doesn't suggest the allergy, so waking alone hardly counts.
    // Without use the allergy is gone at 30.
    let steps = "D 3\nU 0\nS 0 0\nG 4 4\nF 7 6 2\nM 29 0 0\nM 40 0 3";
    let recording = Recording::read(steps, VECTORS.concat(), WORDS)?;
    let case = recording.cases.first().ok_or("no conversation")?;
    let version = format!("test engram trace_fade=10 least=0 {SHARP}").parse()?;
    for (replies, expected) in [
        (vec!["used 7", "used"], vec![vec![7], vec![7]]),
        (vec!["used", "used"], vec![vec![7], vec![]]),
        (
            vec!["again 5", "again 6", "used 7", "used"],
            vec![vec![7], vec![], vec![7], vec![7]],
        ),
    ] {
        let mut replies = replies.into_iter();
        let mut seen = Vec::new();
        converse(&recording, case, &version, 100, |_, places| {
            seen.push(places.to_vec());
            Ok(replies.next().unwrap_or_default().parse()?)
        })?;
        assert_eq!(seen, expected);
    }
    assert_eq!(
        "used 3 1".parse::<Reply>()?,
        Reply::Used(BTreeSet::from([1, 3]))
    );
    for bad in ["", "again", "again 1 2", "used x", "yes"] {
        assert!(bad.parse::<Reply>().is_err(), "{bad:?}");
    }
    Ok(())
}

#[test]
fn memory_with_a_size_keeps_the_most_viscous_details() -> TestResult {
    // Two details of 6 tokens. With room for half of that, one of them goes, and
    // a question about health finds out which.
    let steps =
        |older: &str| format!("S 0 0\nG 0 1\nF 7 6 2{older}\nS 1 0\nG 0 1\nF 8 6 3\nQ 2\nN 7 0 2");
    let half = "engram free_gists=1 trace_fade=100 room=0.5";
    for (version, older, found, held) in [
        ("engram", "", 1, 2),
        (half, "", 0, 1),
        (half, " 2", 1, 1),
        ("plain", " 2", 1, 2),
    ] {
        let [waking] = wakings(&steps(older), version, 100)?[..] else {
            return Err("expected one waking".into());
        };
        assert_eq!(
            (waking.found, waking.held),
            (found, held),
            "{version}{older}"
        );
    }
    Ok(())
}
