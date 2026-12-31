"""Stops a run as soon as something would spoil its results.

Until 2026-12-31 a run could give a version the file of another one and go on, because names were
cut at a dot, and nobody noticed until the scores were out. These checks don't depend on why it
happens. Each of them raises `Spoiled`, and nothing is scored.

- `Files`: no two versions of a run write the same file, and a file that a version plays is still
  the one that was written for it.
- `remembers`: before a version plays a file, its texts and costs are compared with its own.
- `showed`: a version showed only what it still remembers, within its limit.
- `whole`: every question has exactly one answer, and no answer is empty.
- `Made`: what was made in a work folder, by which settings, with checksums. A second run can't
  put other answers under a name that is taken, and what is judged is what was made.
- `versions_in`: a versions file doesn't name two versions alike.

test_guard.py brings back the real mistake and others, and shows that each one stops the run.
"""
import collections
import csv
import hashlib
import json


class Spoiled(Exception):
    """The results would be wrong, so the run stops."""


def checksum(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def versions_in(text):
    """A versions file, if no name is in it twice. `json` alone would keep the last one."""
    def once(pairs):
        twice = [name for name, count in collections.Counter(name for name, _ in pairs).items() if count > 1]
        if twice:
            raise Spoiled(f"the versions file has {twice} twice")
        return dict(pairs)

    return json.loads(text, object_pairs_hook=once)


class Files:
    """The files that the versions of one run are played from."""

    def __init__(self):
        self.written = {}

    def new(self, path):
        """The same path, if this run hasn't written it yet."""
        if path in self.written:
            raise Spoiled(f"two versions would share the file {path.name}")
        self.written[path] = None
        return path

    def seal(self, paths):
        """Remembers what is in them now."""
        for path in paths:
            self.written[path] = checksum(path)

    def same(self, paths):
        """Stops if one of them isn't what was written for this version."""
        for path in paths:
            if not self.written.get(path):
                raise Spoiled(f"{path.name} wasn't written by this run")
            if checksum(path) != self.written[path]:
                raise Spoiled(f"{path.name} was changed after it was written")


def remembers(events, conversations, model, name):
    """Stops unless this file has exactly the texts that the version still has, at their own costs."""
    found = []
    for line in events.read_text().splitlines():
        kind, *fields = line.split()
        if kind == "U":
            found.append({})
        elif kind == "F":
            found[-1][int(fields[0])] = int(fields[1])
    if found != [{place: max(1, model.tokens(one.written(place))) for place in one.kept} for one in conversations]:
        raise Spoiled(f"{events.name} isn't the memory of {name}")


def showed(places, one, tokens, budget, name):
    """Stops if a version showed something that it had forgotten, or too much."""
    if not set(places) <= one.kept:
        raise Spoiled(f"{name} showed something it no longer had: is this the file of another version?")
    if tokens > budget:
        raise Spoiled(f"{name} showed {tokens} tokens, and its limit is {budget}")


def whole(rows, asked, name):
    """Stops unless there is one answer to each question that was asked, as (conversation, question)."""
    found = collections.Counter((row["conversation"], row["question"]) for row in rows)
    asked = set(asked)
    missing, twice, extra = asked - set(found), [one for one, count in found.items() if count > 1], set(found) - asked
    if missing or twice or extra:
        raise Spoiled(f"{name}: {len(missing)} answers are missing, {len(twice)} are there twice, "
                      f"and {len(extra)} are to other questions")
    empty = sum(not row["answer"] for row in rows if "answer" in row)
    if empty:
        raise Spoiled(f"{name}: {empty} answers are empty")


def alike(versions):
    """Stops unless all versions, as {name: rows}, answered the same questions, each once."""
    names = list(versions)
    if not names:
        raise Spoiled("there are no answers")
    asked = {(row["conversation"], row["question"]) for row in versions[names[0]]}
    for name in names:
        whole(versions[name], asked, name)


class Made:
    """made-<part>.json in the work folder: for each file of answers, the settings and the checksum."""

    def __init__(self, work, part):
        self.path, self.folder = work / f"made-{part}.json", work / part
        self.files = json.loads(self.path.read_text()) if self.path.exists() else {}
        self.checked = set()

    def free(self, out, how):
        """Stops if this name has answers of other settings, or answers that nobody knows the settings of."""
        how = json.loads(json.dumps(how, sort_keys=True))
        known = self.files.get(out.name)
        if known and known["how"] != how:
            raise Spoiled(f"{out.name} has answers of other settings; take a new work folder or a new name")
        if not known and out.exists():
            raise Spoiled(f"nobody knows how {out.name} was made; take a new work folder")
        self.checked.add(out.name)

    def add(self, out, how):
        assert out.name in self.checked, "free() comes first"
        self.files[out.name] = {"how": json.loads(json.dumps(how, sort_keys=True)), "sha256": checksum(out)}
        new = self.path.with_name(self.path.name + ".new")
        new.write_text(json.dumps(self.files, indent=1, sort_keys=True) + "\n")
        new.replace(self.path)

    def answers(self):
        """All answers of this part, as {version: rows}, if they are what was made and answer the same questions."""
        there = {path.name: path for path in self.folder.glob("*.jsonl")}
        if set(there) != set(self.files):
            raise Spoiled(f"not the files that were made: {sorted(set(there) ^ set(self.files))}")
        for name, path in there.items():
            if checksum(path) != self.files[name]["sha256"]:
                raise Spoiled(f"{name} was changed after it was made")
        versions = {there[name].stem: [json.loads(line) for line in there[name].read_text().splitlines()] for name in sorted(there)}
        alike(versions)
        return versions


def scored(path, separate=()):
    """The rows of a file with scores, as {version: rows}, if they can be compared.

    Versions whose questions differ on purpose are named in `separate`."""
    versions = collections.defaultdict(list)
    with open(path, newline="") as file:
        for row in csv.DictReader(file):
            versions[row["version"]].append(row)
    for name, rows in versions.items():
        for row in rows:
            verdicts = [int(row[one]) for one in ("right", "wrong", "incomplete") if one in row]
            if not set(verdicts) <= {0, 1} or sum(verdicts) > 1:
                raise Spoiled(f"{name} has an answer that is {verdicts} right, wrong and incomplete")
    alike({name: rows for name, rows in versions.items() if name not in separate})
    for name in separate:
        if name in versions:
            whole(versions[name], {(row["conversation"], row["question"]) for row in versions[name]}, name)
    return dict(versions)
