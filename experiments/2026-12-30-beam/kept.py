# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy==2.6.0", "snowballstemmer==3.0.1", "pyarrow==27.0.0"]
# ///
"""Counts for how many questions a memory still has something of every needed
message, after half of BEAM's tokens are forgotten. No model answers.

usage: uv run kept.py <folder with BEAM's files> <URL of a server that counts tokens>

"at the end" chooses once, with every word counted. "during" chooses after every
message, by how rare the words are against everything said until then.
"""
import sys
from multiprocessing import Pool
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "2026-12-30-forgetting"))
from during import answers, left  # noqa: E402


def check(one):
    model = answers.Model(sys.argv[2], Path("/dev/null"))
    found = []
    for unit in ("whole", "pieces"):
        cut = answers.Conversation(one, unit)
        cut.forget(50, model, cut.own_rarity())
        for when, memory in (("at the end", cut), ("during", left(one, unit, model, 0.5, "share")[0])):
            message = [place[0] for place in memory.stored]
            has = {message[place] for place in memory.kept}
            for question in one["questions"]:
                needed = {message[place] for place in memory.evidence(question)}
                if needed and not question["unanswerable"]:
                    found.append((unit, when, needed <= has))
    return found


def main():
    with Pool(4) as pool:
        rows = [row for some in pool.imap(check, answers.load(Path(sys.argv[1]), "beam")) for row in some]
    for unit, when in dict.fromkeys(row[:2] for row in rows):
        had = [row[2] for row in rows if row[:2] == (unit, when)]
        print(f"{unit:7} {when:11} {100 * sum(had) / len(had):5.1f}% of {len(had)}")


if __name__ == "__main__":
    main()
