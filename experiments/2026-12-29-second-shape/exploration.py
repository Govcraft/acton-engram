"""Two looks at the first test's data, from before the plan's versions were fixed:
what makes the published recipe good, and what a match should be judged against.

    python exploration.py --work FOLDER    (the folder of the first test)
"""

import argparse
import json
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).parents[1] / "2026-12-28-associations"))
import associations as a  # noqa: E402

RIVALS = 50


def recipe_apart(work):
    settings = json.loads((a.HERE / "settings.json").read_text())["wildchat"]["versions"]
    match = a.fit(work, "wildchat-tuning")

    def show(versions, words=0):
        rows = a.run(work, "wildchat-tuning", versions, a.BUDGETS["wildchat"], words)
        for version in versions:
            scores = (a.score("wildchat-tuning", rows[version, b]) for b in a.BUDGETS["wildchat"])
            print(f"  {version}: " + " ".join(f"{s:.1f}" for s in scores))

    print("WildChat's tuning part, 120 and 50 tokens:")
    show({
        "plain": settings["plain"],
        "recipe": settings["recipe"],
        "recipe-without-half-lives": f"recipe {match} least=0",
    })
    for share in (0.25, 0.5):
        show({f"plain-keywords-{share}": f"plain {a.fit(work, 'wildchat-tuning', share)} thrift=1"}, share)


def cases(work, name):
    """The similarity of every stored detail to each cue, and which were needed."""
    lines = (work / f"{name}.events").read_text().splitlines()
    vectors = np.memmap(work / f"{name}.vectors", "<f4", "r").reshape(-1, int(lines[0].split()[1]))
    details, new, cue, needed, asked = {}, {}, None, set(), False
    for line in [*lines[1:], "U 0"]:
        kind, *rest = line.split()
        if kind in "UMSQ":
            if cue is not None and len(details) >= 10 and needed & details.keys():
                rows = list(details.values())
                yield vectors[rows] @ vectors[cue], np.array([place in needed for place in details])
            details, new, needed = details | new, {}, set()
            cue, asked = int(rest[-1]) if kind in "MQ" else None, kind == "Q"
            if kind == "U":
                details = {}
        elif kind in "NF":
            if not asked:
                new[int(rest[0])] = int(rest[2])
            if kind == "N":
                needed.add(int(rest[0]))


def against(some):
    return lambda alike: (alike - some(alike).mean()) / (some(alike).std() + 1e-6)


def judged(work):
    ways = {
        "similarity": lambda alike: alike,
        "against all": against(lambda alike: alike),
        "below the best": lambda alike: alike - alike.max(),
        f"against the {RIVALS} most similar": against(lambda alike: np.sort(alike)[-RIVALS:]),
        "rank": lambda alike: -np.argsort(np.argsort(-alike, kind="stable")).astype(float),
    }
    cuts = {}
    for name in ("locomo-tuning", "wildchat-tuning", "locomo-test", "plus", "stories-related"):
        found = list(cases(work, name))
        print(f"\n{name}, {len(found)} cues, found and wrong at the cut-off from LoCoMo's tuning part:")
        for way, judge in ways.items():
            scored = [(judge(alike), needed) for alike, needed in found]
            if way not in cuts:
                wrong = np.sort(np.concatenate([x[~needed] for x, needed in scored]))[::-1]
                cuts[way] = wrong[2 * len(scored)]
            share = np.mean([(x[needed] > cuts[way]).mean() for x, needed in scored])
            wrong = np.mean([(x[~needed] > cuts[way]).sum() for x, needed in scored])
            print(f"  {way}: {100 * share:.1f} found, {wrong:.1f} wrong")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--work", type=Path, required=True)
    work = parser.parse_args().work
    recipe_apart(work)
    judged(work)
