"""Writes what each version showed, and how long the messages are, as numbers without any text.

usage: uv run --with numpy==2.6.0 --with pyarrow==27.0.0 --with snowballstemmer==3.0.1 python shown.py
       <data file or folder> <part> <work folder> <server that counts tokens> <new folder>

shown.csv has a row for each answer: the tokens that were shown, how many messages the
question needs, and of how many of them something (started) or everything (complete) was shown.
messages.csv has a row for each message: its tokens, and in how many pieces it is stored.
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "2026-12-29-answers"))
import answers as a  # noqa: E402

COLUMNS = ("conversation", "question", "kind", "tokens", "needed", "started", "complete", "evidence", "found")


def main():
    data, part, work, url, out = Path(sys.argv[1]), sys.argv[2], Path(sys.argv[3]), sys.argv[4], Path(sys.argv[5])
    out.mkdir(parents=True, exist_ok=True)
    lines = ["version," + ",".join(COLUMNS)]
    for path in sorted((work / part).glob("*.jsonl")):
        for row in map(json.loads, path.read_text().splitlines()):
            lines.append(path.stem + "," + ",".join(str(row[name]) for name in COLUMNS))
    (out / "shown.csv").write_text("\n".join(lines) + "\n")
    model = a.Model(url, work / "no-answers.jsonl")
    lines = ["conversation,message,tokens,pieces"]
    for number, one in enumerate(a.load(data, part)):
        texts = [" ".join(said.split()) for *_, said in one["turns"]]
        with a.ThreadPoolExecutor(4) as pool:
            tokens = list(pool.map(model.tokens, texts))
        lines += [f"{number},{place},{count},{len(a.pieces(text))}" for place, (count, text) in enumerate(zip(tokens, texts))]
    (out / "messages.csv").write_text("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
