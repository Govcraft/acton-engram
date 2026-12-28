# Where the raw results live

The raw outputs are too large for git (about 300 MB) and are ignored by it. Until 2026-12-28 they existed only on the computer that ran the experiments. They now have two homes, and a third is proposed for publication.

| Copy | What it holds | Who can see it |
|---|---|---|
| The computer that ran the runs | `results/` and `data/`, as written by the runs, never edited | the owner |
| Draft release `raw-results-2026-12-28` on this repository | `engram-raw-results-2026-12-28.tar.zst`, 24 MB, sha256 `84057b5b612830ae6b16a6de535906db20f9bda5e083948cffa9dfde7091b3e3` | repository maintainers only; a draft stays hidden when the repository becomes public |
| Proposed: an archive with a DOI, such as Zenodo | the same bundle | everyone, once the owner agrees |

Checksums of every original file are in [`raw-files.sha256`](raw-files.sha256), so any copy can be checked against what the runs wrote.

## What the bundle holds

Every file under `results/` and `data/processed/`, including the degraded files rebuilt on 2026-12-28, with three exceptions:

- **The raw SQuAD file** (`data/squad/train-v2.0.json`, 42 MB) is left out, because anyone can download it from the [SQuAD site](https://rajpurkar.github.io/SQuAD-explorer/). Its sha256 is in the manifest.
- **The saved `engram-experiment-1` binaries** are left out. They can contain local paths, and the code commit is the better record. Their sha256 values are in the manifest.
- **Eleven small metadata files** of the Gemma runs (`run.sh`, `run.log`, `*.meta.json`, `inputs.sha256`) had local paths replaced by placeholders. The bundle lists them in `SCRUBBED_FILES.txt` and carries checksums of both the originals and the bundled copies.

To restore it, unpack the bundle at the repository root and run the checks in the [README](README.md#checking-the-figures).

## Before publishing

- **SQuAD 2.0** is released under CC BY-SA 4.0. The corpus and every output that quotes passage text must carry the same licence and credit SQuAD.
- **Model outputs** come from Llama 3.1 8B Instruct, GLM-4.7-flash and Gemma 4 26B-A4B. Check each model's licence terms for sharing outputs before the bundle is made public.
- **Placeholders.** The scrubbed files name the model folder `<models>/` and the adapter folder `<adapters>/`. The run records give the file names and hashes that matter.

## For future runs

Write each run's outputs to its own folder under `results/`, add their checksums to [`raw-files.sha256`](raw-files.sha256) when the run ends, and add the folder to the next bundle. Keep local paths out of the files a run writes: pass paths relative to the repository root. Include the run logs (`*.runs.jsonl`), and scrub the model file paths and server addresses in the bundled copies as was done for the Gemma metadata.
