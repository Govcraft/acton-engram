"""Checks the first runs, on single passages, again from the model's answers. No model runs.

usage: python passages.py <results folder> <data/processed/corpus.json>

Shares no code with the program that ran them or with scripts/verify/recompute_figures.py. It scores every
saved answer again against the corpus, looks for missing and repeated answers, for passages that got another
share of their tokens than planned, and for conditions with the same answers. Then it prints the figures.
Numbers only.
"""
import collections
import json
import random
import re
import string
import sys
from pathlib import Path

GEMMA = "gemma4_26b_a4b_q4km_word_level"
RUNS = {
    "Llama, standard": ("evaluations/evaluations.json", "degraded/degraded.json"),
    "GLM, standard": ("evaluations/evaluations_ollama_glm_4_7_flash.json", "degraded/degraded.json"),
    "GLM, gap markers": ("evaluations/evaluations_gap_markers_ollama_glm_4_7_flash.json", "degraded/degraded_markers.json"),
    "GLM, instruction only": ("evaluations/evaluations_gap_instruct_ollama_glm_4_7_flash.json", "degraded/degraded.json"),
    "GLM, reconstruction prompt": ("evaluations/evaluations_recon_ollama_glm_4_7_flash.json", "degraded/degraded_markers.json"),
    "Gemma, whole words": (f"{GEMMA}/small_250/evaluations.json", f"{GEMMA}/small_250/degraded.json"),
    "Gemma, simple rules": (f"{GEMMA}/small_250_simple_rules/evaluations.json", f"{GEMMA}/small_250_simple_rules/degraded.json"),
}


def words(text):
    plain = "".join(" " if one in string.punctuation else one for one in text.lower())
    joined = "".join(one for one in text.lower() if one not in string.punctuation)
    return [[one for one in some.split() if one not in ("a", "an", "the")] for some in (joined, plain)]


def f1(said, true):
    both = sum((collections.Counter(said) & collections.Counter(true)).values())
    if not said or not true:
        return float(said == true)
    return 2 * both / (len(said) + len(true))


def cell(row):
    return re.sub(r"[^a-z]", "", str(row["policy"]).lower()), row["compression_ratio"]


def margin(cells, base, new, old):
    """The change as points of the full-text score, and its 95% range over passages."""
    names = sorted(cells[new])
    assert names == sorted(cells[old])
    mean = lambda some: sum(some) / len(some)  # noqa: E731
    change = [mean(cells[new][name]) - mean(cells[old][name]) for name in names]
    full, dice, drawn = [base[name] for name in names], random.Random(5), []
    for _ in range(2000):
        some = dice.choices(range(len(names)), k=len(names))
        drawn.append(100 * sum(change[i] for i in some) / sum(full[i] for i in some))
    drawn.sort()
    return f"{100 * sum(change) / sum(full):+5.1f} [{drawn[50]:+.1f}, {drawn[1949]:+.1f}]"


def main():
    results, corpus = Path(sys.argv[1]), json.loads(Path(sys.argv[2]).read_text())
    triples = {one["id"]: one for one in (corpus if isinstance(corpus, list) else corpus["triples"])}
    keys = next(iter(triples.values()))
    answer = next(name for name in ("answer", "answer_text", "ground_truth") if name in keys)
    for name, (scores, cut) in RUNS.items():
        rows = json.loads((results / scores).read_text())
        print(f"\n{name}: {len(rows)} answers")
        seen = collections.Counter((row["passage_id"], *cell(row), row["seed"]) for row in rows)
        true = lambda row: triples[row["passage_id"]][answer]  # noqa: E731
        fits = [0, 0]
        for row in rows:
            for way in (0, 1):
                fits[way] += abs(f1(words(row["predicted_answer"])[way], words(true(row))[way]) - row["f1"]) > 1e-4
        print(f"  there twice {sum(count > 1 for count in seen.values())}, other right answer than the corpus {sum(row['ground_truth'] != true(row) for row in rows)}, "
              f"empty {sum(not row['predicted_answer'].strip() for row in rows)}, F1 differs {min(fits)}")
        base, cells = {}, collections.defaultdict(lambda: collections.defaultdict(list))
        said = collections.defaultdict(dict)
        for row in rows:
            if row["compression_ratio"] is None:
                base[row["passage_id"]] = row["f1"]
            else:
                cells[cell(row)][row["passage_id"]].append(row["f1"])
                said[(*cell(row), row["seed"] if "random" not in cell(row)[0] else "any")][row["passage_id"]] = row["predicted_answer"]
        uneven = {where: len(some) for where, some in cells.items() if set(some) != set(base)}
        print(f"  passages {len(base)}, conditions without all of them {uneven or 'none'}, "
              f"answers for each {sorted({(where[0], len(some)) for where, them in cells.items() for some in them.values()})}")
        kept = collections.defaultdict(list)
        for row in json.loads((results / cut).read_text()):
            kept[cell(row)].append(row["surviving_token_count"] / row["original_token_count"])
        full = sum(base.values()) / len(base)
        print(f"  full text {full:.4f}")
        for policy, ratio in sorted(cells, key=str):
            some = [one for them in cells[policy, ratio].values() for one in them]
            left = kept.get((policy, ratio), [0])
            print(f"  {policy:16} {ratio:.0%} removed: {100 * sum(some) / len(some) / full:5.1f}% of the full-text score, "
                  f"tokens kept {100 * sum(left) / len(left):.1f}% ({100 * min(left):.0f} to {100 * max(left):.0f})")
        policies = {policy for policy, _ in cells}
        pairs = [("salience", "random"), ("wordsalience", "wordrandom"), ("wordsalience", "salience"), ("wordsalience", "wordcommon"),
                 ("wordsalience", "wordshort"), ("wordcommon", "wordrandom")]
        for new, old in pairs:
            if {new, old} <= policies:
                for ratio in sorted({ratio for _, ratio in cells}):
                    print(f"    {new} - {old}, {ratio:.0%}: {margin(cells, base, (new, ratio), (old, ratio))}")
        names = list(said)
        same = [(a, b) for i, a in enumerate(names) for b in names[:i]
                if a[1] == b[1] and sum(said[a][one] == said[b].get(one) for one in said[a]) > 0.98 * len(said[a])]
        print(f"  conditions with nearly the same answers: {same or 'none'}")


if __name__ == "__main__":
    main()
