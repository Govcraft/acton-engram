"""The conversations and questions of the tests, in one form for all data sets.

Each conversation has `people`, `turns` as (id, date, speaker, text) and
`questions`. A question has its text, its answer, the ids of the turns it needs,
and whether nobody ever said the answer.
"""
import ast
import collections
import hashlib
import json
import random
import re
import sys
from datetime import datetime
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "embedding_models"))
import compare  # noqa: E402

UNANSWERABLE = 5
LONGMEMEVAL = "d6f21ea9d60a0d56f34a05b609c79c88a451d2ae03597821ea3d5a9678c3a442"
# The files of huggingface.co/datasets/Mohammadta/BEAM at 3205395e, by Tavakoli et al., CC BY-SA 4.0.
BEAM = {
    "100K-00000-of-00001.parquet": "c0519be25907005ba873c927c50877471d550873039d96c041554d0075a78ace",
    "500K-00000-of-00001.parquet": "af05921c979355038e1761b7cde3d2dd713200dd3071b278de0200f6c7f30122",
    "1M-00000-of-00001.parquet": "41b5acbbb55a586b1305514ef9d9fb03365d9b3331b598a1c2dd7603d93ef533",
}
# Its other kinds of question ask for a summary, an order or a style, or have no single answer.
BEAM_KINDS = ("information_extraction", "knowledge_update", "multi_session_reasoning", "temporal_reasoning")
# What the assistant said isn't stored, and a preference has no short answer.
LEFT_OUT = ("single-session-assistant", "single-session-preference")


def load(path, part):
    """`part` is tuning or test, for LoCoMo, or longmemeval, or beam. For beam, the path is a folder."""
    if part == "beam":
        return beam(Path(path))
    content = Path(path).read_bytes()
    checksum = LONGMEMEVAL if part == "longmemeval" else compare.LOCOMO[1]
    assert hashlib.sha256(content).hexdigest() == checksum, "another file"
    raw = json.loads(content)
    if part == "longmemeval":
        return [longmemeval(one) for one in raw if one["question_type"] not in LEFT_OUT]
    return [locomo(one) for one in {"tuning": raw[:3], "test": raw[3:]}[part]]


def drawn(conversations, count):
    """That many of the questions that have an answer, as (conversation, question)."""
    every = [(number, place) for number, one in enumerate(conversations)
             for place, question in enumerate(one["questions"]) if not question["unanswerable"]]
    return set(random.Random(0).sample(every, min(count, len(every))))


def drawn_evenly(conversations, count):
    """That many questions with an answer and named messages, as many from each conversation, or all it has."""
    each, found = count // len(conversations), set()
    for number, one in enumerate(conversations):
        every = [(number, place) for place, question in enumerate(one["questions"])
                 if not question["unanswerable"] and question["needs"]]
        found.update(random.Random(number).sample(every, min(each, len(every))))
    return found


def day_of(when):
    """The day of a date and time, in fewer tokens: "1:56 pm on 8 May, 2023" is "8 May 2023"."""
    if re.fullmatch(r"[A-Z][a-z]+-\d+-\d+", when):  # March-15-2024
        month, day, year = when.split("-")
        return f"{int(day)} {month} {year}"
    if " on " in when:
        return when.split(" on ")[1].replace(",", "")
    day = datetime.strptime(when.split(" (")[0], "%Y/%m/%d")
    return f"{day.day} {day:%B %Y}"


def locomo(sample):
    raw, turns = sample["conversation"], []
    names = [name for name in raw if re.fullmatch(r"session_\d+", name)]
    for name in sorted(names, key=lambda name: int(name.split("_")[1])):
        for turn in raw[name]:
            speaker, said = compare.message_text(turn).split(": ", 1)
            turns.append((turn["dia_id"], raw[f"{name}_date_time"], speaker, said))
    questions = [{
        "text": one["question"], "asked": one["question"], "answer": str(one.get("answer", "")),
        "kind": one["category"], "unanswerable": one["category"] == UNANSWERABLE,
        "needs": sorted(compare.evidence_ids(one.get("evidence", []))),
    } for one in sample["qa"]]
    return {"people": f"{raw['speaker_a']} and {raw['speaker_b']}", "turns": turns, "questions": questions}


def longmemeval(one):
    """One question with a history of its own. Only what the person said is kept."""
    turns, needs = [], []
    sessions = zip(one["haystack_dates"], one["haystack_sessions"], strict=True)
    for number, (date, session) in enumerate(sorted(sessions, key=lambda pair: pair[0])):
        for place, turn in enumerate(session):
            if turn["role"] == "user" and turn["content"].strip():
                turns.append((f"{number}:{place}", date, "User", turn["content"]))
                if turn.get("has_answer"):
                    needs.append(turns[-1][0])
    question = {
        "text": one["question"], "asked": f"(asked on {one['question_date']}) {one['question']}",
        "answer": str(one["answer"]), "kind": one["question_type"],
        "unanswerable": one["question_id"].endswith("_abs"), "needs": needs,
    }
    return {"people": "a user and an assistant", "turns": turns, "questions": [question]}


def beam(folder):
    """Conversations with an assistant. Only what the person said is kept."""
    import pyarrow.parquet as parquet  # nothing else needs it

    found = []
    for name, checksum in BEAM.items():
        assert hashlib.sha256((folder / name).read_bytes()).hexdigest() == checksum, "another file"
        for row in parquet.read_table(folder / name).to_pylist():
            said = [(message, session[0]["time_anchor"]) for session in row["chat"] for message in session]
            # In four conversations the messages' numbers repeat, so the marks don't say which ones are meant.
            if max(collections.Counter(message["id"] for message, _ in said).values()) > 1:
                continue
            turns = [(message["id"], when, "User", without_mark(message["content"]))
                     for message, when in said if message["role"] == "user"]
            turns = [turn for turn in turns if turn[-1]]
            stored, questions = {turn[0] for turn in turns}, []
            asked = ast.literal_eval(row["probing_questions"])
            for kind in (*BEAM_KINDS, "abstention"):
                for one in asked[kind]:
                    needs = sorted(set(numbers(one.get("source_chat_ids") or [])))
                    if kind != "abstention" and not (needs and stored.issuperset(needs)):
                        continue  # it needs what the assistant said
                    questions.append({"text": one["question"], "asked": one["question"], "answer": one.get("answer", ""),
                                      "kind": kind, "unanswerable": kind == "abstention", "needs": needs})
            found.append({"people": "a user and an assistant", "turns": turns, "questions": questions})
    return found


def without_mark(text):
    """BEAM ends most messages with the numbers of its plan, such as "->-> 3,12"."""
    return text.split("->->")[0].strip()


def numbers(marks):
    """All message numbers in BEAM's marks, which are nested in several ways."""
    if isinstance(marks, dict):
        marks = marks.values()
    return [marks] if isinstance(marks, int) else [n for one in marks for n in numbers(one)]
