# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy==2.6.0", "pyarrow==27.0.0", "snowballstemmer==3.0.1", "tokenizers==0.22.1"]
# ///
"""Checks after a run that every version was shown only what it still remembered. No model runs.

usage: uv run inputs.py <data file or folder> <part> <versions.json> <folder with the answers> <Gemma's tokenizer.json>
       uv run inputs.py <data folder> beam <versions.json> <raw/places.csv> <Gemma's tokenizer.json>
       with "as-if <version>=<other version>" at the end, a version was played from the file of the other one

It works out again what each version had kept when it was asked: half of the tokens, chosen by the
rule of its version. Then it looks at each answer.

- **shown**: the text that was shown is in the answers of the later tests. It has to consist of texts
  that this version had kept, in its own unit (whole messages or pieces), in its own words. This finds
  a version that got the file of another one.
- **counts**: older answers have only counts. Of no more needed messages can something, or everything,
  have been shown than the version still had. A mix-up can pass this check, so it is weaker.
- **budget**: the shown text is counted again with Gemma's own tokenizer, and may not cost too much.

It prints numbers only, never any text.
"""
import collections
import csv
import json
import math
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "2026-12-29-answers"), str(HERE.parent / "2026-12-30-forgetting")]
import answers as a  # noqa: E402
from during import left  # noqa: E402

FORMED, FLOOR = 1.0, 0.05  # of the crate's rules in engram-replay


class Counter:
    """Counts tokens as the answering server does, without the server."""

    def __init__(self, path):
        from tokenizers import Tokenizer

        self.tokenizer, self.lengths = Tokenizer.from_file(path), {}

    def tokens(self, text):
        if text not in self.lengths:
            self.lengths[text] = len(self.tokenizer.encode(text, add_special_tokens=False).ids)
        return self.lengths[text]


def setting(version, name):
    found = re.search(rf"\b{name}=(\S+)", version["settings"])
    return float(found[1]) if found else None


def forgets_itself(one, power, room, fade, model, played=None):
    """What the crate still has: after each engram, whatever would fade first goes until the rest fits.
    `played` is the conversation whose file was played, if that was another version's by mistake."""
    viscosities = one.viscosities(power)
    costs = [max(1, model.tokens((played or one).written(place))) for place in range(len(one.stored))]
    most, told, held, start = int(room * sum(costs)), 0, {}, 0
    while start < len(costs):
        end = start
        while end < len(costs) and one.stored[end][0] == one.stored[start][0] and end - start < a.MOST_DETAILS:
            end += 1
        for place in range(start, end):
            held[place] = told + fade * round(viscosities[place], 9) * math.log(FORMED / FLOOR)
        cost = sum(costs[place] for place in held)
        for place in sorted(held, key=lambda place: (held[place], place)):
            if cost <= most:
                break
            del held[place]
            cost -= costs[place]
        told += sum(costs[start:end])
        start = end
    one.kept = set(held)
    return one


def memories(chosen, version, model, rarity, played=None):
    """The conversations with only what this version still has when it is asked. `played` is the
    version whose file it got, for the mistake that is described in this folder's README."""
    unit, common = "whole" if version["unit"] == "whole" else "pieces", version.get("common")
    if "viscosity" in version:
        some = [a.Conversation(one, unit, common) for one in chosen]
        room = float(re.search(r"room=(\S+)", a.roomy(version["settings"], some, model))[1])
        files = [a.Conversation(one, unit, played["common"]) for one in chosen] if played else some
        return [forgets_itself(one, version["viscosity"], room, setting(version, "trace_fade"), model, file)
                for one, file in zip(some, files)]
    if played:  # the file has the other version's texts, and the answers are written in this one's words
        others = memories(chosen, played, model, rarity)
        some = [a.Conversation(one, unit, common) for one in chosen]
        for one, other in zip(some, others):
            one.kept = other.kept
        return some
    if "keep" not in version:
        return [a.Conversation(one, unit) for one in chosen]
    by = version.get("by", "words")
    if by == "so far":
        return [left(one, unit, model, version["keep"] / 100, "share", common)[0] for one in chosen]
    some = [a.Conversation(one, unit) for one in chosen]
    for number, one in enumerate(some):
        dice = a.random.Random(number)
        one.forget(version["keep"], model, rarity if by == "words" else one.own_rarity(),
                   [dice.random() for _ in one.stored] if by == "chance" else None)
    return some


def places_in(one, shown):
    """The places that make up this text, or None if this memory can't show it. Reads the text back
    line by line, as `Conversation.shown` writes it."""
    if shown == "(nothing)":
        return set()
    of = collections.defaultdict(list)
    for place in sorted(one.kept):
        of[one.stored[place][0]].append(place)

    def reads(message, line):
        """The kept places of one message whose texts make exactly this line."""
        speaker, count = one.messages[message][1:]
        if not line.startswith(f"{speaker}: "):
            return None

        def go(at, some, before):
            for index, place in enumerate(some):
                number, text = one.stored[place][1], one.written(place)
                if before is None:
                    starts = [("… " if number else "") + text]
                elif number == before + 1:
                    starts = [f" {text}"]
                else:  # answers.py marks the end of one text and the gap, and the Emergent loop only the gap
                    starts = [f" … … {text}", f" … {text}"]
                for start in starts:
                    if not line.startswith(start, at):
                        continue
                    end = at + len(start)
                    if line[end:] == ("" if number + 1 == count else " …"):
                        return [place]
                    rest = go(end, some[index + 1:], number)
                    if rest is not None:
                        return [place, *rest]
            return None

        return go(len(speaker) + 2, of[message], None)

    messages, found, at, day = sorted(of), set(), 0, None
    for line in shown.split("\n"):
        if re.fullmatch(r"\[.*\]", line) and any(f"[{one.messages[m][0]}]" == line for m in messages[at:]):
            day = line
            continue
        while at < len(messages):
            message, at = messages[at], at + 1
            if f"[{one.messages[message][0]}]" == day and (some := reads(message, line)):
                found.update(some)
                break
        else:
            return None
    return found


def possible(one, question):
    """Of how many needed messages this memory has something, and everything."""
    needed = collections.defaultdict(set)
    for place in one.evidence(question):
        needed[one.stored[place][0]].add(place)
    return len(needed), sum(bool(some & one.kept) for some in needed.values()), sum(some <= one.kept for some in needed.values())


def could(one, question, row):
    """Whether this memory could have shown as much of what was needed as this answer's counts say."""
    if "needed" in row:
        needed, started, complete = possible(one, question)
        if row["needed"] != needed or row["started"] > started or row["complete"] > complete:
            return False
    evidence = one.evidence(question)
    return "evidence" not in row or (row["evidence"] == len(evidence) and row["found"] <= len(evidence & one.kept))


def rows_in(path, name, budget):
    if path.suffix == ".csv":
        with path.open(newline="") as file:
            return [{key: int(value) for key, value in row.items() if key != "version"}
                    for row in csv.DictReader(file) if (row["version"], row["budget"]) == (name, str(budget))]
    return [json.loads(line) for line in (path / f"{name}-{budget}.jsonl").read_text().splitlines()]


def look(chosen, own, some, others, rows, budget, model):
    """What is wrong with one version's answers at one budget, as counts."""
    wrong, fits_other = collections.Counter(), collections.Counter()
    asked = {(number, place) for number, one in enumerate(some) for place, _ in one.questions}
    seen = collections.Counter((row["conversation"], row["question"]) for row in rows)
    wrong["missing"], wrong["twice"] = len(asked - set(seen)), sum(count > 1 for count in seen.values())
    wrong["not asked"] = len(set(seen) - asked)
    for row in rows:
        one = some[row["conversation"]]
        wrong["over budget"] += row["tokens"] > budget
        if "shown" in row:
            wrong["tokens differ"] += (0 if row["shown"] == "(nothing)" else model.tokens(row["shown"])) != row["tokens"]
            wrong["not its memory"] += (places := places_in(one, row["shown"])) is None
            if places is not None:
                wrong["other evidence"] += len(places & one.evidence(chosen[row["conversation"]]["questions"][row["question"]])) != row["found"]
            for name, (unit, other) in others.items():  # by places, because two versions can show a text in other words
                fits_other[name] += unit == own and places is not None and places <= other[row["conversation"]].kept
        question = chosen[row["conversation"]]["questions"][row["question"]]
        wrong["more than it had"] += not could(one, question, row)
        if "shown" not in row:
            for name, (_, other) in others.items():
                fits_other[name] += could(other[row["conversation"]], question, row)
    return wrong, fits_other


def main():
    data, part, versions, path = Path(sys.argv[1]), sys.argv[2], Path(sys.argv[3]), Path(sys.argv[4])
    model, file = Counter(sys.argv[5]), json.loads(versions.read_text())
    chosen = a.load(data, part)
    if file.get("short_dates"):
        for one in chosen:
            one["turns"] = [(name, a.day_of(when), *rest) for name, when, *rest in one["turns"]]
    if "questions" in file:
        drawn = (a.drawn_evenly if file.get("evenly") else a.drawn)(chosen, file["questions"])
        for number, one in enumerate(chosen):
            for place, question in enumerate(one["questions"]):
                question["left out"] = (number, place) not in drawn
    rarity = None
    if any("keep" in one and one.get("by", "words") == "words" for one in file["versions"].values()):
        assert part == "tuning", "how rare words are comes from LoCoMo's tuning conversations"
        units = [a.Conversation(one, "pieces") for one in chosen]
        rarity = a.first.rare_stems(a.first.stemmed([one.embedded(place) for one in units for place in range(len(one.stored))]))
    # "as-if version=other version" says that a version was played from the file of another one.
    mixed = dict(one.split("=") for one in sys.argv[7:]) if sys.argv[6:7] == ["as-if"] else {}
    had = {name: memories(chosen, version, model, rarity, file["versions"].get(mixed.get(name)))
           for name, version in file["versions"].items()}
    unit_of = lambda name: "whole" if file["versions"][name]["unit"] == "whole" else "pieces"  # noqa: E731
    said = {unit: sum(model.tokens(text) for one in chosen for *_, text in a.Conversation(one, unit).stored) for unit in ("whole", "pieces")}
    print("What each version still had, in tokens as it shows them, as a share of what was said")
    for name, some in had.items():
        tokens = sum(model.tokens(one.written(place)) for one in some for place in one.kept)
        print(f"  {name:44} {100 * tokens / said[unit_of(name)]:5.1f}%  {sum(len(one.kept) for one in some)} of {sum(len(one.stored) for one in some)} texts")
    print("\nAnswers that don't fit, and how many would also fit another version's memory")
    bad = 0
    for name, some in had.items():
        for budget in file["budgets"]:
            rows = rows_in(path, name, budget)
            others = {other: (unit_of(other), them) for other, them in had.items() if other != name}
            wrong, fits = look(chosen, unit_of(name), some, others, rows, budget, model)
            bad += (problem := bool(+wrong))
            print(f"  {'BAD ' if problem else 'fine'} {name}-{budget}: {len(rows)} answers {dict(+wrong) or ''} {dict(fits) or ''}")
    print(f"\n{bad} files don't fit")
    return bad > 0


if __name__ == "__main__":
    sys.exit(main())
