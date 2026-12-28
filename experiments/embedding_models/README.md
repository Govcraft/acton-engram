# Which embedding model should recall use?

Engram compares the embedding of a new message with the embedding of each stored piece, and turns the similarity into a probability that the piece is needed. The crate has no embedding model in it, so whoever calls it has to choose one. This experiment compares small models that run locally in llama.cpp.

## Answer

**Use Harrier 0.6B** (`harrier-oss-v1-0.6b`, MIT license, 639 MB at Q8_0), with the "memory" prompt below.

- **Direct questions:** it put 70.7% of the needed messages in its top 10. The next small model, Qwen3-Embedding 0.6B, reached 65.4% with its best prompt, and EmbeddingGemma 2 reached 61.5%.
- **Probabilities:** its scores also separate needed from unneeded messages best, so they turn into the most useful probabilities.
- **Hidden links are the weak spot.** When the message and the memory are related but not alike, it found the memory in its top 10 only 49% of the time. Qwen3-Embedding 4B found 61% to 74%, depending on the prompt, but did worse than Harrier on direct questions and is about four times the size.
- **The lead doesn't depend on the prompt.** Harrier scored higher on direct questions than every other model with each of its three prompts. Its "memory" and "limits" prompts are too close to call.
- **No model passed the peanut test.** For "Can you book a restaurant for Friday night?", every model ranked "allergic to peanuts" 26th or lower out of 52 phrases. Similarity alone won't bring up that kind of memory.

Starting point for Engram's `MatchSettings` with this model and prompt: `slope` 33.2 and `middle` 0.741. Read [what they depend on](#turning-scores-into-probabilities) first.

## What was measured

| Test | Searches | What counts as a hit |
|---|---|---|
| [LoCoMo](https://github.com/snap-research/locomo) | 1,536 questions about 10 long conversations of 369 to 689 messages | The messages that LoCoMo lists as evidence for the answer |
| [LoCoMo-Plus](https://github.com/xjtuleeyf/Locomo-Plus) | 401 messages, each needing a hint said earlier | Any message of the hint, hidden in one LoCoMo conversation |
| [`phrases.json`](phrases.json) | 12 requests, written for this experiment | The one phrase out of 52 that should change how the request is done |

No language model judges anything. LoCoMo's 446 unanswerable questions are left out, because no message is needed for them. So are four questions with no evidence listed. The few evidence ids that don't match any message are ignored. A stored message is `Speaker: text`, with the caption if it shared an image.

The keyword row is BM25 (k1 1.2, b 0.75, no stemming), to show what a model adds.

## Results

### Finding the messages that hold the answer (LoCoMo)

In the first table, a score is the share of a question's needed messages that made the top 5, 10, 20 or 50, averaged over the questions. The interval is for the top 10.

| Model and prompt | Top 5 | Top 10 | 95% interval | Top 20 | Top 50 |
|---|---|---|---|---|---|
| keywords | 44.1 | 51.8 | 50.4 to 53.2 | 58.7 | 68.4 |
| embeddinggemma-2, search | 51.8 | 61.5 | 57.5 to 65.6 | 69.9 | 80.7 |
| embeddinggemma-2, question | 49.3 | 58.7 | 54.1 to 63.3 | 67.2 | 78.9 |
| qwen3-embedding-0.6b, search | 54.2 | 63.8 | 60.7 to 67.1 | 73.4 | 83.1 |
| qwen3-embedding-0.6b, memory | 48.1 | 58.5 | 54.7 to 62.2 | 68.0 | 79.5 |
| qwen3-embedding-0.6b, limits | 54.6 | 65.4 | 62.2 to 69.0 | 74.7 | 83.9 |
| harrier-0.6b, search | 58.3 | 67.9 | 65.0 to 71.0 | 76.0 | 85.4 |
| harrier-0.6b, memory | 60.3 | 70.7 | 67.9 to 73.5 | 77.9 | 86.6 |
| harrier-0.6b, limits | 59.8 | 69.8 | 66.0 to 73.4 | 77.7 | 86.6 |
| qwen3-embedding-4b, search | 50.3 | 59.8 | 54.8 to 65.4 | 67.0 | 76.5 |
| qwen3-embedding-4b, memory | 49.3 | 58.4 | 53.4 to 64.0 | 66.3 | 75.7 |
| qwen3-embedding-4b, limits | 56.9 | 65.6 | 60.7 to 70.9 | 73.3 | 81.9 |

Top 10 by kind of question:

| Model and prompt | common sense | dates | one message | several messages |
|---|---|---|---|---|
| keywords | 25.9 | 61.2 | 61.5 | 21.0 |
| embeddinggemma-2, search | 34.7 | 69.1 | 70.1 | 36.3 |
| embeddinggemma-2, question | 33.0 | 68.4 | 66.3 | 33.3 |
| qwen3-embedding-0.6b, search | 40.2 | 76.0 | 68.3 | 43.8 |
| qwen3-embedding-0.6b, memory | 37.0 | 74.2 | 62.1 | 37.0 |
| qwen3-embedding-0.6b, limits | 41.7 | 77.0 | 70.8 | 44.0 |
| harrier-0.6b, search | 45.0 | 70.7 | 76.6 | 46.2 |
| harrier-0.6b, memory | 48.3 | 78.0 | 77.2 | 50.4 |
| harrier-0.6b, limits | 45.7 | 76.8 | 77.1 | 47.7 |
| qwen3-embedding-4b, search | 42.5 | 61.0 | 68.3 | 38.7 |
| qwen3-embedding-4b, memory | 39.5 | 60.0 | 66.6 | 38.2 |
| qwen3-embedding-4b, limits | 43.1 | 66.5 | 74.7 | 44.6 |

### Turning a score into a probability (LoCoMo)

- **Separation:** the chance that a needed message scores higher than an unneeded one, over all searches together. "Within a search" compares only messages from the same search.
- **Needed, when half are kept:** with one cut-off that keeps half of the needed messages, the share of kept messages that are needed.
- **Uncertainty removed:** how much better the probabilities are than giving every message the same average chance. 100% would be perfect.

| Model and prompt | Separation | Within a search | Needed, when half are kept | Uncertainty removed | Slope | Middle |
|---|---|---|---|---|---|---|
| keywords | 0.795 | 0.854 | 2.4% | 17.5% | 0.41 | 17.730 |
| embeddinggemma-2, search | 0.921 | 0.941 | 4.4% | 26.1% | 38.03 | 0.893 |
| embeddinggemma-2, question | 0.912 | 0.936 | 3.9% | 24.4% | 37.66 | 0.896 |
| qwen3-embedding-0.6b, search | 0.914 | 0.941 | 3.7% | 23.3% | 16.76 | 0.859 |
| qwen3-embedding-0.6b, memory | 0.902 | 0.929 | 3.1% | 21.1% | 17.75 | 0.899 |
| qwen3-embedding-0.6b, limits | 0.916 | 0.943 | 3.8% | 23.5% | 16.42 | 0.844 |
| harrier-0.6b, search | 0.929 | 0.950 | 6.1% | 29.3% | 31.76 | 0.708 |
| harrier-0.6b, memory | 0.939 | 0.956 | 8.0% | 31.8% | 33.19 | 0.741 |
| harrier-0.6b, limits | 0.935 | 0.954 | 7.8% | 31.2% | 33.84 | 0.687 |
| qwen3-embedding-4b, search | 0.882 | 0.911 | 2.9% | 19.9% | 15.76 | 0.859 |
| qwen3-embedding-4b, memory | 0.883 | 0.909 | 3.3% | 20.6% | 17.37 | 0.889 |
| qwen3-embedding-4b, limits | 0.905 | 0.934 | 4.1% | 23.9% | 16.78 | 0.816 |

Calibration of harrier-0.6b, memory, fitted on the other nine conversations:

| Probability given | Messages | Average given | Really needed | Share of all needed |
|---|---|---|---|---|
| 0 to 0.001 | 678,999 | 0.0% | 0.0% | 6.7% |
| 0.001 to 0.01 | 203,487 | 0.3% | 0.3% | 24.7% |
| 0.01 to 0.05 | 34,277 | 2.1% | 2.2% | 31.3% |
| 0.05 to 0.1 | 4,437 | 6.9% | 6.6% | 12.4% |
| 0.1 to 0.2 | 1,981 | 13.7% | 15.1% | 12.7% |
| 0.2 to 0.4 | 774 | 27.6% | 24.9% | 8.2% |
| 0.4 to 1 | 229 | 52.3% | 41.0% | 4.0% |

### Hints that are related but not alike (LoCoMo-Plus)

Here a search counts as a hit if any message of the hint made the top 10 or top 50.

| Model and prompt | Top 10 | 95% interval | Top 50 | causal | goal | state | value |
|---|---|---|---|---|---|---|---|
| keywords | 6.0 | 3.7 to 8.5 | 13.2 | 5.9 | 7.0 | 6.0 | 5.0 |
| embeddinggemma-2, search | 46.4 | 41.6 to 51.1 | 74.1 | 63.4 | 36.0 | 55.0 | 31.0 |
| embeddinggemma-2, question | 48.6 | 43.9 to 53.4 | 74.8 | 64.4 | 40.0 | 55.0 | 35.0 |
| qwen3-embedding-0.6b, search | 47.6 | 42.6 to 52.6 | 77.8 | 64.4 | 39.0 | 52.0 | 35.0 |
| qwen3-embedding-0.6b, memory | 35.2 | 30.7 to 39.9 | 69.8 | 50.5 | 31.0 | 41.0 | 18.0 |
| qwen3-embedding-0.6b, limits | 54.9 | 50.1 to 59.9 | 82.8 | 71.3 | 43.0 | 54.0 | 51.0 |
| harrier-0.6b, search | 51.6 | 46.6 to 56.4 | 77.3 | 65.3 | 39.0 | 64.0 | 38.0 |
| harrier-0.6b, memory | 49.1 | 44.4 to 54.1 | 75.8 | 60.4 | 47.0 | 58.0 | 31.0 |
| harrier-0.6b, limits | 48.1 | 43.4 to 53.1 | 78.3 | 57.4 | 50.0 | 43.0 | 42.0 |
| qwen3-embedding-4b, search | 61.3 | 56.6 to 66.1 | 85.5 | 83.2 | 50.0 | 58.0 | 54.0 |
| qwen3-embedding-4b, memory | 69.3 | 64.8 to 73.8 | 86.8 | 87.1 | 63.0 | 67.0 | 60.0 |
| qwen3-embedding-4b, limits | 73.6 | 69.1 to 77.8 | 90.5 | 88.1 | 66.0 | 70.0 | 70.0 |

### Phrase-sized pieces (our own small set)

The rank of the one piece that the message needs.

| Message | keywords | embeddinggemma-2, search | embeddinggemma-2, question | qwen3-embedding-0.6b, search | qwen3-embedding-0.6b, memory | qwen3-embedding-0.6b, limits | harrier-0.6b, search | harrier-0.6b, memory | harrier-0.6b, limits | qwen3-embedding-4b, search | qwen3-embedding-4b, memory | qwen3-embedding-4b, limits |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Can you book a restaurant for Friday night? | 52 | 49 | 50 | 26 | 26 | 26 | 34 | 36 | 44 | 48 | 47 | 51 |
| Find me a flight to Denver for the conference. | 7 | 3 | 2 | 7 | 6 | 7 | 2 | 6 | 4 | 5 | 5 | 2 |
| What should I get my sister for her birthday? | 52 | 1 | 1 | 22 | 25 | 20 | 9 | 4 | 15 | 5 | 12 | 4 |
| Plan a team lunch for Wednesday. | 3 | 10 | 10 | 18 | 18 | 17 | 14 | 13 | 9 | 23 | 21 | 16 |
| Set up the new laptop for me. | 52 | 36 | 40 | 5 | 9 | 15 | 20 | 6 | 8 | 3 | 5 | 4 |
| Suggest a weekend hike. | 52 | 10 | 11 | 21 | 21 | 21 | 34 | 31 | 24 | 35 | 35 | 36 |
| Schedule the demo with the client. | 31 | 8 | 7 | 1 | 1 | 1 | 13 | 13 | 7 | 7 | 7 | 4 |
| Which database should this service use? | 52 | 1 | 1 | 2 | 2 | 2 | 2 | 2 | 2 | 1 | 1 | 1 |
| Write a script to clean up old log files. | 7 | 2 | 2 | 1 | 1 | 1 | 2 | 2 | 2 | 2 | 2 | 2 |
| Recommend a movie for tonight. | 52 | 2 | 2 | 4 | 6 | 5 | 1 | 2 | 2 | 1 | 2 | 2 |
| Order wine for the dinner party. | 3 | 24 | 23 | 14 | 9 | 11 | 13 | 17 | 18 | 12 | 12 | 3 |
| Deploy the new version this afternoon. | 27 | 1 | 2 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |

### harrier-0.6b, memory minus each other model, top 10, in points

| Compared with | LoCoMo | 95% interval | LoCoMo-Plus | 95% interval |
|---|---|---|---|---|
| keywords | +18.9 | +15.8 to +21.9 | +43.1 | +37.9 to +48.4 |
| embeddinggemma-2, search | +9.2 | +6.4 to +12.2 | +2.7 | -2.7 to +8.0 |
| embeddinggemma-2, question | +12.0 | +8.7 to +15.6 | +0.5 | -5.0 to +5.7 |
| qwen3-embedding-0.6b, search | +6.9 | +4.7 to +9.5 | +1.5 | -3.2 to +6.5 |
| qwen3-embedding-0.6b, memory | +12.2 | +9.2 to +16.0 | +14.0 | +9.2 to +18.7 |
| qwen3-embedding-0.6b, limits | +5.3 | +3.3 to +7.9 | -5.7 | -10.7 to -0.7 |
| harrier-0.6b, search | +2.8 | +1.4 to +4.0 | -2.5 | -6.0 to +1.0 |
| harrier-0.6b, limits | +0.9 | -0.6 to +2.5 | +1.0 | -2.7 to +4.7 |
| qwen3-embedding-4b, search | +10.9 | +7.0 to +14.5 | -12.2 | -17.2 to -7.0 |
| qwen3-embedding-4b, memory | +12.3 | +8.6 to +15.6 | -20.2 | -25.2 to -15.2 |
| qwen3-embedding-4b, limits | +5.1 | +1.6 to +8.4 | -24.4 | -29.4 to -19.5 |

## Turning scores into probabilities

The crate uses `1 / (1 + e^(-slope * (similarity - middle)))`. The slope and middle were fitted to LoCoMo, and the calibration table uses a fit on the other nine conversations each time.

- **The probabilities are honest but low.** With Harrier, messages given 5% to 10% were needed 6.6% of the time, and messages given 10% to 20% were needed 15.1% of the time. Above 40% it is too sure of itself: 52% said, 41% needed, over only 229 messages.
- **A cut-off of 0.1 is too high here.** The examples and the simulator use a `least_probability` of 0.1. On LoCoMo that would drop 75% of the needed messages before the token budget is even considered. A cut-off of 0.01 would drop about 31%.
- **The middle depends on how much is stored.** Only about one message in 400 is needed in these searches. In a memory with fewer pieces, each one is more likely to be needed, and the same similarity should mean a higher probability. The fit has to be redone on Engram's own pieces.

## What this can't tell you

- **LoCoMo messages are not Engram pieces.** They are whole sentences with a speaker's name. Engram stores phrases such as "allergic to peanuts", which carry less context. The 12-phrase set suggests that this makes recall harder, but it is far too small to measure by how much.
- **The questions are easier than real use.** LoCoMo asks direct questions about the past. An agent mostly gets requests that don't mention the memory they need, which is closer to LoCoMo-Plus.
- **LoCoMo-Plus is hard on purpose.** Its authors kept hints with low similarity under two older embedding models and BM25, so its scores say more about order than about everyday success.
- **Ten conversations is a small sample.** The LoCoMo intervals resample whole conversations. They are not adjusted for comparing 12 rows, and the best row was picked on the same data that scored it.
- **Compression differs.** The three small models ran at Q8_0. The 4B model ran at Q4_K_M to fit the graphics card, which may have cost it some accuracy.

## What was decided before and after seeing results

This was not registered in advance. The first commit came after the first run.

- **Before any results:** the four models, the "search", "memory" and "question" prompts, the three tests, the 12 requests and 40 other phrases, every score in the tables, and the way of resampling.
- **After the first results of the three small models:** the "limits" prompt. Treat those rows as exploratory.
- **After all results:** the choice of Harrier with the "memory" prompt as the row that the others are compared with.

As a check on the pipeline, [Madeleine](https://arxiv.org/abs/2610.01118) (table 9) reports the same LoCoMo-Plus score, with the same prompt, for the full-precision Qwen models: 35.9 for 0.6B and 71.1 for 4B. This run gave 35.2 and 69.3.

## Does it repeat?

The whole comparison ran twice on the same computer, and the tables come from the second run. Ten of the fifteen sets of embeddings came out identical. In the other five, the least similar pair had a cosine similarity of 0.9992. No overall top 10 score moved by more than 0.3 points, and the order of the rows stayed the same. Scores for one kind of LoCoMo-Plus hint, which has about 100 searches, moved by up to 2 points.

The cause of the small differences wasn't looked into. Expect the same conclusions on other hardware, but not the same last digit.

## Prompts

Each model gets the text that its makers trained it to expect.

| Model | Before a message | Before a memory |
|---|---|---|
| EmbeddingGemma 2 | search: `task: search result \| query: `<br>question: `task: question answering \| query: ` | `title: none \| text: ` |
| Qwen3-Embedding | `Instruct: {task}\nQuery:` | nothing |
| Harrier | `Instruct: {task}\nQuery: ` | nothing |

The tasks for the last two:

- **search**, their default: "Given a web search query, retrieve relevant passages that answer the query"
- **memory**, from Madeleine: "Given a new message in a long conversation, retrieve earlier conversation content that is relevant to it"
- **limits**: "Given a request to an assistant, retrieve facts about the people and the situation that should change how it is carried out"

## Run it again

You need [uv](https://docs.astral.sh/uv/) and a llama.cpp server that knows EmbeddingGemma 2 (0.7.0 or later). The script downloads the data and models, checks their SHA-256, and starts the server itself.

```bash
uv run experiments/embedding_models/compare.py --llama-server llama-server --server-args "-ngl 99"
```

Add `--models harrier-0.6b` to run only one model. The 4B model needs about 3 GB of graphics memory, or fewer layers with `-ngl`. The scoring tests run with `uv run --with numpy --with pytest pytest experiments/embedding_models`.

[`recorded/`](recorded) holds the run behind these tables:

- `record.json`: the data, model files, llama.cpp build, options, prompts and hardware, with SHA-256 hashes
- `ranks.csv`: the rank and score of every needed memory for every row, which is enough to recompute the hit rates and their intervals
- `scores.json`: every number in the tables, in full
- `first-run-scores.json`: the same numbers from the first run, which was made before the script saved its settings

The run used the script at commit `3a57089`, and its hash is in the record. Two of the models are marked `uncommitted_changes` because this README was being written at the time. The script's hash is the same for all four.

The llama.cpp build reports version 1.1.1-dev with no commit, so its exact source is unknown. The record has the hashes of its files instead.

LoCoMo is licensed [CC BY-NC 4.0](https://github.com/snap-research/locomo/blob/main/LICENSE.txt), and LoCoMo-Plus states no license. Neither dataset, nor any vector made from them, is in this repository.
