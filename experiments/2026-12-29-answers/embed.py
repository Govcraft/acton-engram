"""Embeds LoCoMo's messages, their pieces and its questions, once for all versions.

usage: python embed.py <work folder of the first association test>

Uses Harrier 0.6B as that test did, and keeps the embeddings in the same file.
"""
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "2026-12-28-associations")]
import associations as first  # noqa: E402
from pieces import pieces  # noqa: E402


def main():
    work = Path(sys.argv[1])
    harrier = first.Harrier(work)
    raw, _ = first.locomo_data(work)
    texts = []
    for sample in raw:
        texts += first.models.read_conversation(sample["conversation"]).texts
        for session in sample["conversation"].values():
            for turn in session if isinstance(session, list) else ():
                texts += [f"{turn['speaker']}: {piece}" for piece in pieces(turn["text"])]
        texts += [harrier.prompt + question["question"] for question in sample["qa"]]
    texts = list(dict.fromkeys(texts))
    print(f"{len(texts)} texts, {len(harrier.known.missing(texts))} to embed", flush=True)
    harrier.embed(texts)


if __name__ == "__main__":
    main()
