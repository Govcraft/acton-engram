# Experiment records

Every experiment gets a folder here, named `YYYY-MM-DD-short-name`, so that someone else can repeat it and check what we claim from it. The folder holds a `plan.md`, committed before the run, and a `result.md` written after it, together with any outputs small enough for git. [`TEMPLATE.md`](TEMPLATE.md) gives both forms. [Missed chances](2026-12-28-missed-chances/plan.md) is the first experiment done this way.

Runs from before these rules have a single `record.md`, written afterwards.

## The rules

1. **Write the plan first and commit it.** Before a run starts, its `plan.md` states the question, the comparison that answers it, the sample, and what result would count for or against the idea. The commit that adds the plan must come before the first output file. A rule added after any result was seen is labelled as such, with what had been seen.
2. **Run from a script in the results folder.** Nothing that changes the outputs is typed by hand. The script gives every path relative to the repository root.
3. **Record the environment.** Model name, exact file and its sha256, quantization, precision it was loaded at, server name and version, every server and sampling setting, prompts, seeds, dataset version and sha256, and how the sample was drawn, as code. Since version 0.2.0, `engram-experiment-1` writes most of this itself (see [the run log](#the-run-log)). The record adds what the program cannot see, such as why the run was made and how the sample was chosen.
4. **Keep every raw output.** Raw files are never overwritten or deleted. A file rebuilt later goes beside the original with a date in its folder name. Their checksums go in [`raw-files.sha256`](raw-files.sha256). The program and the tasks enforce this (see [protecting raw results](#protecting-raw-results)).
5. **Analyse with a committed script.** Every figure in a write-up comes from a script in the repository, with uncertainty (a bootstrap or exact interval). Figures computed by hand are not quoted.
6. **Report every run.** A run that was stopped, failed or gave a dull answer still gets a record.
7. **Correct openly.** A claim found wrong later stays visible, followed by a dated correction that says what was wrong and how we found out. Nothing is silently rewritten.
8. **Mark what is unknown.** If a fact was not recorded and cannot be recovered, the record says *unknown*. Nothing is filled in by guessing.
9. **Keep it publishable.** The repository will be public, so records give file names and hashes, never local paths, machine names or private details.

## The run log

Every subcommand of `engram-experiment-1` appends to a log beside its output: `results/x.json` logs to `results/x.runs.jsonl`, and `analyze` logs to `runs.jsonl` inside its output folder. Each invocation adds two lines of JSON that share a `run_id`:

- **`started`**, written before any work: the git commit the binary was built from and whether tracked files had uncommitted changes, the binary's sha256, the command line, the operating system, CPU, memory and GPUs (never the host name), each input file with its size and sha256, the settings, and the prompt template with `{context}` and `{question}` as placeholders.
- **`finished`**: the time, whether the run completed or failed with which error, and each output file with its sha256.

The `started` entry also describes every model, as exactly as its source allows:

| Backend | What is recorded |
|---|---|
| Hugging Face (candle) | the repository, the commit of the cached files, the sha256 of the tokenizer, config and every weight file, the `--quantization` asked for, the precision actually loaded (BF16 for `q8-0`), and the device |
| Ollama | the name asked for, the manifest digest, the server version, the format, family, size and quantization, the default parameters, the template, and the `general.*` metadata of the model file |
| llama-server | the model file and alias, its file type, the server build, the default generation settings including context size, the number of slots, the chat template and any LoRA adapters |

The log is only appended to. A run that is resumed adds an entry for each session, so a change of model or server between sessions shows. A run that is stopped keeps its `started` entry, so it still says what it was running. The log replaces the `.meta.json` files that llama-server runs wrote before 0.2.0.

Run logs can hold local paths and server addresses, because they record the command and the model file as given. Scrub them as the [raw results](raw-results.md) describe before publishing.

## Protecting raw results

- `prepare`, `salience`, `degrade`, `evaluate` and `analyze` keep an output that already exists, print that they kept it, and do nothing else. Only `--force`, typed by hand, replaces one. Before 0.2.0, `analyze` ignored `--force` and always overwrote its folder, and `salience` and `evaluate` rebuilt a finished file whose checkpoint was missing.
- No task in [`Taskfile.yml`](../Taskfile.yml) passes `--force` to an experiment path or deletes `results/` or `data/`. The `clean:results` and `clean:all` tasks are gone.
- `rerun:salience`, `rerun:degrade` and `rerun:evaluate` write to `results/reruns/<date>/`, beside the originals.
- Plots are skipped when their PDF exists.
- The smoke test and the sanity check run in `results/smoke/`, which is scratch and is rebuilt each time. The smoke files from 2026-03 stay where they were and are checksummed with the rest.

## Checks that stop a run

The scripts with a model that answers use [`guard.py`](2026-12-29-answers/guard.py). A run stops when two versions share a file, when a file holds another version's memory or has changed since it was made, and when answers or verdicts are missing, doubled or empty. A folder of answers made before these checks is refused, because nothing says which version its files belong to. [`test_guard.py`](2026-12-29-answers/test_guard.py) shows that each check catches its mistake.

After a run, [`inputs.py`](2026-12-31-audit/inputs.py) and [`verdicts.py`](2026-12-31-audit/verdicts.py) check the answers and the scores with code of their own. Until both have passed, its figures are called unchecked.

## The runs so far

**[The audit](2026-12-31-audit/README.md) says which of these can be cited.**

Why each run was designed as it was, and the prior work it relates to, are in [`docs/design-decisions.md`](../docs/design-decisions.md).

None of the model runs had a written plan of the kind rule 1 asks for. The design document [`experiment_one.md`](../experiment_one.md) came before the first run and fixed its question, policies and removal levels. Later runs were decided in conversation, so their records were written afterwards, on 2026-12-28, from the code history, the raw files and the notes.

| Record | Date | Model | What it tested | Reported in the notes |
|---|---|---|---|---|
| [Token removal, Llama](2026-03-29-llama-token-removal/record.md) | 2026-03-29 | Llama 3.1 8B Instruct | Does removing the least surprising tokens first beat random removal? | Phase 1 |
| [Cross-model answering](2026-03-29-glm-cross-model/record.md) | 2026-03-29 | GLM-4.7-flash | Do Llama's scores still help when another model answers? | Phase 2 |
| [Gap markers](2026-03-30-glm-gap-markers/record.md) | 2026-03-30 | GLM-4.7-flash | Does marking where text was removed help? | Phase 3 |
| [Curve analyses](2026-03-31-curve-analyses/record.md) | 2026-03-31 | none | Could a better order give a plateau-then-cliff curve? | Phase 4 |
| [Reconstruction prompt](2026-03-31-glm-reconstruction-prompt/record.md) | 2026-03-31 | GLM-4.7-flash | Does telling the model what decay removed help? | **No**, first reported here |
| [Whole words, Gemma](2026-12-28-gemma-whole-words/record.md) | 2026-12-28 | Gemma 4 26B-A4B | Is word-level surprise a useful order for whole words? | Phase 5 |
| [Simple word rules](2026-12-28-gemma-simple-rules/record.md) | 2026-12-28 | Gemma 4 26B-A4B | Does surprise beat dropping short or common words? | Phase 6 |
| [Missed chances](2026-12-28-missed-chances/result.md) | 2026-12-28 | none, made-up conversations | Does fading pieces that missed a chance to help find more needed pieces? | not part of these notes; [plan](2026-12-28-missed-chances/plan.md) committed first |
| [When real details are needed again](2026-12-28-real-reuse/result.md) | 2026-12-28 | none, real ChatGPT logs from WildChat | Which pattern do real needs follow, and does fading or ranking by past use find more of them? | not part of these notes; [plan](2026-12-28-real-reuse/plan.md) committed first |
| [Do associations wake what is needed?](2026-12-28-associations/result.md) | 2026-12-29 | none; Harrier 0.6B and potion-base-8M for embeddings | Which parts of the engram find more of what is needed, and does it beat a graph that never fades and SurrealDB's recipe? | **Not as built**; [plan](2026-12-28-associations/plan.md) committed first |
| [Embedding models for recall](embedding_models/README.md) | 2026-12-28 | Harrier 0.6B, EmbeddingGemma 2, Qwen3-Embedding 0.6B and 4B | Which small local model finds the needed messages best? | not part of these notes; no plan was committed before the first run, and its README lists what was decided before and after seeing results |
| [What the model fills in](2026-12-31-filling-in/result.md) | 2026-12-31 | Gemma 4 26B-A4B | Does the main point survive when half is forgotten, and can filled-in words be recognized? | not part of these notes |
| [Details without their commonest words](2026-12-31-shorter-details/tuning.md) | 2026-12-31 | Gemma 4 26B-A4B | Do shorter details give more right answers for the same tokens? | not part of these notes; tuning conversations only |
| [Inside a live loop](2026-12-31-emergent-loop/result.md) | 2026-12-31 | Gemma 4 26B-A4B | Does the memory do as well in a loop on Emergent as in our scripts? | not part of these notes |
| [Conversations never used before](2026-12-31-new-people/result.md) | 2026-12-31 | Gemma 4 26B-A4B | Does the lead hold on new conversations between real people, against a stronger rival? | **Not confirmed**, and no better than plain pieces |
| [Audit of all results](2026-12-31-audit/README.md) | 2026-12-31 | none | Which results can be cited? | not part of these notes |

The programs that [missed chances](2026-12-28-missed-chances/result.md) and [real reuse](2026-12-28-real-reuse/result.md) ran, `missed-chances` and `replay` in `crates/engram-sim`, were removed when the memory was rebuilt around associations. To repeat either, check out the commit that its result names, or `8c24813`, the last one with both.

## Data sets

The repository holds numbers that we computed from these data sets, such as scores and ranks. It holds no conversation, question or passage from them. The scripts download the originals.

| Data set | License | Used for |
|---|---|---|
| [SQuAD 2.0](https://rajpurkar.github.io/SQuAD-explorer/) | CC BY-SA 4.0 | Removing words from a passage |
| [LoCoMo](https://github.com/snap-research/locomo) | CC BY-NC 4.0, no commercial use | Recall and answers |
| [LoCoMo-Plus](https://github.com/xjtuleeyf/Locomo-Plus) | None stated | Hints that aren't alike |
| [LongMemEval](https://huggingface.co/datasets/xiaowu0162/longmemeval-cleaned) | MIT | Recall and answers |
| [BEAM](https://huggingface.co/datasets/Mohammadta/BEAM) | CC BY-SA 4.0 | Answers after forgetting |
| [REALTALK](https://github.com/danny911kr/REALTALK) | Apache 2.0 | Answers after forgetting, in chats between real people |
| [WildChat](https://huggingface.co/datasets/allenai/WildChat-1M), 1M and 4.8M | ODC-BY | When real details are needed again |

Whoever runs an experiment has to follow the license of the data it downloads.

## Checking the figures

The raw files are not in git (see [where the raw results live](raw-results.md)). With a copy of them in `results/` and `data/`:

```bash
sha256sum -c experiments/raw-files.sha256
python3 scripts/verify/recompute_figures.py --regenerated results/degraded/regenerated_2026-12-28
python3 scripts/verify/draw_gemma_sample.py \
  --corpus data/processed/corpus.json \
  --scored results/gemma4_26b_a4b_q4km_word_level/salience.jsonl \
  --trial results/gemma4_26b_a4b_q4km_word_level/smoke/corpus.json \
  --check results/gemma4_26b_a4b_q4km_word_level/small_250/corpus.json
```

The scripts need only Python 3. The output of the first, as of 2026-12-28, is in [`figures-2026-12-28.txt`](figures-2026-12-28.txt). Bootstrap intervals use a fixed seed; an interval that lies within a few tenths of zero can still flip sign under a different seed, and the records say so where it matters.

## What could and could not be repeated on 2026-12-28

- **The corpus.** `prepare` with seed 42 rebuilt `data/processed/corpus.json` byte for byte from SQuAD 2.0.
- **Token removal for the 2026-03 runs.** `degrade` rebuilt both degraded files from the saved Llama scores. The removed tokens and the text matched exactly. Only the answer-survival flags differed, in 338 of 25,000 rows, because the survival check was fixed in between (see the [notes](../EXPERIMENT_NOTES.md)).
- **Word removal for the Gemma runs.** `degrade` rebuilt both 250-passage degraded files byte for byte.
- **The Gemma sample.** [`draw_gemma_sample.py`](../scripts/verify/draw_gemma_sample.py) reproduces the 250 passages in the same order.
- **Scoring and answering were not rerun.** The Llama weights and the GLM model are no longer on the computer that ran them. The Gemma server was shared with other work and ran up to four requests at once, so its answers are not expected to repeat bit for bit even at temperature 0.
