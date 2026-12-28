#!/usr/bin/env python3
"""Recompute every figure quoted in EXPERIMENT_NOTES.md from the raw results.

The notes were written from the pipeline's own summaries, which label
"F1 as a share of the full-text score" as "F1", and from survival flags that
had a bug. This script reads the raw evaluation and degradation files and
prints each figure with its label spelled out, so a reader can check the notes
against the data without trusting either.

It needs only the Python standard library. Run it from the repository root:

    python3 scripts/verify/recompute_figures.py \
        --results results --data data/processed \
        --regenerated results/degraded/regenerated_2026-12-28

`--regenerated` points at degraded files rebuilt with the fixed answer-survival
check (see experiments/2026-03-29-llama-token-removal/record.md for the command).
Without it, the corrected survival figures are skipped.

Bootstrap intervals resample passages with replacement (10,000 times for the
250-passage Gemma runs, 2,000 for the 1,000-passage token runs) from a fixed
seed, so the output is the same on every run.
"""

from __future__ import annotations

import argparse
import json
import random
import statistics
import sys
from collections import defaultdict
from pathlib import Path

BOOTSTRAP_SEED = 20261228
# Gemma runs have 250 passages; the token runs have 1,000 and use fewer resamples to stay quick.
GEMMA_RESAMPLES = 10_000
TOKEN_RESAMPLES = 2_000

TOKEN_RUNS = {
    "R1 Llama 3.1 8B, standard prompt": "evaluations.json",
    "R2 GLM-4.7-flash, standard prompt": "evaluations_ollama_glm_4_7_flash.json",
    "R3 GLM-4.7-flash, gap markers": "evaluations_gap_markers_ollama_glm_4_7_flash.json",
    "R4 GLM-4.7-flash, instruction only": "evaluations_gap_instruct_ollama_glm_4_7_flash.json",
    "R5 GLM-4.7-flash, reconstruction prompt and markers": "evaluations_recon_ollama_glm_4_7_flash.json",
}

GEMMA_DIR = "gemma4_26b_a4b_q4km_word_level"


def load_json(path: Path):
    with path.open(encoding="utf-8") as handle:
        return json.load(handle)


def load_jsonl(path: Path):
    with path.open(encoding="utf-8") as handle:
        return [json.loads(line) for line in handle if line.strip()]


def key_of(record: dict, id_field: str) -> tuple:
    return (
        record[id_field],
        record["policy"],
        record["compression_ratio"],
        record["seed"],
    )


class Run:
    """One evaluation file, indexed by passage, policy and ratio."""

    def __init__(self, records: list[dict]):
        self.records = records
        self.baseline: dict[str, float] = {}
        # (policy, ratio) -> passage -> list of F1 over seeds
        self.cells: dict[tuple, dict[str, list[float]]] = defaultdict(lambda: defaultdict(list))
        for record in records:
            ratio = record["compression_ratio"]
            if ratio is None:
                self.baseline[record["passage_id"]] = record["f1"]
            else:
                self.cells[(record["policy"], ratio)][record["passage_id"]].append(record["f1"])

    def passages(self) -> list[str]:
        return sorted(self.baseline)

    def per_passage(self, policy: str, ratio: float) -> dict[str, float]:
        """F1 per passage, averaged over random seeds."""
        return {pid: statistics.fmean(v) for pid, v in self.cells[(policy, ratio)].items()}

    def ratios(self) -> list[float]:
        return sorted({ratio for (_, ratio) in self.cells})

    def policies(self) -> list[str]:
        return sorted({policy for (policy, _) in self.cells})


def share_margin(run: Run, policy_a: str, policy_b: str, ratio: float, rng: random.Random, resamples: int):
    """Difference of two policies as points of the full-text score, with a bootstrap interval."""
    a = run.per_passage(policy_a, ratio)
    b = run.per_passage(policy_b, ratio)
    pids = [pid for pid in run.passages() if pid in a and pid in b]
    base = [run.baseline[pid] for pid in pids]
    xa = [a[pid] for pid in pids]
    xb = [b[pid] for pid in pids]

    diff = [x - y for x, y in zip(xa, xb)]

    def margin(idx):
        # Means share the same denominator, so the ratio of sums is the ratio of means.
        return 100 * sum(diff[i] for i in idx) / sum(base[i] for i in idx)

    n = len(pids)
    population = range(n)
    point = margin(population)
    draws = sorted(margin(rng.choices(population, k=n)) for _ in range(resamples))
    low = draws[int(0.025 * resamples)]
    high = draws[int(0.975 * resamples) - 1]
    return point, low, high, n


def print_curve(run: Run):
    base = statistics.fmean(run.baseline.values())
    print(f"  full-text F1 = {base:.4f} (n={len(run.baseline)})")
    print("  policy            removed   mean F1   share of full text")
    for policy in run.policies():
        for ratio in run.ratios():
            values = [f for seeds in run.cells[(policy, ratio)].values() for f in seeds]
            if not values:
                continue
            mean = statistics.fmean(values)
            print(f"  {policy:<17} {ratio:>6.0%}   {mean:7.4f}   {mean / base:7.1%}")


def survival_table(records: list[dict], flags: dict[tuple, bool] | None, label: str):
    """Mean raw F1 of the salience policy, split by whether the whole answer survived."""
    survived, lost = [], []
    for record in records:
        if record["policy"] != "Salience" or record["compression_ratio"] is None:
            continue
        flag = record["answer_tokens_survived"] if flags is None else flags[key_of(record, "passage_id")]
        (survived if flag else lost).append(record["f1"])
    print(
        f"  {label}: survived F1 = {statistics.fmean(survived):.4f} (n={len(survived)}), "
        f"lost F1 = {statistics.fmean(lost):.4f} (n={len(lost)}), "
        f"gap = {statistics.fmean(survived) - statistics.fmean(lost):.4f}"
    )


def flags_from(degraded: list[dict]) -> dict[tuple, bool]:
    return {key_of(d, "id"): d["answer_tokens_survived"] for d in degraded}


def oracle_rows(records: list[dict], flags: dict[tuple, bool], baseline: dict[str, float]):
    """What the Phase 4 "oracle" computed, and how easy the surviving passages already were."""
    base_mean = statistics.fmean(baseline.values())
    by_ratio: dict[float, list[tuple[bool, float, float]]] = defaultdict(list)
    for record in records:
        if record["policy"] != "Salience" or record["compression_ratio"] is None:
            continue
        flag = flags[key_of(record, "passage_id")]
        by_ratio[record["compression_ratio"]].append((flag, record["f1"], baseline[record["passage_id"]]))
    print("  removed  survival  oracle share  full-text F1 of survivors  of the rest")
    for ratio in sorted(by_ratio):
        rows = by_ratio[ratio]
        kept = [r for r in rows if r[0]]
        rest = [r for r in rows if not r[0]]
        print(
            f"  {ratio:>6.0%}   {len(kept) / len(rows):6.1%}   {statistics.fmean(r[1] for r in kept) / base_mean:10.1%}"
            f"   {statistics.fmean(r[2] for r in kept):22.3f}   {statistics.fmean(r[2] for r in rest):10.3f}"
        )


def marker_cost(markers: list[dict], standard_run: Run, marker_run: Run):
    """Tokens the gap markers add, and the standard curve at the same context length."""
    base_std = statistics.fmean(standard_run.baseline.values())
    base_mark = statistics.fmean(marker_run.baseline.values())
    # Standard-prompt salience curve as (kept share of tokens, share of full text).
    curve = [(1.0, 1.0)]
    for ratio in standard_run.ratios():
        values = [f for seeds in standard_run.cells[("Salience", ratio)].values() for f in seeds]
        curve.append((1 - ratio, statistics.fmean(values) / base_std))
    curve.sort()

    def interpolate(kept: float) -> float:
        for (x0, y0), (x1, y1) in zip(curve, curve[1:]):
            if x0 <= kept <= x1:
                return y0 + (y1 - y0) * (kept - x0) / (x1 - x0)
        return curve[-1][1]

    by_ratio: dict[float, list[tuple[int, int, int]]] = defaultdict(list)
    for d in markers:
        if d["policy"] != "Salience":
            continue
        by_ratio[d["compression_ratio"]].append(
            (d["degraded_text"].count("_"), d["surviving_token_count"], d["original_token_count"])
        )
    print(
        "  removed  markers per passage  markers / surviving tokens  context with markers"
        "  marker share  standard share at that length"
    )
    for ratio in sorted(by_ratio):
        rows = by_ratio[ratio]
        markers_mean = statistics.fmean(r[0] for r in rows)
        overhead = sum(r[0] for r in rows) / sum(r[1] for r in rows)
        kept_with_markers = sum(r[1] + r[0] for r in rows) / sum(r[2] for r in rows)
        values = [f for seeds in marker_run.cells[("Salience", ratio)].values() for f in seeds]
        marker_share = statistics.fmean(values) / base_mark
        print(
            f"  {ratio:>6.0%}   {markers_mean:17.1f}   {overhead:24.1%}   {kept_with_markers:18.1%}"
            f"   {marker_share:10.1%}   {interpolate(min(kept_with_markers, 1.0)):10.1%}"
        )


def marker_cost_by_policy(markers: list[dict]):
    """Markers and context length per policy, to see whether any order gets more of either."""
    cells: dict[tuple, list[tuple[int, int, int]]] = defaultdict(list)
    for d in markers:
        cells[(d["policy"], d["compression_ratio"])].append(
            (d["degraded_text"].count("_"), d["surviving_token_count"], d["original_token_count"])
        )
    print("  policy            removed  markers per passage  context with markers")
    for (policy, ratio), rows in sorted(cells.items()):
        kept = sum(r[0] + r[1] for r in rows) / sum(r[2] for r in rows)
        print(f"  {policy:<17} {ratio:>6.0%}   {statistics.fmean(r[0] for r in rows):17.1f}   {kept:18.1%}")


def margin_change(run: Run, reference: Run, ratio: float, rng: random.Random):
    """How much wider salience's margin over random is in `run` than in `reference`.

    Each margin is in points of its own run's full-text score. The same passages
    are drawn for both runs, so the interval is for the paired difference.
    """
    columns = []
    pids = [pid for pid in run.passages() if pid in reference.baseline]
    for r in (run, reference):
        salience = r.per_passage("Salience", ratio)
        rand = r.per_passage("Random", ratio)
        columns.append(([salience[p] - rand[p] for p in pids], [r.baseline[p] for p in pids]))

    def change(idx):
        a, b = (100 * sum(diff[i] for i in idx) / sum(base[i] for i in idx) for diff, base in columns)
        return a - b

    population = range(len(pids))
    draws = sorted(change(rng.choices(population, k=len(pids))) for _ in range(TOKEN_RESAMPLES))
    return change(population), draws[int(0.025 * TOKEN_RESAMPLES)], draws[int(0.975 * TOKEN_RESAMPLES) - 1]


def gemma_section(results: Path, rng: random.Random):
    folder = results / GEMMA_DIR / "small_250_simple_rules"
    records = load_json(folder / "evaluations.json")
    degraded = load_json(folder / "degraded.json")
    corpus = {c["id"]: c for c in load_json(folder / "corpus.json")}
    run = Run(records)
    print_curve(run)

    print("\n  Margins, points of the full-text score [bootstrap 95% interval]")
    pairs = [
        ("WordSalience", "WordRandom"),
        ("Salience", "Random"),
        ("WordSalience", "Salience"),
        ("WordSalience", "WordCommon"),
        ("WordSalience", "WordShort"),
        ("WordCommon", "WordRandom"),
    ]
    for a, b in pairs:
        for ratio in run.ratios():
            point, low, high, n = share_margin(run, a, b, ratio, rng, GEMMA_RESAMPLES)
            print(f"  {a} over {b} at {ratio:.0%}: {point:+.1f} [{low:.1f}, {high:.1f}] (n={n})")

    print("\n  Whole answer survived, share of kept tokens and of kept characters")
    cells: dict[tuple, list[tuple[bool, float, float]]] = defaultdict(list)
    for d in degraded:
        passage = corpus[d["id"]]["passage"]
        cells[(d["policy"], d["compression_ratio"])].append(
            (
                d["answer_tokens_survived"],
                d["surviving_token_count"] / d["original_token_count"],
                len(d["degraded_text"]) / len(passage),
            )
        )
    for (policy, ratio), rows in sorted(cells.items()):
        print(
            f"  {policy:<13} {ratio:>4.0%}  answer {statistics.fmean(r[0] for r in rows):6.1%}"
            f"  tokens {statistics.fmean(r[1] for r in rows):6.1%}  characters {statistics.fmean(r[2] for r in rows):6.1%}"
        )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--results", type=Path, default=Path("results"))
    parser.add_argument("--data", type=Path, default=Path("data/processed"))
    parser.add_argument("--regenerated", type=Path, default=None)
    args = parser.parse_args()
    rng = random.Random(BOOTSTRAP_SEED)

    runs: dict[str, Run] = {}
    raw: dict[str, list[dict]] = {}
    for label, name in TOKEN_RUNS.items():
        records = load_json(args.results / "evaluations" / name)
        raw[label] = records
        runs[label] = Run(records)

    print("== Token-level runs (Phases 1 to 3, and the unreported R5) ==")
    for label, run in runs.items():
        print(f"\n{label}")
        print_curve(run)
        print("  Salience over random, points of the full-text score [bootstrap 95% interval]")
        for ratio in run.ratios():
            point, low, high, n = share_margin(run, "Salience", "Random", ratio, rng, TOKEN_RESAMPLES)
            print(f"    {ratio:>4.0%}: {point:+.1f} [{low:.1f}, {high:.1f}] (n={n})")

    think = args.results / "evaluations" / "evaluations_recon_think_ollama_glm_4_7_flash.jsonl"
    if think.exists():
        records = load_jsonl(think)
        print(
            f"\nR5b GLM-4.7-flash, reconstruction prompt with thinking (stopped): {len(records)} evaluations,"
            f" all full-text; mean F1 {statistics.fmean(r['f1'] for r in records):.4f}"
        )

    print("\n== Answer survival (raw F1, salience policy, all removal levels pooled) ==")
    regenerated_rows = None
    regenerated = None
    if args.regenerated is not None:
        regenerated_rows = load_json(args.regenerated / "degraded.json")
        regenerated = flags_from(regenerated_rows)
    for label in ("R1 Llama 3.1 8B, standard prompt", "R2 GLM-4.7-flash, standard prompt"):
        print(label)
        survival_table(raw[label], None, "as recorded (buggy check)")
        if regenerated is not None:
            survival_table(raw[label], regenerated, "corrected check     ")

    if regenerated_rows is not None:
        original = flags_from(load_json(args.results / "degraded" / "degraded.json"))
        changed = [k for k in original if original[k] != regenerated[k]]
        print(
            f"\nFlags changed by the fix: {len(changed)} of {len(original)} degraded passages,"
            f" in {len({k[0] for k in changed})} distinct passages"
            f" ({sum(regenerated[k] for k in changed)} now survive, "
            f"{sum(not regenerated[k] for k in changed)} no longer survive)"
        )

        print("\n== Whole answer survived, by token policy, with the corrected check ==")
        survival: dict[tuple, list[bool]] = defaultdict(list)
        for d in regenerated_rows:
            survival[(d["policy"], d["compression_ratio"])].append(d["answer_tokens_survived"])
        for (policy, ratio), flags in sorted(survival.items()):
            print(f"  {policy:<17} {ratio:>4.0%}  {statistics.fmean(flags):6.1%}")

        print("\n== Phase 4 'oracle' (R1), with the corrected check ==")
        oracle_rows(raw["R1 Llama 3.1 8B, standard prompt"], regenerated, runs["R1 Llama 3.1 8B, standard prompt"].baseline)

    print("\n== Cost of the gap markers (R3 against R2, salience policy) ==")
    markers = load_json(args.results / "degraded" / "degraded_markers.json")
    marker_cost(markers, runs["R2 GLM-4.7-flash, standard prompt"], runs["R3 GLM-4.7-flash, gap markers"])

    print("\n== Gap markers by policy (R3) ==")
    marker_cost_by_policy(markers)

    print("\n== Change in salience's margin over random, against GLM's standard prompt (R2), points [95% interval] ==")
    # Its own generator, so adding this section leaves every other interval as it was.
    change_rng = random.Random(BOOTSTRAP_SEED)
    reference = runs["R2 GLM-4.7-flash, standard prompt"]
    for label, run in runs.items():
        if label.startswith(("R3", "R4", "R5")):
            print(label)
            for ratio in run.ratios():
                point, low, high = margin_change(run, reference, ratio, change_rng)
                print(f"    {ratio:>4.0%}: {point:+.1f} [{low:.1f}, {high:.1f}]")

    print("\n== Whole-word runs on Gemma 4 (Phases 5 and 6) ==")
    gemma_section(args.results, rng)
    return 0


if __name__ == "__main__":
    sys.exit(main())
