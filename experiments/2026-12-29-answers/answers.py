# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy==2.6.0", "pyarrow==27.0.0", "snowballstemmer==3.0.1"]
# ///
"""Lets a model answer questions about conversations from what each memory wakes.

usage: uv run answers.py <data file> <harrier.gguf> <work folder> <engram-replay>
       <llama-server> <answering server's URL> <part> [options for llama-server]

The parts are tuning and test, of LoCoMo, longmemeval, beam, and realtalk. Tuning goes first.
Embeds the texts once, then plays every version of versions.json at every budget.
ANSWERS_VERSIONS can name another file of versions, for a later experiment. In it,
`keep` is the percentage of the stored tokens that a version still has when it is asked.
With `fill` in it, the model may fill in what it has forgotten, and the probability of
every token that it writes is kept. With `questions`, only that many are asked, drawn
from those that have an answer, and with `evenly` as many from each conversation. With
`common` in a version, its details are stored without the words that more than this share
of the pieces so far had. How much it can hold stays the same number of tokens, so it can
hold more details.
The answering server has to be running already, with the answering model. Answers
are kept, so it can be stopped and started again. guard.py stops the run if something would
spoil it, such as two versions that share a file. LoCoMo's licence forbids
commercial use, so the work folder must stay out of the repository.
"""
import collections
import hashlib
import itertools
import json
import math
import os
import random
import re
import subprocess
import sys
import threading
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "2026-12-28-associations")]
import associations as first  # noqa: E402
import guard  # noqa: E402
from data import day_of, drawn, drawn_evenly, load  # noqa: E402
from pieces import pieces  # noqa: E402
from shorter import Shorter  # noqa: E402

HARRIER = next(one for one in first.models.MODELS if one.name == "harrier-0.6b")
KEYWORDS = 0.15  # their share of an embedding, chosen before on LoCoMo's tuning conversations
EMBEDDED = 4000  # characters; the rest of a longer text isn't embedded
AT_ONCE = 32768  # texts embedded between two savings
TELLING = 0.01  # a word in more of the texts than this says little about where an answer is from
MOST_DETAILS = 63
MOST_WRITTEN = 200  # tokens in an answer
ENDS = (".events", ".vectors", ".terms")  # of the files that engram-replay reads
UNKNOWN = "The memory doesn't say."
PROMPT = f"""Below is what you remember of a conversation between {{people}}. "…" marks words you have forgotten.

{{memory}}

Answer the question from this memory alone, in as few words as you can. The date in brackets is when the messages below it were written. Use it to say when something happened, but never more exactly than the memory does: with 9 June 2023 in brackets, "last year" is 2022, "yesterday" is 8 June 2023, and "last week" is the week before 9 June 2023. Don't guess. If the memory doesn't say, reply exactly: {UNKNOWN}

Question: {{question}}"""
CAREFUL = f"Don't guess. If the memory doesn't say, reply exactly: {UNKNOWN}"
FILL = """You have forgotten parts of the conversation. Where the memory doesn't say, fill in what is most likely, as people do when they are pressed for a detail. Always give a specific answer, as exact as the question asks for. Never say that you don't know, that something is missing or that you are guessing."""


def beside(path, end):
    """The file with this ending. `with_suffix` would cut a name such as "common0.05-whole" at its dot,
    and versions would overwrite each other's files. That happened until 2026-12-31."""
    return path.with_name(path.name + end)


class Words:
    """How many texts had each word, so far."""

    def __init__(self):
        self.texts, self.having = 0, collections.Counter()

    def add(self, stems):
        self.texts += 1
        self.having.update(set(stems))

    def rare(self, stems):
        """The mean of ln(1 + texts / texts with it)."""
        return sum(math.log(1 + self.texts / self.having[s]) for s in stems) / max(1, len(stems))


class Conversation:
    def __init__(self, one, unit, common=None):
        """`unit` is "whole" or "pieces". A place is a stored text's number. With `common`,
        texts are shown and paid for without their commonest words, but found by all of them."""
        self.people = one["people"]
        # With their numbers, because some can be left out.
        self.questions = [(place, one) for place, one in enumerate(one["questions"]) if not one.get("left out")]
        self.messages, self.stored, self.where = [], [], {}
        shorter, self.short = Shorter(common) if common else None, {}
        for name, when, speaker, said in one["turns"]:
            self.where[name] = len(self.messages)
            parts = pieces(said) if unit == "pieces" else [" ".join(said.split())]
            if shorter:
                shorter.hear(pieces(said))
                self.short.update((len(self.stored) + number, shorter.shorten(part)) for number, part in enumerate(parts))
            self.stored += [(len(self.messages), number, part) for number, part in enumerate(parts)]
            self.messages.append((when, speaker, len(parts)))
        self.kept = set(range(len(self.stored)))

    def written(self, place):
        """The words that are kept of a text."""
        return self.short.get(place, self.stored[place][2])

    def own_rarity(self):
        """How rare each word is in this conversation alone, whatever the unit."""
        whole = collections.defaultdict(list)
        for message, _, text in self.stored:
            whole[message].append(text)
        return first.rare_stems(first.stemmed([part for some in whole.values() for part in pieces(" ".join(some))]))

    def forget(self, keep, model, rarity, rare=None):
        """Keeps this percentage of the tokens. What has the most common words goes first,
        or what has the lowest value in `rare`."""
        words = first.stemmed([text for _, _, text in self.stored])
        unseen = max(rarity.values())
        rare = rare or [sum(rarity.get(s, unseen) for s in stems) / max(1, len(stems)) for stems in words]
        costs = [model.tokens(text) for _, _, text in self.stored]
        left, self.kept = keep / 100 * sum(costs), set()
        for place in sorted(range(len(costs)), key=lambda place: (-rare[place], place)):
            if costs[place] <= left:
                left -= costs[place]
                self.kept.add(place)
        return self

    def viscosities(self, power):
        """What each place gets when it is stored: how rare its words are in the
        conversation so far, divided by the mean of all until then, to this power."""
        words, seen, found = Words(), [], []
        stems = first.stemmed([text for _, _, text in self.stored])
        for _, some in itertools.groupby(range(len(stems)), key=lambda place: self.stored[place][0]):
            some = list(some)
            for place in some:
                words.add(stems[place])
            for place in some:
                seen.append(words.rare(stems[place]))
                # A viscosity has to be above 0, also without any word.
                found.append(max(0.01, seen[-1] / (sum(seen) / len(seen))) ** power)
        return found

    def embedded(self, place):
        message, _, text = self.stored[place]
        return f"{self.messages[message][1]}: {text}"

    def shown(self, places):
        """The memory as the model reads it, with the oldest first."""
        lines, last, day = [], None, None
        for place in sorted(places):
            message, number, _ = self.stored[place]
            text = self.written(place)
            when, speaker, count = self.messages[message]
            if when != day:
                lines.append(f"[{when}]")
                day = when
            if message != last:
                lines.append(f"{speaker}: {'… ' if number else ''}{text}")
            else:
                lines[-1] += ("" if number == before + 1 else " …") + f" {text}"
            last, before = message, number
            following = place + 1
            ends = following not in places or self.stored[following][0] != message
            if ends and number + 1 < count:
                lines[-1] += " …"
        return "\n".join(lines) or "(nothing)"

    def evidence(self, question):
        wanted = {self.where[name] for name in question["needs"] if name in self.where}
        return {place for place, (message, *_) in enumerate(self.stored) if message in wanted}


class Model:
    """The answering server. Every reply is kept by what was asked."""

    def __init__(self, url, path, fill=False):
        """With `fill`, it may guess, and `sure` has the tokens and their ln probabilities."""
        self.fill, self.sure = fill, {}
        self.url, self.path, self.lock = url.rstrip("/"), path, threading.Lock()
        lines = path.read_text().splitlines() if path.exists() else []
        self.known = {key: text for key, text, *_ in map(json.loads, lines)}
        if fill:
            self.sure = {key: tokens for key, _, tokens in map(json.loads, lines)}
        self.lengths = {}

    def post(self, where, body):
        request = urllib.request.Request(self.url + where, json.dumps(body).encode(),
                                         {"Content-Type": "application/json"})
        with urllib.request.urlopen(request, timeout=600) as response:
            return json.load(response)

    def name(self):
        with urllib.request.urlopen(self.url + "/v1/models", timeout=60) as response:
            return json.load(response)["data"][0]["id"]

    def tokens(self, text):
        if text not in self.lengths:
            found = self.post("/tokenize", {"content": text, "add_special": False})
            self.lengths[text] = len(found["tokens"])
        return self.lengths[text]

    def answer(self, prompt):
        if self.fill:
            assert prompt.count(CAREFUL) == 1
            prompt = prompt.replace(CAREFUL, FILL)
        key = hashlib.sha256(prompt.encode()).hexdigest()
        if key not in self.known:
            reply = self.post("/v1/chat/completions", {
                "messages": [{"role": "user", "content": prompt}], "temperature": 0, "seed": 0,
                "max_tokens": MOST_WRITTEN, "chat_template_kwargs": {"enable_thinking": False},
                **({"logprobs": True} if self.fill else {})})
            text = (reply["choices"][0]["message"]["content"] or "").strip()
            if not text:
                raise guard.Spoiled("the model gave an empty answer")
            with self.lock, self.path.open("a") as file:
                kept = [key, text]
                if self.fill:
                    self.sure[key] = [[one["token"], one["logprob"]] for one in reply["choices"][0]["logprobs"]["content"]]
                    kept.append(self.sure[key])
                file.write(json.dumps(kept) + "\n")
            self.known[key] = text
        return self.known[key]

    def tokens_of(self, prompt):
        """The tokens of its answer to this prompt, with their ln probabilities."""
        return self.sure[hashlib.sha256(prompt.replace(CAREFUL, FILL).encode()).hexdigest()]


def record(conversations, unit, work, name, vectors, model, rarity, files, power=None):
    """Writes the conversations for engram-replay, with every question as a message.

    An engram's gist is the first words of its message. With the unit
    "pieces-of-messages" it is the whole message, so a message can also wake its
    pieces as a whole. No gist is ever shown, so none costs tokens. With a power,
    details get viscosities, and activity goes up by the tokens that are stored."""
    texts, seen, lines = [], {}, []

    def row(text):
        if text not in seen:
            seen[text] = len(texts)
            texts.append(text)
        return seen[text]

    for which, one in enumerate(conversations):
        lines.append(f"U {which}")
        last, details, told = None, 0, 0
        viscosities = one.viscosities(power) if power else None
        for place, (message, number, text) in enumerate(one.stored):
            if place not in one.kept:
                continue
            details = 1 if message != last else details + 1
            # An engram is a message, or as much of it as an engram can hold.
            if details % MOST_DETAILS == 1:
                # The cue is of the whole message, also when some of its words are forgotten.
                start = place - number if details == 1 else place
                whole = " ".join(part for other, _, part in one.stored[start:start + 1000] if other == message)
                gist = whole if unit == "pieces-of-messages" else first.opening(text)
                gist = row(f"{one.messages[message][1]}: {gist}")
                lines += [f"S {told} 0", f"G 1 {gist}"]
                last = message
            tokens = max(1, model.tokens(one.written(place)))
            lines.append(f"F {place} {tokens} {row(one.embedded(place))}")
            if power:
                lines[-1] += f" {viscosities[place]:.9g}"
                told += tokens
        prompt = HARRIER.query_prompts["memory"]
        lines += [f"M {told} 0 {row(prompt + question['text'])}" for _, question in one.questions]
    stems = first.stemmed([text.removeprefix(prompt) for text in texts])
    words = first.keywords(stems, rarity)
    joined = np.hstack([vectors(texts) * math.sqrt(1 - KEYWORDS), words * math.sqrt(KEYWORDS)])
    path = work / f"{name}-{unit}"
    events, embeddings, terms = (files.new(beside(path, end)) for end in ENDS)
    joined.astype("<f4").tofile(embeddings)
    events.write_text("\n".join([f"D {joined.shape[1]}", *lines]) + "\n")
    numbers = {}
    terms.write_text("".join(
        " ".join(str(numbers.setdefault(s, len(numbers))) for s in stem) + "\n" for stem in stems))
    files.seal((events, embeddings, terms))
    return path


def used(one, places, question, answer, rarity):
    """The places with a telling word that the answer has and the question doesn't."""
    if answer.startswith(UNKNOWN):
        return []
    said, asked = map(set, first.stemmed([answer, question]))
    telling = {s for s in said - asked if rarity.get(s, math.inf) >= math.log(1 + 1 / TELLING)}
    texts = first.stemmed([one.written(place) for place in places])
    return [place for place, stem in zip(places, texts) if telling & set(stem)]


def play(conversations, path, settings, budget, program, model, rarity, files, out):
    recorded = [beside(path, end) for end in ENDS]
    files.same(recorded)
    guard.remembers(recorded[0], conversations, model, out.stem)
    command = [program, "--ask", "--budget", str(budget), "--version-of", f"version {settings}", "--recording"]
    command += map(str, recorded)
    rows = []
    with subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as process:
        def say(text):
            process.stdin.write(text + "\n")
            process.stdin.flush()

        def woke():
            return sorted({int(place) for place in process.stdout.readline().split()[2:]})

        for number, one in enumerate(conversations):
            for place, question in one.questions:
                places, low, high, now = woke(), 0, budget, budget
                while True:  # names and dates cost tokens too
                    if model.tokens(one.shown(set(places))) <= budget:
                        low = now
                    else:
                        high = now - 1
                    if low >= high:
                        break
                    now = (low + high + 1) // 2
                    say(f"again {now}")
                    places = woke()
                if now != low:
                    say(f"again {low}")
                    places = woke()
                guard.showed(places, one, model.tokens(one.shown(set(places))) if places else 0, budget, out.stem)
                row = ask(one, number, place, question, set(places), model)
                rows.append(row)
                say(" ".join(["used", *map(str, used(one, places, question["text"], row["answer"], rarity))]))
    if process.returncode != 0:
        raise guard.Spoiled(f"engram-replay failed for {out.stem}")
    files.same(recorded)
    keep(rows, conversations, out)


def keep(rows, conversations, out):
    guard.whole(rows, ((number, place) for number, one in enumerate(conversations) for place, _ in one.questions), out.stem)
    out.write_text("".join(json.dumps(row) + "\n" for row in rows))


def ask(one, number, place, question, places, model):
    shown = one.shown(places)
    prompt = PROMPT.format(people=one.people, memory=shown, question=question["asked"])
    needed = collections.defaultdict(set)
    for needs in one.evidence(question):
        needed[one.stored[needs][0]].add(needs)
    messages = {"needed": len(needed), "started": sum(bool(some & places) for some in needed.values()),
                "complete": sum(some <= places for some in needed.values())}
    return {"conversation": number, "question": place, "kind": question["kind"], "unanswerable": question["unanswerable"],
            "tokens": model.tokens(shown) if places else 0, "evidence": len(one.evidence(question)),
            "found": len(places & one.evidence(question)), **messages, "answer": model.answer(prompt),
            **({"sure": model.tokens_of(prompt), "shown": shown} if model.fill else {})}


def fixed(conversations, choose, model, out):
    """A version without a memory: shows whatever `choose` picks."""
    rows = [ask(one, number, place, question, choose(one, question), model)
            for number, one in enumerate(conversations) for place, question in one.questions]
    keep(rows, conversations, out)


def forgetting(version):
    """How a version forgets. `by` is "words", for how rare LoCoMo's tuning conversations make
    them, "own words", for how rare they are in the same conversation, or "chance". With
    "so far", it forgets during the conversation, by how rare words are until then."""
    return version["unit"], version["keep"], version.get("by", "words"), version.get("common", 0)


def roomy(settings, some, model):
    """A crate's settings, with room for the same number of tokens as if no word was left out.
    The room is one share for all conversations, so the smallest that any of them needs."""
    if not any(one.short for one in some):
        return settings
    more = min(sum(model.tokens(text) for *_, text in one.stored)
               / sum(max(1, model.tokens(one.written(place))) for place in range(len(one.stored))) for one in some)
    return re.sub(r"room=(\S+)", lambda room: f"room={float(room[1]) * more:.4f}", settings)


def main():
    data, harrier, work = map(Path, sys.argv[1:4])
    program, server, url, part = sys.argv[4:8]
    work.mkdir(parents=True, exist_ok=True)
    chosen = load(data, part)
    file = guard.versions_in(Path(os.environ.get("ANSWERS_VERSIONS", HERE / "versions.json")).read_text())
    files, made = guard.Files(), guard.Made(work, part)
    if file.get("short_dates"):
        for one in chosen:
            one["turns"] = [(name, day_of(when), *rest) for name, when, *rest in one["turns"]]
    if "questions" in file:
        some = (drawn_evenly if file.get("evenly") else drawn)(chosen, file["questions"])
        for number, one in enumerate(chosen):
            for place, question in enumerate(one["questions"]):
                question["left out"] = (number, place) not in some
    model = Model(url, work / ("filled.jsonl" if file.get("fill") else "answers.jsonl"), file.get("fill", False))
    assert hashlib.sha256(harrier.read_bytes()).hexdigest() == HARRIER.sha256, "another model"
    known = first.models.Vectors(work / "harrier.npz")

    def vectors(texts):
        texts = [text[:EMBEDDED] for text in texts]
        missing = sorted(known.missing(texts), key=len)
        if missing:
            options = ["-c", "8192", "-b", "4096", "-ub", "4096", *sys.argv[8:]]
            with first.models.Server(server, harrier, "last", 8199, options) as embedding:
                for start in range(0, len(missing), AT_ONCE):
                    some = missing[start:start + AT_ONCE]
                    known.add(some, embedding.embed(some))
                    print(f"embedded {start + len(some)} of {len(missing)}", flush=True)
        return known.of(texts)

    units = {unit: [Conversation(one, unit) for one in chosen] for unit in ("whole", "pieces")}
    units["pieces-of-messages"] = units["pieces"]
    # How rare a word is always comes from LoCoMo's tuning conversations.
    kept = work / "rarity.json"
    if part == "tuning":
        told = [one.embedded(place) for one in units["pieces"] for place in range(len(one.stored))]
        kept.write_text(json.dumps(first.rare_stems(first.stemmed(told))))
    rarity = json.loads(kept.read_text())
    paths = {unit: record(some, unit, work, part, vectors, model, rarity, files) for unit, some in units.items()}
    for unit, keep, by, common in sorted({forgetting(one) for one in file["versions"].values() if "keep" in one}):
        assert not common or by == "so far", "words are left out as a conversation goes"
        some = [Conversation(one, "whole" if unit == "whole" else "pieces") for one in chosen]
        if by == "so far":
            sys.path.append(str(HERE.parent / "2026-12-30-forgetting"))
            from during import left  # it needs this file

            some = [left(one, "whole" if unit == "whole" else "pieces", model, keep / 100, "share", common)[0] for one in chosen]
        for number, one in enumerate(some if by != "so far" else []):
            dice = random.Random(number)
            one.forget(keep, model, one.own_rarity() if by == "own words" else rarity,
                       [dice.random() for _ in one.stored] if by == "chance" else None)
        units[unit, keep, by, common] = some
        name = f"{part}-keep{keep}-{by.replace(' ', '-')}" + (f"-common{common}" if common else "")
        paths[unit, keep, by, common] = record(some, unit, work, name, vectors, model, rarity, files)
    # The crate's own way: it has a size, and forgets during the conversation.
    for power, common in sorted({(one["viscosity"], one.get("common", 0))
                                 for one in file["versions"].values() if "viscosity" in one}):
        some = [Conversation(one, "pieces", common) for one in chosen] if common else units["pieces"]
        units["viscosity", power, common] = some
        name = f"{part}-viscosity{power}" + (f"-common{common}" if common else "")
        paths["viscosity", power, common] = record(some, "pieces-of-messages", work, name, vectors, model, rarity, files, power)
    out = work / part
    out.mkdir(exist_ok=True)
    jobs = [(fixed, units["whole"], lambda one, _: set(), model, out / "nothing.jsonl"),
            (fixed, units["whole"], lambda one, question: one.evidence(question), model, out / "evidence.jsonl")]
    for common in sorted({one["common"] for one in file["versions"].values() if "common" in one}):
        jobs.append((fixed, [Conversation(one, "whole", common) for one in chosen],
                     lambda one, question: one.evidence(question), model, out / f"evidence-common{common}.jsonl"))
    for budget in file["budgets"]:
        for name, version in file["versions"].items():
            unit = forgetting(version) if "keep" in version else version["unit"]
            if "viscosity" in version:
                unit = "viscosity", version["viscosity"], version.get("common", 0)
            settings = roomy(version["settings"], units[unit], model)
            jobs.append((play, units[unit], paths[unit], settings, budget, program, model,
                         rarity, files, out / f"{name}-{budget}.jsonl"))
    how = asked_how(file, jobs, model.name())
    for job in jobs:
        made.free(job[-1], how[job[-1]])
    with ThreadPoolExecutor(4) as pool:
        for done, job in zip([pool.submit(*job) for job in jobs], jobs):
            done.result()
            made.add(job[-1], how[job[-1]])
            print(job[-1].name, flush=True)


def asked_how(file, jobs, model):
    """What decides the answers in each file: the model, the questions, the prompt, and the version with its limit."""
    if len({job[-1] for job in jobs}) < len(jobs):
        raise guard.Spoiled("two versions would write the same answers file")
    both = {key: file.get(key) for key in ("questions", "evenly", "short_dates", "fill")}
    settings = {f"{name}-{budget}.jsonl": {**version, "budget": budget}
                for budget in file["budgets"] for name, version in file["versions"].items()}
    return {job[-1]: {**both, "model": model, "version": settings.get(job[-1].name)} for job in jobs}


if __name__ == "__main__":
    main()
