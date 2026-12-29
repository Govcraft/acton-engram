# /// script
# requires-python = ">=3.11"
# dependencies = ["model2vec==0.13.0", "numpy==2.6.0", "pyarrow>=20", "snowballstemmer==3.0.1"]
# ///
"""Later real chats: WildChat-4.8M without anything that WildChat-1M covers.

usage: uv run chats.py <work folder> <files to read at once>

Keeps English conversations that began after the last one in WildChat-1M, by
people who aren't in it. Each file is deleted once it has been read. It scores
nothing, and prints only counts. The texts must stay out of the repository.
"""
import datetime
import hashlib
import pickle
import sys
import time
import urllib.request
from multiprocessing import Pool
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "2026-12-28-associations"))
import associations as first  # noqa: E402

OLD = first.reuse.DATASET
NEW = "https://huggingface.co/datasets/allenai/WildChat-4.8M/resolve/c827c6df8fcf008219ffaffa4d1dd77491099367/data/"
NEW_FILES = 86


def fetch(url, path):
    if not path.exists():
        unfinished = path.with_suffix(".part")
        for wait in (5, 20, 60, 120, None):
            try:
                urllib.request.urlretrieve(url, unfinished)
                break
            except OSError as error:  # the site limits how often we may ask
                if wait is None:
                    raise SystemExit(f"{url}: {error}") from None
                print(f"{path.name}: {error}, trying again in {wait} s", flush=True)
                time.sleep(wait)
        unfinished.rename(path)
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def rows(path, columns):
    import pyarrow.parquet as parquet

    for batch in parquet.ParquetFile(path).iter_batches(1000, columns=columns):
        yield from batch.to_pylist()


def utc(moment):
    """WildChat-4.8M leaves the time zone out."""
    return moment if moment.tzinfo else moment.replace(tzinfo=datetime.UTC)


def covered(job):
    """Everyone in one file of WildChat-1M, in any language, and its last moment."""
    number, work = job
    kept = work / f"old-{number:02}.pkl"
    if not kept.exists():
        name = f"train-{number:05}-of-{len(first.reuse.SHARDS):05}.parquet"
        path = work / name
        assert fetch(OLD + name, path) == first.reuse.SHARDS[number], name
        addresses, last = set(), None
        for row in rows(path, ["timestamp", "hashed_ip"]):
            addresses.add(row["hashed_ip"])
            last = max(filter(None, (last, utc(row["timestamp"]))))
        kept.write_bytes(pickle.dumps((addresses, last)))
        path.unlink()
    return pickle.loads(kept.read_bytes())


def later(job):
    """One file's conversations after the last old one, by nobody old."""
    number, work, addresses, last = job
    kept = work / f"new-{number:02}.pkl"
    if not kept.exists():
        name = f"train-{number:05}-of-{NEW_FILES:05}.parquet"
        path = work / name
        checksum = fetch(NEW + name, path)
        found, seen, early, same = [], 0, 0, 0
        for row in rows(path, ["timestamp", "conversation", "language", "hashed_ip", "header"]):
            seen += 1
            turns = row["conversation"]
            times = [t["timestamp"] for t in turns if t.get("timestamp")] or [row["timestamp"]]
            times = [utc(moment) for moment in times]
            if min(times) <= last:  # shows whether both name an address alike
                early += 1
                same += row["hashed_ip"] in addresses
            if row["language"] != "English" or min(times) <= last or row["hashed_ip"] in addresses:
                continue
            typed = [t["content"] or "" for t in turns if t["role"] == "user"]
            replies = [len(t["content"] or "") for t in turns if t["role"] != "user"]
            key = first.reuse.user_key(row["hashed_ip"], row["header"])
            found.append((key, min(times).timestamp(), max(times).timestamp(), typed, replies))
        kept.write_bytes(pickle.dumps((checksum, seen, early, same, found)))
        path.unlink()
    checksum, seen, early, same, found = pickle.loads(kept.read_bytes())
    return number, checksum, seen, early, same, len(found)


def main():
    work, workers = Path(sys.argv[1]), int(sys.argv[2])
    work.mkdir(parents=True, exist_ok=True)
    with Pool(workers) as pool:
        old = pool.map(covered, [(n, work) for n in range(len(first.reuse.SHARDS))], chunksize=1)
        addresses = set().union(*(one for one, _ in old))
        last = max(moment for _, moment in old)
        print(f"WildChat-1M: {len(addresses)} addresses, last at {last.astimezone(datetime.UTC)}", flush=True)
        jobs = [(n, work, addresses, last) for n in range(NEW_FILES)]
        for number, checksum, seen, early, same, kept in pool.imap_unordered(later, jobs):
            print(f"file {number:2} {checksum} {seen} conversations, {early} early, "
                  f"{same} of them from known addresses, {kept} kept", flush=True)


if __name__ == "__main__":
    main()
