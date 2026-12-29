"""Looks further into the test's results. Decided after seeing them, so nothing
here counts as a test.

Run it after `associations.py test`, with the same work folder:

    python exploration.py --work FOLDER
"""

import argparse
import collections
import json
import math
import shutil
import zlib
from pathlib import Path

import numpy as np

import associations as a

LOCOMO = json.loads((a.HERE / "settings.json").read_text())["locomo"]["versions"]


def show(name, rows, budgets):
    for version in dict.fromkeys(version for version, _ in rows):
        found = " ".join(f"{a.score(name, rows[version, b]):.1f}" for b in budgets)
        wrong = " ".join(f"{a.wrong_wakes(rows[version, b]):.1f}" for b in budgets)
        print(f"  {version}: found {found}, wrong {wrong}")


def without_cut_off(work):
    """The test's least probability, 0.001, was meant to change nothing. On
    requests that sound like nothing in the memory, it stopped nearly all."""
    names = ("plain", "similarity", "within", "graph", "recipe", "whole-free-gists", "graph-free-gists")
    versions = {name: f"{LOCOMO[name].replace(' least=0', '')} least=0" for name in names}
    for link in (0.5, 0.75, 0.95):
        versions[f"within-link-{link}"] = versions["within"].replace("link=0.25", f"link={link}")
    for kind in ("related", "unrelated"):
        print(f"\n{kind} stories without a least probability, 60 tokens:")
        for (version, _), rows in a.run(work, f"stories-{kind}", versions, [60]).items():
            which = [int(r["case"]) + 1 for r in rows if r["found"]]
            print(f"  {version}: {len(which)} found {which}, {a.wrong_wakes(rows):.1f} wrong")
    print("\nLoCoMo-Plus without a least probability, 500 and 200 tokens:")
    rows = a.run(work, "plus", versions, a.BUDGETS["plus"])
    show("plus", rows, a.BUDGETS["plus"])
    for new, old in (("similarity", "plain"), ("within", "similarity"), ("within", "plain"), ("within", "recipe"),
                     ("within", "graph"), ("whole-free-gists", "plain"), ("whole-free-gists", "recipe"),
                     ("whole-free-gists", "graph-free-gists")):
        gained = [a.difference("plus", rows[new, b], rows[old, b]) for b in a.BUDGETS["plus"]]
        print(f"  {new} against {old}: " + ", ".join("{:+.1f} ({:+.1f} to {:+.1f})".format(*g) for g in gained))
    print("\nLoCoMo's test part without a least probability, 500 and 200 tokens:")
    show("locomo-test", a.run(work, "locomo-test", versions, a.BUDGETS["locomo"]), a.BUDGETS["locomo"])


def own_words(work):
    """How rare a word is came from the tuning conversations, so the names of
    the test's speakers counted as very rare. Here every conversation counts
    its own words, as the recipe's keyword search does."""
    fits, tuned = {}, {}
    for part in ("tuning", "test"):
        name = f"locomo-own-{part}"
        lines = (work / f"locomo-{part}.events").read_text().splitlines()
        stems = [line.split() for line in (work / f"locomo-{part}.terms").read_text().splitlines()]
        vectors = np.fromfile(work / f"locomo-{part}.vectors", "<f4").reshape(len(stems), -1)
        memories = []
        for line in lines[1:]:
            kind, *rest = line.split()
            if kind == "U":
                memories.append(([], []))
            elif kind == "F":
                memories[-1][0].append(int(rest[2]))
            elif kind in "QG":
                memories[-1][1].append(int(rest[-1]))
        words = np.zeros((len(stems), a.PLACES), "<f4")
        for details, others in memories:
            having = collections.Counter(s for row in details for s in set(stems[row]))
            for row in dict.fromkeys(details + others):
                for s in sorted(set(stems[row])):
                    number = zlib.crc32(s.encode())
                    rarity = math.log(1 + len(details) / having[s]) if having[s] else 0.0
                    words[row, number % a.PLACES] += rarity * (1 if number & 0x80000000 else -1)
        lengths = np.linalg.norm(words, axis=1, keepdims=True)
        words /= np.where(lengths > 0, lengths, 1)
        shutil.copy(work / f"locomo-{part}.terms", work / f"{name}.terms")
        for share in (0.25, 0.5):
            joined = np.hstack([vectors * math.sqrt(1 - share), words * math.sqrt(share)])
            joined.astype("<f4").tofile(work / f"{name}-words{share}.vectors")
            text = "\n".join([f"D {joined.shape[1]}", *lines[1:]]) + "\n"
            (work / f"{name}-words{share}.events").write_text(text)
    for share in (0.25, 0.5):
        match = a.fit(work, "locomo-own-tuning", share)
        fits[share] = {f"{kind}-keywords-{share}": f"{kind} {match} thrift=0{more}"
                       for kind, more in (("plain", ""), ("engram", " hops=1 link=0.25"))}
        print(f"\nEach conversation's own rare words, LoCoMo's tuning part, share {share}:")
        rows = a.run(work, "locomo-own-tuning", fits[share], a.BUDGETS["locomo"], share)
        show("locomo-own-tuning", rows, a.BUDGETS["locomo"])
        tuned[share] = sum(a.score("locomo-own-tuning", some) for some in rows.values())
    share = max(tuned, key=tuned.get)
    print(f"\nThe better share, {share}, on LoCoMo's test part:")
    rows = a.run(work, "locomo-own-test", fits[share], a.BUDGETS["locomo"], share)
    show("locomo-own-test", rows, a.BUDGETS["locomo"])
    tested = a.results("locomo-test")
    for new in fits[share]:
        for old in ("plain", "within", "recipe"):
            gained = [a.difference("locomo", rows[new, b], tested[old, b]) for b in a.BUDGETS["locomo"]]
            print(f"  {new} against {old}: " + ", ".join("{:+.1f} ({:+.1f} to {:+.1f})".format(*g) for g in gained))


def most_alike(work):
    """The recipe's cut-off works by rank, and every other version's by
    probability. Here plain search stays quiet by rank too."""
    print("\nPlain search on LoCoMo that wakes a fixed number of messages:")
    for part in ("tuning", "test"):
        lines = (work / f"locomo-{part}.events").read_text().splitlines()
        vectors = np.fromfile(work / f"locomo-{part}.vectors", "<f4").reshape(-1, int(lines[0].split()[1]))
        for most in (2, 3, 4):
            shares, wrong, details, asked = [], [], {}, None
            for line in [*lines[1:], "U 0"]:
                kind, *rest = line.split()
                if kind == "N":
                    needed.add(int(rest[0]))
                    continue
                if asked is not None and needed:
                    places = list(details)
                    alike = vectors[[details[p] for p in places]] @ vectors[asked]
                    woke = {places[i] for i in np.argsort(-alike, kind="stable")[:most]}
                    shares.append(len(woke & needed) / len(needed))
                    wrong.append(len(woke - needed))
                asked, needed = (int(rest[-1]) if kind == "Q" else None), set()
                if kind == "U":
                    details = {}
                elif kind == "F":
                    details[int(rest[0])] = int(rest[2])
            print(f"  {part}, {most} messages: found {100 * np.mean(shares):.1f}, wrong {np.mean(wrong):.2f}")


def without_gists(work):
    """Do associations gain anything in WildChat, or do they only fill up
    engrams whose gist is paid for? And how good is version 4 without gists?"""
    settings = json.loads((a.HERE / "settings.json").read_text())["wildchat"]["versions"]
    names = ("within", "strength")
    versions = {f"{name}-free-gists": f"{settings[name]} free_gists=1" for name in names}
    budgets = a.BUDGETS["wildchat"]
    rows, tested = a.run(work, "wildchat-test", versions, budgets), a.results("wildchat-test")
    print("\nWildChat's test part with free gists, 120 and 50 tokens:")
    show("wildchat-test", rows, budgets)
    rows |= {key: tested[key] for key in tested if key not in rows}
    for new, old in (("within-free-gists", "similarity-free-gists"), ("strength-free-gists", "within-free-gists"),
                     ("whole-free-gists", "strength-free-gists"), ("strength-free-gists", "plain"),
                     ("strength-free-gists", "recipe"), ("strength-free-gists", "graph-free-gists")):
        gained = [a.difference("wildchat-test", rows[new, b], rows[old, b]) for b in budgets]
        print(f"  {new} against {old}: " + ", ".join("{:+.1f} ({:+.1f} to {:+.1f})".format(*g) for g in gained))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--work", type=Path, required=True, help="the folder that the test used")
    work = parser.parse_args().work
    without_cut_off(work)
    own_words(work)
    most_alike(work)
    without_gists(work)
