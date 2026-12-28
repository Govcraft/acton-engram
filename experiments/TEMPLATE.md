# Templates for an experiment folder

Make a folder `experiments/YYYY-MM-DD-short-name/`. Copy the first part to `plan.md`, fill it in and commit it before the run starts. Copy the second part to `result.md` and fill it in as the run goes. Write *unknown* for anything not recorded, and never guess.

---

# Plan: short name of the run

Written on YYYY-MM-DD, before the run.

- **Question:** one sentence, answerable by the run.
- **Comparison:** which conditions are compared, on what measure, at which removal levels.
- **Decision rule:** what result would count for the idea, against it, or as too uncertain to say. Give the basis for any threshold.
- **Sample:** which passages, how many, and the code that draws them. Say why this size.
- **Stopping rule:** when the run ends, including what happens if it is cut short.
- **Analysis:** the script that will produce the figures, and the interval it reports.
- **Where the idea came from:** earlier runs, prior work or conversation that led here.

---

# Result: short name of the run

Plan: [`plan.md`](plan.md), committed in `<hash>`.

## What ran

Most of this table can be copied from the run log beside each output (`*.runs.jsonl`, see the [README](README.md#the-run-log)).

| Item | Value |
|---|---|
| Code commit | `<hash>`, and whether the tree had uncommitted changes |
| Binary sha256 | |
| Command | the script in the results folder, with paths shortened to the results folder |
| Started, finished | ISO 8601 with offset |
| Hardware | CPU, RAM, GPU |
| Scoring model | name, source, exact file, sha256, quantization, precision loaded at |
| Answering model | as above |
| Server | name, version or commit, every setting that can change outputs |
| Sampling | temperature, max tokens, seed, concurrency |
| Prompts | source file and function at the commit, and the exact text |
| Dataset | name, version, sha256 of the raw file |
| Sample | the file of IDs, and how to redraw it |
| Seeds | every random seed and what it controls |

## Changes of plan

Each change, with the date, what had been seen when it was made, and why.

## Outputs

Folder, and the files in it, with their checksums in `raw-files.sha256`.

## Results

Figures from the analysis script, with intervals. Say which result answers the question and how sure it is.

## Limits

What the run cannot show.

## Corrections

Dated entries, added later. Never edit the sections above to change a claim.
