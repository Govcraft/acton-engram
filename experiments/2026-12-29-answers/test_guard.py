# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy==2.6.0", "pyarrow==27.0.0", "snowballstemmer==3.0.1", "pytest==9.0.2"]
# ///
"""Brings back the mistakes that spoiled results, and shows that each of them stops the run.

usage: uv run test_guard.py <engram-replay>

Plays made-up conversations through answers.py and the real engram-replay. The embeddings, the token
counts and the answers are stand-ins, so no model is needed.
"""
import hashlib
import json
import random
import sys
import types
from pathlib import Path

import numpy as np
import pytest

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "2026-12-31-filling-in")]
import answers  # noqa: E402
import claude  # noqa: E402
import guard  # noqa: E402
import judge  # noqa: E402

PLAIN = "plain slope=36 middle=0.6 least=0 thrift=0"
CRATE = "engram slope=1.1 middle=4.2 rivals=50 usual=0.5 spread=0.03 free_gists=1 thrift=0 trace_fade=640000 room=0.5"
VERSIONS = {
    "whole-common0.05": {"unit": "whole", "settings": PLAIN, "keep": 50, "by": "so far", "common": 0.05},
    "pieces-common0.05": {"unit": "pieces", "settings": PLAIN, "keep": 50, "by": "so far", "common": 0.05},
    "crate-common0.05": {"unit": "pieces-of-messages", "settings": CRATE, "viscosity": 2, "common": 0.05},
    "crate-common0.1": {"unit": "pieces-of-messages", "settings": CRATE, "viscosity": 2, "common": 0.1},
}


def conversations():
    """Two people who talk about things, in messages of one to four sentences."""
    dice = random.Random(3)
    words = [f"{a}{b}" for a in ("ba", "do", "ki", "lu", "me", "po", "ra", "su") for b in ("ran", "tel", "mos", "vik", "nal", "gur")]
    found = []
    for _ in range(2):
        said = [". ".join(f"I saw the {' and the '.join(dice.sample(words, 4))} near the {dice.choice(words)}"
                          for _ in range(dice.randint(1, 4))) + "." for _ in range(40)]
        turns = [(f"D1:{n}", f"{1 + n // 10} May 2023", ("Ann", "Bob")[n % 2], text) for n, text in enumerate(said)]
        questions = [{"text": f"What was near the {said[n].split()[3]}?", "asked": f"What was near the {said[n].split()[3]}?",
                      "answer": said[n].split()[5], "kind": 1, "unanswerable": False, "needs": [f"D1:{n}"]} for n in range(0, 40, 4)]
        found.append({"people": "Ann and Bob", "turns": turns, "questions": questions})
    return found


class Model(answers.Model):
    """Counts words as tokens, and answers with a word of what it was shown."""

    said = staticmethod(lambda prompt: prompt.split("\n\n")[1].split()[-1])
    called = "stand-in"

    def name(self):
        return self.called

    def tokens(self, text):
        return len(text.split())

    def post(self, where, body):
        return {"choices": [{"message": {"content": self.said(body["messages"][0]["content"])}}]}


class Vectors:
    def __init__(self, _):
        pass

    def missing(self, _):
        return []

    def of(self, texts):
        found = np.zeros((len(texts), 64), "<f4")
        for row, text in zip(found, texts):
            for word in text.lower().split():
                row[int(hashlib.sha256(word.encode()).hexdigest(), 16) % 64] += 1
        return found / np.maximum(np.linalg.norm(found, axis=1, keepdims=True), 1e-9)


@pytest.fixture
def run(tmp_path, monkeypatch):
    """Plays versions, by default all of them, in one work folder."""
    harrier, file = tmp_path / "harrier", tmp_path / "versions.json"
    harrier.write_bytes(b"")
    monkeypatch.setattr(answers, "load", lambda *_: conversations())
    monkeypatch.setattr(judge, "load", lambda *_: conversations())
    monkeypatch.setattr(claude, "load", lambda *_: conversations())
    monkeypatch.setattr(answers, "Model", Model)
    monkeypatch.setattr(answers.first.models, "Vectors", Vectors)
    monkeypatch.setattr(answers, "HARRIER", types.SimpleNamespace(
        sha256=hashlib.sha256(b"").hexdigest(), query_prompts=answers.HARRIER.query_prompts))
    monkeypatch.setenv("ANSWERS_VERSIONS", str(file))

    def play(versions=VERSIONS, **settings):
        text = versions if isinstance(versions, str) else json.dumps({"budgets": [40], "versions": versions, **settings})
        file.write_text(text)
        work = tmp_path / "work"
        monkeypatch.setattr(sys, "argv", ["answers.py", "data", str(harrier), str(work), PROGRAM, "server", "url", "tuning"])
        answers.main()
        return work

    return play


def places_shown(work, name):
    return [(row["tokens"], row["found"], row["answer"]) for row in map(json.loads, (work / "tuning" / name).read_text().splitlines())]


def cut_names(monkeypatch):
    """The mistake of 2026-12-31: names are cut at their last dot."""
    monkeypatch.setattr(answers, "beside", lambda path, end: path.with_suffix(end))


def unguarded(monkeypatch):
    """Files as they were before: anyone can write anything."""
    monkeypatch.setattr(guard.Files, "new", lambda self, path: path)
    monkeypatch.setattr(guard.Files, "same", lambda self, paths: None)


def test_good_run_passes_and_can_be_repeated(run):
    work = run()
    first = places_shown(work, "pieces-common0.05-40.jsonl")
    assert len(guard.Made(work, "tuning").answers()) == len(VERSIONS) + 4  # with nothing and the evidence
    assert places_shown(run(), "pieces-common0.05-40.jsonl") == first


def test_mistake_did_change_results_without_the_guards(run, monkeypatch, tmp_path):
    good = {name: places_shown(run(), f"{name}-40.jsonl") for name in VERSIONS}
    cut_names(monkeypatch)
    unguarded(monkeypatch)
    monkeypatch.setattr(guard, "remembers", lambda *_: None)
    monkeypatch.setattr(guard, "showed", lambda *_: None)
    (tmp_path / "work").rename(tmp_path / "good")
    work = run()
    bad = {name: places_shown(work, f"{name}-40.jsonl") for name in VERSIONS}
    assert {name for name in VERSIONS if bad[name] != good[name]} == {"pieces-common0.05", "crate-common0.05"}


def test_shared_file_stops_the_run(run, monkeypatch):
    cut_names(monkeypatch)
    with pytest.raises(guard.Spoiled, match="share the file"):
        run()


def test_file_of_another_version_stops_the_run_however_it_got_there(run, monkeypatch):
    cut_names(monkeypatch)
    unguarded(monkeypatch)
    with pytest.raises(guard.Spoiled, match="isn't the memory of"):
        run()


def test_file_that_changes_during_the_run_stops_it(run, monkeypatch):
    ask = answers.ask

    def meddle(*some):
        for path in Path(sys.argv[3]).glob("*.events"):
            path.write_text(path.read_text() + "U 9\n")
        return ask(*some)

    monkeypatch.setattr(answers, "ask", meddle)
    with pytest.raises(guard.Spoiled, match="changed after"):
        run()


def test_same_name_with_other_settings_stops_the_run(run):
    run()
    with pytest.raises(guard.Spoiled, match="other settings"):
        run({**VERSIONS, "pieces-common0.05": {**VERSIONS["pieces-common0.05"], "keep": 25}})


def test_other_model_stops_the_run(run, monkeypatch):
    run()
    monkeypatch.setattr(Model, "called", "another")
    with pytest.raises(guard.Spoiled, match="other settings"):
        run()


def test_answers_of_unknown_origin_stop_the_run(run):
    work = run()
    (work / "made-tuning.json").unlink()
    with pytest.raises(guard.Spoiled, match="nobody knows"):
        run()


def test_two_versions_of_one_name_stop_the_run(run):
    one = json.dumps(VERSIONS["pieces-common0.05"])
    with pytest.raises(guard.Spoiled, match="twice"):
        run(f'{{"budgets": [40], "versions": {{"a": {one}, "a": {one}}}}}')


def test_empty_answer_stops_the_run(run, monkeypatch):
    monkeypatch.setattr(Model, "said", staticmethod(lambda _: " "))
    with pytest.raises(guard.Spoiled, match="empty answer"):
        run()


def test_missing_answer_stops_the_run(run, monkeypatch):
    keep = answers.keep
    monkeypatch.setattr(answers, "keep", lambda rows, *rest: keep(rows[1:], *rest))
    with pytest.raises(guard.Spoiled, match="1 answers are missing"):
        run()


def test_showing_what_was_forgotten_or_too_much_stops_the_run():
    one = types.SimpleNamespace(kept={1, 2})
    guard.showed({1, 2}, one, 40, 40, "a")
    with pytest.raises(guard.Spoiled, match="no longer had"):
        guard.showed({1, 3}, one, 40, 40, "a")
    with pytest.raises(guard.Spoiled, match="its limit is 40"):
        guard.showed({1}, one, 41, 40, "a")


@pytest.mark.parametrize("lose", ["a line", "a file", "a change"])
def test_judges_stop_when_answers_are_not_what_was_made(run, monkeypatch, tmp_path, lose):
    work = run()
    path = work / "tuning" / "pieces-common0.05-40.jsonl"
    if lose == "a line":
        path.write_text("".join(path.read_text().splitlines(keepends=True)[1:]))
    elif lose == "a file":
        path.unlink()
    else:
        path.write_text(path.read_text().replace('"question": 0', '"question": 1', 1))
    with pytest.raises(guard.Spoiled):
        claude.batches("data", "tuning", work, tmp_path / "batches", together=True)
    monkeypatch.setattr(sys, "argv", ["judge.py", "data", str(work), "url", "name", "tuning"])
    with pytest.raises(guard.Spoiled):
        judge.main()


def test_unclear_verdict_stops_the_scores(tmp_path):
    item, other = ("q", "c", "a"), ("q", "c", "b")
    one = judge.Judge("url", "name", tmp_path / "judged.jsonl")
    one.ask = lambda it: {"key": it[2], "question": "q", "correct": "c", "answer": it[2], "said": "", "verdict": "right" if it == item else None}
    with pytest.raises(guard.Spoiled, match="1 answers have no clear verdict"):
        one.judge({item, other})


def test_verdict_for_another_answer_stops_the_scores(tmp_path):
    (tmp_path / "batch-00.jsonl").write_text('{"id": "a"}\n{"id": "b"}\n')
    (tmp_path / "batch-00.txt").write_text("a right\n")
    with pytest.raises(guard.Spoiled, match="other ids"):
        claude.collect(tmp_path, tmp_path / "verdicts.json")


HEAD = "version,conversation,question,unanswerable,right,wrong,incomplete\n"


@pytest.mark.parametrize("rows", ["a,0,0,0,1,0,0\na,0,1,0,1,0,0\nb,0,0,0,1,0,0\n",
                                  "a,0,0,0,1,0,0\na,0,0,0,1,0,0\n", "a,0,0,0,1,1,0\n", ""])
def test_scores_that_cannot_be_compared_are_refused(tmp_path, rows):
    (tmp_path / "raw.csv").write_text(HEAD + rows)
    with pytest.raises(guard.Spoiled):
        guard.scored(tmp_path / "raw.csv")


ASIDE = "kept", "words lost", "piece lost", "never said"  # made situations, each with questions of its own


@pytest.mark.parametrize("path", sorted(HERE.parent.glob("*/raw/*.csv")), ids=lambda path: f"{path.parts[-3]}/{path.name}")
def test_published_scores_can_be_compared(path):
    if path.open().readline().startswith("version,conversation,question,unanswerable"):
        guard.scored(path, ASIDE)


if __name__ == "__main__":
    PROGRAM = str(Path(sys.argv[1]).resolve())
    sys.modules["test_guard"] = sys.modules["__main__"]
    sys.exit(pytest.main([str(Path(__file__)), "-q", "-x", "-p", "no:cacheprovider", *sys.argv[2:]]))
