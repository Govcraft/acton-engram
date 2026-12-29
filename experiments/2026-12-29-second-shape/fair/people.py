# /// script
# requires-python = ">=3.11"
# dependencies = ["huggingface-hub>=1", "model2vec==0.13.0", "numpy==2.6.0", "snowballstemmer==3.0.1"]
# ///
"""The people that chats.py found, as memories for engram-replay.

usage: uv run people.py <work folder of chats.py> <work folder of the first test> [name least most]

Without the last three it takes everyone with ten or more sessions. With them it
takes people with `least` to `most` sessions, and files them under `name`.

Prepares them exactly as the first test did. How rare a word is still comes
from the first test's tuning people, so nothing here is learned from the new
chats. It scores nothing. The texts stay in the work folder, never in the
repository.
"""
import collections
import gc
import pickle
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "2026-12-28-associations"))
import associations as first  # noqa: E402

NAME = "wildchat-later"
MOST_DETAILS = 63  # what an engram can hold


def files(work):
    for path in sorted(work.glob("new-*.pkl")):
        yield pickle.loads(path.read_bytes())[4]


def might_count(spans, least):
    """Whether there are enough sessions, before looking at what was typed."""
    count, end = 0, None
    for start, stop in sorted(spans):
        if end is None or start - end > first.reuse.SESSION_GAP:
            count, end = count + 1, stop
        end = max(end, stop)
    return count >= least


def trimmed(lines):
    """Without the details of a message past the most that an engram can hold."""
    kept, count = [], 0
    for line in lines:
        count = count + 1 if line[0] in "NF" else 0 if line[0] == "M" else count
        if count <= MOST_DETAILS or line[0] not in "NF":
            kept.append(line)
    return kept


def main():
    work, before = Path(sys.argv[1]), Path(sys.argv[2])
    name, least, most = sys.argv[3:] or (NAME, first.reuse.SESSIONS["replay"], sys.maxsize)
    least, most = int(least), int(most)
    gc.disable()  # millions of small objects, and none in a circle
    spans = collections.defaultdict(list)
    for found in files(work):
        for key, start, stop, _, _ in found:
            spans[key].append((start, stop))
    chosen = {key for key, some in spans.items() if might_count(some, least)}
    print(f"{len(spans)} people, {len(chosen)} with enough sessions", flush=True)
    users = collections.defaultdict(list)
    for found in files(work):
        for key, *conversation in found:
            if key in chosen:
                users[key].append(conversation)

    typed_by, groups = pickle.loads((before / "wildchat.pkl").read_bytes())
    tokens = lambda text: round(len(text) / 4)  # noqa: E731
    tuning = first.Replay(tokens)
    for person in groups["tuning"]:
        first.write_person(tuning, person, typed_by)
    rarity = first.rare_stems(first.stemmed(tuning.texts))
    del tuning, groups

    replay, kept, sessions = first.Replay(tokens), 0, 0
    for key in sorted(users):
        person = first.people(users.pop(key))
        if least <= len(person) <= most:
            replay.add("U", kept)
            first.write_person(replay, person, typed_by)
            kept, sessions = kept + 1, sessions + len(person)
    del users
    before_trimming = len(replay.lines)
    replay.lines = trimmed(replay.lines)
    print(f"{before_trimming - len(replay.lines)} details left out of messages with too many", flush=True)
    print(f"{kept} people kept, {sessions} sessions, {len(replay.texts)} texts", flush=True)

    from huggingface_hub import snapshot_download
    from model2vec import StaticModel

    embedder, revision = first.reuse.MODEL
    model = StaticModel.from_pretrained(snapshot_download(embedder, revision=revision))
    vectors = model.encode(replay.texts).astype("<f4")
    vectors[~vectors.any(axis=1)] = 1.0  # no known words: like nothing in particular
    replay.write(work / name, first.models.unit(vectors), rarity)


if __name__ == "__main__":
    main()
