"""Lets Claude judge answers without knowing which version they came from.

usage: python claude.py batches <locomo10.json> <part> <work folder> <new folder>
       python claude.py collect <folder with the batches> <verdicts file>

`batches` writes every different answer of the test once, in a random order, and a
second and a third reading of some of them, for the same and for another model. `collect` joins the verdicts, which are in files named
like the batches but ending in .txt, and checks that none is missing. The folders have
LoCoMo's text in them, so keep them out of the repository.
"""
import hashlib
import json
import random
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "2026-12-29-answers")]

SIZE = 250
QUESTIONS = 400
VERDICTS = ("right", "incomplete", "incomplete-lost", "detail", "wrong")


def name_of(question, correct, answer):
    return hashlib.sha256(json.dumps([question, correct, answer]).encode()).hexdigest()[:12]


def drawn(conversations):
    """The questions of part 2 that are judged, as (conversation, question)."""
    every = [(number, place) for number, one in enumerate(conversations)
             for place, question in enumerate(one["questions"]) if not question["unanswerable"]]
    return set(random.Random(0).sample(every, min(QUESTIONS, len(every))))


def batches(data, part, work, out):
    from data import load
    from judge import says_unknown

    conversations = load(data, part)
    chosen, items = drawn(conversations), {}
    rows = [json.loads(line) for line in (work / f"filled-{part}.jsonl").read_text().splitlines()]
    for path in sorted((work / part).glob("*.jsonl")):
        rows += [row for row in map(json.loads, path.read_text().splitlines())
                 if (row["conversation"], row["question"]) in chosen]
    for row in rows:
        question = conversations[row["conversation"]]["questions"][row["question"]]
        if row["answer"] and not question["unanswerable"] and not says_unknown(row["answer"]):
            item = question["text"], question["answer"], row["answer"]
            items[name_of(*item)] = item
    out.mkdir(parents=True)
    names = sorted(items)
    random.Random(1).shuffle(names)
    again = random.Random(2).sample(names, min(SIZE, len(names)))
    parts = [(f"batch-{at // SIZE:02}", names[at:at + SIZE]) for at in range(0, len(names), SIZE)]
    parts += [("again", again), ("other", again)]
    for file, some in parts:
        (out / f"{file}.jsonl").write_text("".join(
            json.dumps(dict(zip(("id", "question", "true", "said"), (name, *items[name]))), ensure_ascii=False) + "\n"
            for name in some))
    print(f"{len(names)} different answers in {len(parts) - 2} batches, and {len(again)} again")


def collect(folder, out):
    found, again, other = {}, {}, {}
    for path in sorted(folder.glob("*.jsonl")):
        names = [json.loads(line)["id"] for line in path.read_text().splitlines()]
        said = [line.split() for line in path.with_suffix(".txt").read_text().splitlines() if line.strip()]
        assert [name for name, _ in said] == names, f"{path.stem}: other ids than in the batch"
        assert all(verdict in VERDICTS for _, verdict in said), f"{path.stem}: an unknown verdict"
        {"again": again, "other": other}.get(path.stem, found).update(map(tuple, said))
    out.write_text(json.dumps({"verdicts": found, "again": again, "other": other}, indent=0) + "\n")
    print(f"{len(found)} verdicts, and the same one for {sum(found[name] == said for name, said in again.items())} of {len(again)} again")


if __name__ == "__main__":
    if sys.argv[1] == "batches":
        batches(Path(sys.argv[2]), sys.argv[3], Path(sys.argv[4]), Path(sys.argv[5]))
    else:
        collect(Path(sys.argv[2]), Path(sys.argv[3]))
