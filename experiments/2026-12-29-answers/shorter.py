"""Leaves the commonest words out of a text, so that it costs fewer tokens.

usage: python shorter.py <locomo.json>    prints what is left at a few limits

A word is common if it is in more than this share of the pieces heard so far. For the
first pieces, the count stands on 20 made-up ones without the word, so that a word isn't
common because it was said twice. Words that turn a sentence around, such as "not",
always stay.
"""
import collections
import re
import sys

MADE_UP = 20
WORD = re.compile(r"[^\W\d_]+(?:['’][^\W\d_]+)*")
TURNING = {"no", "not", "never", "none", "nothing", "nobody", "nor", "neither", "without", "cannot", "only", "unless"}


def word(found):
    return found.group().lower().replace("’", "'")


class Shorter:
    def __init__(self, common):
        self.common, self.heard, self.having = common, 0, collections.Counter()

    def hear(self, pieces):
        for piece in pieces:
            self.heard += 1
            self.having.update(set(map(word, WORD.finditer(piece))))

    def goes(self, one):
        if one in TURNING or one.endswith("n't"):
            return False
        return self.having[one] > self.common * (self.heard + MADE_UP)

    def shorten(self, text):
        """The text without its common words. A text of common words alone stays."""
        if all(self.goes(word(one)) for one in WORD.finditer(text)) and not re.search(r"\d", text):
            return text
        left = WORD.sub(lambda one: "" if self.goes(word(one)) else one.group(), text)
        left = re.sub(r"\s+([.,!?;:])", r"\1", " ".join(left.split()))
        left = re.sub(r"[,;:]+(?=[.,!?;:])", "", left)  # "Yes, and, well." leaves marks behind
        return re.sub(r"^[\s.,!?;:]+", "", left) or text


def check():
    some = Shorter(0.3)
    some.hear(["The cat is on the mat."] * 20 + ["A red hat"] * 2)
    assert some.shorten("The cat is not red.") == "not red."
    assert some.shorten("The cat is on the mat.") == "The cat is on the mat."
    assert some.shorten("Is the cat, on 9 June, red?") == "9 June, red?"
    assert some.shorten("Ann, the cat isn't red") == "Ann, isn't red"


def main():
    from pathlib import Path

    from data import load
    from pieces import pieces

    for one in load(Path(sys.argv[1]), "tuning"):
        for common in (0.1, 0.05, 0.02, 0.01):
            some, before, after, shown = Shorter(common), 0, 0, []
            for *_, said in one["turns"]:
                parts = pieces(said)
                some.hear(parts)
                shown += [some.shorten(part) for part in parts]
                before += sum(len(part.split()) for part in parts)
            after = sum(len(part.split()) for part in shown)
            print(f"in more than {common:.0%} of the pieces: {1 - after / before:.0%} of the words go")


if __name__ == "__main__":
    check()
    main()
