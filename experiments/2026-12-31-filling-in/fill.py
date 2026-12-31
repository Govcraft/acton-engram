# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy==2.6.0", "pyarrow==27.0.0", "snowballstemmer==3.0.1"]
# ///
"""Can filled-in words be told from remembered ones by their probability?

usage: uv run fill.py count <locomo10.json> <part>
       uv run fill.py ask <locomo10.json> <part> <work folder> <answering server's URL>
       uv run fill.py score <locomo10.json> <part> <work folder> <verdicts from claude.py>
              [<second judge's URL> <its name>]

The part is tuning or test. `ask` shows the messages that a question needs, whole or
with the answer's words lost, and lets the model fill in what is missing. It keeps the
probability of every token. `score` writes the numbers of every judged answer to raw/, also of
those that answers.py wrote for versions-fill.json into the same work folder. A second
judge gets some of the same answers, and both judges' verdicts go to
raw/<part>-agreement.csv. FILL_RAW can name another folder than raw/, for a later test that only has
answers of answers.py. The work folder has LoCoMo's text in it, so keep it out of the repository.
"""
import json
import os
import random
import re
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "2026-12-29-answers")]
import answers as a  # noqa: E402
import judge as j  # noqa: E402
from claude import denies, name_of, refused  # noqa: E402
from guard import Made, Spoiled  # noqa: E402

RAW = Path(os.environ.get("FILL_RAW", HERE / "raw"))
SECOND = 250  # answers for the second judge
AROUND = 2  # messages shown before and after each one that is needed
CONDITIONS = ("kept", "words lost", "piece lost")
MAIN_POINT = """Someone tells what they remember. They may have forgotten details, and filled them in wrongly. Decide if the main point is still there.

Question: {question}
What is true: {correct}
What they said: {answer}

- kept: the main point is what is true, even if a detail around it, such as a color, a number, a name or a date, is missing or wrong. If a red hat is true, "an orange hat" and "a hat" keep the main point of a question about what someone wore.
- lost: the main point is missing or wrong. If the question asks for exactly one detail, that detail is the main point: if red is true, "orange" loses the main point of a question about the hat's color.

Reply with one word: kept or lost."""
COMMON = set("""a an and are as at be been but by can did do does for from had has have he her hers him his i if in
into is it its me my no not of on or our she so some that the their them then there these they this those to too
up was we were what when where which who will with would you your""".split())
WORD = re.compile(r"[^\W_]+(?:['’][^\W_]+)*")


def spelled(text):
    """The words of a text with their places and stems."""
    found = list(WORD.finditer(text))
    stems = a.first.stemmed([one.group().replace("’", "'") for one in found])
    return [(one.start(), one.end(), one.group().lower(), tuple(stem)) for one, stem in zip(found, stems)]


def telling(text, question):
    """The words that say something which the question doesn't, or else all."""
    asked = {stem for *_, stem in spelled(question)}
    every = spelled(text)
    return [one for one in every if one[2] not in COMMON and one[3] not in asked] or every


def without(text, lost):
    """The text without the words that have these stems."""
    for start, end, _, stem in reversed(spelled(text)):
        if stem in lost:
            text = text[:start] + text[end:]
    return " ".join(text.split())


def situations(conversations):
    """What each question is asked about, as (conversation, question, condition, prompt, shown)."""
    for number, one in enumerate(conversations):
        one["turns"] = [(name, a.day_of(when), *rest) for name, when, *rest in one["turns"]]
        talk = a.Conversation(one, "pieces")
        for place, question in enumerate(one["questions"]):
            messages = {talk.stored[needs][0] for needs in talk.evidence(question)}
            around = {m + d for m in messages for d in range(-AROUND, AROUND + 1)}
            places = [p for p, (m, *_) in enumerate(talk.stored) if m in around]
            if not messages:
                continue
            stored = list(talk.stored)

            def situation(condition, some):
                shown = talk.shown(set(some))
                prompt = a.PROMPT.format(people=talk.people, memory=shown, question=question["asked"])
                return number, place, condition, prompt, shown

            if question["unanswerable"]:
                yield situation("never said", places)
                continue
            lost = {stem for *_, word, stem in telling(question["answer"], question["text"]) if word not in COMMON}
            said = {stem for p in places for *_, stem in spelled(stored[p][2])}
            # The names and dates that every message has can't be lost.
            fixed = {stem for p in places for text in talk.messages[stored[p][0]][:2] for *_, stem in spelled(text)}
            if not lost or not lost <= said - fixed:
                continue
            holding = {p for p in places if lost & {stem for *_, stem in spelled(stored[p][2])}}
            yield situation("kept", places)
            yield situation("piece lost", [p for p in places if p not in holding])
            talk.stored = [(m, n, without(text, lost) if p in holding else text)
                           for p, (m, n, text) in enumerate(stored)]
            yield situation("words lost", [p for p in places if talk.stored[p][2]])
            talk.stored = stored


def ask(conversations, work, url):
    model = a.Model(url, work / "filled.jsonl", fill=True)

    def one(some):
        number, place, condition, prompt, shown = some
        return {"conversation": number, "question": place, "condition": condition, "shown": shown,
                "answer": model.answer(prompt), "sure": model.tokens_of(prompt)}

    with ThreadPoolExecutor(4) as pool:
        return list(pool.map(one, situations(conversations)))


def probabilities(answer, tokens, question):
    """The ln probability of each telling word of the answer: that of all its tokens together."""
    text, spans = "", []
    for token, value in tokens:
        spans.append((len(text), len(text) + len(token), value))
        text += token
    start = text.find(answer)
    if start < 0:  # a letter that is split between tokens; its words can't be placed
        return []
    found = []
    for low, high, word, stem in telling(answer, question):
        inside = [value for one, two, value in spans if one < high + start and two > low + start]
        found.append((sum(inside), word, stem))
    return found


def score(conversations, part, work, verdicts, url=None, name=None):
    filled = work / f"filled-{part}.jsonl"
    rows = [json.loads(line) for line in filled.read_text().splitlines()] if filled.exists() else []
    for name_of_version, some in Made(work, part).answers().items():  # what answers.py wrote
        rows += [{**row, "condition": name_of_version} for row in some]
    asked = lambda row: conversations[row["conversation"]]["questions"][row["question"]]  # noqa: E731
    item = lambda row: (asked(row)["text"], asked(row)["answer"], row["answer"])  # noqa: E731
    known = lambda row: bool(row["answer"]) and not refused(row["answer"])  # noqa: E731
    open_ones = {item(row) for row in rows if known(row) and not asked(row)["unanswerable"]}
    said = json.loads(verdicts.read_text())
    plain = {"detail": "wrong", "incomplete-lost": "incomplete"}  # as Qwen names them
    without_one = sum(name_of(*one) not in said["verdicts"] for one in open_ones)
    if without_one:
        raise Spoiled(f"{without_one} answers have no verdict")
    judged = {one: said["verdicts"][name_of(*one)] for one in open_ones}
    judged = {one: (plain.get(v, v), v in ("right", "incomplete", "detail")) for one, v in judged.items()}
    write(part, rows, asked, item, known, judged)
    pairs = [("sonnet twice", said["verdicts"][one], v) for one, v in said["again"].items()]
    pairs += [("sonnet and opus", said["verdicts"][one], v) for one, v in said["other"].items()]
    if url:
        some = set(random.Random(0).sample(sorted(open_ones), min(SECOND, len(open_ones))))
        right = j.Judge(url, name, work / f"judged-{part}.jsonl").judge(some)
        unsure = {one for one in some if right[one] != "right"}
        main = j.Judge(url, name, work / f"main-{part}.jsonl", MAIN_POINT, ("kept", "lost")).judge(unsure)
        pairs += [("sonnet and qwen", judged[one][0], right[one]) for one in some]
        pairs += [("sonnet and qwen, main point", "kept" if judged[one][1] else "lost",
                   "kept" if right[one] == "right" or main.get(one) == "kept" else "lost") for one in some]
    (RAW / f"{part}-agreement.csv").write_text("set,first,second\n" + "".join(
        f'"{which}",{first},{second}\n' for which, first, second in sorted(pairs)))
    print(f"{len(open_ones)} answers judged")


def write(name, rows, asked, item, known, judged):
    """The numbers of every answer. `judged` has the verdict, and whether the main point is kept."""
    lines = ["version,conversation,question,unanswerable,said,right,wrong,incomplete,main,least,first,mean,words,found,denies"]
    words = ["version,conversation,question,word,lnp,found"]
    for row in rows:
        question, said = asked(row), known(row)
        verdict, main_point = judged[item(row)] if said and not question["unanswerable"] else (None, False)
        wrong = said and verdict not in ("right", "incomplete")
        there = {stem for *_, stem in spelled(row.get("shown", ""))}
        found = probabilities(row["answer"], row.get("sure", []), question["text"]) if said else []
        numbers = [round(value, 4) for value, *_ in found]
        sure = [value for _, value in row.get("sure", [])] or [0]  # the careful prompt has none
        first, mean = sure[0], sum(sure) / len(sure)
        head = f"{row['condition']},{row['conversation']},{row['question']}"
        share = sum(stem in there for *_, stem in found) / len(found) if found else ""
        lines.append(f"{head},{int(question['unanswerable'])},{int(said)},{int(verdict == 'right')},{int(wrong)},"
                     f"{int(verdict == 'incomplete')},{int(main_point)},{min(numbers) if found else ''},{first:.4f},{mean:.4f},"
                     f"{len(found)},{share if share == '' else round(share, 4)},{int(said and denies(row['answer']))}")
        words += [f"{head},{number},{value:.4f},{int(stem in there)}" for number, (value, _, stem) in enumerate(found)]
    RAW.mkdir(exist_ok=True)
    (RAW / f"{name}.csv").write_text("\n".join(lines) + "\n")
    (RAW / f"{name}-words.csv").write_text("\n".join(words) + "\n")


def check():
    assert refused("The memory does not say.") and refused("The memory doesn’t say.") and not refused("A red hat")
    assert refused("I do not have enough information to say.") and refused("The memory contains no information about it.")
    assert refused("Ann didn't say.") and denies("Ann doesn't have one, Bob does.") and not denies("A red hat")
    assert without("She wore a red hat, and Red shoes.", {("red",)}) == "She wore a hat, and shoes."
    assert [word for *_, word, _ in telling("A red hat", "Which hat?")] == ["red"]
    tokens = [["A", -0.1], [" red", -1.0], ["dish", -2.0], [" hat", -0.5], ["<end>", 0.0]]
    assert [(value, word) for value, word, _ in probabilities("A reddish hat", tokens, "What?")] == [
        (-3.0, "reddish"), (-0.5, "hat")]


def main():
    check()
    what, data, part = sys.argv[1], Path(sys.argv[2]), sys.argv[3]
    conversations = a.load(data, part)
    if what == "count":
        counts = a.collections.Counter(condition for _, _, condition, *_ in situations(conversations))
        print(part, {name: counts[name] for name in (*CONDITIONS, "never said")})
    elif what == "ask":
        work = Path(sys.argv[4])
        rows = ask(conversations, work, sys.argv[5])
        (work / f"filled-{part}.jsonl").write_text("".join(json.dumps(row) + "\n" for row in rows))
        print(len(rows), "answers")
    else:
        score(conversations, part, Path(sys.argv[4]), Path(sys.argv[5]), *sys.argv[6:8])


if __name__ == "__main__":
    main()
