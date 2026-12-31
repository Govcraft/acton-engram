# Can we tell what the model filled in?

**Written 2026-12-31, before any model answered with the prompt of this test.**

## Question

People forget details, and fill them in when they are asked. Someone remembers a person with a hat, has lost that the hat was red, and says orange when pressed. The hat may have been what mattered.

Our goal is now worded that way: more correct answers for the same number of tokens than memory that keeps or drops whole facts, **keeping what matters, even when lost details get filled in wrongly**. Until 2026-12-31 it ended with "without inventing more details", and the plans and results before this one say so.

All tests so far told the model not to guess. So none of them shows what it fills in. This test asks:

1. **Can a filled-in word be recognized because the model gave it a low probability?** This is the owner's idea.
2. **Does memory that forgets pieces keep the main point more often** than memory that forgets whole messages, when the model may fill in the rest?

## Part 1: the same question, with the detail and without it

`fill.py` takes LoCoMo's questions whose answer stands word for word in the messages that they need. It shows those messages and the two before and after each. There are three versions of that memory:

- **kept**: everything.
- **words lost**: every word of the answer is gone from all of it. A red hat becomes a hat. No gap is marked.
- **piece lost**: every piece (a sentence or a clause) with a word of the answer is gone. This is how the crate forgets.

Questions about things that were never said are asked too, with the messages that LoCoMo names for them.

An answer is as sure as its least likely telling word. Telling words are those that aren't common words and aren't in the question. A word's probability is that of all its tokens together, as the answering model gave it.

**Main measure:** the share of questions where the model is surer with the detail than without it, for "words lost". Chance is 50%.

**Second measures:**

- The same for "piece lost".
- AUC: how often a remembered answer is surer than a filled-in one when the two are of different questions. A real agent has no second version to compare with, so this says more about use than the main measure does.
- The same for things never said, and for single words in the shown memory against words that aren't.
- **A rival without probabilities:** the share of the answer's words that are in the shown memory. It costs nothing. If it separates the two as well, probabilities aren't needed.
- A limit for the probability, chosen on the tuning conversations: how many filled-in answers it notices, and how many remembered ones it doubts wrongly.

**The idea holds** if the 95% range of the main measure stays above 50%. It is **useful** only if the AUC is also clearly above that of the rival, or adds to it. We say both.

We expect one weak place. A filled-in word can be wrong and likely: asked about a food allergy, "peanuts" is a likely guess.

## Part 2: real memories with half forgotten

The scripts of [the answer tests](../2026-12-29-answers), with [`versions-fill.json`](versions-fill.json): whole messages, plain pieces, the crate, and the crate that forgets by itself, each with half of the tokens kept, at 300 and at 120 tokens. The model may fill in. [`versions-careful.json`](versions-careful.json) has the same at 300 tokens with the old prompt, to show what filling in changes.

The judge gives every answer that isn't right a second verdict: is the **main point** kept or lost? If the question asks for exactly one detail, that detail is the main point.

**Main measure:** the share of answers with the main point kept, on questions that have an answer, for the crate minus whole messages, both with half kept, at 300 tokens. It is a gain if the 95% range stays above 0. `compare.R` gives the range and a permutation test. With 7 conversations its p can't be lower than 0.016.

**Second:** right answers, 120 tokens, the crate that forgets by itself, the crate minus pieces, and how well the probability tells right answers from the others.

The limits of 300 and 120 tokens are only those of the earlier tests. No plan gives a reason for them. A later test should use a range of limits and show the whole curve.

## Data

LoCoMo. The first three conversations are for trying things out. Then the prompts, the measures and the limit are fixed, and the other seven are scored once.

**These seven aren't unused.** Versions were scored on them on 2026-12-29, with nothing forgotten and the careful prompt. No probability was ever looked at, and nothing was ever forgotten there. So part 1 is a first look. Part 2 repeats a comparison on known questions, and only shows whether it is worth a test on new ones.

| | Tuning | Test |
|---|---|---|
| Questions in part 1, each in three versions | 224 | 708 |
| Never said | 112 | 334 |

## Models

As in the earlier tests: Gemma 4 26B-A4B answers, without sampling, and Qwen4 35B-A3B judges. Checksums and versions go into the result.

## Known limits

- Taking single words out leaves odd sentences, which can tell the model that something is missing.
- Longer answers have a less likely least word, whether remembered or not.
- One answering model. How honest its probabilities are is its own property.
- LoCoMo's conversations were written by models, so their details may be easier to guess than real ones.
