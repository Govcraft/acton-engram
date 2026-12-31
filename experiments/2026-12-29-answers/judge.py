# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy==2.6.0", "pyarrow==27.0.0"]
# ///
"""Judges the answers of answers.py with a second model, and scores the versions.

usage: uv run judge.py <data file> <work folder> <judging server's URL> <judging model's name> <part>
       uv run judge.py --by-hand <data file> <work folder> <part>

The server speaks the OpenAI chat interface, as llama-server and Ollama do. The
judge never sees which version an answer came from, and equal answers to one
question are judged once. The second form writes 100 judgements, drawn at random,
to check by hand. It writes scores without any text to raw/.
"""
import collections
import hashlib
import json
import random
import re
import string
import sys
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from data import load  # noqa: E402
from guard import Made, Spoiled  # noqa: E402

UNKNOWN = "the memory doesn't say"
MAIN = "whole-messages"
PROMPT = """Decide if an answer to a question is right, incomplete or wrong.

Question: {question}
Correct answer: {correct}
Answer to judge: {answer}

- right: it says the same as the correct answer. Other words, another date format, or more detail that doesn't contradict the correct answer are fine.
- incomplete: everything it says agrees with the correct answer, but part of the correct answer is missing. A time such as "last week", with nothing to count from, is incomplete.
- wrong: it says something that differs from the correct answer or contradicts it, even if another part is right. A date that isn't the correct one, or lies outside the time that the correct answer gives, is wrong.

Reply with one word: right, incomplete or wrong."""


def words(text):
    """LoCoMo's way: no case, punctuation or articles."""
    plain = str(text).lower().translate(str.maketrans("", "", string.punctuation))
    return re.sub(r"\b(a|an|the|and)\b", " ", plain).split()


def overlap(answer, correct):
    """The F1 score of the words that both have."""
    a, b = collections.Counter(words(answer)), collections.Counter(words(correct))
    both = sum((a & b).values())
    return 2 * both / (sum(a.values()) + sum(b.values())) if both else 0.0


def says_unknown(answer):
    return answer.lower().replace("’", "'").strip(' "').startswith(UNKNOWN)


class Judge:
    def __init__(self, url, name, path, prompt=PROMPT, choices=("right", "incomplete", "wrong")):
        self.prompt, self.choices = prompt, "|".join(choices)
        self.url, self.name, self.path = url.rstrip("/"), name, path
        lines = path.read_text().splitlines() if path.exists() else []
        self.known = {line["key"]: line for line in map(json.loads, lines)}

    def ask(self, item):
        question, correct, answer = item
        prompt = self.prompt.format(question=question, correct=correct, answer=answer)
        key = hashlib.sha256(prompt.encode()).hexdigest()
        if key in self.known:
            return None
        body = {"model": self.name, "messages": [{"role": "user", "content": prompt}], "temperature": 0,
                "seed": 0, "max_tokens": 2000, "reasoning_effort": "none",
                "chat_template_kwargs": {"enable_thinking": False}}
        request = urllib.request.Request(self.url + "/v1/chat/completions", json.dumps(body).encode(),
                                         {"Content-Type": "application/json"})
        with urllib.request.urlopen(request, timeout=600) as response:
            said = json.load(response)["choices"][0]["message"]["content"] or ""
        verdicts = re.findall(rf"\b({self.choices})\b", said.lower())
        return {"key": key, "question": question, "correct": correct, "answer": answer,
                "said": said, "verdict": verdicts[-1] if verdicts else None}

    def judge(self, items):
        with ThreadPoolExecutor(4) as pool, self.path.open("a") as file:
            for found in pool.map(self.ask, sorted(items)):
                if found:
                    file.write(json.dumps(found) + "\n")
                    self.known[found["key"]] = found
        found = {(one["question"], one["correct"], one["answer"]): one["verdict"] for one in self.known.values()}
        unclear = sum(found.get(item) not in self.choices.split("|") for item in items)
        if unclear:
            raise Spoiled(f"{unclear} answers have no clear verdict; read them in {self.path.name}")
        return found


def difference(new, old, groups):
    """The mean difference, with conversations drawn again and then questions in them."""
    change = new - old
    places = [np.flatnonzero(groups == group) for group in np.unique(groups)]
    dice, means = np.random.default_rng(0), []
    for _ in range(10_000):
        drawn = [places[i] for i in dice.integers(len(places), size=len(places))]
        means.append(change[np.concatenate([dice.choice(some, len(some)) for some in drawn])].mean())
    return 100 * change.mean(), *(100 * np.quantile(means, [0.025, 0.975]))


def main():
    by_hand = sys.argv[1] == "--by-hand"
    data, work = map(Path, sys.argv[2:4] if by_hand else sys.argv[1:3])
    part = sys.argv[-1]
    if by_hand:
        some = [json.loads(line) for line in (work / f"judged-{part}.jsonl").read_text().splitlines()]
        for one in random.Random(0).sample(some, min(100, len(some))):
            print(json.dumps({k: one[k] for k in ("question", "correct", "answer", "verdict")}, ensure_ascii=False))
        return
    conversations = load(data, part)
    asked = lambda row: conversations[row["conversation"]]["questions"][row["question"]]  # noqa: E731
    versions = Made(work, part).answers()
    item = lambda row: (asked(row)["text"], asked(row)["answer"], row["answer"])  # noqa: E731
    open_ones = {item(row) for rows in versions.values() for row in rows
                 if not row["unanswerable"] and not says_unknown(row["answer"])}
    verdicts = Judge(sys.argv[3], sys.argv[4], work / f"judged-{part}.jsonl").judge(open_ones)
    print(f"{len(open_ones)} answers judged")
    scores = {}
    for name, rows in versions.items():
        found = []
        for row in rows:
            unknown, nothing_to_say = says_unknown(row["answer"]), row["unanswerable"]
            verdict = None if unknown or nothing_to_say else verdicts[item(row)]
            right = unknown if nothing_to_say else verdict == "right"
            incomplete = verdict == "incomplete"
            shared = 0.0 if nothing_to_say else overlap(row["answer"], asked(row)["answer"])
            found.append((row["conversation"], row["question"], nothing_to_say, row["tokens"],
                          int(right), int(not (right or incomplete or unknown)), round(shared, 4), int(incomplete)))
        scores[name] = np.array(found, dtype=float)
    lines = ["version,conversation,question,unanswerable,tokens,right,wrong,overlap,incomplete"]
    lines += [f"{name},{','.join(f'{value:g}' for value in row)}" for name, rows in scores.items() for row in rows]
    (HERE / "raw").mkdir(exist_ok=True)
    (HERE / "raw" / f"{part}.csv").write_text("\n".join(lines) + "\n")
    answerable = next(iter(scores.values()))[:, 2] == 0
    groups = next(iter(scores.values()))[:, 0]
    print("\nright, incomplete and LoCoMo's word score: questions that have an answer. wrong: all questions, and those without an answer")
    for name, rows in scores.items():
        print(f"{name:32} right {100 * rows[answerable, 4].mean():5.1f}%  incomplete "
              f"{100 * rows[answerable, 7].mean():5.1f}%  words {100 * rows[answerable, 6].mean():5.1f}  "
              f"wrong {100 * rows[:, 5].mean():5.1f}%  {100 * rows[~answerable, 5].mean():5.1f}%  "
              f"tokens {rows[:, 3].mean():4.0f}")

    def compare(name, base):
        new, old = scores[name], scores[base]
        right = difference(new[answerable, 4], old[answerable, 4], groups[answerable])
        wrong = difference(new[:, 5], old[:, 5], groups)
        print(f"{name:32} right {right[0]:+.1f} [{right[1]:+.1f}, {right[2]:+.1f}]  "
              f"wrong {wrong[0]:+.1f} [{wrong[1]:+.1f}, {wrong[2]:+.1f}]")

    # With the same budget, and with as much forgotten.
    endings = {name: found.group() for name in scores if (found := re.search(r"(-keep\d+)?-\d+$", name))}
    for base in (MAIN, "pieces"):
        print(f"\nchanges from {base} at the same budget")
        for name, ending in endings.items():
            if base + ending in scores and not name.startswith((MAIN, base)):
                compare(name, base + ending)
    print(f"\nchanges from {MAIN} that forgot nothing")
    for name, ending in endings.items():
        everything = f"{MAIN}-{ending.rsplit('-', 1)[-1]}"
        if "-keep" in ending and everything in scores and not name.startswith(MAIN):
            compare(name, everything)


if __name__ == "__main__":
    main()
