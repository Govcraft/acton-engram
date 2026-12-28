//! Integration test: full pipeline from corpus -> salience -> degradation -> scoring.
//! Uses mock salience scores (no GPU required).

use engram_experiment_1::corpus::SquadTriple;
use engram_experiment_1::degradation::{
    apply_degradation, DegradationPolicy, GapMode, PassageSalience, TokenSalience,
};
use engram_experiment_1::scoring::{compute_exact_match, compute_f1};
use engram_experiment_1::types::{
    CompressionRatio, PassageId, PassageText, SalienceScore, TokenIndex,
};

/// Creates a synthetic passage with known salience scores.
///
/// Passage: "The Normans conquered England in 1066"
/// High-salience tokens: "Normans", "conquered", "England", "1066"
/// Low-salience tokens: "The", "in"
fn make_test_passage() -> (SquadTriple, PassageSalience) {
    let squad_id = "test_integration_001";
    let passage_id = PassageId::from_squad_id(squad_id);

    let passage_text = "The Normans conquered England in 1066";
    let passage = PassageText::new(passage_text.to_owned()).unwrap_or_else(|e| panic!("{e}"));

    let triple = SquadTriple {
        id: passage_id.clone(),
        squad_id: squad_id.to_owned(),
        passage,
        question: "When did the Normans conquer England?".to_owned(),
        answer: "1066".to_owned(),
        answer_start: 33, // "1066" starts at char 33
    };

    // Simulate BPE tokenization (simplified: word-level)
    let tokens = vec![
        TokenSalience {
            index: TokenIndex::new(0),
            text: "The".to_owned(),
            token_id: 0,
            salience: SalienceScore::maximum(), // first token always max
            char_start: 0,
            char_end: 3,
        },
        TokenSalience {
            index: TokenIndex::new(1),
            text: " Normans".to_owned(),
            token_id: 1,
            salience: SalienceScore::new(8.5).unwrap_or_else(|e| panic!("{e}")),
            char_start: 3,
            char_end: 11,
        },
        TokenSalience {
            index: TokenIndex::new(2),
            text: " conquered".to_owned(),
            token_id: 2,
            salience: SalienceScore::new(6.2).unwrap_or_else(|e| panic!("{e}")),
            char_start: 11,
            char_end: 21,
        },
        TokenSalience {
            index: TokenIndex::new(3),
            text: " England".to_owned(),
            token_id: 3,
            salience: SalienceScore::new(7.8).unwrap_or_else(|e| panic!("{e}")),
            char_start: 21,
            char_end: 29,
        },
        TokenSalience {
            index: TokenIndex::new(4),
            text: " in".to_owned(),
            token_id: 4,
            salience: SalienceScore::new(0.3).unwrap_or_else(|e| panic!("{e}")),
            char_start: 29,
            char_end: 32,
        },
        TokenSalience {
            index: TokenIndex::new(5),
            text: " 1066".to_owned(),
            token_id: 5,
            salience: SalienceScore::new(9.1).unwrap_or_else(|e| panic!("{e}")),
            char_start: 32,
            char_end: 37,
        },
    ];

    let salience = PassageSalience {
        id: passage_id,
        tokens,
    };

    (triple, salience)
}

#[test]
fn salience_degradation_preserves_answer_at_50_percent() {
    let (triple, salience) = make_test_passage();

    // At 50% removal with salience-ordered, lowest-salience tokens removed first
    // Tokens by ascending salience: "in"(0.3), "conquered"(6.2), "England"(7.8), ...
    // Remove 3 tokens (50% of 6): "in", "conquered", "England"
    // Wait, "The" has max salience, so ordering is: "in"(0.3), "conquered"(6.2),
    // "England"(7.8), "Normans"(8.5), "1066"(9.1), "The"(MAX)
    // Remove first 3: "in", "conquered", "England"
    // Surviving: "The", "Normans", "1066" → answer "1066" survives!

    let degraded = apply_degradation(
        &salience,
        DegradationPolicy::Salience,
        CompressionRatio::FIFTY_PERCENT,
        triple.answer_start,
        triple.answer.len(),
        None,
            GapMode::None,
    );

    assert!(degraded.answer_tokens_survived, "answer '1066' should survive salience-ordered 50% removal");
    assert_eq!(degraded.surviving_token_count, 3);
    assert!(degraded.degraded_text.as_str().contains("1066"), "degraded text should contain the answer");
}

#[test]
fn inverse_salience_removes_answer_at_50_percent() {
    let (triple, salience) = make_test_passage();

    // Inverse: remove highest-salience first
    // Order by descending: "The"(MAX), "1066"(9.1), "Normans"(8.5), ...
    // Remove 3: "The", "1066", "Normans"
    // "1066" is the answer → removed

    let degraded = apply_degradation(
        &salience,
        DegradationPolicy::InverseSalience,
        CompressionRatio::FIFTY_PERCENT,
        triple.answer_start,
        triple.answer.len(),
        None,
            GapMode::None,
    );

    assert!(!degraded.answer_tokens_survived, "answer '1066' should NOT survive inverse-salience 50% removal");
}

#[test]
fn scoring_works_on_degraded_text() {
    let (triple, salience) = make_test_passage();

    let degraded = apply_degradation(
        &salience,
        DegradationPolicy::Salience,
        CompressionRatio::TEN_PERCENT,
        triple.answer_start,
        triple.answer.len(),
        None,
            GapMode::None,
    );

    // At 10%, only 1 token removed (the lowest: "in")
    // Degraded text contains most of the original
    // Simulate model predicting "1066" correctly
    let predicted = "1066";

    let f1 = compute_f1(predicted, &triple.answer);
    let em = compute_exact_match(predicted, &triple.answer);

    assert!((f1.as_f64() - 1.0).abs() < 1e-10, "exact prediction should get F1=1.0");
    assert!(em.is_match(), "exact prediction should be exact match");

    // Verify degradation preserved most content
    assert!(degraded.surviving_token_count >= 5);
}

#[test]
fn all_policies_produce_correct_token_counts() {
    let (_triple, salience) = make_test_passage();
    let total = salience.tokens.len(); // 6

    for &ratio in &CompressionRatio::standard_ratios() {
        let expected_removed = ratio.tokens_to_remove(total);
        let expected_surviving = total - expected_removed;

        for policy in [
            DegradationPolicy::Salience,
            DegradationPolicy::Random,
            DegradationPolicy::InverseSalience,
        ] {
            let degraded = apply_degradation(
                &salience,
                policy,
                ratio,
                0,
                0,
                Some(42),
                GapMode::None,
            );

            assert_eq!(
                degraded.original_token_count, total,
                "original count should be {total} for {policy:?} at {ratio}"
            );
            assert_eq!(
                degraded.surviving_token_count, expected_surviving,
                "surviving count should be {expected_surviving} for {policy:?} at {ratio}"
            );
        }
    }
}
