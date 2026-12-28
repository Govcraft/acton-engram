# /// script
# requires-python = ">=3.11"
# dependencies = ["model2vec==0.13.0", "numpy>=2,<3", "pyarrow>=20", "huggingface-hub"]
# ///
"""Measures when details come back in real conversations.

`prepare` downloads WildChat-1M, checks it, and writes two sets of users to a
work folder. `pattern` measures when details come back. The work folder holds
people's text, so keep it out of git. Only counts are printed.

A detail is a rare word that a user typed. It is needed again when the user
types it again in a later session.
"""

import argparse
import collections
import hashlib
import json
import math
import pickle
import re
import urllib.request
from multiprocessing import Pool
from pathlib import Path

import numpy as np

DATASET = "https://huggingface.co/datasets/allenai/WildChat-1M/resolve/f12f35c1a0a6084770f68fa40a6167d36b1984e1/data/"
MODEL = ("minishlab/potion-base-8M", "bf8b056651a2c21b8d2565580b8569da283cab23")
SHARDS = [
    "26f20268b34238aa38fe898eed618232c1f6be52371ea398e1bbd983f15c1882",
    "f10fa35bb52703baad5e3177d3382d63b855fce9e9d1b9ab1fe2f0e762464f2a",
    "9a4912ec14c1012970f57b6710518dda17dbf6cdfb9b6e694880f5456b0b031f",
    "3f2d50ee227e32848f6c4fdb0f8ea543b379b2219bec72be9446e232d3d2a670",
    "08c7e0c31edc120606d67cfa82486471d82945a7a414761501ea44b1ab0cd804",
    "1caab40d8d4f01d76d8e1fa03e80f31b2f4d8b8b4c47cb3aa0280f4467e04555",
    "0bd2fff31c74feb6b44b0397b4e7ab6285dd69ccbe4cc8b5f19c42cdbf691303",
    "f498ea6771be5bf00d259ec76bd9fba51ceaa99c76147a0bb95fd7fa1769b984",
    "a69578183dde5de1aa94134da2d7c2d13f00d88a577ef91140a492fbbbf10792",
    "d2eb8868323274c60c9fd5437eaf2159a08ac278598b1197bc20ac04c633648a",
    "328b0d702d91ffd47e51aff2de56d74d0f2b874a31f2530f1948474a582f0467",
    "a458b915aeab7a4a81bd18770f33c3ebb908c91e67d916db5525819c88dbe778",
    "5353f1a829ac86de165c2fb537a30d7d756259dbe37a8a0fa6ec791321a37d6e",
    "440be579bf012a6e98d179b8dd0bedd73634e5527f7000c067d19c88b5cefa6c",
]

SESSION_GAP = 3600  # seconds without a message
LONGEST_TYPED = 2000  # characters; longer messages are mostly pasted
RARE = 50  # a detail is a word that at most this many tuning users typed
SESSIONS = {"pattern": 5, "replay": 10}
PIECES = 6  # the most new pieces from one message
MATCH = 0.1  # least similarity at which a session gave a detail a chance
WORD = re.compile(r"[A-Za-z][A-Za-z0-9_'\-]+|\d[\d.,:/\-]*\d|\d")


def words(text):
    """Every word with its place, in lower case."""
    return [(w.group().lower().strip("'-_"), w.span()) for w in WORD.finditer(text)]


# --- prepare ---------------------------------------------------------------


def download(folder):
    folder.mkdir(parents=True, exist_ok=True)
    for number, expected in enumerate(SHARDS):
        name = f"train-{number:05}-of-{len(SHARDS):05}.parquet"
        path = folder / name
        if not path.exists():
            urllib.request.urlretrieve(DATASET + name, path)
        with path.open("rb") as file:
            found = hashlib.file_digest(file, "sha256").hexdigest()
        if found != expected:
            raise SystemExit(f"{name} has sha256 {found}, expected {expected}")
        yield path


def user_key(address, header):
    """One browser at one address. It can still be several people."""
    header = header or {}
    parts = [address, header.get("user-agent"), header.get("accept-language")]
    return hashlib.sha256("\x1f".join(p or "" for p in parts).encode()).hexdigest()


def read_shard(path):
    import pyarrow.parquet as parquet

    found = []
    columns = ["timestamp", "conversation", "language", "hashed_ip", "header"]
    for batch in parquet.ParquetFile(path).iter_batches(2000, columns=columns):
        for row in batch.to_pylist():
            if row["language"] != "English":
                continue
            turns = row["conversation"]
            times = [t["timestamp"] for t in turns if t.get("timestamp")] or [row["timestamp"]]
            typed = [t["content"] or "" for t in turns if t["role"] == "user"]
            replies = [len(t["content"] or "") for t in turns if t["role"] != "user"]
            key = user_key(row["hashed_ip"], row["header"])
            found.append((key, min(times).timestamp(), max(times).timestamp(), typed, replies))
    return found


def sessions(conversations):
    """Groups a user's conversations. A gap of an hour starts a new session."""
    groups = []
    for conversation in sorted(conversations, key=lambda c: (c[0], c[1])):
        if groups and conversation[0] - max(c[1] for c in groups[-1]) <= SESSION_GAP:
            groups[-1].append(conversation)
        else:
            groups.append([conversation])
    return groups


def runs(tokens, length=8):
    return {tuple(tokens[i : i + length]) for i in range(max(1, len(tokens) - length + 1))}


def typed_messages(conversations):
    """A user's sessions as lists of (tokens so far, text).

    Leaves out a message sent before, one that mostly repeats text from an
    earlier session, and one too long to have been typed. Their tokens count.
    """
    result, activity, sent, old = [], 0.0, set(), set()
    for group in sessions(conversations):
        messages, new = [], set()
        for _, _, typed, replies in group:
            for text in typed:
                if text in sent:
                    continue
                sent.add(text)
                activity += min(2000, len(text) / 4)
                tokens = [w for w, _ in words(text)]
                if not tokens:
                    continue
                here = runs(tokens)
                new |= here
                if len(here & old) / len(here) < 0.5 and len(text) <= LONGEST_TYPED:
                    messages.append((activity, text))
            activity += sum(min(2000, size / 4) for size in replies)
        old |= new
        if messages:
            result.append(messages)
    return result


def prepare(work):
    users = collections.defaultdict(list)
    with Pool() as pool:
        for rows in pool.imap(read_shard, list(download(work / "wildchat"))):
            for key, *conversation in rows:
                users[key].append(conversation)
    groups = {"tuning": {}, "test": {}}
    for key, conversations in sorted(users.items()):
        groups["tuning" if int(key[:8], 16) % 5 == 0 else "test"][key] = conversations

    typed_by = collections.Counter()
    for conversations in groups["tuning"].values():
        typed_by.update({w for c in conversations for t in c[2] for w, _ in words(t[:4000])})
    known = {"users": len(groups["tuning"]), "typed_by": typed_by}
    for name, members in groups.items():
        kept = [typed_messages(c) for c in members.values()]
        kept = [s for s in kept if len(s) >= SESSIONS["pattern"]]
        with (work / f"{name}.pkl").open("wb") as file:
            pickle.dump({"known": known, "sessions": kept}, file)
        print(f"{name}: {len(members)} users, {len(kept)} with {SESSIONS['pattern']} or more sessions")


# --- replay files ----------------------------------------------------------


def replay_files(work, name):
    """Writes what the replay needs, as numbers. No text goes in."""
    from huggingface_hub import snapshot_download
    from model2vec import StaticModel

    model = StaticModel.from_pretrained(snapshot_download(MODEL[0], revision=MODEL[1]))
    with (work / f"{name}.pkl").open("rb") as file:
        data = pickle.load(file)
    typed_by = data["known"]["typed_by"]
    lines, texts = [], []

    def row(text):
        texts.append(text)
        return len(texts) - 1

    people = [s for s in data["sessions"] if len(s) >= SESSIONS["replay"]]
    for person in people:
        lines.append("U")
        places = {}
        for session in person:
            said = set()
            for activity, text in session:
                first = {}
                for word, span in words(text):
                    if word not in said:
                        first.setdefault(word, span)
                again = [w for w in first if w in places]
                fresh = [w for w in first if w not in places and typed_by[w] <= RARE]
                fresh = sorted(fresh, key=lambda w: typed_by[w])[:PIECES]
                said |= first.keys()
                # The message without the details it needs, as if the user
                # counted on the memory for them.
                cue = " ".join(w for w, _ in words(text) if w not in again)
                lines.append(f"M {activity:.2f} {row(cue)}")
                for word in again + fresh:
                    kind = "N" if word in places else "F"
                    place = places.setdefault(word, len(places))
                    phrase = around(text, first[word])
                    lines.append(f"{kind} {place} {max(1, round(len(phrase) / 4))} {row(phrase)}")
    vectors = model.encode(texts).astype("<f4")
    vectors[~vectors.any(axis=1)] = 1.0  # no known words: like nothing in particular
    vectors /= np.linalg.norm(vectors, axis=1, keepdims=True)
    (work / f"{name}.events").write_text("\n".join(lines) + "\n")
    vectors.tofile(work / f"{name}.vectors")
    print(f"{name}: {len(people)} users to replay, {len(texts)} vectors of {vectors.shape[1]}")


def fit(work, name):
    """Fits the crate's match curve: the chance that a stored phrase is needed,
    from its similarity to the message."""
    vectors = np.fromfile(work / f"{name}.vectors", "<f4").reshape(-1, 256)
    alike, needed = [], []
    for block in (work / f"{name}.events").read_text().split("U\n")[1:]:
        phrases, cue, wanted = {}, None, set()

        def close(cue, wanted):
            if cue is not None and phrases:
                places = list(phrases)
                alike.append(vectors[[phrases[p] for p in places]] @ vectors[cue])
                needed.append(np.array([p in wanted for p in places]))

        pending = {}
        for line in block.splitlines():
            kind, *rest = line.split()
            if kind == "M":
                close(cue, wanted)
                phrases |= pending
                cue, wanted, pending = int(rest[1]), set(), {}
            else:
                pending[int(rest[0])] = int(rest[2])
                if kind == "N":
                    wanted.add(int(rest[0]))
        close(cue, wanted)
    x, y = np.concatenate(alike).astype(float), np.concatenate(needed).astype(float)
    slope, start = 1.0, -4.0
    for _ in range(50):  # Newton's method for logistic regression
        chance = 1 / (1 + np.exp(-(slope * x + start)))
        weight, error = chance * (1 - chance), y - chance
        curve = np.array([[(weight * x * x).sum(), (weight * x).sum()], [(weight * x).sum(), weight.sum()]])
        step = np.linalg.solve(curve, [(error * x).sum(), error.sum()])
        slope, start = slope + step[0], start + step[1]
    print(json.dumps({"pairs": len(x), "needed": int(y.sum()), "slope": round(slope, 2), "middle": round(-start / slope, 3)}))


RANKERS = {
    "similarity": [0],
    "similarity, recency": [0, 1],
    "similarity, uses": [0, 2],
    "similarity, recency, uses": [0, 1, 2],
    "similarity, recency, uses, missed chances": [0, 1, 2, 3],
    "similarity, missed chances": [0, 3],
}
BUDGETS = [120, 50]
GIST_TOKENS = 4


def scenes(work, name, curve):
    """For every person, each message with what a memory that never forgets
    knows about its pieces: features, tokens, origin and whether needed."""
    vectors = np.fromfile(work / f"{name}.vectors", "<f4").reshape(-1, 256)
    for block in (work / f"{name}.events").read_text().split("U\n")[1:]:
        messages = []
        for line in block.splitlines():
            kind, *rest = line.split()
            if kind == "M":
                messages.append((float(rest[0]), int(rest[1]), []))
            else:
                messages[-1][2].append((kind == "N", *map(int, rest)))
        count = 1 + max((d[1] for m in messages for d in m[2]), default=0)
        phrase, tokens, origin = (np.zeros(count, int) for _ in range(3))
        last, uses, missed = (np.zeros(count) for _ in range(3))
        scene, known = [], 0
        for number, (activity, cue, details) in enumerate(messages):
            needed = np.zeros(known, bool)
            needed[[d[1] for d in details if d[0]]] = True
            if known:
                alike = (vectors[phrase[:known]] @ vectors[cue]).astype(float)
                since = np.log1p((activity - last[:known]) / 1000)
                features = np.stack([alike, since, np.log(uses[:known]), np.log1p(100 * missed[:known])], 1)
                scene.append((features, tokens[:known].copy(), origin[:known].copy(), needed))
                missed[:known] += np.where(needed, 0, 1 / (1 + np.exp(-curve[0] * (alike - curve[1]))))
            for again, place, size, row in details:
                phrase[place], tokens[place], last[place] = row, size, activity
                uses[place], missed[place] = uses[place] + 1, 0
                if not again:
                    origin[place] = number
                known = max(known, place + 1)
        yield scene


def logistic(x, y):
    """Logistic regression by Newton's method. The first weight is the start."""
    x = np.column_stack([np.ones(len(x)), x])
    weights = np.zeros(x.shape[1])
    weights[0] = math.log(y.mean() / (1 - y.mean()))
    for _ in range(30):
        chance = 1 / (1 + np.exp(-x @ weights))
        step = np.linalg.solve((x * (chance * (1 - chance))[:, None]).T @ x, x.T @ (y - chance))
        weights += step
        if np.abs(step).max() < 1e-9:
            break
    return weights


def supplied(chance, tokens, origin, budget):
    """The crate's choice: best chance for each token first, and the first piece
    of a message also pays for its gist."""
    chosen, opened = np.zeros(len(chance), bool), set()
    for piece in np.argsort(-chance / tokens, kind="stable"):
        cost = tokens[piece] + (0 if origin[piece] in opened else GIST_TOKENS)
        if cost <= budget:
            budget -= cost
            opened.add(origin[piece])
            chosen[piece] = True
        if budget < 1:
            break
    return chosen


def rank(work, name, weights_file):
    """Compares ways to rank pieces for recall, with nothing ever deleted."""
    curve = (5.92, 1.265)  # from `fit` on the tuning users
    if name == "tuning":
        people = list(scenes(work, name, curve))
        x = np.concatenate([s[0] for scene in people for s in scene])
        y = np.concatenate([s[3] for scene in people for s in scene]).astype(float)
        weights = {r: [round(float(w), 4) for w in logistic(x[:, c], y)] for r, c in RANKERS.items()}
        weights_file.write_text(json.dumps(weights, indent=2) + "\n")
    weights = json.loads(weights_file.read_text())
    lines = ["person,ranker,budget,needed,found"]
    for person, scene in enumerate(scenes(work, name, curve)):
        asked = [s for s in scene if s[3].any()]
        for ranker, columns in RANKERS.items():
            start, *slopes = weights[ranker]
            for budget in BUDGETS:
                found = 0
                for features, tokens, origin, needed in asked:
                    chance = 1 / (1 + np.exp(-(start + features[:, columns] @ np.array(slopes))))
                    found += int((supplied(chance, tokens, origin, budget) & needed).sum())
                total = sum(int(s[3].sum()) for s in asked)
                lines.append(f'{person},"{ranker}",{budget},{total},{found}')
    (work / f"{name}-ranks.csv").write_text("\n".join(lines) + "\n")


def compare(work, name, first, second):
    """Prints how two settings differ, for each budget. Every person with at
    least five needed details counts the same. The interval resamples people."""
    import csv

    found = collections.defaultdict(dict)
    for path in [work / f"{name}-outcomes.csv", work / f"{name}-ranks.csv"]:
        with path.open() as file:
            for r in csv.DictReader(file):
                if int(r["needed"]) >= 5:
                    setting = r.get("ranker") or f"{float(r['fade_activity']):g}:{r['missed_ages']}"
                    share = 100 * int(r["found"]) / int(r["needed"])
                    found[int(r["budget"]), setting][int(r["person"])] = (share, int(r["found"]), int(r["needed"]))
    for budget in BUDGETS:
        a, b = found[budget, first], found[budget, second]
        both = np.array([(a[p][0], b[p][0]) for p in sorted(a)])
        gain = both[:, 1] - both[:, 0]
        picks = np.random.default_rng(2027).choice(len(gain), (10_000, len(gain)))
        low, high = np.percentile(gain[picks].mean(1), [2.5, 97.5])
        pooled = [100 * sum(v[1] for v in x.values()) / sum(v[2] for v in x.values()) for x in (a, b)]
        print(json.dumps({
            "budget": budget, "from": first, "to": second, "people": len(gain),
            "found": [round(float(v), 2) for v in both.mean(0)],
            "gain": round(float(gain.mean()), 2), "low": round(float(low), 2), "high": round(float(high), 2),
            "all needs together": [round(v, 2) for v in pooled],
        }))


def around(text, span, each_side=5):
    before = text[: span[0]].split()[-each_side:]
    after = text[span[1] :].split()[:each_side]
    return " ".join([*before, text[slice(*span)], *after])


# --- pattern ---------------------------------------------------------------


def chances(job):
    """One row for every session after a detail's first, with its history."""
    number, person, known = job
    typed_by, total = known["typed_by"], known["users"]
    sets = [({w for w, _ in words(t)}, s, a) for s, ms in enumerate(person) for a, t in ms]
    place = {}
    for message, _, _ in sets:
        for word in sorted(message):
            place.setdefault(word, len(place))
    session = np.array([s for _, s, _ in sets])
    weight = {w: math.log((total + 1) / (typed_by[w] + 1)) for w in place}
    matrix = np.zeros((len(sets), len(place)), np.float32)
    for r, (message, _, _) in enumerate(sets):
        for word in message:
            matrix[r, place[word]] = weight[word]
    sizes, dots = (matrix**2).sum(1), matrix @ matrix.T
    members = [np.flatnonzero(session == s) for s in range(len(person))]
    rows = []
    for word, column in place.items():
        if typed_by[word] > RARE:
            continue
        has, own = matrix[:, column] > 0, weight[word] ** 2
        first = session[has][0]
        context = np.flatnonzero(has & (session == first))
        uses, missed, matched, last = 1, 0, 0, first
        for now in range(first + 1, len(person)):
            here = members[now]
            # Similarity to where the detail was last typed, without the detail.
            dot = dots[np.ix_(here, context)] - own * has[here][:, None]
            size = np.sqrt(np.maximum(sizes[here] - own * has[here], 1e-9))[:, None]
            size = size * np.sqrt(np.maximum(sizes[context] - own, 1e-9))[None]
            alike, used = float((dot / size).max()), bool(has[here].any())
            rows.append((number, now, uses, missed, matched, now - last, now - first, alike, used))
            matched += alike >= MATCH
            if used:
                uses, missed, last, context = uses + 1, 0, now, here[has[here]]
            else:
                missed += alike >= MATCH
    return np.array(rows, np.float32).reshape(-1, 9)


def ratio(rows, exposed, other, strata, draws=2000):
    """The Mantel-Haenszel risk ratio: how much likelier use is in `exposed`
    than in `other`, within groups that agree on `strata`. The interval
    resamples users."""
    both = exposed | other
    groups = np.stack([s[both] for s in strata])
    key = np.unique(groups, axis=1, return_inverse=True)[1].ravel()
    e, used, user = exposed[both], rows[both, 8] > 0, rows[both, 0].astype(int)
    size, ones = np.bincount(key), np.bincount(key, e)
    top = np.bincount(key, e & used) * (size - ones) / size
    bottom = np.bincount(key, ~e & used) * ones / size
    owner = np.zeros(len(size), int)
    owner[key] = user
    top, bottom = np.bincount(owner, top), np.bincount(owner, bottom)
    counted = np.flatnonzero(top + bottom)
    random = np.random.default_rng(2027)
    picks = random.choice(counted, (draws, len(counted)))
    spread = top[picks].sum(1) / np.maximum(bottom[picks].sum(1), 1e-9)
    low, high = np.percentile(spread, [2.5, 97.5])
    return {
        "ratio": round(float(top.sum() / bottom.sum()), 3),
        "low": round(float(low), 3),
        "high": round(float(high), 3),
        "users": len(counted),
        "uses": [int((e & used).sum()), int((~e & used).sum())],
    }


def pattern(work, name):
    with (work / f"{name}.pkl").open("rb") as file:
        data = pickle.load(file)
    jobs = ((n, person, data["known"]) for n, person in enumerate(data["sessions"]))
    with Pool() as pool:
        rows = np.concatenate(pool.map(chances, jobs, 8))
    user, now, uses, missed, matched, gap, _, alike, used = rows.T
    match = alike >= MATCH
    level = np.digitize(alike, [0.05, 0.1, 0.15, 0.2, 0.25, 0.3, 0.4, 0.5, 0.6])
    few, wait = np.minimum(uses, 5), np.digitize(gap, [2, 3, 4, 6, 9, 14, 21, 33])
    same = (user, now, few, level)
    repeated = match & (uses >= 2) & (matched >= 2)

    def share(which):
        return [int(which.sum()), round(100 * float(used[which].mean()), 2)]

    result = {
        "users": len(data["sessions"]),
        "chances": len(rows),
        "uses": int(used.sum()),
        "percent_needed_by_gap": {
            f"{a}-{b}": share(match & (gap >= a) & (gap <= b))
            for a, b in [(1, 1), (2, 2), (3, 4), (5, 8), (9, 16), (17, 9999)]
        },
        "percent_needed_by_uses": {
            f"{a}-{b}": share(match & (uses >= a) & (uses <= b))
            for a, b in [(1, 1), (2, 3), (4, 8), (9, 9999)]
        },
        "fading: gap of 5 or more against 1": ratio(rows, match & (gap >= 5), match & (gap == 1), same),
        "order: 2 or more missed against 0 or 1, same uses and chances": ratio(
            rows, repeated & (missed >= 2), repeated & (missed <= 1), (user, now, uses, matched)
        ),
        "uses: 2 or more against 1, same missed": ratio(
            rows, match & (uses >= 2), match & (uses == 1), (user, now, level, missed)
        ),
        "missed chances: 2 or more against 0 or 1, same gap": ratio(
            rows, match & (missed >= 2), match & (missed <= 1), (*same, wait)
        ),
    }
    print(json.dumps(result, indent=2))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("step", choices=["prepare", "replay-files", "fit", "rank", "pattern", "compare"])
    parser.add_argument("--work", type=Path, required=True, help="a folder outside git")
    parser.add_argument("--users", choices=["tuning", "test"], default="tuning")
    parser.add_argument("--settings", nargs=2, metavar=("FROM", "TO"), help="for `compare`")
    options = parser.parse_args()
    if options.step == "prepare":
        prepare(options.work)
    elif options.step == "replay-files":
        replay_files(options.work, options.users)
    elif options.step == "fit":
        fit(options.work, options.users)
    elif options.step == "rank":
        rank(options.work, options.users, Path(__file__).with_name("weights.json"))
    elif options.step == "compare":
        compare(options.work, options.users, *options.settings)
    else:
        pattern(options.work, options.users)


if __name__ == "__main__":
    main()
