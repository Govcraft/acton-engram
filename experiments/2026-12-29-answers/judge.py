# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy==2.6.0"]
# ///
"""Judges the answers of answers.py with a second model, and scores the versions.

usage: uv run judge.py <locomo.json> <work folder> <judging server's URL> <judging model's name> <tuning or test>
       uv run judge.py --by-hand <locomo.json> <work folder> <tuning or test>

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
UNKNOWN = "the memory doesn't say"
UNANSWERABLE = 5
TUNING = 3
MAIN = "whole-messages"
PROMPT = """Decide if an answer to a question is right.

Question: {question}
Correct answer: {correct}
Answer to judge: {answer}

It is right if it says the same as the correct answer, also in other words, in another date format, or with more detail that doesn't contradict it. If the correct answer lists several things, it needs all of them. It is wrong if it differs, contradicts, or leaves out part of the correct answer.

Reply with one word: right or wrong."""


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
    def __init__(self, url, name, path):
        self.url, self.name, self.path = url.rstrip("/"), name, path
        lines = path.read_text().splitlines() if path.exists() else []
        self.known = {line["key"]: line for line in map(json.loads, lines)}

    def ask(self, item):
        question, correct, answer = item
        prompt = PROMPT.format(question=question, correct=correct, answer=answer)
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
        verdicts = re.findall(r"\b(right|wrong)\b", said.lower())
        return {"key": key, "question": question, "correct": correct, "answer": answer,
                "said": said, "right": verdicts[-1] == "right" if verdicts else None}

    def judge(self, items):
        with ThreadPoolExecutor(4) as pool, self.path.open("a") as file:
            for found in pool.map(self.ask, sorted(items)):
                if found:
                    file.write(json.dumps(found) + "\n")
                    self.known[found["key"]] = found
        return {(one["question"], one["correct"], one["answer"]): one["right"] for one in self.known.values()}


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
    raw = json.loads(data.read_text())
    raw = raw[:TUNING] if part == "tuning" else raw[TUNING:]
    if by_hand:
        some = [json.loads(line) for line in (work / f"judged-{part}.jsonl").read_text().splitlines()]
        for one in random.Random(0).sample(some, min(100, len(some))):
            print(json.dumps({k: one[k] for k in ("question", "correct", "answer", "right")}, ensure_ascii=False))
        return
    asked = lambda row: raw[row["conversation"]]["qa"][row["question"]]  # noqa: E731
    versions = {path.stem: [json.loads(line) for line in path.read_text().splitlines()]
                for path in sorted((work / part).glob("*.jsonl"))}
    item = lambda row: (asked(row)["question"], str(asked(row)["answer"]), row["answer"])  # noqa: E731
    open_ones = {item(row) for rows in versions.values() for row in rows
                 if row["category"] != UNANSWERABLE and not says_unknown(row["answer"])}
    verdicts = Judge(sys.argv[3], sys.argv[4], work / f"judged-{part}.jsonl").judge(open_ones)
    unclear = sum(verdicts[one] is None for one in open_ones)
    print(f"{len(open_ones)} answers judged, {unclear} without a clear verdict (counted as wrong)")
    scores = {}
    for name, rows in versions.items():
        found = []
        for row in rows:
            unknown, nothing_to_say = says_unknown(row["answer"]), row["category"] == UNANSWERABLE
            right = unknown if nothing_to_say else not unknown and bool(verdicts[item(row)])
            shared = 0.0 if nothing_to_say else overlap(row["answer"], asked(row)["answer"])
            found.append((row["conversation"], row["question"], row["category"], row["tokens"],
                          int(right), int(not right and not unknown), round(shared, 4)))
        scores[name] = np.array(found, dtype=float)
    lines = ["version,conversation,question,category,tokens,right,wrong,overlap"]
    lines += [f"{name},{','.join(f'{value:g}' for value in row)}" for name, rows in scores.items() for row in rows]
    (HERE / "raw").mkdir(exist_ok=True)
    (HERE / "raw" / f"{part}.csv").write_text("\n".join(lines) + "\n")
    answerable = next(iter(scores.values()))[:, 2] != UNANSWERABLE
    groups = next(iter(scores.values()))[:, 0]
    print("\nright and LoCoMo's word score: questions that have an answer. wrong: all questions, and those without an answer")
    for name, rows in scores.items():
        print(f"{name:32} right {100 * rows[answerable, 4].mean():5.1f}%  words {100 * rows[answerable, 6].mean():5.1f}  "
              f"wrong {100 * rows[:, 5].mean():5.1f}%  {100 * rows[~answerable, 5].mean():5.1f}%  "
              f"tokens {rows[:, 3].mean():4.0f}")
    print(f"\nchanges from {MAIN} at the same budget")
    for name, rows in scores.items():
        other = scores.get(f"{MAIN}-{name.rsplit('-', 1)[-1]}")
        if other is None or name.startswith(MAIN):
            continue
        right = difference(rows[answerable, 4], other[answerable, 4], groups[answerable])
        wrong = difference(rows[:, 5], other[:, 5], groups)
        print(f"{name:32} right {right[0]:+.1f} [{right[1]:+.1f}, {right[2]:+.1f}]  "
              f"wrong {wrong[0]:+.1f} [{wrong[1]:+.1f}, {wrong[2]:+.1f}]")


if __name__ == "__main__":
    main()
