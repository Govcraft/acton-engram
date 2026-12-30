# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy==2.6.0", "snowballstemmer==3.0.1"]
# ///
"""Counts how often the words of an answer survive when a memory forgets during
the conversation, and not once after it.

usage: uv run during.py <locomo10.json> <URL of a server that counts tokens>

The memory has room for a share of what the whole conversation costs. After each
message, what has the most common words goes until the rest fits. How rare a word
is, ln(1 + texts / texts with it), comes from one of these:

- after: the finished conversation, which no memory could know
- now: the conversation so far, counted again whenever something has to go
- formed: the conversation so far, when the words were stored
- share: the same, divided by the mean of everything stored until then

The second table is how the crate's `Memory::make_room` chooses, with a
viscosity of share^2. A detail with a viscosity of 1 that nobody uses lasts for
as many tokens of conversation as that many times the room.
"""
import collections
import math
import statistics
import sys
from pathlib import Path

from count import COMMON, answers

RULES = ("after", "now", "formed", "share")
ROOMS = (1, 2, 4, 8, 16, 64)


class Words:
    """How many texts had each word, so far."""

    def __init__(self):
        self.texts, self.having = 0, collections.Counter()

    def add(self, stems):
        self.texts += 1
        self.having.update(set(stems))

    def rare(self, stems):
        return sum(math.log(1 + self.texts / self.having[s]) for s in stems) / max(1, len(stems))


def left(one, unit, model, share, rule):
    """The places that a memory still has after the conversation."""
    memory = answers.Conversation(one, unit)
    small = memory if unit == "pieces" else answers.Conversation(one, "pieces")
    told = collections.defaultdict(list)
    for (message, _, _), stems in zip(small.stored, answers.first.stemmed([t for _, _, t in small.stored])):
        told[message].append(stems)
    stems = answers.first.stemmed([text for _, _, text in memory.stored])
    costs = [model.tokens(text) for _, _, text in memory.stored]
    places = collections.defaultdict(list)
    for place, (message, _, _) in enumerate(memory.stored):
        places[message].append(place)
    room, words, value, seen, kept, cost, told_so_far = share * sum(costs), Words(), {}, [], set(), 0, 0
    if rule == "after":
        for message in told:
            for some in told[message]:
                words.add(some)
    for message in sorted(places):
        if rule != "after":
            for some in told[message]:
                words.add(some)
        for place in places[message]:
            rare = words.rare(stems[place])
            seen.append(rare)
            told_so_far += costs[place]
            if rule in ("share", *ROOMS):
                rare /= statistics.mean(seen)
            value[place] = told_so_far + rule * room * rare**2 if rule in ROOMS else rare
            kept.add(place)
            cost += costs[place]
        if cost > room:
            if rule == "now":
                value = {place: words.rare(stems[place]) for place in kept}
            for place in sorted(kept, key=lambda place: (value[place], -place)):
                if cost <= room:
                    break
                kept.remove(place)
                cost -= costs[place]
    memory.kept = kept
    return memory, stems


def survive(chosen, model, rarity, unit, share, rule):
    known = []
    for one in chosen:
        memory, stems = left(one, unit, model, share, rule)
        for question in one["questions"]:
            needed = memory.evidence(question)
            if question["unanswerable"] or not needed:
                continue
            said = {s for s in answers.first.stemmed([question["answer"]])[0] if rarity.get(s, 9) >= COMMON}
            said &= {s for place in needed for s in stems[place]}
            if said:
                known.append(said <= {s for place in needed & memory.kept for s in stems[place]})
    return 100 * sum(known) / len(known)


def main():
    chosen = answers.load(Path(sys.argv[1]), "tuning")
    model = answers.Model(sys.argv[2], Path("/dev/null"))
    told = [one.embedded(place) for one in (answers.Conversation(one, "pieces") for one in chosen)
            for place in range(len(one.stored))]
    rarity = answers.first.rare_stems(answers.first.stemmed(told))
    for rules in (RULES, ROOMS):
        print("room  unit    " + "".join(f"{rule:>9}" for rule in rules))
        for share in (0.5, 0.25):
            for unit in ("whole", "pieces"):
                numbers = [survive(chosen, model, rarity, unit, share, rule) for rule in rules]
                print(f"{share:<5} {unit:<8}" + "".join(f"{number:8.1f}%" for number in numbers), flush=True)


if __name__ == "__main__":
    main()
