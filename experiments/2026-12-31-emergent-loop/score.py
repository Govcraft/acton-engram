# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy==2.6.0", "pyarrow==27.0.0"]
# ///
"""Has the answers of run.py and of the earlier scripts judged alike, and scores them.

usage: uv run score.py batches <longmemeval_s_cleaned.json> <answers.jsonl> <folder of the earlier answers> <new folder>
       python ../2026-12-31-filling-in/claude.py judge <that folder>
       uv run score.py scores <longmemeval_s_cleaned.json> <answers.jsonl> <folder of the earlier answers> <that folder>

The earlier answers are crate-300.jsonl, pieces-300.jsonl and whole-messages-300.jsonl of
the test on 2026-12-29. Every different answer to a question is judged once, in a random
order, without its version. `scores` writes the verdicts to raw/, without any text, in the
form that 2026-12-29-answers/rescore.py reads.
"""
import collections
import json
import random
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "2026-12-29-answers"), str(HERE.parent / "2026-12-31-filling-in")]

from claude import name_of  # noqa: E402
from data import load  # noqa: E402
from judge import difference, says_unknown  # noqa: E402

EARLIER = ("crate-300", "whole-messages-300", "pieces-300")
SIZE = 250  # answers in a batch
AGAIN = 100  # answers that the same judge and another one read again
# judging.md has two more verdicts than this test needs.
MEANS = {"right": "right", "incomplete": "incomplete", "incomplete-lost": "incomplete", "detail": "wrong", "wrong": "wrong"}


def rows_of(path):
    rows = [json.loads(line) for line in path.read_text().splitlines()]
    return sorted(rows, key=lambda row: row["conversation"])


def versions_of(answers, earlier):
    versions = {"loop-300": rows_of(answers)} | {name: rows_of(earlier / f"{name}.jsonl") for name in EARLIER}
    asked = {name: [row["conversation"] for row in rows] for name, rows in versions.items()}
    assert len(set(map(tuple, asked.values()))) == 1, "not the same questions"
    return versions


def to_judge(conversations, versions):
    """What the judge has to read, as {id: (question, correct answer, answer)}."""
    items = {}
    for rows in versions.values():
        for row in rows:
            if not row["unanswerable"] and not says_unknown(row["answer"]):
                item = item_of(conversations, row)
                items[name_of(*item)] = item
    return items


def item_of(conversations, row):
    question = conversations[row["conversation"]]["questions"][0]
    return question["text"], question["answer"], row["answer"]


def batches(items, out):
    out.mkdir(parents=True)
    names = sorted(items)
    random.Random(1).shuffle(names)
    again = random.Random(2).sample(names, min(AGAIN, len(names)))
    parts = [(f"batch-{at // SIZE:02}", names[at:at + SIZE]) for at in range(0, len(names), SIZE)]
    for file, some in [*parts, ("again", again), ("other", again)]:
        lines = [dict(zip(("id", "question", "true", "said"), (name, *items[name]))) for name in some]
        (out / f"{file}.jsonl").write_text("".join(json.dumps(line, ensure_ascii=False) + "\n" for line in lines))
    print(f"{len(names)} different answers in {len(parts)} batches, and {len(again)} again")


def verdicts_in(path):
    return dict(line.split() for line in path.read_text().splitlines() if line.strip())


def kappa(pairs):
    """Cohen's kappa for pairs of verdicts."""
    same = sum(a == b for a, b in pairs) / len(pairs)
    first, second = (collections.Counter(side) for side in zip(*pairs))
    chance = sum(first[one] * second[one] for one in first) / len(pairs) ** 2
    return 1.0 if chance == 1 else (same - chance) / (1 - chance)


def scores(conversations, versions, items, folder):
    verdicts = {}
    for path in sorted(folder.glob("batch-*.txt")):
        verdicts |= verdicts_in(path)
    assert set(verdicts) == set(items), "a verdict is missing, or is for another answer"
    for file, who in (("again", "the same judge"), ("other", "another judge")):
        other = verdicts_in(folder / f"{file}.txt")
        print(f"kappa with {who}: {kappa([(MEANS[verdicts[name]], MEANS[said]) for name, said in other.items()]):.2f}")

    lines, found = ["version,conversation,question,unanswerable,tokens,right,wrong,incomplete"], {}
    for name, rows in versions.items():
        for row in rows:
            unknown, nobody_said = says_unknown(row["answer"]), row["unanswerable"]
            verdict = None if unknown or nobody_said else MEANS[verdicts[name_of(*item_of(conversations, row))]]
            right = unknown if nobody_said else verdict == "right"
            wrong = nobody_said and not unknown or verdict == "wrong"
            values = row["conversation"], 0, int(nobody_said), row["tokens"], int(right), int(wrong), int(verdict == "incomplete")
            lines.append(",".join([name, *map(str, values)]))
            found.setdefault(name, []).append(values)
    (HERE / "raw").mkdir(exist_ok=True)
    (HERE / "raw" / "longmemeval.csv").write_text("\n".join(lines) + "\n")

    table = {name: np.array(rows, dtype=float) for name, rows in found.items()}
    has_answer = table["loop-300"][:, 2] == 0
    for name, rows in table.items():
        print(f"{name:20} right {100 * rows[has_answer, 4].mean():5.1f}%  incomplete {100 * rows[has_answer, 6].mean():5.1f}%  "
              f"wrong {100 * rows[:, 5].mean():5.1f}%  tokens {rows[:, 3].mean():4.0f}")
    loop = table["loop-300"]
    for name in EARLIER:
        old = table[name]
        for what, some, column in (("right", has_answer, 4), ("wrong", has_answer | True, 5)):
            mean, low, high = difference(loop[some, column], old[some, column], loop[some, 0])
            print(f"loop - {name:20} {what:6} {mean:+5.1f} [{low:+.1f}, {high:+.1f}]")


def main():
    data, answers, earlier, folder = map(Path, sys.argv[2:6])
    conversations, versions = load(data, "longmemeval"), versions_of(answers, earlier)
    items = to_judge(conversations, versions)
    if sys.argv[1] == "batches":
        batches(items, folder)
    else:
        scores(conversations, versions, items, folder)


if __name__ == "__main__":
    main()
