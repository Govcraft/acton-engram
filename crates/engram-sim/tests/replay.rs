//! Checks that a history is read and replayed as described.

use acton_engram::{Activity, TokenCount};
use engram_sim::need::{Arm, Checks};
use engram_sim::replay::{BadHistory, DIMENSIONS, Outcome, Setting, play, read};

/// Vectors that each point along their own axis.
fn axes(count: usize) -> Vec<f32> {
    (0..count * DIMENSIONS)
        .map(|at| {
            if at / DIMENSIONS == at % DIMENSIONS {
                1.0
            } else {
                0.0
            }
        })
        .collect()
}

fn setting(fade_activity: f64, budget: u32) -> Result<Setting, Box<dyn std::error::Error>> {
    Ok(Setting {
        arm: Arm {
            fade_activity: Activity::new(fade_activity)?,
            missed_ages: 0.0,
        },
        checks: Checks {
            rate: 0.0,
            wrong: 0.0,
        },
        budget: TokenCount::new(budget),
        slope: 10.0,
        middle: 0.5,
    })
}

/// Two details are typed, and later the first one again. The later message
/// looks like the first detail.
const EVENTS: &str = "U\nM 10 2\nF 0 5 0\nF 1 5 1\nM 1000 0\nN 0 5 0\n";

#[test]
fn recall_supplies_the_detail_that_is_typed_again() -> Result<(), Box<dyn std::error::Error>> {
    let people = read(EVENTS, &axes(3))?;
    let [person] = people.as_slice() else {
        return Err("expected one person".into());
    };
    let outcome = play(person, 1, &setting(1e12, 9)?)?;
    let expected = Outcome {
        needed: 1,
        found: 1,
        held: 1,
        alive: 4,
        tokens: 9,
    };
    assert_eq!(outcome, expected);
    Ok(())
}

#[test]
fn a_faded_detail_is_not_found_and_forms_again() -> Result<(), Box<dyn std::error::Error>> {
    let people = read(EVENTS, &axes(3))?;
    let [person] = people.as_slice() else {
        return Err("expected one person".into());
    };
    let outcome = play(person, 1, &setting(100.0, 9)?)?;
    assert_eq!((outcome.needed, outcome.found, outcome.held), (1, 0, 0));
    assert_eq!(outcome.alive, 3, "two pieces at first, then the new one");
    Ok(())
}

#[test]
fn a_bad_line_is_named() {
    let missing_vector = read("U\nM 10 7\n", &axes(1));
    assert_eq!(missing_vector, Err(BadHistory { line: 2 }));
    assert_eq!(read("M 10 0\n", &axes(1)), Err(BadHistory { line: 1 }));
}
