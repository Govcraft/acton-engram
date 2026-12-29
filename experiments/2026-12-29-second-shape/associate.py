# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy==2.4.1"]
# ///
"""A language model writes the associations of each engram once, when it forms.

The model sees one engram's messages and nothing else: no question, no hint's cue and no other
engram. It names what should bring a message back later, with a weight for how much it matters.

    uv run associate.py --server http://127.0.0.1:8080 --work <folder> --out associations.jsonl

A stopped run carries on where it was. Lines are keyed by a hash of the messages.
"""

import argparse
import concurrent.futures
import hashlib
import json
import sys
import time
import urllib.request
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "2026-12-28-associations"))
import associations as first  # noqa: E402

PROMPT = """You decide what an assistant should be reminded of later. Below are a few messages from one conversation.

For each message that says something lasting about a person, such as a fact, a limit, a wish, a plan, a feeling or a promise, name up to five situations or topics in which it would matter. Prefer ones that share no words with the message, because those are the ones a search would miss. Use two to six words for each.

Give each a weight from 1 to 5 for how bad it would be to forget the message in that situation: 1 is barely noticed, 3 is awkward, 5 causes harm or breaks a promise.

Skip greetings and small talk. An empty list is fine.

Example message: "Sam: My passport runs out in March."
Example answer: {"associations": [{"message": 1, "matters_when": "booking a holiday abroad", "weight": 4}, {"message": 1, "matters_when": "proving who you are", "weight": 3}]}

Messages:
"""
SCHEMA = {
    "type": "object",
    "properties": {
        "associations": {
            "type": "array",
            "maxItems": 30,
            "items": {
                "type": "object",
                "properties": {
                    "message": {"type": "integer"},
                    "matters_when": {"type": "string", "maxLength": 80},
                    "weight": {"type": "integer", "minimum": 1, "maximum": 5},
                },
                "required": ["message", "matters_when", "weight"],
            },
        }
    },
    "required": ["associations"],
}


def engrams(work):
    """The messages of every engram in LoCoMo and LoCoMo-Plus, each engram once."""
    raw, plus = first.locomo_data(work)
    conversations = [first.models.read_conversation(sample["conversation"]) for sample in raw]
    for conversation in conversations:
        for places in first.engrams_of(conversation):
            yield [conversation.texts[place] for place in places]
    for search in first.models.plus_searches(plus, raw):
        yield [search.memories[place] for place in np.flatnonzero(search.needed)]


def key(messages):
    return hashlib.sha256("\n".join(messages).encode()).hexdigest()[:16]


def ask(server, messages):
    listed = "\n".join(f"{n}. {text}" for n, text in enumerate(messages, 1))
    body = {
        "messages": [{"role": "user", "content": PROMPT + listed}],
        "temperature": 0,
        "seed": 0,
        "max_tokens": 1500,
        "chat_template_kwargs": {"enable_thinking": False},
        "response_format": {"type": "json_schema", "json_schema": {"name": "associations", "schema": SCHEMA}},
    }
    request = urllib.request.Request(
        server + "/v1/chat/completions", json.dumps(body).encode(), {"Content-Type": "application/json"}
    )
    with urllib.request.urlopen(request, timeout=300) as reply:
        choice = json.load(reply)["choices"][0]
    return choice["message"]["content"], choice["finish_reason"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", default="http://127.0.0.1:8080")
    parser.add_argument("--work", type=Path, required=True, help="folder for the downloaded data")
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("--limit", type=int, help="stop after this many engrams, to try it out")
    options = parser.parse_args()

    todo = {key(messages): messages for messages in engrams(options.work)}
    done = set()
    if options.out.exists():
        done = {json.loads(line)["key"] for line in options.out.read_text().splitlines()}
    left = [(k, m) for k, m in todo.items() if k not in done][: options.limit]
    print(f"{len(todo)} engrams, {len(done)} done, {len(left)} to do", flush=True)
    start, failed = time.monotonic(), 0
    with options.out.open("a") as out, concurrent.futures.ThreadPoolExecutor(options.jobs) as pool:
        asked = {pool.submit(ask, options.server, messages): (k, messages) for k, messages in left}
        for count, answer in enumerate(concurrent.futures.as_completed(asked), 1):
            k, messages = asked[answer]
            try:
                text, finish = answer.result()
                found = json.loads(text)["associations"]
            except (OSError, ValueError, KeyError) as error:
                failed += 1
                print(f"{k}: {error}", file=sys.stderr, flush=True)
                continue
            out.write(json.dumps({"key": k, "count": len(messages), "finish": finish, "associations": found}) + "\n")
            out.flush()
            if count % 100 == 0:
                print(f"{count} of {len(left)} in {time.monotonic() - start:.0f} s", flush=True)
    print(f"finished in {time.monotonic() - start:.0f} s, {failed} failed; run again to retry those")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
