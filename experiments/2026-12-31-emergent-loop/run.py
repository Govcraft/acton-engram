# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy==2.6.0", "pyarrow==27.0.0", "snowballstemmer==3.0.1"]
# ///
"""Tells every history of LongMemEval to the Emergent loop, and keeps the answers.

usage: uv run run.py <longmemeval_s_cleaned.json> <work folder> <engram-memory> [<how many at once> [<question>…]]

`emergent` has to be on the PATH, with the primitives of loop.toml installed. The
embedding server and the answering one have to be running, at the addresses in
loop.toml or in the variables EMBEDDINGS and MODEL. With numbers of questions, it asks only those. A question that has an answer isn't asked
again, so it can be stopped and started again. Each question leaves its events in the
work folder, and one line in answers.jsonl.
"""
import json
import os
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from datetime import UTC, datetime
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "2026-12-29-answers")]

from answers import PROMPT  # noqa: E402
from data import load  # noqa: E402

# The addresses in loop.toml, and those to use.
ADDRESSES = {"http://127.0.0.1:8199": os.environ.get("EMBEDDINGS", "http://127.0.0.1:8199"),
             "http://127.0.0.1:8080": os.environ.get("MODEL", "http://127.0.0.1:8080")}
MODEL = ADDRESSES["http://127.0.0.1:8080"]
BUDGET = 300
LONGEST = 1800  # seconds for one question
# One of these ends a question.
ENDS = ("chat.answered", "model.failed", "memory.failed", "step.failed", "message.stuck",
        "history.unread", "history.rejected", "system.error.%")


def millis(when):
    """The time of a date such as "2023/05/20 (Sat) 02:21"."""
    day, _, clock = when.split(" ")
    return int(datetime.strptime(f"{day} {clock}", "%Y/%m/%d %H:%M").replace(tzinfo=UTC).timestamp() * 1000)


def events(one):
    """The messages as payloads of chat.heard, and the question as one of chat.said."""
    told, at = [], 0
    for name, when, speaker, text in one["turns"]:
        # A second after the last, if they have the same time.
        at = max(millis(when), at + 1000)
        told.append({"chat": f"session {name.split(':')[0]}", "turn": name, "at": at, "speaker": speaker, "text": text})
    question = one["questions"][0]
    return told, {"chat": "question", "turn": "question", "at": at + 1000,
                  "text": question["text"], "asked": question["asked"]}


def prompt(one):
    """What comes before the memory, between it and the question, and after."""
    before, rest = PROMPT.replace("{people}", one["people"]).split("{memory}")
    return [before, *rest.split("{question}")]


def post(where, body):
    request = urllib.request.Request(MODEL + where, json.dumps(body).encode(), {"Content-Type": "application/json"})
    with urllib.request.urlopen(request, timeout=600) as response:
        return json.load(response)


def tokens(text):
    return len(post("/tokenize", {"content": text, "add_special": False})["tokens"])


def check_model():
    """llm-handler can't switch thinking off, as the earlier scripts did, so it has to be off already."""
    body = {"messages": [{"role": "user", "content": "How many days are there from 8 June to 2 July?"}],
            "temperature": 0, "seed": 0, "max_tokens": 200}
    plain, off = (post("/v1/chat/completions", body | more)["choices"][0]["message"]
                  for more in ({}, {"chat_template_kwargs": {"enable_thinking": False}}))
    assert not plain.get("reasoning_content") and plain["content"] == off["content"], "the model thinks by default"


def found(path, *kinds):
    """The newest event of one of these kinds, as (kind, payload)."""
    if not path.exists():
        return None
    wanted = " OR ".join("message_type LIKE ?" for _ in kinds)
    with sqlite3.connect(f"file:{path}?mode=ro", uri=True) as store:
        try:
            row = store.execute(f"SELECT message_type, payload_json FROM events WHERE {wanted} "
                                "ORDER BY rowid DESC LIMIT 1", kinds).fetchone()
        except sqlite3.OperationalError:  # it is being made
            return None
    return row and (row[0], json.loads(row[1]))


def ask(number, one, work, program):
    folder = work / f"{number:03}"
    if folder.exists():
        shutil.rmtree(folder)  # it was stopped in the middle
    folder.mkdir(parents=True)
    told, question = events(one)
    for name, content in (("history", told), ("question", question), ("prompt", prompt(one))):
        (folder / f"{name}.json").write_text(json.dumps(content))
    topology = (HERE / "loop.toml").read_text()
    for written, used in ADDRESSES.items():
        topology = topology.replace(written, used)
    (folder / "loop.toml").write_text(topology)
    began = time.monotonic()
    # The engine's socket is there, so that several can run at once. Its path has to be short.
    with tempfile.TemporaryDirectory() as sockets, (folder / "log.txt").open("w") as log:
        environment = os.environ | {"XDG_RUNTIME_DIR": sockets, "PATH": f"{program.parent}:{os.environ['PATH']}"}
        engine = subprocess.Popen(["emergent", "--config", "loop.toml"], cwd=folder,
                                  env=environment, stdout=log, stderr=log)
        try:
            end = None
            while end is None and engine.poll() is None and time.monotonic() - began < LONGEST:
                time.sleep(0.5)
                end = found(folder / "events.db", *ENDS)
        finally:
            engine.terminate()
            engine.wait()
    if end is None or end[0] != "chat.answered":
        raise RuntimeError(f"question {number}: {str(end)[:400]}; see {folder}")
    shown = found(folder / "events.db", "memory.recalled")[1]["remembered"]
    spent = tokens(shown) if shown else 0
    assert spent <= BUDGET, f"question {number}: {spent} tokens"
    shutil.rmtree(folder / "memory")  # its embeddings are large, and the events can make it again
    what = one["questions"][0]
    return {"conversation": number, "question": 0, "kind": what["kind"], "unanswerable": what["unanswerable"],
            "tokens": spent, "seconds": round(time.monotonic() - began, 1), "shown": shown,
            "answer": (end[1]["text"] or "").strip()}


def main():
    data, work, program = map(lambda path: Path(path).resolve(), sys.argv[1:4])
    at_once = int(sys.argv[4]) if len(sys.argv) > 4 else 1
    conversations = load(data, "longmemeval")
    wanted = [int(number) for number in sys.argv[5:]] or range(len(conversations))
    check_model()
    work.mkdir(parents=True, exist_ok=True)
    out = work / "answers.jsonl"
    known = {json.loads(line)["conversation"] for line in out.read_text().splitlines()} if out.exists() else set()
    left, failed = [number for number in wanted if number not in known], 0

    def attempt(number):
        try:
            return ask(number, conversations[number], work, program)
        except (RuntimeError, AssertionError) as error:
            return str(error)

    with ThreadPoolExecutor(at_once) as pool, out.open("a") as file:
        for row in pool.map(attempt, left):
            if isinstance(row, str):
                failed += 1
                print(row, flush=True)
                continue
            file.write(json.dumps(row) + "\n")
            file.flush()
            print(f"question {row['conversation']}: {row['tokens']} tokens, {row['seconds']} s", flush=True)
    print(f"{len(left) - failed} answered, {failed} failed")
    sys.exit(bool(failed))


if __name__ == "__main__":
    main()
