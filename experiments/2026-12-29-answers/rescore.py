# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy==2.6.0", "snowballstemmer==3.0.1"]
# ///
"""Makes the scores and their ranges again from a file with every question's verdicts.

usage: uv run rescore.py <raw/….csv> [<version> <version to compare with>]…

Without versions, it prints every score. No model or data set is needed.
"""
import csv
import sys

import numpy as np

from judge import difference


def main():
    scores = {}
    with open(sys.argv[1], newline="") as file:
        for row in csv.DictReader(file):
            scores.setdefault(row["version"], []).append(
                [float(row[key]) for key in ("conversation", "question", "unanswerable", "right", "wrong")])
    scores = {name: np.array(sorted(rows)) for name, rows in scores.items()}
    for new, old in zip(sys.argv[2::2], sys.argv[3::2]):
        a, b = scores[new], scores[old]
        assert (a[:, :3] == b[:, :3]).all(), "not the same questions"
        some = a[:, 2] == 0
        for name, chosen, column in (("right", some, 3), ("wrong", some | True, 4), ("wrong, no answer", ~some, 4)):
            if chosen.any():
                mean, low, high = difference(a[chosen, column], b[chosen, column], a[chosen, 0])
                print(f"{new} - {old}  {name:16} {mean:+5.1f} [{low:+.1f}, {high:+.1f}]")
    if len(sys.argv) == 2:
        for name, rows in scores.items():
            some = rows[:, 2] == 0
            print(f"{name:36} right {100 * rows[some, 3].mean():5.1f}%  wrong {100 * rows[:, 4].mean():5.1f}%")


if __name__ == "__main__":
    main()
