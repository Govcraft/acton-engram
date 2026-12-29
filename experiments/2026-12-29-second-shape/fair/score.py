# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy==2.6.0", "snowballstemmer==3.0.1"]
# ///
"""The fair test on LongMemEval-S: every version of settings.json, scored once.

usage: uv run score.py <work folder of prepare.py> <engram-replay program> [--rehearse]

A rehearsal uses random embeddings and random needed messages, so it shows that
everything runs without showing a score.
"""
import collections
import csv
import json
import math
import subprocess
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "2026-12-28-associations"))
import associations as first  # noqa: E402

BUDGETS = (500, 200)
MOST_DETAILS = 63  # what an engram can hold; a longer one becomes several with the same gist
RIVAL = "similarity-plus-keywords"  # the comparison that counts
MEASURES = {
    "all but preferences": lambda kind: kind != "single-session-preference",
    "preferences": lambda kind: kind == "single-session-preference",
}


def write(work, share, vectors, rehearse):
    """The memories as engram-replay reads them, with `share` of each embedding
    made of keywords. Each memory counts for itself how rare a word is."""
    found = json.loads((work / "memories.json").read_text())
    tokens = json.loads((work / "tokens.json").read_text())
    texts = json.loads((work / "texts.json").read_text())
    rows = {text: row for row, text in enumerate(texts)}
    prompt = next(m for m in first.models.MODELS if m.name == "harrier-0.6b").query_prompts["memory"]
    name = work / f"memories-words{share}{'-rehearsal' if rehearse else ''}"
    luck, numbers, count = np.random.default_rng(0), {}, 0
    lines, stems_of = [], dict(zip(texts, first.stemmed(texts), strict=True))
    with name.with_suffix(name.suffix + ".vectors").open("wb") as out, \
            name.with_suffix(name.suffix + ".terms").open("w") as terms:
        for group, memory in enumerate(found):
            stored = [t for e in memory["engrams"] for t in (e["gist"], *(d for _, d in e["details"]))]
            here = list(dict.fromkeys(stored))
            asked = first.stemmed([memory["question"]])[0]
            stems = [*(stems_of[text] for text in here), asked]
            rarity = first.rare_stems([stems_of[text] for text in stored])
            meaning = vectors[[*(rows[text] for text in here), rows[prompt + memory["question"]]]]
            both = meaning * math.sqrt(1 - share)
            if share:
                both = np.hstack([both, first.keywords(stems, rarity) * math.sqrt(share)])
            both.astype("<f4").tofile(out)
            for stem in stems:
                terms.write(" ".join(str(numbers.setdefault(s, len(numbers))) for s in stem) + "\n")
            at = {text: count + place for place, text in enumerate(here)}
            lines.append(f"U {group}")
            for engram in memory["engrams"]:
                details = engram["details"]
                for start in range(0, len(details), MOST_DETAILS):
                    lines += ["S 0 0", f"G {tokens[engram['gist']]} {at[engram['gist']]}"]
                    some = details[start : start + MOST_DETAILS]
                    lines += [f"F {message} {tokens[text]} {at[text]}" for message, text in some]
            lines.append(f"Q {count + len(here)}")
            needed = memory["needed"]
            if rehearse:
                last = memory["engrams"][-1]["details"][-1][0]
                needed = sorted(luck.choice(last + 1, len(needed), replace=False))
            lines += [f"N {message} 0 0" for message in needed]
            count += len(stems)
    name.with_suffix(name.suffix + ".events").write_text(
        "\n".join([f"D {both.shape[1]}", *lines]) + "\n")
    return name, [memory["kind"] for memory in found]


def play(program, name, versions):
    out = name.with_suffix(name.suffix + ".csv")
    command = [program, "--out", str(out), "--recording"]
    command += [str(name.with_suffix(name.suffix + end)) for end in (".events", ".vectors", ".terms")]
    for budget in BUDGETS:
        command += ["--budget", str(budget)]
    for version, settings in versions.items():
        command += ["--version-of", f"{version} {settings}"]
    subprocess.run(command, check=True)
    shares = collections.defaultdict(dict)
    for row in csv.DictReader(out.open()):
        # One question for each memory, so any share above 0 means that something
        # needed was found.
        shares[row["version"], int(row["budget"])][int(row["group"])] = float(row["share"])
    return {key: np.array([one[g] for g in sorted(one)]) for key, one in shares.items()}


def main():
    work, program = Path(sys.argv[1]), sys.argv[2]
    rehearse = "--rehearse" in sys.argv
    settings = json.loads((HERE / "settings.json").read_text())["longmemeval"]
    texts = json.loads((work / "texts.json").read_text())
    if rehearse:
        vectors = first.models.unit(np.random.default_rng(1).normal(size=(len(texts), 64)).astype("f4"))
    else:
        vectors = np.vstack([np.load(shard) for shard in sorted(work.glob("vectors-*.npy"))])
    assert len(vectors) == len(texts), "prepare.py hasn't finished"
    found = {}
    for share in sorted({one["words"] for one in settings.values()}):
        name, kinds = write(work, share, vectors, rehearse)
        some = {v: one["settings"] for v, one in settings.items() if one["words"] == share}
        found |= play(program, name, some)
    kinds = np.array(kinds)
    for measure, fits in MEASURES.items():
        some = np.array([fits(kind) for kind in kinds])
        for budget in BUDGETS:
            count = some.sum()
            places = np.random.default_rng(0).integers(count, size=(10_000, count))
            for counted in ("share of what was needed", "anything needed at all"):
                scores = {
                    version: (lambda s: s if counted.startswith("share") else (s > 0).astype(float))(
                        found[version, budget][some])
                    for version in settings
                }
                print(f"\n{measure}, {budget} tokens, {count} questions: {counted}")
                for version, other in scores.items():
                    line = f"  {version:36} {100 * other.mean():5.1f}%"
                    if version != "crate":
                        gain = 100 * (scores["crate"] - other)
                        low, high = np.quantile(gain[places].mean(axis=1), [0.025, 0.975])
                        main_one = " *" if version == RIVAL else ""
                        line += f"   the crate finds {gain.mean():+.1f} [{low:+.1f}, {high:+.1f}]{main_one}"
                    print(line)
    print("\nby kind, 500 tokens: the crate, and similarity plus keywords")
    for kind in sorted(set(kinds)):
        one = kinds == kind
        print(f"  {kind:28} {one.sum():4} {100 * found['crate', 500][one].mean():5.1f}%"
              f" {100 * found[RIVAL, 500][one].mean():5.1f}%")


if __name__ == "__main__":
    main()
