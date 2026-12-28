//! Checks the simulation that knows what each question needs.

use std::error::Error;

use acton_engram::{Activity, TokenCount};
use engram_sim::need::{Arm, Checks, Conversation, Pattern, Score, score};

type TestResult = Result<(), Box<dyn Error>>;

const CHECKS: Checks = Checks {
    rate: 0.25,
    wrong: 0.1,
};

fn run(pattern: Pattern, arm: (f64, f64), budget: u32) -> Result<Score, Box<dyn Error>> {
    let arm = Arm {
        fade_activity: Activity::new(arm.0)?,
        missed_ages: arm.1,
    };
    let conversation = Conversation::new(7, pattern)?;
    let budget = TokenCount::new(budget);
    Ok(score(&conversation, 7, arm, CHECKS, budget)?)
}

const NEVER: (f64, f64) = (1e12, 0.0);

#[test]
fn same_seed_gives_the_same_score() -> TestResult {
    let play = || run(Pattern::Changing, (40_000.0, 4.0), 120);
    assert_eq!(play()?, play()?);
    Ok(())
}

#[test]
fn every_question_is_the_same_whatever_the_memory_does() -> TestResult {
    let (kept, faded) = (
        run(Pattern::Critical, NEVER, 120)?,
        run(Pattern::Critical, (5_000.0, 16.0), 120)?,
    );
    assert_eq!(kept.questions, faded.questions);
    assert_eq!(kept.critical_questions, faded.critical_questions);
    assert!(kept.critical_questions > 0);
    assert!(faded.alive < kept.alive / 2);
    Ok(())
}

#[test]
fn nothing_is_found_without_tokens_and_more_with_more() -> TestResult {
    let found = |budget| run(Pattern::Lasting, NEVER, budget).map(|score| score.found);
    let (none, some, most) = (found(0)?, found(60)?, found(10_000)?);
    assert_eq!(none, 0);
    assert!(some < most, "{some} and {most}");
    let questions = run(Pattern::Lasting, NEVER, 0)?.questions;
    assert!(most * 100 > questions * 95, "{most} of {questions}");
    Ok(())
}

#[test]
fn patterns_ask_for_different_pieces() -> TestResult {
    let score = |pattern| run(pattern, (20_000.0, 0.0), 120);
    let recent = score(Pattern::Recent)?.found_percent();
    let even = score(Pattern::Even)?.found_percent();
    assert!(
        recent > even,
        "fading by age suits recent needs: {recent}, {even}"
    );
    assert_eq!(score(Pattern::Even)?.critical_questions, 0);
    Ok(())
}
