"""Splits a message into pieces small enough to be forgotten one by one.

usage: python pieces.py <locomo.json>    prints what the pieces of LoCoMo look like

A piece ends where a sentence ends. A sentence that is still long is split again
before a word that starts a clause. Names, numbers, dates and amounts have no such
place inside them, so they stay whole. The only exception is text without any such
place in 40 words, which is mostly pasted. Nothing is lost: the pieces, joined with
spaces, are the message.
"""
import json
import re
import statistics
import sys

LONG = 12  # words; a shorter sentence stays whole
SHORT = 4  # words; no piece of a split sentence is shorter
LONGEST = 40  # words; text without sentences, such as code, is cut here

# Not after "Dr." and the like, nor after an initial.
SENTENCE = re.compile(r"(?<=[.!?])(?<!\b[A-Z]\.)(?<!\b(?:Dr|Mr|Ms|St|vs)\.)(?<!\bMrs\.)\s+(?=\S)")
CLAUSE = re.compile(
    r"(?<=[,;:])\s+(?=(?:and|but|so|because|which|who|where|when|while|though|although|then|or)\b)"
    r"|(?<=;)\s+|\s+(?=(?:because|although|while|whereas)\b)|\s+(?=[-–—]\s)", re.IGNORECASE)


def pieces(message):
    found = []
    for sentence in SENTENCE.split(" ".join(message.split())):
        if len(sentence.split()) <= LONG:
            found.append(sentence)
            continue
        built = ""
        parts = CLAUSE.split(sentence)
        for place, part in enumerate(parts):
            built = f"{built} {part}".strip()
            rest = " ".join(parts[place + 1:])
            if len(built.split()) >= SHORT and (not rest or len(rest.split()) >= SHORT):
                found.append(built)
                built = ""
        if built:
            found.append(built)
    cut = [piece.split() for piece in found]
    return [" ".join(some[i:i + LONGEST]) for some in cut for i in range(0, len(some), LONGEST)]


def check():
    assert pieces("Hi Mel! I saw Dr. Lee on 7 May, 2023.") == ["Hi Mel!", "I saw Dr. Lee on 7 May, 2023."]
    long = "We drove to Lake Tahoe with the kids on Friday, and Sam caught a trout that weighed 3.5 pounds."
    assert pieces(long) == ["We drove to Lake Tahoe with the kids on Friday,",
                            "and Sam caught a trout that weighed 3.5 pounds."]
    short_end = "We drove all the way to Lake Tahoe with the kids and the dog, and swam."
    assert pieces(short_end) == [short_end]


def main():
    check()
    messages = [turn["text"] for sample in json.load(open(sys.argv[1]))
                for name, session in sample["conversation"].items()
                if isinstance(session, list) for turn in session]
    split = [pieces(message) for message in messages]
    for message, parts in zip(messages, split):
        assert " ".join(parts) == " ".join(message.split())
    words = [len(piece.split()) for parts in split for piece in parts]
    print(f"{len(messages)} messages, {len(words)} pieces, {len(words) / len(messages):.1f} each")
    print(f"most in one message: {max(map(len, split))}")
    print(f"words in a piece: median {statistics.median(words)}, longest {max(words)}")


if __name__ == "__main__":
    main()
