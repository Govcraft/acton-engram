#!/usr/bin/env python3
"""Redraw the 250 passages used by the Gemma 4 whole-word runs (Phases 5 and 6).

The full Gemma run was stopped after 686 of the 1,000 passages had been scored.
The 250-passage runs used a random sample of those 686, leaving out the 20
trial passages whose results had already been seen. The draw was made by hand
at the time and its code was not saved; this script reproduces it exactly and
checks the result against the saved sample.

    python3 scripts/verify/draw_gemma_sample.py \
        --corpus data/processed/corpus.json \
        --scored results/gemma4_26b_a4b_q4km_word_level/salience.jsonl \
        --trial results/gemma4_26b_a4b_q4km_word_level/smoke/corpus.json \
        --check results/gemma4_26b_a4b_q4km_word_level/small_250/corpus.json

The rule: take the corpus in file order, keep the passages that were scored
and were not trial passages, then call Python's random.sample(..., 250) after
random.seed(20261228). Order matters: the saved sample is in draw order.
"""

from __future__ import annotations

import argparse
import json
import random
import sys
from pathlib import Path

SEED = 20261228
SAMPLE_SIZE = 250


def draw(corpus_ids: list[str], scored: set[str], trial: set[str]) -> list[str]:
    candidates = [pid for pid in corpus_ids if pid in scored and pid not in trial]
    rng = random.Random(SEED)
    return rng.sample(candidates, SAMPLE_SIZE)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--corpus", type=Path, required=True)
    parser.add_argument("--scored", type=Path, required=True, help="salience.jsonl of the stopped full run")
    parser.add_argument("--trial", type=Path, required=True, help="corpus.json of the 20-passage trial run")
    parser.add_argument("--check", type=Path, default=None, help="saved sample to compare against")
    args = parser.parse_args()

    corpus_ids = [entry["id"] for entry in json.loads(args.corpus.read_text(encoding="utf-8"))]
    with args.scored.open(encoding="utf-8") as handle:
        scored = {json.loads(line)["id"] for line in handle if line.strip()}
    trial = {entry["id"] for entry in json.loads(args.trial.read_text(encoding="utf-8"))}

    sample = draw(corpus_ids, scored, trial)
    print(f"{len(scored)} scored, {len(trial)} trial, {len(sample)} drawn")

    if args.check is None:
        print("\n".join(sample))
        return 0
    saved = [entry["id"] for entry in json.loads(args.check.read_text(encoding="utf-8"))]
    if sample == saved:
        print("matches the saved sample, in the same order")
        return 0
    print("does NOT match the saved sample", file=sys.stderr)
    return 1


if __name__ == "__main__":
    sys.exit(main())
