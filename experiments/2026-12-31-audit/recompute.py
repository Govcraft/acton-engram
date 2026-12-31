# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy==2.6.0"]
# ///
"""Works out every main figure of the write-ups again from the raw scores, and compares them.

usage: uv run recompute.py            prints every figure, and fails if one doesn't match
       uv run recompute.py --all      also prints the shares of every version

It shares no code with the scripts that made the figures: it has its own reading, its own bootstrap over
conversations and then questions, and its own exact sign-flip test. A mean has to match to the last digit
that is published. The ends of a range come from random drawings, so they may differ by up to 0.6 points.
"""
import collections
import csv
import itertools
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parents[1]
LIMITS = (60, 120, 300, 600, 1200)
NEAR = 0.6

BEAM, LOCOMO, LONG = "2026-12-30-beam/raw/beam.csv", "2026-12-29-answers/raw/test.csv", "2026-12-29-answers/raw/longmemeval.csv"
FILL, LOOP = "2026-12-31-filling-in/raw/test.csv", "2026-12-31-emergent-loop/raw/longmemeval.csv"
SHORT, REAL = "2026-12-31-shorter-details/raw/tuning.csv", "2026-12-31-audit/raw/realtalk-first-run.csv"
CUT = "2026-12-30-forgetting/raw/"
ITSELF, SO_FAR, PIECES = "crate-itself-keep50", "whole-messages-so-far-keep50", "pieces-so-far-keep50"

# file, version, other version, what, published change, its range, and p where one is published.
# "*" stands for the mean over the five limits.
AGAIN, SECOND = "2026-12-31-shorter-details/raw/tuning-repeat.csv", "2026-12-31-new-people/raw/second-round.csv"
CHANGES = [
    (LOCOMO, "crate-300", "whole-messages-300", "right", 0.7, -2.8, 4.0, 0.67),
    (LOCOMO, "crate-300", "whole-messages-300", "wrong", 0.9, -1.0, 2.9, None),
    (LOCOMO, "crate-120", "whole-messages-120", "right", 8.6, 5.0, 12.2, None),
    (LONG, "crate-300", "whole-messages-300", "right", 10.9, 6.2, 15.9, 0.00001),
    (LONG, "crate-300", "whole-messages-300", "wrong", -2.7, -6.0, 0.7, None),
    (BEAM, "crate-keep50-300", "whole-messages-keep50-300", "right", 5.4, 1.4, 9.6, 0.0012),
    (BEAM, "crate-keep50-300", "whole-messages-keep50-300", "wrong", 0.0, -3.6, 3.6, None),
    (BEAM, "crate-keep50-300", "whole-messages-keep50-300", "invented", 4.7, -0.6, 10.5, 0.08),
    (BEAM, "crate-itself-keep50-300", "whole-messages-keep50-300", "right", 10.8, 6.4, 15.4, None),
    (BEAM, "crate-keep50-300", "pieces-keep50-300", "right", 3.3, 0.2, 6.6, None),
    (BEAM, "crate-keep50-300", "whole-messages-300", "right", -7.3, -12.4, -2.3, None),
    (BEAM, "crate-300", "whole-messages-300", "right", 3.7, -0.4, 7.9, None),
    (BEAM, "crate-300", "pieces-300", "right", 4.9, 0.9, 8.7, None),
    (FILL, f"{ITSELF}-*", f"{SO_FAR}-*", "main", 13.2, 8.5, 18.6, 0.016),
    (FILL, f"{ITSELF}-*", f"{SO_FAR}-*", "right", 11.8, 7.5, 16.4, 0.016),
    (FILL, f"{ITSELF}-*", f"{SO_FAR}-*", "wrong", -9.0, -13.3, -4.7, 0.016),
    (FILL, f"{ITSELF}-*", f"{PIECES}-*", "main", 3.2, 0.8, 5.5, 0.031),
    (FILL, f"{ITSELF}-*", f"{PIECES}-*", "right", 2.7, 0.5, 5.0, 0.016),
    (FILL, f"{ITSELF}-*", "whole-messages-*", "main", 2.4, -1.3, 5.7, 0.12),
    (FILL, f"{ITSELF}-*", "whole-messages-*", "right", 1.2, -3.4, 5.7, 0.81),
    (LOOP, "loop-300", "crate-300", "right", 0.0, -3.1, 3.1, None),
    (LOOP, "loop-300", "whole-messages-300", "right", 12.0, 7.3, 16.7, None),
    (LOOP, "loop-300", "pieces-300", "right", 1.3, -2.6, 5.2, None),
    (CUT + "forgetting-tuning.csv", "crate-keep50-300", "whole-messages-keep50-300", "right", 10.9, 3.1, 19.7, None),
    (CUT + "forgetting-tuning.csv", "crate-keep25-300", "whole-messages-keep25-300", "right", 10.6, 4.8, 20.4, None),
    (CUT + "forgetting-tuning-3.csv", "crate-itself-keep50-300", "whole-messages-keep50-300", "right", 11.2, 6.1, 16.2, None),
    (REAL, f"{ITSELF}-common0.05-*", f"{SO_FAR}-common0.05-*", "right", 0.7, -3.0, 4.6, 0.66),
    (REAL, f"{ITSELF}-common0.05-*", f"{SO_FAR}-common0.05-*", "main", 1.2, -2.9, 5.8, 0.53),
    (REAL, f"{ITSELF}-common0.05-*", f"{SO_FAR}-common0.05-*", "wrong", 0.5, -3.8, 4.8, 0.81),
    (REAL, f"{ITSELF}-common0.05-*", "whole-messages-*", "right", -4.1, -8.1, -0.4, 0.039),
    (REAL, f"{ITSELF}-common0.05-60", f"{SO_FAR}-common0.05-60", "right", 9.0, 3.8, 14.8, 0.0039),
    (REAL, f"{ITSELF}-300", f"{SO_FAR}-300", "wrong", 6.8, 0.2, 13.2, 0.039),
    # First worked out here, for the corrected write-up.
    (SHORT, f"{ITSELF}-common0.1-120+300", f"{ITSELF}-120+300", "right", 0.0, -3.0, 3.1, None),
    (SHORT, f"{SO_FAR}-common0.1-120+300", f"{SO_FAR}-120+300", "right", 4.3, 1.4, 7.6, None),
    (SHORT, f"{SO_FAR}-common0.1-120+300", f"{SO_FAR}-120+300", "main", 6.0, 2.6, 9.6, None),
    (SHORT, f"{ITSELF}-common0.1-120+300", f"{SO_FAR}-common0.1-120+300", "right", 7.7, 1.0, 14.5, None),
    (SHORT, f"{ITSELF}-120+300", f"{SO_FAR}-120+300", "right", 11.9, 4.2, 20.1, None),
    (SECOND, f"{ITSELF}-common0.05-*", f"{PIECES}-common0.05-*", "right", -0.7, -3.1, 1.6, 0.484),
    (SECOND, f"{ITSELF}-common0.05-*", f"{PIECES}-common0.05-*", "main", -2.4, -4.8, 0.2, 0.0117),
    (SECOND, f"{ITSELF}-common0.05-*", f"{PIECES}-common0.05-*", "wrong", 0.95, -1.5, 3.5, 0.273),
    (SECOND, f"{PIECES}-common0.05-*", f"{SO_FAR}-common0.05-*", "right", 1.6, -1.3, 5, 0.207),
    (SECOND, f"{PIECES}-common0.05-*", f"{SO_FAR}-common0.05-*", "main", 3.5, 0, 7.6, 0.0547),
    (SECOND, f"{PIECES}-common0.05-*", f"{SO_FAR}-common0.05-*", "wrong", -1.3, -5.2, 2.7, 0.42),
    (SECOND, f"{ITSELF}-common0.05-*", "whole-messages-*", "right", -3.95, -7.8, -0.4, 0.0352),
    (SECOND, f"{ITSELF}-common0.05-*", "whole-messages-*", "main", -2.75, -6.6, 1, 0.0781),
    (SECOND, f"{ITSELF}-common0.05-*", "whole-messages-*", "wrong", 2.55, -1.5, 6.9, 0.176),
    (SECOND, f"{ITSELF}-common0.05-*", f"{SO_FAR}-common0.05-*", "right", 0.9, -2.5, 4.8, 0.598),
    (SECOND, f"{ITSELF}-common0.05-*", f"{SO_FAR}-common0.05-*", "main", 1.1, -2.8, 5.6, 0.49),
    (SECOND, f"{ITSELF}-common0.05-*", f"{SO_FAR}-common0.05-*", "wrong", -0.35, -4.8, 4.1, 0.867),
    (SECOND, f"{ITSELF}-common0.05-60", f"{SO_FAR}-common0.05-60", "right", 8.5, 3.5, 14.5, 0.00391),
    (SECOND, f"{PIECES}-common0.05-60", f"{SO_FAR}-common0.05-60", "right", 6.5, 2.0, 11.2, 0.0117),
    (SECOND, f"{ITSELF}-300", f"{SO_FAR}-300", "wrong", 7.0, 0.5, 13.0, 0.0273),
    (AGAIN, f"{ITSELF}-common0.05-120+300", f"{ITSELF}-120+300", "right", 1.6, -1.8, 5.7, 0.25),
    (AGAIN, f"{SO_FAR}-common0.05-120+300", f"{SO_FAR}-120+300", "right", 10.6, 3.8, 16.2, 0.25),
    (AGAIN, f"{ITSELF}-common0.05-120+300", f"{SO_FAR}-common0.05-120+300", "right", 3.2, -1.9, 9.5, 0.5),
    (AGAIN, f"{ITSELF}-120+300", f"{SO_FAR}-120+300", "right", 12.3, 4.5, 20.7, 0.25),
]
# file, version, what, published share
SHARES = [
    (LOCOMO, "crate-300", "right", 44.4), (LOCOMO, "whole-messages-300", "right", 43.7), (LOCOMO, "crate-without-links-300", "right", 37.8),
    (LOCOMO, "pieces-300", "right", 37.7), (LOCOMO, "crate-120", "right", 32.4), (LOCOMO, "whole-messages-120", "right", 23.8),
    (LONG, "crate-300", "right", 55.7), (LONG, "whole-messages-300", "right", 44.8), (LONG, "pieces-300", "right", 54.9),
    (LONG, "crate-120", "right", 40.6), (LONG, "whole-messages-120", "right", 11.2), (LONG, "pieces-120", "right", 35.9),
    (BEAM, "crate-keep50-300", "right", 26.7), (BEAM, "whole-messages-keep50-300", "right", 21.3), (BEAM, "pieces-keep50-300", "right", 23.4),
    (BEAM, "crate-itself-keep50-300", "right", 32.2), (BEAM, "whole-messages-300", "right", 34.1), (BEAM, "crate-300", "right", 37.8),
    (BEAM, "crate-keep50-300", "invented", 15.1), (BEAM, "whole-messages-keep50-300", "invented", 10.5), (BEAM, "pieces-keep50-300", "invented", 9.9),
    (FILL, f"{ITSELF}-*", "main", 61.7), (FILL, f"{SO_FAR}-*", "main", 48.5), (FILL, f"{PIECES}-*", "main", 58.5), (FILL, "whole-messages-*", "main", 59.3),
    (FILL, f"{ITSELF}-*", "right", 44.6), (FILL, f"{SO_FAR}-*", "right", 32.9), (FILL, f"{PIECES}-*", "right", 41.9), (FILL, "whole-messages-*", "right", 43.4),
    (LOOP, "loop-300", "right", 57.3), (LOOP, "crate-300", "right", 57.3), (LOOP, "whole-messages-300", "right", 45.3),
    (CUT + "forgetting-tuning-2.csv", "crate-chance-keep50-300", "right", 26.5), (CUT + "forgetting-tuning-2.csv", "whole-messages-chance-keep50-300", "right", 27.8),
    (CUT + "forgetting-tuning-2.csv", "crate-keep50-300", "right", 49.6), (CUT + "forgetting-tuning-3.csv", "crate-itself-keep50-300", "right", 51.2),
    ("2026-12-30-finishing/raw/finishing-tuning.csv", "crate-finishing-half-300", "right", 55.8), ("2026-12-30-finishing/raw/finishing-tuning.csv", "crate-300", "right", 54.0),
    (SHORT, f"{ITSELF}-120+300", "right", 52.7), (SHORT, f"{ITSELF}-common0.1-120+300", "right", 52.7),
    (SHORT, f"{SO_FAR}-120+300", "right", 40.8), (SHORT, f"{SO_FAR}-common0.1-120+300", "right", 45.1),
    (REAL, f"{ITSELF}-common0.05-60", "right", 24.8), (REAL, f"{SO_FAR}-common0.05-60", "right", 15.8),
    (REAL, f"{ITSELF}-common0.05-1200", "right", 36.5), (REAL, f"{SO_FAR}-common0.05-1200", "right", 39.8),
    (AGAIN, f"{ITSELF}-120+300", "right", 51.7), (AGAIN, f"{ITSELF}-120+300", "main", 68.3),
    (AGAIN, f"{ITSELF}-common0.1-120+300", "right", 51.7), (AGAIN, f"{ITSELF}-common0.1-120+300", "main", 68.7),
    (AGAIN, f"{ITSELF}-common0.05-120+300", "right", 53.2), (AGAIN, f"{ITSELF}-common0.05-120+300", "main", 71.0),
    (AGAIN, f"{ITSELF}-common0.02-120+300", "right", 50.9), (AGAIN, f"{ITSELF}-common0.02-120+300", "main", 69.1),
    (AGAIN, f"{SO_FAR}-120+300", "right", 39.4), (AGAIN, f"{SO_FAR}-120+300", "main", 54.5),
    (AGAIN, f"{SO_FAR}-common0.1-120+300", "right", 43.8), (AGAIN, f"{SO_FAR}-common0.1-120+300", "main", 59.7),
    (AGAIN, f"{SO_FAR}-common0.05-120+300", "right", 50.0), (AGAIN, f"{SO_FAR}-common0.05-120+300", "main", 65.7),
    (AGAIN, f"{SO_FAR}-common0.02-120+300", "right", 46.2), (AGAIN, f"{SO_FAR}-common0.02-120+300", "main", 64.4),
    (SECOND, f"{ITSELF}-common0.05-60", "right", 24.5), (SECOND, f"{ITSELF}-common0.05-120", "right", 29), (SECOND, f"{ITSELF}-common0.05-300", "right", 33), (SECOND, f"{ITSELF}-common0.05-600", "right", 35.8), (SECOND, f"{ITSELF}-common0.05-1200", "right", 37),
    (SECOND, f"{PIECES}-common0.05-60", "right", 22.5), (SECOND, f"{PIECES}-common0.05-120", "right", 28.5), (SECOND, f"{PIECES}-common0.05-300", "right", 33.5), (SECOND, f"{PIECES}-common0.05-600", "right", 39.8), (SECOND, f"{PIECES}-common0.05-1200", "right", 38.5),
    (SECOND, f"{SO_FAR}-common0.05-60", "right", 16), (SECOND, f"{SO_FAR}-common0.05-120", "right", 26), (SECOND, f"{SO_FAR}-common0.05-300", "right", 34.2), (SECOND, f"{SO_FAR}-common0.05-600", "right", 38.5), (SECOND, f"{SO_FAR}-common0.05-1200", "right", 40),
    (SECOND, "whole-messages-60", "right", 18.8), (SECOND, "whole-messages-120", "right", 29.2), (SECOND, "whole-messages-300", "right", 38.5), (SECOND, "whole-messages-600", "right", 45.2), (SECOND, "whole-messages-1200", "right", 47.2),
]
WILD, FAIR = "2026-12-29-second-shape/learning/raw/", "2026-12-29-second-shape/fair/raw/"
# Counts without a model: files, version, other version, tokens, published shares, change and range.
FOUND = [
    ((WILD + "wildchat-few.csv", WILD + "wildchat-few-words0.5.csv"), "crate", "whole-messages", 120, 61.4, 48.4, 13.0, 11.5, 14.5),
    ((WILD + "wildchat-few.csv", WILD + "wildchat-few-words0.5.csv"), "crate", "similarity-plus-keywords", 120, 61.4, 57.9, 3.5, 2.4, 4.5),
    ((WILD + "wildchat-few.csv", WILD + "wildchat-few-words0.5.csv"), "crate", "recipe", 120, 61.4, 54.1, 7.3, 6.1, 8.5),
    ((WILD + "wildchat-tuning.csv", WILD + "wildchat-tuning-words0.5.csv"), "crate", "similarity-plus-keywords", 120, 55.0, 49.0, 6.0, 4.6, 7.6),
    ((FAIR + "wildchat-later.csv", FAIR + "wildchat-later-words0.5.csv"), "crate", "similarity-plus-keywords", 120, 48.3, 47.8, 0.5, -0.3, 1.4),
    (("2026-12-28-associations/test/wildchat-test.csv",), "fading", "recipe", 120, 34.5, 45.5, -11.0, -11.9, -10.1),
    (("2026-12-28-associations/test/wildchat-test.csv",), "strength", "use", 120, 35.9, 33.8, 2.1, 1.8, 2.5),
    (("2026-12-28-associations/test/wildchat-test.csv",), "fading", "strength", 120, 34.5, 35.9, -1.4, -1.9, -1.0),
]


def read(name):
    versions = collections.defaultdict(dict)
    with (HERE / name).open(newline="") as file:
        for row in csv.DictReader(file):
            where = int(row["conversation"]), int(row["question"])
            assert where not in versions[row["version"]], f"{name}: an answer is there twice"
            versions[row["version"]][where] = row
    return versions


def values(versions, name, what):
    """One value for each question: 0 or 1, or their mean over several limits."""
    ends = [name.replace("*", str(limit)) for limit in LIMITS] if "*" in name else [name]
    if "+" in name:
        start, last = name.rsplit("-", 1)
        ends = [f"{start}-{limit}" for limit in last.split("+")]
    column = "wrong" if what == "invented" else what
    asked = {"right": "0", "main": "0", "wrong": "01", "invented": "1"}[what]
    found = [{where: float(row[column]) for where, row in versions[end].items() if row["unanswerable"] in asked} for end in ends]
    assert found[0] and all(set(one) == set(found[0]) for one in found), f"{name}: not the same questions at every limit"
    return {where: float(np.mean([one[where] for one in found])) for where in sorted(found[0])}


def spread(groups, seed, inside=True, drawings=4000):
    dice, means = np.random.default_rng(seed), []
    for _ in range(drawings):
        some = [groups[i] for i in dice.integers(len(groups), size=len(groups))]
        means.append(np.concatenate([one[dice.integers(len(one), size=len(one))] if inside else one for one in some]).mean())
    return 100 * np.quantile(means, [0.025, 0.975])


def flip(groups, seed):
    sums = np.array([one.sum() for one in groups])
    if len(sums) <= 16:
        signs = np.array(list(itertools.product([-1, 1], repeat=len(sums))))
        return float((abs(signs @ sums) >= abs(sums.sum()) - 1e-9).mean())
    dice, extreme = np.random.default_rng(seed), 1
    for _ in range(10):
        extreme += int((abs(dice.choice([-1, 1], size=(10_000, len(sums))) @ sums) >= abs(sums.sum()) - 1e-9).sum())
    return extreme / 100_001


def people(files, version, tokens):
    found = {}
    for name in files:
        with (HERE / name).open(newline="") as file:
            for row in csv.DictReader(file):
                if (row["version"], int(row["budget"])) == (version, tokens) and int(row["needed"]) >= 5:
                    assert row["case"] not in found, "a person is there twice"
                    found[row["case"]] = int(row["found"]) / int(row["needed"])
    return found


def close(mine, published, places=1):
    return abs(mine - published) <= 0.5 * 10**-places + 1e-6


def main():
    bad, files = 0, {}

    def tell(fine, text):
        nonlocal bad
        bad += not fine
        print(("fine  " if fine else "DIFFERS ") + text)

    for name in {one[0] for one in (*CHANGES, *SHARES)}:
        files[name] = read(name)
    print("Shares, as published and as counted here")
    for name, version, what, published in SHARES:
        mine = 100 * np.mean(list(values(files[name], version, what).values()))
        tell(close(mine, published), f"{published:5.1f} {mine:6.2f}  {what:8} {version}  ({name})")
    print("\nChanges, as published and as counted here")
    for number, (name, new, old, what, change, low, high, p) in enumerate(CHANGES):
        a, b = values(files[name], new, what), values(files[name], old, what)
        assert set(a) == set(b), f"{new} and {old}: not the same questions"
        by = collections.defaultdict(list)
        for where in a:
            by[where[0]].append(a[where] - b[where])
        groups = [np.array(one) for one in by.values()]
        mine, (from_, to), chance = 100 * np.concatenate(groups).mean(), spread(groups, number), flip(groups, number)
        fine = close(mine, change) and abs(from_ - low) <= NEAR and abs(to - high) <= NEAR
        if p:
            fine &= abs(chance - p) <= max(0.1 * p, 0.0004)
        tell(fine, f"{change:+5.1f} [{low:+.1f}, {high:+.1f}]{f' p {p:g}' if p else ''} | {mine:+6.2f} [{from_:+.1f}, {to:+.1f}] p {chance:.2g}  "
                   f"{what}: {new} - {old}  ({name.split('/')[0]}, {len(groups)} conversations)")
    print("\nNeeded details found, without a model")
    for number, (some, new, old, tokens, first, second, change, low, high) in enumerate(FOUND):
        a, b = people(some, new, tokens), people(some, old, tokens)
        assert set(a) == set(b)
        mine, (from_, to) = 100 * np.mean([a[one] - b[one] for one in a]), spread([np.array([a[one] - b[one]]) for one in a], number, inside=False)
        fine = close(100 * np.mean(list(a.values())), first) and close(100 * np.mean(list(b.values())), second) and close(mine, change)
        tell(fine and abs(from_ - low) <= NEAR and abs(to - high) <= NEAR,
             f"{change:+5.1f} [{low:+.1f}, {high:+.1f}] | {mine:+6.2f} [{from_:+.1f}, {to:+.1f}]  {new} - {old}, {len(a)} people  ({some[0]})")
    if "--all" in sys.argv:
        for name, versions in sorted(files.items()):
            print(f"\n{name}")
            for version in versions:
                print(f"  {version:46}" + "".join(f" {what} {100 * np.mean(list(values(versions, version, what).values())):5.1f}"
                                                  for what in ("right", "wrong", "main") if any(what in row and row["unanswerable"] == "0" for row in versions[version].values())))
    print(f"\n{bad} figures don't match")
    return bad > 0


if __name__ == "__main__":
    sys.exit(main())
