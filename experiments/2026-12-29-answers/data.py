"""The conversations and questions of the test, in one form for both data sets.

Each conversation has `people`, `turns` as (id, date, speaker, text) and
`questions`. A question has its text, its answer, the ids of the turns it needs,
and whether nobody ever said the answer.
"""
import hashlib
import json
import re
import sys
from datetime import datetime
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "embedding_models"))
import compare  # noqa: E402

UNANSWERABLE = 5
LONGMEMEVAL = "d6f21ea9d60a0d56f34a05b609c79c88a451d2ae03597821ea3d5a9678c3a442"
# What the assistant said isn't stored, and a preference has no short answer.
LEFT_OUT = ("single-session-assistant", "single-session-preference")


def load(path, part):
    """`part` is tuning or test, for LoCoMo, or longmemeval."""
    content = Path(path).read_bytes()
    checksum = LONGMEMEVAL if part == "longmemeval" else compare.LOCOMO[1]
    assert hashlib.sha256(content).hexdigest() == checksum, "another file"
    raw = json.loads(content)
    if part == "longmemeval":
        return [longmemeval(one) for one in raw if one["question_type"] not in LEFT_OUT]
    return [locomo(one) for one in {"tuning": raw[:3], "test": raw[3:]}[part]]


def day_of(when):
    """The day of a date and time, in fewer tokens: "1:56 pm on 8 May, 2023" is "8 May 2023"."""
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
