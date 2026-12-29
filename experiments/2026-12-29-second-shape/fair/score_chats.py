# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy==2.6.0", "snowballstemmer==3.0.1"]
# ///
"""The fair test on later real chats: every version of settings.json, scored once.

usage: uv run score_chats.py <work folder> <recording> <engram-replay program> <output folder>
       [settings file]

The recording is wildchat-later. To check this script, use wildchat-tuning from
the first test's work folder, whose scores are known.
"""
import collections
import csv
import json
import subprocess
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "2026-12-28-associations"))
import associations as first  # noqa: E402

BUDGETS = (120, 50)


def play(program, work, recording, share, versions, out):
    name = f"{recording}{f'-words{share}' if share else ''}"
    command = [program, "--out", str(out / f"{name}.csv"), "--recording"]
    command += [str(work / f"{name}.events"), str(work / f"{name}.vectors")]
    command += [str(work / f"{recording}.terms")]
    for budget in BUDGETS:
        command += ["--budget", str(budget)]
    for version, settings in versions.items():
        command += ["--version-of", f"{version} {settings}"]
    subprocess.run(command, check=True)
    found = collections.defaultdict(list)
    with (out / f"{name}.csv").open() as file:
        for row in csv.DictReader(file):
            key = row.pop("version"), int(row.pop("budget"))
            found[key].append({name: float(value) for name, value in row.items()})
    return found


def main():
    work, recording, program, out = Path(sys.argv[1]), sys.argv[2], sys.argv[3], Path(sys.argv[4])
    out.mkdir(parents=True, exist_ok=True)
    if sys.argv[5:]:
        file = json.loads(Path(sys.argv[5]).read_text())
        settings, mains = file["versions"], file["main"]  # the comparisons that count
    else:
        settings = json.loads((HERE / "settings.json").read_text())["wildchat"]
        mains = ["similarity-plus-keywords"]
    found = {}
    for share in sorted({one["words"] for one in settings.values()}):
        some = {v: one["settings"] for v, one in settings.items() if one["words"] == share}
        found |= play(program, work, recording, share, some, out)
    counts = {
        "share of what was needed": ("found", "needed"),  # as in the first test
        "messages that found anything needed": ("any", "asked"),
    }
    for budget in BUDGETS:
        for counted, (part, whole) in counts.items():
            shares = {
                version: np.array([row[part] / row[whole] for row in found[version, budget]
                                   if row["needed"] >= first.FEWEST])
                for version in settings
            }
            count = len(shares["crate"])
            places = np.random.default_rng(0).integers(count, size=(10_000, count))
            print(f"\n{recording}, {budget} tokens, {count} people: {counted}, and wrong wakes a message")
            for version, other in shares.items():
                wrong = first.wrong_wakes(found[version, budget])
                line = f"  {version:36} {100 * other.mean():5.1f}% {wrong:5.1f}"
                if version != "crate":
                    gain = 100 * (shares["crate"] - other)
                    low, high = np.quantile(gain[places].mean(axis=1), [0.025, 0.975])
                    main_one = " *" if version in mains else ""
                    line += f"   the crate finds {gain.mean():+.1f} [{low:+.1f}, {high:+.1f}]{main_one}"
                print(line)


if __name__ == "__main__":
    main()
