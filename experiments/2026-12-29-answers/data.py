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
# The chats of github.com/danny911kr/REALTALK at 48b3ab88, by Lee et al., Apache 2.0, by their number.
# The rest of a file's name is the first names of the two people.
REALTALK = {
    1: "4e947998a751a1ba2c3710fc873b90fbcbc234fda7a5e4e75db2b762e0f25a36",
    2: "4ac6e319c206731aa9a025c93325eb1edb43686cf39473f058c87ae7deb2d62a",
    3: "10c9208016538cbe7a28aafa6cfd72587b072677964c36ec242159fdf58961f2",
    4: "80aa012ed6a918f5b317bd942b4d4811a158d27a6e07b7a5c6182994107a9367",
    5: "32dd7c45786b1a26861dc1574a1bb698a855196fd2ae3fc0c091f3c9ab2d6d06",
    6: "9d5ee072ab5a0667ef71d5644d7cd3a4c6777a1e6e2252bf306f310d982e40ac",
    7: "b5716bb093217980e747dec0d98996829b569febc09587a025efc6b79806e9ce",
    8: "814f64ad7e8a46f0398f550fe84184e2ba495a292290b9ff96ffc95448280800",
    9: "05b9b4331bf0e25a2a64dc89c404622c83a61ab5e7c935fb7d844449caf6dd39",
    10: "26135a9e3482f40bea4c71de570a2d994a361848111067e60587be1dd82a0127",
}
# What the assistant said isn't stored, and a preference has no short answer.
LEFT_OUT = ("single-session-assistant", "single-session-preference")


def load(path, part):
    """`part` is tuning or test, for LoCoMo, or longmemeval, beam or realtalk. For the last two, the path is a folder."""
    if part == "beam":
        return beam(Path(path))
    if part == "realtalk":
        return [realtalk(chat(Path(path), number)) for number in REALTALK]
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
    if re.fullmatch(r"\d+\.\d+\.\d+, \d+:\d+:\d+", when):  # 31.12.2023, 18:05:09
        day = datetime.strptime(when, "%d.%m.%Y, %H:%M:%S")
        return f"{day.day} {day:%B %Y}"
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


def chat(folder, number):
    [path] = folder.glob(f"Chat_{number}_*.json")
    content = path.read_bytes()
    assert hashlib.sha256(content).hexdigest() == REALTALK[number], "another file"
    return json.loads(content)


def realtalk(raw):
    """A chat between two people. Every message has a time of its own, because many sessions run past midnight."""
    names = sorted((name for name in raw if re.fullmatch(r"session_\d+", name)), key=lambda name: int(name.split("_")[1]))
    turns, pictures = [], {}
    for one in (one for name in names for one in raw[name]):
        text, caption = one["clean_text"].strip(), one.get("blip_caption")
        place = tuple(map(int, re.fullmatch(r"D(\d+):(\d+)", one["dia_id"]).groups()))
        assert place not in pictures, "a repeated ID"
        pictures[place] = bool(caption)
        # It doesn't say who sent the picture, because some are at a message of the other person.
        turns.append((one["dia_id"], one["date_time"], one["speaker"],
                      f"{text} [an image was shared: {caption}]".strip() if caption else text))
    questions = [{"text": one["question"], "asked": one["question"], "answer": str(one["answer"]), "kind": one["category"],
                  "unanswerable": False, "needs": evidence(one["evidence"], pictures)} for one in raw["qa"]]
    return {"people": " and ".join(raw["name"].values()), "turns": turns, "questions": questions}


def evidence(entries, pictures):
    """The messages that a question of REALTALK needs, or none if one of them can't be found.

    `pictures` says for every message if it has a picture. The authors moved pictures without
    text to a message beside them, whose number is one lower or higher. So a missing message
    stands for that neighbor, if only one of the two has a picture."""
    def found(place):
        if place in pictures:
            return place
        beside = [(place[0], place[1] + step) for step in (-1, 1) if pictures.get((place[0], place[1] + step))]
        return beside[0] if len(beside) == 1 else None

    one, needs = r"D?\s*(\d+)\s*[:;]\s*(\d+)", set()
    for entry in entries:
        rest = entry
        for match in re.finditer(rf"{one}\s*-\s*{one}|{one}", entry):
            rest = rest.replace(match.group(), "", 1)
            numbers = [int(number) for number in match.groups() if number]
            ends = [found(place) for place in zip(numbers[::2], numbers[1::2])]
            if None in ends:
                return []
            needs.update(place for place in pictures if ends[0] <= place <= ends[-1])
        if rest == entry or re.search(r"\d", rest):
            return []
    return [f"D{session}:{turn}" for session, turn in sorted(needs)]


def without_mark(text):
    """BEAM ends most messages with the numbers of its plan, such as "->-> 3,12"."""
    return text.split("->->")[0].strip()


def numbers(marks):
    """All message numbers in BEAM's marks, which are nested in several ways."""
    if isinstance(marks, dict):
        marks = marks.values()
    return [marks] if isinstance(marks, int) else [n for one in marks for n in numbers(one)]
