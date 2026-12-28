"""Run with: uv run --with numpy --with pytest pytest experiments/embedding_models"""

import compare
import numpy as np
import pytest


def test_evidence_ids_reads_the_forms_locomo_uses():
    assert compare.evidence_ids(["D1:3"]) == {"D1:3"}
    assert compare.evidence_ids(["D8:6; D9:17"]) == {"D8:6", "D9:17"}
    assert compare.evidence_ids(["D9:1 D4:4 D4:6"]) == {"D9:1", "D4:4", "D4:6"}
    assert compare.evidence_ids(["D:11:26", "D30:05", "D"]) == {"D11:26", "D30:5"}


def test_unanswerable_questions_and_missing_messages_are_left_out():
    message = {"speaker": "Ana", "dia_id": "D1:1", "text": "Hi"}
    talk = {"speaker_a": "Ana", "speaker_b": "Ben", "session_1": [message]}
    questions = [
        {"question": "kept", "evidence": ["D1:1"], "category": 4},
        {"question": "unanswerable", "evidence": ["D1:1"], "category": 5},
        {"question": "not there", "evidence": ["D9:9"], "category": 4},
    ]
    found = compare.locomo_searches([{"conversation": talk, "qa": questions}])
    assert [search.cue for search in found] == ["kept"]
    assert found[0].memories == ["Ana: Hi"]


def test_a_hint_is_hidden_after_the_conversation_and_the_message_is_not_stored():
    message = {"speaker": "Ana", "dia_id": "D1:1", "text": "Hi"}
    talk = {"speaker_a": "Ana", "speaker_b": "Ben", "session_1": [message]}
    hint = {
        "cue_dialogue": "A: I can't eat nuts.\nB: Good to know.",
        "trigger_query": "A: Book us a table.",
        "relation_type": "state",
    }
    [search] = compare.plus_searches([hint], [{"conversation": talk}])
    assert search.cue == "Book us a table."
    assert search.memories == ["Ana: Hi", "Ana: I can't eat nuts.", "Ben: Good to know."]
    assert search.needed.tolist() == [False, True, True]


def test_ties_count_against_the_needed_memory():
    scores = np.array([0.5, 0.5, 0.9, 0.1])
    assert compare.ranks(scores, np.array([True, False, False, False])).tolist() == [3]


def test_separation_is_one_when_perfect_and_half_when_tied():
    needed = np.array([True, False, False])
    assert compare.separation(np.array([3.0, 1.0, 2.0]), needed) == 1
    assert compare.separation(np.array([1.0, 1.0, 1.0]), needed) == 0.5


def test_fit_recovers_the_curve_that_made_the_data():
    random = np.random.default_rng(1)
    scores = random.uniform(0, 1, 200_000)
    chance = 1 / (1 + np.exp(-12 * (scores - 0.7)))
    slope, middle = compare.fit(scores, random.random(200_000) < chance)
    assert slope == pytest.approx(12, rel=0.03)
    assert middle == pytest.approx(0.7, abs=0.01)


def test_nothing_is_explained_by_the_base_rate():
    needed = np.array([True, False, False, False])
    assert compare.explained(np.full(4, 0.25), needed) == pytest.approx(0)


def test_keywords_prefer_the_memory_that_shares_a_rare_word():
    memories = ["the cat sat", "the dog ran", "the bird sang"]
    search = compare.Search("where is the dog", memories, np.array([False, True, False]), 0, "")
    assert compare.keyword_scores([search])[0].argmax() == 1
