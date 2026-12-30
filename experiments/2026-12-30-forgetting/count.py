# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy==2.6.0", "snowballstemmer==3.0.1"]
# ///
"""Counts, without a model, how often the words of an answer survive forgetting.

usage: uv run count.py <locomo10.json> <URL of a server that counts tokens>

Uses LoCoMo's tuning conversations. A question counts if its needed messages
contain a word of its answer. It survives if all those words are still stored.
"""
import json
import random
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "2026-12-29-answers"))
import answers  # noqa: E402

COMMON = answers.math.log(1 + 1 / 0.05)  # a word in more than 5% of the pieces isn't what an answer is about


def survive(chosen, unit, keep, model, rarity, at_random):
    kept = []
    for one in chosen:
        memory = answers.Conversation(one, unit)
        if at_random:
            order = random.Random(0)
            some = {place: order.random() for place in range(len(memory.stored))}
            memory.forget(keep, model, rarity, some)
        else:
            memory.forget(keep, model, rarity)
        words = [set(stems) for stems in answers.first.stemmed([text for _, _, text in memory.stored])]
        for question in one["questions"]:
            needed = memory.evidence(question)
            if question["unanswerable"] or not needed:
                continue
            said = {s for s in answers.first.stemmed([question["answer"]])[0] if rarity.get(s, 9) >= COMMON}
            said &= set().union(*(words[place] for place in needed))
            if said:
                kept.append(said <= set().union(set(), *(words[place] for place in needed & memory.kept)))
    return 100 * sum(kept) / len(kept), len(kept)


def main():
    chosen = answers.load(Path(sys.argv[1]), "tuning")
    model = answers.Model(sys.argv[2], Path("/dev/null"))
    told = [one.embedded(place) for one in (answers.Conversation(one, "pieces") for one in chosen)
            for place in range(len(one.stored))]
    rarity = answers.first.rare_stems(answers.first.stemmed(told))
    print("dropped first        kept  whole messages  pieces  questions")
    for name, at_random in (("the commonest words", False), ("at random", True)):
        for keep in (50, 25, 10):
            whole, _ = survive(chosen, "whole", keep, model, rarity, at_random)
            pieces, count = survive(chosen, "pieces", keep, model, rarity, at_random)
            print(f"{name:20} {keep:3}% {whole:14.1f}% {pieces:6.1f}% {count:9}")


if __name__ == "__main__":
    main()
