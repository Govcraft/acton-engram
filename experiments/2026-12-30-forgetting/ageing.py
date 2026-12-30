# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy==2.6.0", "snowballstemmer==3.0.1"]
# ///
"""Counts how often the words of an answer survive when a piece goes by its age too.

usage: uv run ageing.py <locomo10.json> <URL of a server that counts tokens>

This is how the crate's `Memory::make_room` chooses: the piece that would become
too faint first goes first. Its viscosity is (rarity / mean rarity)^power, counted
in the conversation itself. A life of 1 is as long as the whole conversation.
"""
import statistics
import sys
from pathlib import Path

from count import COMMON, answers


def survive(chosen, model, rarity, life, power):
    kept = []
    for one in chosen:
        memory = answers.Conversation(one, "pieces")
        own = memory.own_rarity()
        words = answers.first.stemmed([text for _, _, text in memory.stored])
        rare = [sum(own[s] for s in stems) / max(1, len(stems)) for stems in words]
        costs = [model.tokens(text) for _, _, text in memory.stored]
        mean, total, formed, faint_at = statistics.mean(rare), sum(costs), 0, []
        for cost, value in zip(costs, rare):
            formed += cost
            faint_at.append(formed / total + life * (value / mean) ** power)
        memory.forget(50, model, own, faint_at)
        for question in one["questions"]:
            needed = memory.evidence(question)
            if question["unanswerable"] or not needed:
                continue
            said = {s for s in answers.first.stemmed([question["answer"]])[0] if rarity.get(s, 9) >= COMMON}
            said &= {s for place in needed for s in words[place]}
            if said:
                kept.append(said <= {s for place in needed & memory.kept for s in words[place]})
    return 100 * sum(kept) / len(kept)


def main():
    chosen = answers.load(Path(sys.argv[1]), "tuning")
    model = answers.Model(sys.argv[2], Path("/dev/null"))
    told = [one.embedded(place) for one in (answers.Conversation(one, "pieces") for one in chosen)
            for place in range(len(one.stored))]
    rarity = answers.first.rare_stems(answers.first.stemmed(told))
    lives = (0.5, 1, 2, 4, 16)
    print("life      " + "".join(f"{life:8}" for life in lives))
    for power in (1, 2, 4):
        print(f"power {power}   " + "".join(f"{survive(chosen, model, rarity, life, power):7.1f}%" for life in lives))


if __name__ == "__main__":
    main()
