"""The share of what was needed that each version showed, from the answers. No model runs, and it prints numbers only.

usage: python pieces.py <folder with the answers>

For each answer it takes `found` / `evidence`, the needed places that were shown out of all of them, and then the
plain mean over the questions whose evidence is known. For whole messages a place is a message, otherwise a piece.
"""
import json
import sys
from pathlib import Path

for path in sorted(Path(sys.argv[1]).glob("*.jsonl")):
    rows = [json.loads(line) for line in path.read_text().splitlines()]
    known = [row["found"] / row["evidence"] for row in rows if row.get("evidence")]
    if known:
        print(f"{path.stem:46} {100 * sum(known) / len(known):5.1f}%  of {len(known)} questions")
