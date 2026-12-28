use acton_engram::{Activity, Embedding, Engram, EngramError, Now, Recalled, TokenCount};

use crate::common::{
    TestResult, date, day, dinner, experience, memory_of, piece, piece_towards, random, rules,
};

fn cue() -> Result<Embedding, acton_engram::InvalidEmbedding> {
    Embedding::new(vec![1.0, 0.0])
}

fn texts(recalled: &[Recalled]) -> Vec<&str> {
    recalled
        .iter()
        .flat_map(|experience| &experience.pieces)
        .map(|piece| piece.text.as_str())
        .collect()
}

#[test]
fn old_experience_costs_fewer_tokens_and_says_how_much_is_gone() -> TestResult {
    let (memory, _) = memory_of(dinner()?)?;
    let mut seen = Vec::new();
    for days in [0, 20, 45, 100] {
        let recalled = memory.recall(day(days)?, &cue()?, TokenCount::new(200))?;
        let [dinner] = recalled.as_slice() else {
            return Err(format!("expected one experience on day {days}").into());
        };
        assert_eq!(dinner.gist.as_str(), "Dinner with Ana");
        assert_eq!(dinner.formed_at, date(0)?);
        seen.push((dinner.tokens.as_u32(), dinner.faded));
    }
    // The gist costs 4 tokens and each piece costs 10.
    assert_eq!(seen, vec![(44, 0), (34, 1), (24, 2), (14, 3)]);
    assert_eq!(
        memory.recall(day(240)?, &cue()?, TokenCount::new(200))?,
        vec![]
    );
    Ok(())
}

#[test]
fn recall_pays_for_each_gist_once_and_stays_within_budget() -> TestResult {
    let (memory, _) = memory_of(dinner()?)?;
    let counts = [(13, 0), (14, 1), (23, 1), (24, 2), (44, 4)];
    for (budget, pieces) in counts {
        let recalled = memory.recall(day(0)?, &cue()?, TokenCount::new(budget))?;
        assert_eq!(texts(&recalled).len(), pieces, "with {budget} tokens");
        let left_out: u16 = recalled.iter().map(|experience| experience.left_out).sum();
        assert_eq!(
            left_out,
            if pieces == 0 {
                0
            } else {
                4 - u16::try_from(pieces)?
            }
        );
    }
    Ok(())
}

#[test]
fn only_pieces_likely_to_be_needed_are_recalled() -> TestResult {
    let pieces = vec![
        piece_towards("opposite", 1.0, [-1.0, 0.0])?,
        piece_towards("close", 1.0, [1.0, 0.5])?,
        piece_towards("unrelated", 1.0, [0.0, 1.0])?,
        piece_towards("same", 1.0, [1.0, 0.0])?,
    ];
    let (memory, _) = memory_of(experience("Mixed", pieces)?)?;

    let recalled = memory.recall(day(0)?, &cue()?, TokenCount::new(1_000))?;

    assert_eq!(texts(&recalled), vec!["close", "same"]);
    let [mixed] = recalled.as_slice() else {
        return Err("expected one experience".into());
    };
    assert!(mixed.pieces.is_sorted_by_key(|piece| piece.probability));
    assert_eq!((mixed.faded, mixed.left_out), (0, 2));
    Ok(())
}

#[test]
fn tight_budget_goes_to_the_better_match() -> TestResult {
    let mut memory = Engram::new(rules()?);
    let further = piece_towards("further", 1.0, [1.0, 0.5])?;
    memory.remember(day(0)?, random(1), experience("Older", vec![further])?)?;
    memory.remember(
        day(1)?,
        random(2),
        experience("Newer", vec![piece("closer", 1.0)?])?,
    )?;
    let recalled = memory.recall(day(1)?, &cue()?, TokenCount::new(14))?;
    assert_eq!(texts(&recalled), vec!["closer"]);
    Ok(())
}

#[test]
fn equal_matches_go_to_the_oldest_experience() -> TestResult {
    let mut memory = Engram::new(rules()?);
    for (days, gist) in [(0, "first"), (1, "second"), (2, "third")] {
        let new = experience(gist, vec![piece(gist, 1.0)?])?;
        memory.remember(day(days)?, random(9), new)?;
    }
    let recalled = memory.recall(day(2)?, &cue()?, TokenCount::new(28))?;
    assert_eq!(texts(&recalled), vec!["first", "second"]);
    Ok(())
}

#[test]
fn faint_piece_is_recalled_as_readily_as_a_strong_one() -> TestResult {
    let (memory, _) = memory_of(experience("One", vec![piece("detail", 1.0)?])?)?;
    let probability = |days| -> Result<_, Box<dyn core::error::Error>> {
        let recalled = memory.recall(day(days)?, &cue()?, TokenCount::new(100))?;
        let piece = recalled
            .first()
            .and_then(|experience| experience.pieces.first())
            .ok_or("nothing was recalled")?;
        Ok((piece.probability, piece.strength))
    };
    let (fresh, faint) = (probability(0)?, probability(14)?);
    assert_eq!(fresh.0, faint.0);
    assert!(faint.1 < fresh.1);
    Ok(())
}

#[test]
fn piece_is_recalled_until_the_moment_it_fades() -> TestResult {
    let (memory, _) = memory_of(dinner()?)?;
    let at = memory.next_faint().ok_or("nothing is due to fade")?;
    let just_before = Activity::new(at.as_f64().next_down())?;
    for (activity, pieces) in [(just_before, 4), (at, 3)] {
        let now = Now::new(date(0)?, activity);
        let recalled = memory.recall(now, &cue()?, TokenCount::new(100))?;
        assert_eq!(texts(&recalled).len(), pieces, "at activity {activity}");
    }
    Ok(())
}

#[test]
fn recall_can_look_ahead_but_not_back() -> TestResult {
    let (mut memory, _) = memory_of(dinner()?)?;
    memory.recall(day(100)?, &cue()?, TokenCount::new(100))?;
    assert_eq!(memory.fade(day(1)?), Ok(vec![]), "recall moved time on");
    assert_eq!(
        memory.recall(day(0)?, &cue()?, TokenCount::new(100)),
        Err(EngramError::TimeWentBack {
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
        memory.recall(day(0)?, &cue, TokenCount::new(100)),
        Err(EngramError::WrongEmbeddingLength { .. })
    ));
    Ok(())
}
