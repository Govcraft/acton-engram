# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy==2.6.0", "pyarrow==27.0.0", "tokenizers==0.22.1"]
# ///
"""Checks after a run that the published scores are what the judge said about the saved answers. No model runs.

usage: uv run verdicts.py <data file or folder> <part> <folder with the answers> <verdicts> <raw/….csv> <Gemma's tokenizer.json>

The verdicts are judged-<part>.jsonl, as judge.py keeps them, or the file from claude.py. This has its own
code for joining and scoring, and shares only the loader of the data set with the test. It also counts what
the scores could hide: answers without a verdict, empty answers, answers cut off at the limit of 200 tokens,
and refusals in other words than the fixed sentence. It prints numbers only, never any text.
"""
import collections
import csv
import hashlib
import json
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "2026-12-29-answers"))
from data import load  # noqa: E402

LIMIT = 200
REFUSAL = re.compile(r"(memory|conversation|text)s? (does|do|did)(n't| not)|not (mention|specif|stat|provid)\w*|"
                     r"\bno (information|mention|record)|n't (say|know|mention|specify)|\bunknown\b|\bunspecified\b")


def main():
    data, part, folder, verdicts, scores, tokenizer = sys.argv[1:7]
    from tokenizers import Tokenizer

    encoder = Tokenizer.from_file(tokenizer)
    conversations = load(Path(data), part)
    by_claude = not verdicts.endswith(".jsonl")
    if by_claude:
        said = json.loads(Path(verdicts).read_text())["verdicts"]
    else:
        said = {}
        for one in map(json.loads, Path(verdicts).read_text().splitlines()):
            said[one["question"], one["correct"], one["answer"]] = one["verdict"]
    published = collections.defaultdict(dict)
    with open(scores, newline="") as file:
        for row in csv.DictReader(file):
            key = row["conversation"], row["question"]
            assert key not in published[row["version"]], "a row is there twice"
            published[row["version"]][key] = row
    bad, unread = 0, set(published)
    for path in sorted(Path(folder).glob("*.jsonl")):
        found, theirs = collections.Counter(), published.get(path.stem)
        if theirs is None:
            print(f"  no scores for {path.stem}")
            continue
        unread.discard(path.stem)
        rows = [json.loads(line) for line in path.read_text().splitlines()]
        found["rows differ"] = abs(len(rows) - len(theirs)) + sum((str(r["conversation"]), str(r["question"])) not in theirs for r in rows)
        for row in rows:
            question = conversations[row["conversation"]]["questions"][row["question"]]
            answer, score = row["answer"], theirs[str(row["conversation"]), str(row["question"])]
            plain = answer.lower().replace("’", "'").strip(' "')
            fixed = plain.startswith("the memory doesn't say")
            other = not fixed and bool(REFUSAL.search(plain))
            found["empty"] += not answer
            found["cut off"] += len(encoder.encode(answer, add_special_tokens=False).ids) >= LIMIT - 1
            item = question["text"], question["answer"], answer
            verdict = said.get(hashlib.sha256(json.dumps(item).encode()).hexdigest()[:12] if by_claude else item, "missing")
            refused = score["said"] == "0" if by_claude else fixed
            if by_claude:
                found["refusals this script reads otherwise"] += refused != (fixed or other or not answer)
            if question["unanswerable"]:
                right = 0 if by_claude else int(refused)
                want = {"right": right, "wrong": int(not refused), "incomplete": 0}
                found["invented by refusing in other words"] += other and not refused
            elif refused:
                want = {"right": 0, "wrong": 0, "incomplete": 0}
            else:
                found["no verdict"] += verdict in (None, "missing")
                found["wrong by refusing in other words"] += other and verdict not in ("right", "incomplete")
                want = {"right": int(verdict == "right"), "incomplete": int(str(verdict).startswith("incomplete")),
                        "wrong": int(verdict not in ("right", "incomplete", "incomplete-lost"))}
            if by_claude and "main" in score:
                want["main"] = int(not refused and not question["unanswerable"] and verdict in ("right", "incomplete", "detail"))
            found["scores differ"] += any(float(score[key]) != value for key, value in want.items())
            found["tokens differ"] += "tokens" in score and float(score["tokens"]) != row["tokens"]
            found["not answerable differs"] += int(score["unanswerable"]) != int(question["unanswerable"])
        problem = any(found[key] for key in ("rows differ", "scores differ", "no verdict", "tokens differ", "not answerable differs"))
        bad += problem
        print(f"  {'BAD ' if problem else 'fine'} {path.stem}: {len(rows)} answers {dict(+found) or ''}")
    print(f"{bad} files don't fit; versions with scores but no answers here: {sorted(unread) or 'none'}")
    return bad > 0


if __name__ == "__main__":
    sys.exit(main())
