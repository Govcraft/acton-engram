"""Lets Claude judge answers without knowing which version they came from.

usage: python claude.py batches <data file or folder> <part> <work folder> <new folder> [together]
       python claude.py judge <folder with the batches>
       python claude.py collect <folder with the batches> <verdicts file>

`batches` writes every different answer of the test once, in a random order, and a
second and a third reading of some of them, for the same and for another model. With
`together`, all answers to one question are in the same batch, next to each other, and
every question that was asked is judged (added after this experiment). `judge`
gives each batch without verdicts to a new call of Claude Code, which knows nothing but
judging.md, and logs the model that answered. Without a call that fits, it can be started
again. `collect` joins the verdicts, which are in files named
like the batches but ending in .txt, and checks that none is missing. The folders have
the conversations' text in them, so keep them out of the repository.
"""
import hashlib
import json
import random
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "2026-12-29-answers")]

from data import drawn, load  # noqa: E402
from guard import Made, Spoiled  # noqa: E402

SIZE = 250
QUESTIONS = 400
VERDICTS = ("right", "incomplete", "incomplete-lost", "detail", "wrong")


def name_of(question, correct, answer):
    return hashlib.sha256(json.dumps([question, correct, answer]).encode()).hexdigest()[:12]


def refused(answer):
    """Whether it says that the memory doesn't say, in any of the ways that we saw in the tuning part."""
    plain = answer.lower().replace("’", "'")
    return bool(re.search(r"\b(memory|conversation|text) (doesn't|does not|didn't|did not) |"
                          r"\b(do|does|did)(n't| not) (\w+ )?(say|mention|describe|specify|state|tell)\b|"
                          r"\bnot have (enough |any |the |that )*information\b|\bno (information|mention|record)\b|"
                          r"\bnot (mentioned|specified|stated|provided|given)\b|\bunspecified\b|"
                          r"\bi (don't|do not|can't|cannot) (know|remember|recall)\b|^unknown\b", plain))


def denies(answer):
    """Whether it says that something isn't so or didn't happen."""
    plain = answer.lower().replace("’", "'")
    return bool(re.search(r"n't\b|\b(not|never|nobody|no one|none|nothing|neither)\b|^no\b", plain))


def joined(names, group_of):
    """Batches in which the names of one group stay together: groups in a random order, and names within them."""
    groups, found = {}, [[]]
    for name in names:  # they are in a random order already
        groups.setdefault(group_of[name], []).append(name)
    for some in groups.values():
        if found[-1] and len(found[-1]) + len(some) > SIZE:
            found.append([])
        found[-1] += some
    return found


def batches(data, part, work, out, together=False):
    conversations = load(data, part)
    chosen, items, group_of = drawn(conversations, QUESTIONS), {}, {}
    filled = work / f"filled-{part}.jsonl"  # a later test has no such part
    rows = [json.loads(line) for line in filled.read_text().splitlines()] if filled.exists() else []
    for some in Made(work, part).answers().values():
        rows += [row for row in some if together or (row["conversation"], row["question"]) in chosen]
    for row in rows:
        question = conversations[row["conversation"]]["questions"][row["question"]]
        if row["answer"] and not question["unanswerable"] and not refused(row["answer"]):
            item = question["text"], question["answer"], row["answer"]
            items[name_of(*item)] = item
            group_of[name_of(*item)] = item[:2]
    out.mkdir(parents=True)
    names = sorted(items)
    random.Random(1).shuffle(names)
    again = random.Random(2).sample(names, min(SIZE, len(names)))
    split = joined(names, group_of) if together else [names[at:at + SIZE] for at in range(0, len(names), SIZE)]
    parts = [(f"batch-{number:02}", some) for number, some in enumerate(split)]
    parts += [("again", again), ("other", again)]
    for file, some in parts:
        (out / f"{file}.jsonl").write_text("".join(
            json.dumps(dict(zip(("id", "question", "true", "said"), (name, *items[name]))), ensure_ascii=False) + "\n"
            for name in some))
    print(f"{len(names)} different answers in {len(parts) - 2} batches, and {len(again)} again")


def verdicts_of(text, names):
    """The lines of a reply, or nothing if it doesn't have one verdict for each id, in order."""
    said = [line.split() for line in text.strip().splitlines() if line.strip()]
    fits = [one[0] for one in said] == names and all(len(one) == 2 and one[1] in VERDICTS for one in said)
    return "".join(f"{name} {verdict}\n" for name, verdict in said) if fits else None


def judge(path):
    model = "claude-opus-5-6" if path.stem == "other" else "claude-sonnet-5-6"
    lines = path.read_text()
    names = [json.loads(line)["id"] for line in lines.splitlines()]
    command = ["claude", "-p", "--model", model, "--safe-mode", "--strict-mcp-config", "--tools", "",
               "--no-session-persistence", "--output-format", "json", "--system-prompt", (HERE / "judging.md").read_text()]
    for attempt in range(3):
        with tempfile.TemporaryDirectory() as empty:
            done = subprocess.run(command, input=lines, capture_output=True, text=True, cwd=empty, check=True)
        reply = json.loads(done.stdout)
        if model not in reply["modelUsage"]:
            raise Spoiled(f"{path.stem} was read by {sorted(reply['modelUsage'])}, not by {model}")
        found = verdicts_of(reply["result"], names)
        with (path.parent / "log.txt").open("a") as log:
            log.write(json.dumps({"batch": path.stem, "attempt": attempt, "fits": bool(found),
                                  "models": sorted(reply["modelUsage"])}) + "\n")
        if found:
            path.with_suffix(".txt").write_text(found)
            return f"{path.stem}: {len(names)} verdicts"
    return f"{path.stem}: no reply that fits"


def collect(folder, out):
    found, again, other = {}, {}, {}
    for path in sorted(folder.glob("*.jsonl")):
        names = [json.loads(line)["id"] for line in path.read_text().splitlines()]
        said = [line.split() for line in path.with_suffix(".txt").read_text().splitlines() if line.strip()]
        if [name for name, _ in said] != names:
            raise Spoiled(f"{path.stem}: other ids than in the batch")
        if not all(verdict in VERDICTS for _, verdict in said):
            raise Spoiled(f"{path.stem}: an unknown verdict")
        {"again": again, "other": other}.get(path.stem, found).update(map(tuple, said))
    out.write_text(json.dumps({"verdicts": found, "again": again, "other": other}, indent=0) + "\n")
    print(f"{len(found)} verdicts, and the same one for {sum(found[name] == said for name, said in again.items())} of {len(again)} again")


if __name__ == "__main__":
    if sys.argv[1] == "batches":
        batches(Path(sys.argv[2]), sys.argv[3], Path(sys.argv[4]), Path(sys.argv[5]), sys.argv[6:] == ["together"])
    elif sys.argv[1] == "judge":
        waiting = [path for path in sorted(Path(sys.argv[2]).glob("*.jsonl")) if not path.with_suffix(".txt").exists()]
        with ThreadPoolExecutor(4) as pool:
            for said in pool.map(judge, waiting):
                print(said, flush=True)
    else:
        collect(Path(sys.argv[2]), Path(sys.argv[3]))
