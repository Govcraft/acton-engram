# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy==2.6.0", "snowballstemmer==3.0.1"]
# ///
"""Lets a model answer LoCoMo's questions from what each memory wakes.

usage: uv run answers.py <locomo.json> <harrier.gguf> <work folder> <engram-replay>
       <llama-server> <answering server's URL> <tuning or test> [options for llama-server]

Embeds the texts once, then plays every version of versions.json at every budget.
The answering server has to be running already, with the answering model. Answers
are kept, so it can be stopped and started again. LoCoMo's licence forbids
commercial use, so the work folder must stay out of the repository.
"""
import hashlib
import json
import math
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
from pieces import pieces  # noqa: E402

HARRIER = next(one for one in first.models.MODELS if one.name == "harrier-0.6b")
KEYWORDS = 0.15  # their share of an embedding, chosen before on LoCoMo's tuning conversations
TELLING = 0.01  # a word in more of the texts than this says little about where an answer is from
UNKNOWN = "The memory doesn't say."
PROMPT = f"""Below is what you remember of a conversation between {{people}}. "…" marks words you have forgotten.

{{memory}}

Answer the question from this memory alone, in as few words as you can. Don't guess. If the memory doesn't say, reply exactly: {UNKNOWN}

Question: {{question}}"""


class Conversation:
    def __init__(self, sample, unit):
        """`unit` is "whole" or "pieces". A place is a stored text's number."""
        raw = sample["conversation"]
        self.people = f"{raw['speaker_a']} and {raw['speaker_b']}"
        self.messages, self.stored, self.where = [], [], {}
        names = [name for name in raw if re.fullmatch(r"session_\d+", name)]
        for name in sorted(names, key=lambda name: int(name.split("_")[1])):
            for turn in raw[name]:
                speaker, said = first.models.message_text(turn).split(": ", 1)
                self.where[turn["dia_id"]] = len(self.messages)
                parts = pieces(said) if unit == "pieces" else [" ".join(said.split())]
                self.stored += [(len(self.messages), number, part) for number, part in enumerate(parts)]
                self.messages.append((raw[f"{name}_date_time"], speaker, len(parts)))
        self.questions = sample["qa"]

    def embedded(self, place):
        message, _, text = self.stored[place]
        return f"{self.messages[message][1]}: {text}"

    def shown(self, places):
        """The memory as the model reads it, with the oldest first."""
        lines, last, day = [], None, None
        for place in sorted(places):
            message, number, text = self.stored[place]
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
        ids = first.models.evidence_ids(question.get("evidence", []))
        wanted = {self.where[name] for name in ids if name in self.where}
        return {place for place, (message, *_) in enumerate(self.stored) if message in wanted}


class Model:
    """The answering server. Every reply is kept by what was asked."""

    def __init__(self, url, path):
        self.url, self.path, self.lock = url.rstrip("/"), path, threading.Lock()
        lines = path.read_text().splitlines() if path.exists() else []
        self.known = dict(json.loads(line) for line in lines)
        self.lengths = {}

    def post(self, where, body):
        request = urllib.request.Request(self.url + where, json.dumps(body).encode(),
                                         {"Content-Type": "application/json"})
        with urllib.request.urlopen(request, timeout=600) as response:
            return json.load(response)

    def tokens(self, text):
        if text not in self.lengths:
            found = self.post("/tokenize", {"content": text, "add_special": False})
            self.lengths[text] = len(found["tokens"])
        return self.lengths[text]

    def answer(self, prompt):
        key = hashlib.sha256(prompt.encode()).hexdigest()
        if key not in self.known:
            reply = self.post("/v1/chat/completions", {
                "messages": [{"role": "user", "content": prompt}], "temperature": 0, "seed": 0,
                "max_tokens": 80, "chat_template_kwargs": {"enable_thinking": False}})
            text = (reply["choices"][0]["message"]["content"] or "").strip()
            with self.lock, self.path.open("a") as file:
                file.write(json.dumps([key, text]) + "\n")
            self.known[key] = text
        return self.known[key]


def record(conversations, unit, work, name, vectors, model, rarity):
    """Writes the conversations for engram-replay, with every question as a message."""
    texts, seen, lines = [], {}, []

    def row(text):
        if text not in seen:
            seen[text] = len(texts)
            texts.append(text)
        return seen[text]

    for number, one in enumerate(conversations):
        lines.append(f"U {number}")
        last = None
        for place, (message, _, text) in enumerate(one.stored):
            if message != last:  # an engram is a message
                gist = row(f"{one.messages[message][1]}: {first.opening(text)}")
                lines += ["S 0 0", f"G 1 {gist}"]
                last = message
            lines.append(f"F {place} {max(1, model.tokens(text))} {row(one.embedded(place))}")
        prompt = HARRIER.query_prompts["memory"]
        lines += [f"M 0 0 {row(prompt + question['question'])}" for question in one.questions]
    stems = first.stemmed([text.removeprefix(prompt) for text in texts])
    words = first.keywords(stems, rarity)
    joined = np.hstack([vectors(texts) * math.sqrt(1 - KEYWORDS), words * math.sqrt(KEYWORDS)])
    path = work / f"{name}-{unit}"
    joined.astype("<f4").tofile(path.with_suffix(".vectors"))
    path.with_suffix(".events").write_text("\n".join([f"D {joined.shape[1]}", *lines]) + "\n")
    numbers = {}
    path.with_suffix(".terms").write_text("".join(
        " ".join(str(numbers.setdefault(s, len(numbers))) for s in stem) + "\n" for stem in stems))
    return path


def used(one, places, question, answer, rarity):
    """The places with a telling word that the answer has and the question doesn't."""
    if answer.startswith(UNKNOWN):
        return []
    said, asked = map(set, first.stemmed([answer, question]))
    telling = {s for s in said - asked if rarity.get(s, math.inf) >= math.log(1 + 1 / TELLING)}
    texts = first.stemmed([one.stored[place][2] for place in places])
    return [place for place, stem in zip(places, texts) if telling & set(stem)]


def play(conversations, path, settings, budget, program, model, rarity, out):
    command = [program, "--ask", "--budget", str(budget), "--version-of", f"version {settings}", "--recording"]
    command += [str(path.with_suffix(end)) for end in (".events", ".vectors", ".terms")]
    rows = []
    with subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as process:
        def say(text):
            process.stdin.write(text + "\n")
            process.stdin.flush()

        def woke():
            return sorted({int(place) for place in process.stdout.readline().split()[2:]})

        for number, one in enumerate(conversations):
            for place, question in enumerate(one.questions):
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
                row = ask(one, number, place, question, set(places), model)
                rows.append(row)
                say(" ".join(["used", *map(str, used(one, places, question["question"], row["answer"], rarity))]))
    assert process.returncode == 0, command
    out.write_text("".join(json.dumps(row) + "\n" for row in rows))


def ask(one, number, place, question, places, model):
    shown = one.shown(places)
    prompt = PROMPT.format(people=one.people, memory=shown, question=question["question"])
    return {"conversation": number, "question": place, "category": question["category"],
            "tokens": model.tokens(shown) if places else 0, "evidence": len(one.evidence(question)),
            "found": len(places & one.evidence(question)), "answer": model.answer(prompt)}


def fixed(conversations, choose, model, out):
    """A version without a memory: shows whatever `choose` picks."""
    rows = [ask(one, number, place, question, choose(one, question), model)
            for number, one in enumerate(conversations) for place, question in enumerate(one.questions)]
    out.write_text("".join(json.dumps(row) + "\n" for row in rows))


def main():
    data, harrier, work = map(Path, sys.argv[1:4])
    program, server, url, part = sys.argv[4:8]
    work.mkdir(parents=True, exist_ok=True)
    _, checksum = first.models.LOCOMO
    assert hashlib.sha256(data.read_bytes()).hexdigest() == checksum, "another file"
    raw = json.loads(data.read_text())
    tuning = first.TUNING_CONVERSATIONS
    chosen = {"tuning": raw[:tuning], "test": raw[tuning:]}[part]
    file = json.loads((HERE / "versions.json").read_text())
    model = Model(url, work / "answers.jsonl")
    assert hashlib.sha256(harrier.read_bytes()).hexdigest() == HARRIER.sha256, "another model"
    known = first.models.Vectors(work / "harrier.npz")

    def vectors(texts):
        missing = sorted(known.missing(texts), key=len)
        if missing:
            options = ["-b", "2048", "-ub", "2048", *sys.argv[8:]]
            with first.models.Server(server, harrier, "last", 8199, options) as embedding:
                known.add(missing, embedding.embed(missing))
        return known.of(texts)

    units = {unit: [Conversation(one, unit) for one in chosen] for unit in ("whole", "pieces")}
    # How rare a word is always comes from the tuning conversations.
    told = [one.embedded(place) for sample in raw[:tuning] for one in [Conversation(sample, "pieces")]
            for place in range(len(one.stored))]
    rarity = first.rare_stems(first.stemmed(told))
    paths = {unit: record(some, unit, work, part, vectors, model, rarity) for unit, some in units.items()}
    out = work / part
    out.mkdir(exist_ok=True)
    jobs = [(fixed, units["whole"], lambda one, _: set(), model, out / "nothing.jsonl"),
            (fixed, units["whole"], lambda one, question: one.evidence(question), model, out / "evidence.jsonl")]
    for budget in file["budgets"]:
        for name, version in file["versions"].items():
            unit = version["unit"]
            jobs.append((play, units[unit], paths[unit], version["settings"], budget, program, model,
                         rarity, out / f"{name}-{budget}.jsonl"))
    with ThreadPoolExecutor(4) as pool:
        for done, job in zip([pool.submit(*job) for job in jobs], jobs):
            done.result()
            print(job[-1].name, flush=True)


if __name__ == "__main__":
    main()
