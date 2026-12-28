# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy>=2"]
# ///
"""Compare embedding models on finding the memories that a message needs.

Downloads LoCoMo and LoCoMo-Plus, embeds every message with each model through
a llama.cpp server, and scores how well each model finds the messages that hold
the answer. Nothing here asks a language model to judge anything.

    uv run experiments/embedding_models/compare.py --llama-server llama-server

See README.md in this folder for what the scores mean.
"""

import argparse
import csv
import hashlib
import itertools
import json
import math
import platform
import re
import shutil
import subprocess
import time
import urllib.request
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass, field
from datetime import UTC, datetime
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent

LOCOMO = (
    (
        "https://raw.githubusercontent.com/snap-research/locomo/"
        "3eb6f2c585f5e1699204e3c3bdf7adc5c28cb376/data/locomo10.json"
    ),
    "79fa87e90f04081343b8c8debecb80a9a6842b76a7aa537dc9fdf651ea698ff4",
)
LOCOMO_PLUS = (
    (
        "https://raw.githubusercontent.com/xjtuleeyf/Locomo-Plus/"
        "059f4e3d38f7f1f96765e8e2cb7de3097551bffb/data/locomo_plus.json"
    ),
    "af2fc6e5e0e88735e28d8dd1ef474b718861a73beb21779809e3b9e1a4fe3d23",
)

# The wording is from Madeleine (arXiv 2610.01118), so that our LoCoMo-Plus
# numbers for the Qwen models can be checked against the ones in that paper.
MEMORY_TASK = (
    "Given a new message in a long conversation, "
    "retrieve earlier conversation content that is relevant to it"
)
# Added after the first results, to see if asking for limits finds more of them.
LIMITS_TASK = (
    "Given a request to an assistant, retrieve facts about the people "
    "and the situation that should change how it is carried out"
)
SEARCH_TASK = "Given a web search query, retrieve relevant passages that answer the query"

CATEGORIES = {1: "several messages", 2: "dates", 3: "common sense", 4: "one message"}
UNANSWERABLE = 5


@dataclass(frozen=True)
class Model:
    name: str
    url: str
    sha256: str
    pooling: str
    query_prompts: dict[str, str]
    memory_prompt: str = ""


HF = "https://huggingface.co/"
MODELS = [
    Model(
        "embeddinggemma-2",
        HF + "ggml-org/embeddinggemma-2-GGUF/resolve/"
        "6ea3e3a309d12a4779cfda98b8c19800d2d5da71/embeddinggemma-2-Q8_0.gguf",
        "2188ac1deca4b77dffefd603c2776a9d76d9d74ec01841392982ebb840b09135",
        "mean",
        {
            "search": "task: search result | query: ",
            "question": "task: question answering | query: ",
        },
        "title: none | text: ",
    ),
    Model(
        "qwen3-embedding-0.6b",
        HF + "Qwen/Qwen3-Embedding-0.6B-GGUF/resolve/"
        "370f27d7550e0def9b39c1f16d3fbaa13aa67728/Qwen3-Embedding-0.6B-Q8_0.gguf",
        "06507c7b42688469c4e7298b0a1e16deff06caf291cf0a5b278c308249c3e439",
        "last",
        {
            "search": f"Instruct: {SEARCH_TASK}\nQuery:",
            "memory": f"Instruct: {MEMORY_TASK}\nQuery:",
            "limits": f"Instruct: {LIMITS_TASK}\nQuery:",
        },
    ),
    Model(
        "harrier-0.6b",
        HF + "mradermacher/harrier-oss-v1-0.6b-GGUF/resolve/"
        "d79decec1ab9442e969e79804515b9c31683d30e/harrier-oss-v1-0.6b.Q8_0.gguf",
        "ba2c9408f82cfdb73aaf70aaea9f125f3fb24c5e76ce0efb469e1530e5ec53e4",
        "last",
        {
            "search": f"Instruct: {SEARCH_TASK}\nQuery: ",
            "memory": f"Instruct: {MEMORY_TASK}\nQuery: ",
            "limits": f"Instruct: {LIMITS_TASK}\nQuery: ",
        },
    ),
    Model(
        "qwen3-embedding-4b",
        HF + "Qwen/Qwen3-Embedding-4B-GGUF/resolve/"
        "f4602530db1d980e16da9d7d3a70294cf5c190be/Qwen3-Embedding-4B-Q4_K_M.gguf",
        "2b0cf8f17b4c723c27303015383c27ec4bf2d8314bb677d05e920dd70bb0f16b",
        "last",
        {
            "search": f"Instruct: {SEARCH_TASK}\nQuery:",
            "memory": f"Instruct: {MEMORY_TASK}\nQuery:",
            "limits": f"Instruct: {LIMITS_TASK}\nQuery:",
        },
    ),
]


# ---------------------------------------------------------------- the datasets


@dataclass
class Search:
    """One message, the memories to look through, and which ones it needs."""

    cue: str
    memories: list[str]
    needed: np.ndarray
    group: int
    kind: str


@dataclass
class Conversation:
    speakers: tuple[str, str]
    ids: list[str] = field(default_factory=list)
    texts: list[str] = field(default_factory=list)


def message_text(message: dict) -> str:
    """The speaker and the text, with the caption of a shared image."""
    text = f"{message['speaker']}: {message['text'].strip()}"
    caption = message.get("blip_caption")
    return f"{text} [shared an image: {caption}]" if caption else text


def read_conversation(raw: dict) -> Conversation:
    conversation = Conversation((raw["speaker_a"], raw["speaker_b"]))
    sessions = [key for key in raw if re.fullmatch(r"session_\d+", key)]
    for key in sorted(sessions, key=lambda name: int(name.split("_")[1])):
        for message in raw[key]:
            conversation.ids.append(message["dia_id"])
            conversation.texts.append(message_text(message))
    return conversation


def evidence_ids(raw: list[str]) -> set[str]:
    """Reads message ids, including the few that LoCoMo wrote in another form."""
    found = re.findall(r"D:?(\d+):(\d+)", " ".join(raw))
    return {f"D{int(session)}:{int(turn)}" for session, turn in found}


def locomo_searches(raw: list[dict]) -> list[Search]:
    searches = []
    for group, sample in enumerate(raw):
        conversation = read_conversation(sample["conversation"])
        for question in sample["qa"]:
            wanted = evidence_ids(question.get("evidence", []))
            needed = np.array([name in wanted for name in conversation.ids])
            if question["category"] == UNANSWERABLE or not needed.any():
                continue
            kind = CATEGORIES[question["category"]]
            searches.append(Search(question["question"], conversation.texts, needed, group, kind))
    return searches


def turns(dialogue: str) -> list[tuple[int, str]]:
    """Splits "A: ...\\nB: ..." into (speaker number, text)."""
    lines = (line.strip() for line in dialogue.split("\n"))
    return [("AB".index(l[0]), l[2:].strip()) for l in lines if l[:2] in ("A:", "B:")]


def plus_searches(plus: list[dict], locomo: list[dict]) -> list[Search]:
    """Hides each hint in a LoCoMo conversation, paired as LoCoMo-Plus pairs them."""
    conversations = [read_conversation(sample["conversation"]) for sample in locomo]
    searches = []
    for number, item in enumerate(plus):
        conversation = conversations[number % len(conversations)]
        hints = [f"{conversation.speakers[s]}: {t}" for s, t in turns(item["cue_dialogue"])]
        cue = " ".join(text for _, text in turns(item["trigger_query"]))
        memories = conversation.texts + hints
        needed = np.arange(len(memories)) >= len(conversation.texts)
        searches.append(Search(cue, memories, needed, number, item["relation_type"]))
    return searches


def phrase_searches(raw: dict) -> list[Search]:
    pieces = [case["needs"] for case in raw["cases"]] + raw["others"]
    return [
        Search(case["message"], pieces, np.arange(len(pieces)) == number, number, "phrases")
        for number, case in enumerate(raw["cases"])
    ]


# ------------------------------------------------------------------- embedding


def download(url: str, sha256: str, path: Path) -> Path:
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        partial = path.with_suffix(path.suffix + ".part")
        urllib.request.urlretrieve(url, partial)
        partial.rename(path)
    actual = file_hash(path)
    if actual != sha256:
        raise SystemExit(f"{path.name} has checksum {actual}, not {sha256}")
    return path


class Server:
    """A llama.cpp embedding server that runs while the `with` block does."""

    def __init__(self, program: str, model: Path, pooling: str, port: int, extra: list[str]):
        self.url = f"http://127.0.0.1:{port}"
        self.command = [program, "-m", str(model), "--embedding", "--pooling", pooling]
        self.command += ["--host", "127.0.0.1", "--port", str(port)]
        self.command += ["-c", "2048", "-b", "512", "-ub", "512", "-np", "4", "--kv-unified"]
        self.command += extra

    def __enter__(self):
        self.process = subprocess.Popen(
            self.command, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL
        )
        for _ in range(240):
            if self.process.poll() is not None:
                raise SystemExit("the llama.cpp server stopped: " + " ".join(self.command))
            try:
                urllib.request.urlopen(self.url + "/health", timeout=2)
                return self
            except OSError:
                time.sleep(0.5)
        raise SystemExit("the llama.cpp server did not start in two minutes")

    def __exit__(self, *_):
        self.process.terminate()
        self.process.wait()

    def embed(self, texts: list[str]) -> np.ndarray:
        batches = [texts[i : i + 16] for i in range(0, len(texts), 16)]
        with ThreadPoolExecutor(2) as pool:
            return np.concatenate(list(pool.map(self._batch, batches)))

    def _batch(self, texts: list[str]) -> np.ndarray:
        request = urllib.request.Request(
            self.url + "/v1/embeddings",
            json.dumps({"input": texts}).encode(),
            {"Content-Type": "application/json"},
        )
        with urllib.request.urlopen(request, timeout=600) as response:
            data = json.load(response)["data"]
        rows = sorted(data, key=lambda row: row["index"])
        return unit(np.array([row["embedding"] for row in rows], dtype=np.float32))


def unit(vectors: np.ndarray) -> np.ndarray:
    return vectors / np.linalg.norm(vectors, axis=1, keepdims=True)


class Vectors:
    """Every text's vector for one model and prompt, kept on disk between runs."""

    def __init__(self, path: Path):
        self.path = path
        self.known: dict[str, np.ndarray] = {}
        if path.exists():
            stored = np.load(path)
            self.known = dict(zip(stored["keys"].tolist(), stored["vectors"]))

    @staticmethod
    def key(text: str) -> str:
        return hashlib.sha256(text.encode()).hexdigest()

    def missing(self, texts: list[str]) -> list[str]:
        return [t for t in dict.fromkeys(texts) if self.key(t) not in self.known]

    def add(self, texts: list[str], vectors: np.ndarray) -> None:
        self.known.update(zip(map(self.key, texts), vectors))
        self.path.parent.mkdir(parents=True, exist_ok=True)
        np.savez(self.path, keys=list(self.known), vectors=np.stack(list(self.known.values())))

    def of(self, texts: list[str]) -> np.ndarray:
        return np.stack([self.known[self.key(t)] for t in texts])


def similarities(cues: Vectors, memories: Vectors, searches: list[Search]) -> list[np.ndarray]:
    cache: dict[int, np.ndarray] = {}
    scores = []
    for search in searches:
        # LoCoMo questions share a list of memories, so stack each list once.
        if id(search.memories) not in cache:
            cache[id(search.memories)] = memories.of(search.memories)
        scores.append(cache[id(search.memories)] @ cues.of([search.cue])[0])
    return scores


def words(text: str) -> list[str]:
    return re.findall(r"[a-z0-9]+", text.lower())


def keyword_scores(searches: list[Search], k1: float = 1.2, b: float = 0.75) -> list[np.ndarray]:
    """BM25, the usual keyword search, as the score to beat without a model."""
    indexes: dict[int, tuple] = {}
    scores = []
    for search in searches:
        if id(search.memories) not in indexes:
            counts = [Counter(words(text)) for text in search.memories]
            lengths = np.array([sum(count.values()) for count in counts], dtype=float)
            seen = Counter(word for count in counts for word in count)
            indexes[id(search.memories)] = counts, lengths / lengths.mean(), seen
        counts, lengths, seen = indexes[id(search.memories)]
        total = np.zeros(len(counts))
        for word in set(words(search.cue)) & seen.keys():
            rarity = math.log(1 + (len(counts) - seen[word] + 0.5) / (seen[word] + 0.5))
            uses = np.array([count[word] for count in counts], dtype=float)
            total += rarity * uses * (k1 + 1) / (uses + k1 * (1 - b + b * lengths))
        scores.append(total)
    return scores


# --------------------------------------------------------------------- scoring


def ranks(scores: np.ndarray, needed: np.ndarray) -> np.ndarray:
    """The rank of each needed memory. A tie counts against it."""
    return np.array([(scores >= score).sum() for score in scores[needed]])


def found(scores: list[np.ndarray], searches: list[Search], top: int) -> np.ndarray:
    """For each search, the share of needed memories in the top `top`."""
    return np.array([(ranks(s, q.needed) <= top).mean() for s, q in zip(scores, searches)])


def any_found(scores: list[np.ndarray], searches: list[Search], top: int) -> np.ndarray:
    """For each search, 1 if any needed memory is in the top `top`."""
    return np.array([ranks(s, q.needed).min() <= top for s, q in zip(scores, searches)], float)


def interval(values: np.ndarray, groups: np.ndarray, rounds: int = 10_000) -> tuple[float, float]:
    """A 95% interval for the mean, resampling whole groups (conversations)."""
    names, index = np.unique(groups, return_inverse=True)
    sums, sizes = np.bincount(index, values), np.bincount(index)
    picks = np.random.default_rng(0).integers(len(names), size=(rounds, len(names)))
    means = sums[picks].sum(1) / sizes[picks].sum(1)
    return tuple(np.quantile(means, [0.025, 0.975]))


def separation(scores: np.ndarray, needed: np.ndarray) -> float:
    """The chance that a needed memory outscores one that isn't (AUC)."""
    unneeded = np.sort(scores[~needed])
    below = np.searchsorted(unneeded, scores[needed], "left")
    upto = np.searchsorted(unneeded, scores[needed], "right")
    return float((below + upto).mean() / 2 / len(unneeded))


def precision_at_half(scores: np.ndarray, needed: np.ndarray) -> float:
    """With one cut-off that keeps half the needed memories, the share that is needed."""
    kept = scores >= np.median(scores[needed])
    return float(needed[kept].mean())


def fit(scores: np.ndarray, needed: np.ndarray) -> tuple[float, float]:
    """Fits the slope and middle of `1 / (1 + e^(-slope * (score - middle)))`."""
    center, spread = scores.mean(), scores.std()
    x = np.stack([np.ones_like(scores), (scores - center) / spread], 1).astype(np.float64)
    base = needed.mean()
    weights = np.array([math.log(base / (1 - base)), 0.0])
    for _ in range(50):
        p = 1 / (1 + np.exp(-x @ weights))
        step = np.linalg.solve((x * (p * (1 - p))[:, None]).T @ x, x.T @ (needed - p))
        weights += step
        if np.abs(step).max() < 1e-9:
            break
    slope = weights[1] / spread
    return float(slope), float(center - weights[0] / slope)


def held_out(scores: list[np.ndarray], searches: list[Search]) -> tuple[np.ndarray, np.ndarray]:
    """Probabilities for each conversation from a fit on the other conversations."""
    groups = np.concatenate([np.full(len(s), q.group) for s, q in zip(scores, searches)])
    flat, needed = np.concatenate(scores), np.concatenate([q.needed for q in searches])
    probability = np.empty(len(flat))
    for group in np.unique(groups):
        slope, middle = fit(flat[groups != group], needed[groups != group])
        mine = groups == group
        probability[mine] = 1 / (1 + np.exp(-slope * (flat[mine] - middle)))
    return probability, needed


def explained(probability: np.ndarray, needed: np.ndarray) -> float:
    """How much of the uncertainty about which memories are needed is removed."""
    p, base = np.clip(probability, 1e-12, 1 - 1e-12), needed.mean()
    loss = -np.where(needed, np.log(p), np.log1p(-p)).mean()
    return float(1 - loss / -(base * math.log(base) + (1 - base) * math.log(1 - base)))


BANDS = [0, 0.001, 0.01, 0.05, 0.1, 0.2, 0.4, 1.0001]


def calibration(probability: np.ndarray, needed: np.ndarray) -> list[dict]:
    rows = []
    for low, high in itertools.pairwise(BANDS):
        band = (probability >= low) & (probability < high)
        if band.any():
            row = {"from": low, "to": min(high, 1), "memories": int(band.sum())}
            row["said"] = float(probability[band].mean())
            row["was_needed"] = float(needed[band].mean())
            row["share_of_needed"] = float(needed[band].sum() / needed.sum())
            rows.append(row)
    return rows


def score_locomo(scores: list[np.ndarray], searches: list[Search]) -> dict:
    groups = np.array([q.group for q in searches])
    kinds = np.array([q.kind for q in searches])
    at_10 = found(scores, searches, 10)
    flat, needed = np.concatenate(scores), np.concatenate([q.needed for q in searches])
    slope, middle = fit(flat, needed)
    probability, _ = held_out(scores, searches)
    return {
        "found_at": {k: float(found(scores, searches, k).mean()) for k in (5, 10, 20, 50)},
        "found_at_10_interval": interval(at_10, groups),
        "found_at_10_by_kind": {k: float(at_10[kinds == k].mean()) for k in np.unique(kinds)},
        "separation": separation(flat, needed),
        "separation_within_a_search": float(
            np.mean([separation(s, q.needed) for s, q in zip(scores, searches)])
        ),
        "needed_share_when_half_are_kept": precision_at_half(flat, needed),
        "slope": slope,
        "middle": middle,
        "uncertainty_removed": explained(probability, needed),
        "calibration": calibration(probability, needed),
        "per_search": at_10.tolist(),
    }


def score_plus(scores: list[np.ndarray], searches: list[Search]) -> dict:
    groups = np.arange(len(searches))
    kinds = np.array([q.kind for q in searches])
    at_10 = any_found(scores, searches, 10)
    return {
        "found_at": {k: float(any_found(scores, searches, k).mean()) for k in (5, 10, 20, 50)},
        "found_at_10_interval": interval(at_10, groups),
        "found_at_10_by_kind": {k: float(at_10[kinds == k].mean()) for k in np.unique(kinds)},
        "per_search": at_10.tolist(),
    }


def score_phrases(scores: list[np.ndarray], searches: list[Search]) -> dict:
    return {q.cue: int(ranks(s, q.needed)[0]) for s, q in zip(scores, searches)}


# ------------------------------------------------------------------ the report


def percent(value: float) -> str:
    return f"{100 * value:.1f}"


def file_hash(path: Path) -> str:
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def output_of(*command: str) -> str:
    try:
        done = subprocess.run(command, check=False, capture_output=True, text=True, cwd=HERE)
    except OSError:
        return "unknown"
    return (done.stdout + done.stderr).strip()


def software(server: str) -> dict:
    """What made the vectors, without the paths or the name of the computer."""
    program = Path(shutil.which(server) or server)
    return {
        "script_sha256": file_hash(Path(__file__)),
        "git_commit": output_of("git", "rev-parse", "HEAD"),
        "uncommitted_changes": bool(output_of("git", "status", "--porcelain", "--", ".")),
        "llama_server_version": output_of(str(program), "--version").splitlines(),
        "llama_server_sha256": file_hash(program),
        "llama_library_sha256": {
            library.name: file_hash(library) for library in sorted(program.parent.glob("lib*.so"))
        },
        "graphics_card": output_of(
            "nvidia-smi", "--query-gpu=name,driver_version", "--format=csv,noheader"
        ),
        "system": f"{platform.system()} {platform.machine()}",
        "python": platform.python_version(),
        "numpy": np.__version__,
    }


def write_ranks(path: Path, all_scores: dict, searches: dict[str, list[Search]]) -> None:
    """One row for each needed memory, with its rank and score for every model.

    A row names a memory by its place in the conversation, so that the file
    holds none of LoCoMo's text.
    """
    with path.open("w", newline="") as file:
        writer = csv.writer(file, lineterminator="\n")
        header = [f"{kind}: {name}" for kind in ("rank", "score") for name in all_scores]
        writer.writerow(["set", "search", "conversation", "kind", "memory", *header])
        for part, group in searches.items():
            for number, search in enumerate(group):
                places = np.flatnonzero(search.needed)
                scores = [all_scores[name][part][number] for name in all_scores]
                order = [ranks(s, search.needed) for s in scores]
                for row, place in enumerate(places):
                    cells = [str(o[row]) for o in order] + [f"{s[place]:.4f}" for s in scores]
                    writer.writerow([part, number, search.group, search.kind, place, *cells])


def report(results: dict, best: str) -> str:
    lines = ["## Finding the messages that hold the answer (LoCoMo)", ""]
    lines += ["| Model and prompt | Top 5 | Top 10 | 95% interval | Top 20 | Top 50 |"]
    lines += ["|---|---|---|---|---|---|"]
    for name, result in results.items():
        r = result["locomo"]
        low, high = map(percent, r["found_at_10_interval"])
        t = {k: percent(v) for k, v in r["found_at"].items()}
        lines += [f"| {name} | {t[5]} | {t[10]} | {low} to {high} | {t[20]} | {t[50]} |"]
    kinds = list(next(iter(results.values()))["locomo"]["found_at_10_by_kind"])
    lines += ["", "Top 10 by kind of question:", "", "| Model and prompt | " + " | ".join(kinds)]
    lines[-1] += " |"
    lines += ["|---" * (len(kinds) + 1) + "|"]
    for name, result in results.items():
        by_kind = result["locomo"]["found_at_10_by_kind"]
        lines += [f"| {name} | " + " | ".join(percent(by_kind[k]) for k in kinds) + " |"]
    lines += ["", "## Turning a score into a probability (LoCoMo)", ""]
    lines += ["| Model and prompt | Separation | Within a search | Needed, when half are kept "]
    lines[-1] += "| Uncertainty removed | Slope | Middle |"
    lines += ["|---|---|---|---|---|---|---|"]
    for name, result in results.items():
        r = result["locomo"]
        cells = [f"{r['separation']:.3f}", f"{r['separation_within_a_search']:.3f}"]
        cells += [percent(r["needed_share_when_half_are_kept"]) + "%"]
        cells += [
            percent(r["uncertainty_removed"]) + "%",
            f"{r['slope']:.2f}",
            f"{r['middle']:.3f}",
        ]
        lines += [f"| {name} | " + " | ".join(cells) + " |"]
    lines += ["", f"Calibration of {best}, fitted on the other nine conversations:", ""]
    lines += [
        "| Probability given | Messages | Average given | Really needed | Share of all needed |"
    ]
    lines += ["|---|---|---|---|---|"]
    for row in results[best]["locomo"]["calibration"]:
        cells = [f"{row['from']} to {row['to']}", f"{row['memories']:,}"]
        cells += [percent(row[k]) + "%" for k in ("said", "was_needed", "share_of_needed")]
        lines += ["| " + " | ".join(cells) + " |"]
    lines += ["", "## Hints that share no words with the message (LoCoMo-Plus)", ""]
    kinds = list(next(iter(results.values()))["plus"]["found_at_10_by_kind"])
    lines += ["| Model and prompt | Top 10 | 95% interval | Top 50 | " + " | ".join(kinds) + " |"]
    lines += ["|---" * (len(kinds) + 4) + "|"]
    for name, result in results.items():
        r = result["plus"]
        low, high = map(percent, r["found_at_10_interval"])
        cells = [percent(r["found_at"][10]), f"{low} to {high}", percent(r["found_at"][50])]
        cells += [percent(r["found_at_10_by_kind"][k]) for k in kinds]
        lines += [f"| {name} | " + " | ".join(cells) + " |"]
    lines += ["", "## Phrase-sized pieces (our own small set)", ""]
    lines += ["The rank of the one piece that the message needs.", ""]
    lines += ["| Message | " + " | ".join(results) + " |", "|---" * (len(results) + 1) + "|"]
    for cue in next(iter(results.values()))["phrases"]:
        cells = [str(result["phrases"][cue]) for result in results.values()]
        lines += [f"| {cue} | " + " | ".join(cells) + " |"]
    return "\n".join(lines) + "\n"


def differences(results: dict, searches: dict[str, list[Search]], best: str) -> str:
    lines = [f"## {best} minus each other model, top 10, in points", ""]
    lines += ["| Compared with | LoCoMo | 95% interval | LoCoMo-Plus | 95% interval |"]
    lines += ["|---|---|---|---|---|"]
    for name in results:
        if name == best:
            continue
        cells = []
        for part in ("locomo", "plus"):
            gap = np.subtract(results[best][part]["per_search"], results[name][part]["per_search"])
            low, high = interval(gap, np.array([q.group for q in searches[part]]))
            cells += [f"{100 * gap.mean():+.1f}", f"{100 * low:+.1f} to {100 * high:+.1f}"]
        lines += [f"| {name} | " + " | ".join(cells) + " |"]
    return "\n".join(lines) + "\n"


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--llama-server", default="llama-server")
    parser.add_argument("--port", type=int, default=18901)
    parser.add_argument("--models", nargs="*", default=[model.name for model in MODELS])
    parser.add_argument("--model-folder", type=Path, default=ROOT / "models")
    parser.add_argument("--out", type=Path, default=ROOT / "results" / "embedding_models")
    parser.add_argument("--best", help="the model and prompt to compare the others with")
    parser.add_argument(
        "--server-args", default="", help="more llama-server options, as one string"
    )
    args = parser.parse_args()

    data, out = ROOT / "data" / "locomo", args.out
    locomo = json.loads(download(*LOCOMO, data / "locomo10.json").read_text())
    plus = json.loads(download(*LOCOMO_PLUS, data / "locomo_plus.json").read_text())
    searches = {
        "locomo": locomo_searches(locomo),
        "plus": plus_searches(plus, locomo),
        "phrases": phrase_searches(json.loads((HERE / "phrases.json").read_text())),
    }
    every = [search for part in searches.values() for search in part]
    memories = list(dict.fromkeys(text for search in every for text in search.memories))
    cues = [search.cue for search in every]
    print(", ".join(f"{len(part)} {name} searches" for name, part in searches.items()))

    all_scores = {"keywords": {part: keyword_scores(s) for part, s in searches.items()}}
    for model in (model for model in MODELS if model.name in args.models):
        stored = Vectors(out / "vectors" / f"{model.name}--memories.npz")
        prompts = {
            name: Vectors(out / "vectors" / f"{model.name}--{name}.npz")
            for name in model.query_prompts
        }
        work = [(stored, model.memory_prompt, stored.missing(memories))]
        work += [(prompts[n], p, prompts[n].missing(cues)) for n, p in model.query_prompts.items()]
        if any(texts for _, _, texts in work):
            file = download(model.url, model.sha256, args.model_folder / model.url.split("/")[-1])
            extra = args.server_args.split()
            made = software(args.llama_server) | {
                "started": datetime.now(UTC).isoformat(timespec="seconds"),
                "url": model.url,
                "sha256": model.sha256,
                "pooling": model.pooling,
                "memory_prompt": model.memory_prompt,
                "query_prompts": model.query_prompts,
            }
            with Server(args.llama_server, file, model.pooling, args.port, extra) as server:
                made["server_options"] = server.command[3:]
                for vectors, prompt, texts in work:
                    if texts:
                        started = time.monotonic()
                        vectors.add(texts, server.embed([prompt + text for text in texts]))
                        spent = time.monotonic() - started
                        print(f"{model.name}: {len(texts)} texts in {spent:.0f} s", flush=True)
            stored.path.with_name(f"{model.name}.json").write_text(json.dumps(made, indent=1))
        for name, vectors in prompts.items():
            all_scores[f"{model.name}, {name}"] = {
                part: similarities(vectors, stored, s) for part, s in searches.items()
            }

    score = {"locomo": score_locomo, "plus": score_plus, "phrases": score_phrases}
    results = {
        name: {part: score[part](scores[part], searches[part]) for part in searches}
        for name, scores in all_scores.items()
    }
    best = args.best or max(results, key=lambda name: results[name]["locomo"]["found_at"][10])
    text = report(results, best) + "\n" + differences(results, searches, best)
    out.mkdir(parents=True, exist_ok=True)
    (out / "report.md").write_text(text)
    write_ranks(out / "ranks.csv", all_scores, searches)
    for result in results.values():
        del result["locomo"]["per_search"], result["plus"]["per_search"]
    (out / "scores.json").write_text(json.dumps(results, indent=1) + "\n")
    made = {
        model.name: json.loads((out / "vectors" / f"{model.name}.json").read_text())
        for model in MODELS
        if model.name in args.models
    }
    record = {
        "locomo": LOCOMO,
        "locomo_plus": LOCOMO_PLUS,
        "phrases_sha256": file_hash(HERE / "phrases.json"),
        "searches": {part: len(s) for part, s in searches.items()},
        "scored_with": {"python": platform.python_version(), "numpy": np.__version__},
        "vectors": made,
    }
    (out / "record.json").write_text(json.dumps(record, indent=1) + "\n")
    print("\n" + text)


if __name__ == "__main__":
    main()
