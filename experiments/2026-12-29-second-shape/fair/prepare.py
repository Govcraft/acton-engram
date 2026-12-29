"""LongMemEval-S as memories: splits what people said into details and embeds it.

usage: prepare.py <longmemeval_s_cleaned.json> <harrier.gguf> <work folder>

It scores nothing, and prints only counts. It can be stopped and started again.
The versions of the packages are those of the first test, in
experiments/2026-12-28-associations/associations.py.
"""
import hashlib
import json
import os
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
    found, piece = [], ""
    for sentence in re.split(r"(?<=[.!?])\s+|\n+", text.strip()):
        units = [sentence] if tokens(sentence) <= MOST_TOKENS else sentence.split()
        for unit in units:
            longer = f"{piece} {unit}".strip()
            if piece and tokens(longer) > MOST_TOKENS:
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
    source, model, work = map(Path, sys.argv[1:])
    work.mkdir(parents=True, exist_ok=True)
    assert hashlib.sha256(source.read_bytes()).hexdigest() == DATA, "another file"
    import llama_cpp

    chosen = next(m for m in first.models.MODELS if m.name == "harrier-0.6b")
    harrier = llama_cpp.Llama(
        str(model), embedding=True, pooling_type=llama_cpp.LLAMA_POOLING_TYPE_LAST,
        n_ctx=2048, n_batch=2048, n_ubatch=2048,
        n_threads=os.cpu_count(), n_threads_batch=os.cpu_count(), verbose=False,
    )
    prepared, listed = work / "memories.json", work / "texts.json"
    if not listed.exists():
        known = {}

        def tokens(text):
            if text not in known:
                known[text] = len(harrier.tokenize(text.encode(), add_bos=False))
            return known[text]

        found = list(memories(json.loads(source.read_text()), tokens))
        stored = {t for m in found for e in m["engrams"] for t in (e["gist"], *(d for _, d in e["details"]))}
        asked = {chosen.query_prompts["memory"] + m["question"] for m in found}
        prepared.write_text(json.dumps(found))
        (work / "tokens.json").write_text(json.dumps({t: max(1, tokens(t)) for t in stored}))
        listed.write_text(json.dumps(sorted(stored | asked, key=lambda t: (len(t), t))))
        print(f"{len(found)} memories, {len(stored)} stored texts, {len(asked)} questions", flush=True)
    texts = json.loads(listed.read_text())
    for start in range(0, len(texts), SHARD):
        shard = work / f"vectors-{start // SHARD:04}.npy"
        if shard.exists():
            continue
        some = texts[start : start + SHARD]
        found = np.array(  # more at once stops llama.cpp
            [v for at in range(0, len(some), 256) for v in harrier.embed(some[at : at + 256])],
            dtype=np.float32)
        unfinished = shard.with_suffix(".part")
        with unfinished.open("wb") as file:
            np.save(file, first.models.unit(found))
        unfinished.rename(shard)
        print(f"embedded {start + len(found)} of {len(texts)}", flush=True)


if __name__ == "__main__":
    main()
