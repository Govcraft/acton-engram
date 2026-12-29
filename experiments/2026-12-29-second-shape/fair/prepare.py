# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy==2.6.0", "snowballstemmer==3.0.1"]
# ///
"""LongMemEval-S as memories: splits what people said into details and embeds it.

usage: uv run prepare.py <longmemeval_s_cleaned.json> <harrier.gguf> <work folder> <llama-server> [its options]

It scores nothing, and prints only counts. It can be stopped and started again.
A graphics card makes it minutes instead of half a day.
"""
import hashlib
import http.client
import json
import re
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "2026-12-28-associations"))
import associations as first  # noqa: E402

DATA = "d6f21ea9d60a0d56f34a05b609c79c88a451d2ae03597821ea3d5a9678c3a442"
MOST_TOKENS = 60
SHARD = 1024


def parts(text, tokens):
    """The text in pieces of up to 60 tokens, cut at the ends of sentences where
    it can be, and else between words."""
    def fits(some):  # a token is at least one byte, so short texts needn't be counted
        return len(some.encode()) <= MOST_TOKENS or tokens(some) <= MOST_TOKENS

    found, piece = [], ""
    for sentence in re.split(r"(?<=[.!?])\s+|\n+", text.strip()):
        units = [sentence] if fits(sentence) else sentence.split()
        for unit in units:
            longer = f"{piece} {unit}".strip()
            if piece and not fits(longer):
                found.append(piece)
                longer = unit
            piece = longer
    return [*found, piece] if piece else found


def memories(data, tokens):
    """One memory for each question that has something to find: its engrams, each
    a gist and its details, and which message each detail came from."""
    split = {}
    for question in data:
        engrams, needed, message = [], set(), 0
        sessions = zip(question["haystack_dates"], question["haystack_sessions"], strict=True)
        for _, session in sorted(sessions, key=lambda pair: pair[0]):
            said = [m for m in session if m["role"] == "user" and m["content"].strip()]
            for start in range(0, len(said), first.TOGETHER):
                details = []
                for m in said[start : start + first.TOGETHER]:
                    text = m["content"]
                    if text not in split:
                        split[text] = parts(text, tokens)
                    details += [(message, part) for part in split[text]]
                    if m.get("has_answer"):
                        needed.add(message)
                    message += 1
                engrams.append({"gist": first.opening(said[start]["content"]), "details": details})
        if needed and not question["question_id"].endswith("_abs"):
            yield {
                "id": question["question_id"], "kind": question["question_type"],
                "question": question["question"], "needed": sorted(needed), "engrams": engrams,
            }


def main():
    source, model, work = map(Path, sys.argv[1:4])
    work.mkdir(parents=True, exist_ok=True)
    assert file_hash(source) == DATA, "another file"
    chosen = next(m for m in first.models.MODELS if m.name == "harrier-0.6b")
    assert file_hash(model) == chosen.sha256, "another model"
    # A text has to fit in one batch, and the longest has 1,142 tokens.
    options = ["-b", "2048", "-ub", "2048", *sys.argv[5:]]
    with first.models.Server(sys.argv[4], model, "last", 8099, options) as server:
        prepare(json.loads(source.read_text()), chosen.query_prompts["memory"], work, server)


def file_hash(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def prepare(data, prompt, work, server):
    listed = work / "texts.json"
    if not listed.exists():
        known, line = {}, http.client.HTTPConnection(server.url.removeprefix("http://"), timeout=60)

        def tokens(text):
            if text not in known:
                line.request("POST", "/tokenize", json.dumps({"content": text, "add_special": False}),
                             {"Content-Type": "application/json"})
                known[text] = len(json.loads(line.getresponse().read())["tokens"])
            return known[text]

        found = list(memories(data, tokens))
        stored = {t for m in found for e in m["engrams"] for t in (e["gist"], *(d for _, d in e["details"]))}
        asked = {prompt + m["question"] for m in found}
        prepared = work / "memories.json"
        prepared.write_text(json.dumps(found))
        (work / "tokens.json").write_text(json.dumps({t: max(1, tokens(t)) for t in sorted(stored)}))
        listed.write_text(json.dumps(sorted(stored | asked, key=lambda t: (len(t), t))))
        print(f"{len(found)} memories, {len(stored)} stored texts, {len(asked)} questions", flush=True)
        for path in (prepared, work / "tokens.json", listed):
            print(path.name, file_hash(path), flush=True)
    texts = json.loads(listed.read_text())
    for start in range(0, len(texts), SHARD):
        shard = work / f"vectors-{start // SHARD:04}.npy"
        if shard.exists():
            continue
        found = server.embed(texts[start : start + SHARD])
        unfinished = shard.with_suffix(".part")
        with unfinished.open("wb") as file:
            np.save(file, found.astype(np.float32))
        unfinished.rename(shard)
        print(f"embedded {start + len(found)} of {len(texts)}", flush=True)


if __name__ == "__main__":
    main()
