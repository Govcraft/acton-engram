# /// script
# requires-python = ">=3.11"
# dependencies = [
#   "huggingface-hub", "llama-cpp-python==0.3.38", "model2vec==0.13.0",
#   "numpy>=2,<3", "pyarrow>=20", "snowballstemmer==3.0.1",
# ]
# ///
"""Tests what associations wake, by replaying conversations through the crate.

`wildchat`, `locomo` and `stories` write what the replay needs, as numbers.
`tune` chooses every setting on the tuning data. `test` runs the chosen
versions, and `compare` prints the tables. See plan.md for what is measured.

The work folder holds people's text, so keep it out of git. Nothing that this
prints or writes elsewhere has any text in it.
"""

import argparse
import collections
import csv
import hashlib
import json
import math
import os
import pickle
import random
import subprocess
import sys
import zlib
from multiprocessing import Pool
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
sys.path[:0] = [str(HERE.parent / "2026-12-28-real-reuse"), str(HERE.parent / "embedding_models")]

import compare as models  # noqa: E402
import reuse  # noqa: E402

GIST_WORDS = 12
TOGETHER = 6  # messages in one engram of LoCoMo
PLACES = 1024  # numbers that hold the hashed keywords
TUNING_CONVERSATIONS = 3
RESAMPLES = 10_000


# --- writing a replay --------------------------------------------------------


class Replay:
    """Steps and texts, written as numbers for the `engram-replay` program.

    D length             the length of every embedding
    U group              a new memory, and whose result it counts towards
    M activity day cue   wake on a message, then settle and form
    S activity day       form, without waking
    Q cue                wake, and change nothing
    G tokens text        the gist of the engram that this step forms
    N place tokens text  a detail that this step needs
    F place tokens text  a detail that is new
    """

    def __init__(self, tokens, prompt=""):
        self.lines, self.texts, self.seen, self.tokens = [], [], {}, tokens
        self.prompt = prompt

    def row(self, text):
        if text not in self.seen:
            self.seen[text] = len(self.texts)
            self.texts.append(text)
        return self.seen[text]

    def add(self, kind, *fields):
        self.lines.append(" ".join([kind, *map(str, fields)]))

    def phrase(self, kind, text, place=None):
        fields = [] if place is None else [place]
        self.add(kind, *fields, max(1, self.tokens(text)), self.row(text))

    def write(self, path, vectors, rarity=None):
        """Also writes the stems of every text, for BM25, and one set of
        embeddings with keywords in them for each share."""
        stems = stemmed([text.removeprefix(self.prompt) for text in self.texts])
        rarity = rarity or rare_stems(stems)
        path.parent.mkdir(parents=True, exist_ok=True)
        numbers = {}
        with path.with_suffix(".terms").open("w") as file:
            for stem in stems:
                ids = (numbers.setdefault(s, len(numbers)) for s in stem)
                file.write(" ".join(map(str, ids)) + "\n")
        for share in (0, 0.25, 0.5):
            name = path.with_name(path.name + (f"-words{share}" if share else ""))
            with name.with_suffix(name.suffix + ".vectors").open("wb") as file:
                for start in range(0, len(stems), 50_000):  # all at once is too much memory
                    joined = vectors[start : start + 50_000]
                    if share:
                        words = keywords(stems[start : start + 50_000], rarity)
                        joined = np.hstack([joined * math.sqrt(1 - share), words * math.sqrt(share)])
                    joined.astype("<f4").tofile(file)
            lines = [f"D {joined.shape[1]}", *self.lines]
            name.with_suffix(name.suffix + ".events").write_text("\n".join(lines) + "\n")
        print(f"{path.name}: {sum(l[0] == 'U' for l in self.lines)} memories, {len(self.texts)} texts")
        return rarity


def stemmed(texts):
    import snowballstemmer

    stemmer = snowballstemmer.stemmer("english")
    known = {}

    def stem(word):
        if word not in known:
            known[word] = stemmer.stemWord(word)
        return known[word]

    return [[stem(word) for word in models.words(text)] for text in texts]


def rare_stems(stems):
    """How rare each stem is among these texts: ln(1 + texts / texts with it)."""
    having = collections.Counter(s for stem in stems for s in set(stem))
    return {stem: math.log(1 + len(stems) / count) for stem, count in having.items()}


def keywords(stems, rarity):
    """Every text as a unit vector with a place for each stem, by its hash."""
    unseen = max(rarity.values())
    vectors = np.zeros((len(stems), PLACES), "<f4")
    for row, stem in zip(vectors, stems):
        for s in sorted(set(stem)):  # in one order, so sums round alike
            number = zlib.crc32(s.encode())
            row[number % PLACES] += rarity.get(s, unseen) * (1 if number & 0x80000000 else -1)
    lengths = np.linalg.norm(vectors, axis=1, keepdims=True)
    return vectors / np.where(lengths > 0, lengths, 1)


def opening(text, without=()):
    """The first words of a text, for a gist."""
    kept = [text[a:b] for word, (a, b) in reuse.words(text) if word not in without]
    return " ".join(kept[:GIST_WORDS]) or "a message"


# --- WildChat ----------------------------------------------------------------


class Dated(str):
    """A message that knows when its conversation began, in days."""

    day = 0.0


def dated(text, seconds):
    text = Dated(text)
    text.day = seconds / 86_400
    return text


def people(job):
    """The dated sessions of everyone in one part of the users."""
    conversations = [[c[0], c[1], [dated(t, c[0]) for t in c[2]], c[3]] for c in job]
    sessions = reuse.typed_messages(conversations)
    return [[(a, t.day, str(t)) for a, t in s] for s in sessions]


def wildchat(work):
    from huggingface_hub import snapshot_download
    from model2vec import StaticModel

    kept = work / "wildchat.pkl"
    if not kept.exists():
        users = collections.defaultdict(list)
        with Pool(4) as pool:
            for rows in pool.imap(reuse.read_shard, list(reuse.download(work / "wildchat"))):
                for key, *conversation in rows:
                    users[key].append(conversation)
            tuning = {key for key in users if int(key[:8], 16) % 5 == 0}
            typed_by = collections.Counter()
            for key in tuning:
                typed_by.update({w for c in users[key] for t in c[2] for w, _ in reuse.words(t[:4000])})
            groups = {}
            for name, chosen in (("tuning", tuning), ("test", users.keys() - tuning)):
                found = pool.map(people, [users[key] for key in sorted(chosen)], chunksize=200)
                groups[name] = [s for s in found if len(s) >= reuse.SESSIONS["replay"]]
        kept.write_bytes(pickle.dumps((typed_by, groups)))
    typed_by, groups = pickle.loads(kept.read_bytes())
    model = StaticModel.from_pretrained(snapshot_download(reuse.MODEL[0], revision=reuse.MODEL[1]))
    rarity = None
    for name in ("tuning", "test"):
        replay = Replay(lambda text: round(len(text) / 4))
        for number, person in enumerate(groups[name]):
            replay.add("U", number)
            write_person(replay, person, typed_by)
        vectors = model.encode(replay.texts).astype("<f4")
        vectors[~vectors.any(axis=1)] = 1.0  # no known words: like nothing in particular
        rarity = replay.write(work / f"wildchat-{name}", models.unit(vectors), rarity)


def write_person(replay, person, typed_by):
    """As in the last experiment, with a gist for every engram."""
    places = {}
    for session in person:
        said = set()
        for activity, day, text in session:
            first = {}
            for word, span in reuse.words(text):
                if word not in said:
                    first.setdefault(word, span)
            again = [w for w in first if w in places]
            fresh = [w for w in first if w not in places and typed_by[w] <= reuse.RARE]
            fresh = sorted(fresh, key=lambda w: typed_by[w])[: reuse.PIECES]
            said |= first.keys()
            cue = " ".join(w for w, _ in reuse.words(text) if w not in again)
            replay.add("M", f"{activity:.2f}", f"{day:.4f}", replay.row(cue))
            if again or fresh:
                replay.phrase("G", opening(text, {*again, *fresh}))
            for word in again + fresh:
                kind = "N" if word in places else "F"
                place = places.setdefault(word, len(places))
                replay.phrase(kind, reuse.around(text, first[word]), place)


# --- LoCoMo, LoCoMo-Plus and the stories -------------------------------------


class Harrier:
    """Harrier 0.6B, with each embedding kept on disk between runs."""

    def __init__(self, work):
        import llama_cpp

        chosen = next(model for model in models.MODELS if model.name == "harrier-0.6b")
        path = models.download(chosen.url, chosen.sha256, work / "models" / "harrier.gguf")
        self.prompt = chosen.query_prompts["memory"]
        self.model = llama_cpp.Llama(
            str(path), embedding=True, pooling_type=llama_cpp.LLAMA_POOLING_TYPE_LAST,
            n_ctx=2048, n_batch=2048, n_ubatch=2048,
            n_threads=os.cpu_count(), n_threads_batch=os.cpu_count(), verbose=False,
        )
        self.known = models.Vectors(work / "models" / "harrier.npz")

    def tokens(self, text):
        return len(self.model.tokenize(text.encode(), add_bos=False))

    def embed(self, texts):
        missing = sorted(self.known.missing(texts), key=len)
        for start in range(0, len(missing), 256):
            some = missing[start : start + 256]
            found = np.array(self.model.embed(some), dtype=np.float32)
            self.known.add(some, models.unit(found))
            print(f"  embedded {start + len(some)} of {len(missing)}", flush=True)
        return self.known.of(texts)


def locomo_data(work):
    found = []
    for name, (url, sha256) in (("locomo", models.LOCOMO), ("plus", models.LOCOMO_PLUS)):
        found.append(json.loads(models.download(url, sha256, work / "data" / f"{name}.json").read_text()))
    return found


def engrams_of(conversation):
    """Runs of messages from one session, as lists of places."""
    sessions = collections.defaultdict(list)
    for place, name in enumerate(conversation.ids):
        sessions[name.split(":")[0]].append(place)
    return [s[i : i + TOGETHER] for s in sessions.values() for i in range(0, len(s), TOGETHER)]


def write_engram(replay, gist, details):
    replay.add("S", 0, 0)
    replay.phrase("G", gist)
    for place, text in details:
        replay.phrase("F", text, place)


def said(text):
    """A message without its speaker."""
    return text.split(": ", 1)[-1]


def locomo(work):
    harrier = Harrier(work)
    raw, plus = locomo_data(work)
    conversations = [models.read_conversation(sample["conversation"]) for sample in raw]
    questions = models.locomo_searches(raw)
    hints = models.plus_searches(plus, raw)

    def write_conversation(replay, number, dealt=None):
        texts = conversations[number].texts
        for engram in dealt or engrams_of(conversations[number]):
            gist = opening(said(texts[engram[0]]))
            write_engram(replay, gist, [(place, texts[place]) for place in engram])

    def write_questions(replay, number):
        for search in (s for s in questions if s.group == number):
            replay.add("Q", replay.row(harrier.prompt + search.cue))
            for place in np.flatnonzero(search.needed):
                replay.add("N", place, 0, 0)

    rarity = None
    parts = {"tuning": range(TUNING_CONVERSATIONS), "test": range(TUNING_CONVERSATIONS, len(raw))}
    for name, numbers in parts.items():
        replay = Replay(harrier.tokens, harrier.prompt)
        for number in numbers:
            replay.add("U", number)
            write_conversation(replay, number)
            write_questions(replay, number)
        rarity = replay.write(work / f"locomo-{name}", harrier.embed(replay.texts), rarity)

    # The same engrams, with the details dealt out at random.
    luck = random.Random(0)
    replay = Replay(harrier.tokens, harrier.prompt)
    for number in parts["test"]:
        engrams = engrams_of(conversations[number])
        places = [place for engram in engrams for place in engram]
        luck.shuffle(places)
        deal = iter(places)
        replay.add("U", number)
        write_conversation(replay, number, [[next(deal) for _ in engram] for engram in engrams])
        write_questions(replay, number)
    replay.write(work / "locomo-random", harrier.embed(replay.texts), rarity)

    replay = Replay(harrier.tokens, harrier.prompt)
    for number, search in enumerate(hints):
        replay.add("U", number)
        write_conversation(replay, number % len(raw))
        added = np.flatnonzero(search.needed)
        write_engram(replay, opening(said(search.memories[added[0]])), [(p, search.memories[p]) for p in added])
        replay.add("Q", replay.row(harrier.prompt + search.cue))
        for place in added:
            replay.add("N", place, 0, 0)
    replay.write(work / "plus", harrier.embed(replay.texts), rarity)


def stories(work):
    harrier = Harrier(work)
    ours = json.loads((HERE / "stories.json").read_text())
    others = json.loads((HERE.parent / "embedding_models" / "phrases.json").read_text())["others"]
    size = len(others) // len(ours["other_gists"])
    for kind in ("related", "unrelated"):
        replay = Replay(harrier.tokens, harrier.prompt)
        for asked, story in enumerate(ours["stories"]):
            replay.add("U", asked)
            engrams = [(g, others[n * size :][:size]) for n, g in enumerate(ours["other_gists"])]
            for told in ours["stories"]:
                learned = told[kind]
                engrams.append((learned["gist"], [told["needed"], *learned["beside"]]))
            place = 0
            for gist, details in engrams:
                write_engram(replay, gist, enumerate(details, place))
                place += len(details)
            before = len(others) + sum(1 + len(s[kind]["beside"]) for s in ours["stories"][:asked])
            replay.add("Q", replay.row(harrier.prompt + story["request"]))
            replay.add("N", before, 0, 0)
        replay.write(work / f"stories-{kind}", harrier.embed(replay.texts))


# --- running the replay ------------------------------------------------------


BUDGETS = {"wildchat": (120, 50), "locomo": (500, 200), "plus": (500, 200), "stories": (60,)}
WRONG = 2  # wrong wakes for each message, for score 3
FEWEST = 5  # needed details, for a person of WildChat to count


def run(work, name, versions, budgets, words=0):
    """Plays a recording and returns {(version, budget): rows}.

    The rows are kept, so that a run that stops can go on where it was."""
    base = work / f"{name}{f'-words{words}' if words else ''}"
    files = [f"{base}.events", f"{base}.vectors", str(work / f"{name}.terms")]
    subprocess.run(["cargo", "build", "-q", "--release", "-p", "engram-replay"], check=True, cwd=ROOT)
    program = ROOT / "target" / "release" / "engram-replay"
    same = hashlib.sha256(program.read_bytes())
    for file in files:
        same.update(f"{file} {os.stat(file).st_size} {os.stat(file).st_mtime_ns}".encode())
    kept = {}
    for version, settings in versions.items():
        for budget in budgets:
            key = same.copy()
            key.update(f"{settings} {budget}".encode())
            kept[version, budget] = work / "rows" / f"{key.hexdigest()}.csv"
    missing = {version for (version, _), path in kept.items() if not path.exists()}
    if missing:
        out = work / f"rows-{os.getpid()}.csv"  # two steps can run side by side
        command = [program, "--out", out, "--recording", *files]
        for budget in budgets:
            command += ["--budget", budget]
        for version in versions:
            if version in missing:
                command += ["--version-of", f"{version} {versions[version]}"]
        subprocess.run(list(map(str, command)), check=True, cwd=ROOT)
        header, *rows = out.read_text().splitlines(keepends=True)
        out.unlink()
        (work / "rows").mkdir(exist_ok=True)
        lines = collections.defaultdict(list)
        for row in rows:
            version, budget, rest = row.split(",", 2)
            lines[version, int(budget)].append(rest)
        for key, some in lines.items():
            kept[key].write_text(header.split(",", 2)[2] + "".join(some))
    found = {}
    for key, path in kept.items():
        with path.open() as file:
            found[key] = [{name: float(value) for name, value in row.items()} for row in csv.DictReader(file)]
    return found


def units(name, rows):
    """What the scores average over: each person's share, or each
    conversation's total of shares with its number of questions."""
    if name.startswith("wildchat"):
        rows = [row for row in rows if row["needed"] >= FEWEST]
        return np.array([row["found"] / row["needed"] for row in rows]), np.ones(len(rows))
    return np.array([r["share"] for r in rows]), np.array([r["asked"] for r in rows])


def score(name, rows):
    shares, weights = units(name, rows)
    return 100 * shares.sum() / weights.sum()


def wrong_wakes(rows):
    return sum(r["wrong"] for r in rows) / sum(r["wakings"] for r in rows)


def fit(work, name, words=0):
    """Slope and middle, from every stored detail and every cue."""
    base = f"{name}{f'-words{words}' if words else ''}"
    lines = (work / f"{base}.events").read_text().splitlines()
    length = int(lines[0].split()[1])
    vectors = np.memmap(work / f"{base}.vectors", "<f4", "r").reshape(-1, length)
    alike, needed = [], []
    phrases, cue, wanted, pending = {}, None, set(), {}

    def close():
        if cue is not None and phrases:
            places = list(phrases)
            alike.append(vectors[[phrases[p] for p in places]] @ vectors[cue])
            needed.append(np.array([p in wanted for p in places]))
        phrases.update(pending)

    for line in [*lines[1:], "U 0"]:
        kind, *rest = line.split()
        if kind in "UMSQ":
            close()
            cue, wanted, pending = int(rest[-1]) if kind in "MQ" else None, set(), {}
            asked = kind == "Q"
            if kind == "U":
                phrases = {}
        elif kind in "NF":
            if not asked:
                pending[int(rest[0])] = int(rest[2])
            if kind == "N":
                wanted.add(int(rest[0]))
    slope, middle = models.fit(np.concatenate(alike).astype(float), np.concatenate(needed))
    return f"slope={slope:.3f} middle={middle:.4f}"


# --- tuning ------------------------------------------------------------------

THRIFT = (0, 0.5, 1)  # how much tokens count when choosing


class Tuning:
    def __init__(self, work, name):
        self.work, self.data, self.name = work, name, f"{name}-tuning"
        self.budgets, self.log = BUDGETS[name], []

    def best(self, part, choices, words=0):
        """The settings with the best mean of score 1 over the budgets."""
        versions = {str(number): settings for number, settings in enumerate(choices)}
        rows = run(self.work, self.name, versions, self.budgets, words)
        scores = {
            number: [score(self.name, rows[number, budget]) for budget in self.budgets]
            for number in versions
        }
        for number, settings in versions.items():
            self.log.append({"part": part, "words": words, "settings": settings, "scores": scores[number]})
            print(f"  {part}: {settings}: " + " ".join(f"{s:.2f}" for s in scores[number]), flush=True)
        return versions[max(versions, key=lambda number: sum(scores[number]))]

    def quiet(self, settings, words=0):
        """The least probability at which a version makes few wrong wakes."""
        low, high = 1e-6, 0.9
        for _ in range(3):
            tried = np.geomspace(low, high, 9)
            versions = {str(n): f"{settings} least={least:.9f}" for n, least in enumerate(tried)}
            rows = run(self.work, self.name, versions, self.budgets[:1], words)
            wrong = [wrong_wakes(rows[str(n), self.budgets[0]]) for n in range(len(tried))]
            over = [n for n, value in enumerate(wrong) if value > WRONG]
            if not over:
                break  # quiet enough at any setting
            low, high = tried[over[-1]], tried[min(over[-1] + 1, len(tried) - 1)]
        nearest = min(range(len(tried)), key=lambda n: (abs(wrong[n] - WRONG), n))
        print(f"  {settings}: least {tried[nearest]:.6f} gives {wrong[nearest]:.2f} wrong", flush=True)
        return round(float(tried[nearest]), 9)


def tune(work):
    chosen, log = {}, {}
    for name in ("locomo", "wildchat"):
        t = Tuning(work, name)
        used = name == "wildchat"
        match = fit(work, t.name)
        versions = {
            "plain": t.best("plain", [f"plain {match} thrift={h}" for h in THRIFT]),
            "similarity": t.best("similarity", [f"engram {match} thrift={h}" for h in THRIFT]),
        }
        versions["within"] = t.best("within", [
            f"{versions['similarity']} hops={hops} link={link}"
            for hops in (1, 2) for link in (0.1, 0.25, 0.5, 0.75, 0.95)
        ])
        whole = versions["within"]
        if used:
            versions["use"] = t.best("use", [f"{whole} boost={b}" for b in (0.1, 0.25, 0.5)])
            versions["strength"] = t.best("strength", [f"{versions['use']} ease={e}" for e in (0.25, 0.5, 1, 2)])
            fades = (20_000, 40_000, 80_000)
            versions["fading"] = whole = t.best("fading", [
                f"{versions['strength']} trace_fade={a} link_fade={b}" for a in fades for b in fades
            ])
            versions["no-associations"] = whole.replace("hops=1", "hops=0").replace("hops=2", "hops=0")
            versions["full-credit"] = f"{whole} full_credit=1"
        versions["graph"] = t.best("graph", [
            f"graph {match} thrift={h} go_on={g}" for h in THRIFT for g in (0.15, 0.5, 0.85)
        ])
        for version, settings in (("similarity", versions["similarity"]), ("whole", whole), ("graph", versions["graph"])):
            versions[f"{version}-free-gists"] = f"{settings} free_gists=1"
        # The recipe's scores are far smaller than probabilities, so its cut-off is off.
        versions["recipe"] = t.best("recipe", [
            f"recipe {match} least=0{f' half_life={h}' if used else ''}"
            for h in ((14, 90, 180) if used else (0,))
        ])
        with_words = []
        for share in (0.25, 0.5):
            settings = whole.replace(match, fit(work, t.name, share))
            t.best("keywords", [settings], share)
            with_words.append((sum(t.log[-1]["scores"]), share, settings))
        _, share, settings = max(with_words)
        versions["keywords"] = settings
        words = {"keywords": share}
        quiet = {}
        for version, settings in versions.items():
            settings = settings.replace(" least=0", "")
            quiet[version] = f"{settings} least={t.quiet(settings, words.get(version, 0))}"
        chosen[name] = {"versions": versions, "quiet": quiet, "words": words}
        log[name] = t.log
        (HERE / "settings.json").write_text(json.dumps(chosen, indent=1) + "\n")
        (HERE / "tuning.json").write_text(json.dumps(log, indent=1) + "\n")


# --- the test ----------------------------------------------------------------


def everything(work, name, chosen, budgets, only=None):
    """Runs every chosen version, with keywords where a version has them."""
    found = {}
    for share in {0, *chosen["words"].values()}:
        for kind in ("versions", "quiet"):
            versions = {
                f"{version}{'-quiet' if kind == 'quiet' else ''}": settings
                for version, settings in chosen[kind].items()
                if chosen["words"].get(version, 0) == share and (only is None or version in only)
            }
            if versions:
                found |= run(work, name, versions, budgets if kind == "versions" else budgets[:1], share)
    return found


def test(work):
    chosen = json.loads((HERE / "settings.json").read_text())
    (HERE / "test").mkdir(exist_ok=True)
    jobs = [("locomo-test", "locomo", None), ("locomo-random", "locomo", ["within"]), ("plus", "locomo", None),
            ("stories-related", "locomo", None), ("stories-unrelated", "locomo", None),
            ("wildchat-test", "wildchat", None)]
    for name, settings, only in jobs:
        rows = everything(work, name, chosen[settings], BUDGETS[name.split("-")[0]], only)
        with (HERE / "test" / f"{name}.csv").open("w", newline="") as file:
            writer = csv.writer(file, lineterminator="\n")
            writer.writerow(["version", "budget", *next(iter(rows.values()))[0]])
            for (version, budget), some in sorted(rows.items()):
                writer.writerows([version, budget, *(f"{v:g}" for v in r.values())] for r in some)
        print(f"{name}: done", flush=True)


# --- the tables --------------------------------------------------------------


def results(name):
    found = collections.defaultdict(list)
    with (HERE / "test" / f"{name}.csv").open() as file:
        for row in csv.DictReader(file):
            key = row.pop("version"), int(row.pop("budget"))
            found[key].append({field: float(value) for field, value in row.items()})
    return found


def difference(name, new, old):
    """Points gained, with a 95% interval from resampling people, or whole
    conversations. Both must hold the same ones in the same order."""
    (a, weights), (b, same) = units(name, new), units(name, old)
    assert len(a) == len(b) and (weights == same).all()
    groups = [r["group"] for r in new if not name.startswith("wildchat") or r["needed"] >= FEWEST]
    if name == "plus":  # the hints are hidden in ten conversations
        groups = [group % 10 for group in groups]
    _, places = np.unique(groups, return_inverse=True)
    gained, weights = np.bincount(places, a - b), np.bincount(places, weights)
    luck = np.random.default_rng(0)
    means = []
    for _ in range(RESAMPLES):
        some = luck.integers(len(gained), size=len(gained))
        means.append(gained[some].sum() / weights[some].sum())
    return [100 * x for x in (gained.sum() / weights.sum(), *np.quantile(means, [0.025, 0.975]))]


COMPARED = [
    ("similarity", "plain"), ("within", "similarity"), ("use", "within"), ("strength", "use"),
    ("fading", "strength"), ("fading", "plain"), ("fading", "graph"), ("fading", "recipe"),
    ("fading", "no-associations"), ("fading", "full-credit"), ("within", "plain"),
    ("within", "graph"), ("within", "recipe"),
    ("similarity-free-gists", "plain"), ("whole-free-gists", "similarity-free-gists"),
    ("whole-free-gists", "plain"), ("whole-free-gists", "graph-free-gists"), ("whole-free-gists", "recipe"),
]


def compare(work):
    for name in ("wildchat-test", "locomo-test", "plus"):
        rows = results(name)
        budgets = BUDGETS[name.split("-")[0]]
        versions = [version for version, budget in rows if budget == budgets[0] and "quiet" not in version]
        print(f"\n## {name}\n\n| Version | " + " | ".join(f"Found, {b}" for b in budgets)
              + " | " + " | ".join(f"Wrong, {b}" for b in budgets) + " | Held | Found, quiet | Wrong, quiet |")
        print("|---" * (2 * len(budgets) + 4) + "|")
        for version in versions:
            here = [rows[version, b] for b in budgets]
            quiet = rows[f"{version}-quiet", budgets[0]]
            cells = [f"{score(name, r):.1f}" for r in here] + [f"{wrong_wakes(r):.2f}" for r in here]
            held = sum(r["held"] for r in here[0]) / sum(r["wakings"] for r in here[0])
            cells += [f"{held:.0f}", f"{score(name, quiet):.1f}", f"{wrong_wakes(quiet):.2f}"]
            print(f"| {version} | " + " | ".join(cells) + " |")
        print("\n| Compared | " + " | ".join(f"{b} tokens" for b in budgets) + " | Quiet |")
        print("|---" * (len(budgets) + 2) + "|")
        whole = "fading" if "fading" in versions else "within"
        pairs = [(a, b) for a, b in COMPARED if a in versions and b in versions]
        for new, old in [*pairs, ("keywords", whole)]:
            keys = [((new, b), (old, b)) for b in budgets]
            keys.append(((f"{new}-quiet", budgets[0]), (f"{old}-quiet", budgets[0])))
            cells = ["{:+.1f} ({:+.1f} to {:+.1f})".format(*difference(name, rows[a], rows[b])) for a, b in keys]
            print(f"| {new} against {old} | " + " | ".join(cells) + " |")
    locomo, dealt = results("locomo-test"), results("locomo-random")
    print("\nwithin against random links: " + ", ".join(
        "{:+.1f} ({:+.1f} to {:+.1f})".format(*difference("locomo", locomo["within", b], dealt["within", b]))
        for b in BUDGETS["locomo"]))
    for kind in ("related", "unrelated"):
        rows = results(f"stories-{kind}")
        print(f"\n{kind} stories, of 12:")
        for (version, _), some in rows.items():
            which = [int(r["case"]) + 1 for r in some if r["found"]]
            print(f"  {version}: {len(which)} found {which}, {wrong_wakes(some):.1f} wrong")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    steps = {f.__name__: f for f in (wildchat, locomo, stories, tune, test, compare)}
    parser.add_argument("step", choices=steps)
    parser.add_argument("--work", type=Path, required=True, help="a folder outside git")
    options = parser.parse_args()
    steps[options.step](options.work)


if __name__ == "__main__":
    main()
