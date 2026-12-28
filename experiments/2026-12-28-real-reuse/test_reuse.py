"""Run with: uv run --with numpy --with pytest pytest experiments/2026-12-28-real-reuse"""

import numpy as np
import pytest

import reuse


def test_an_hour_without_messages_starts_a_new_session():
    talk = [(0, 10, [], []), (3000, 3010, [], []), (6611, 6620, [], [])]
    assert [len(g) for g in reuse.sessions(talk)] == [2, 1]


def test_repeated_text_from_an_earlier_session_is_left_out_but_counts_as_activity():
    template = " ".join(f"word{n}" for n in range(40))
    talk = [(0, 1, [template], []), (9000, 9001, [template + " more", "something new"], [])]
    first, second = reuse.typed_messages(talk)
    assert [text for _, text in second] == ["something new"]
    assert second[0][0] > first[0][0] + len(template) / 4


def test_ratio_matches_a_worked_example():
    # One person, one group: 2 of 4 exposed used, 1 of 4 others. Ratio 2.
    rows = np.zeros((8, 9), np.float32)
    rows[:, 8] = [1, 1, 0, 0, 1, 0, 0, 0]
    exposed = np.arange(8) < 4
    assert reuse.ratio(rows, exposed, ~exposed, (rows[:, 0],))["ratio"] == 2.0


def test_a_message_pays_for_its_gist_once():
    chance, tokens = np.array([0.9, 0.8, 0.1]), np.array([5, 5, 5])
    # 5 + 4 for the first, 5 for its neighbor, and nothing left for the third.
    chosen = reuse.supplied(chance, tokens, np.array([0, 0, 1]), 14)
    assert chosen.tolist() == [True, True, False]


def test_logistic_regression_recovers_the_weights():
    random = np.random.default_rng(1)
    x = random.normal(size=(200_000, 2))
    y = random.random(len(x)) < 1 / (1 + np.exp(-(-1 + 2 * x[:, 0] - 0.5 * x[:, 1])))
    assert reuse.logistic(x, y.astype(float)) == pytest.approx([-1, 2, -0.5], abs=0.05)
