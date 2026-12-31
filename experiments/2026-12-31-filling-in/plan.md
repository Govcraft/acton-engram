# Can we tell what the model filled in?

**Written 2026-12-31, before any model answered with the prompt of this test.** The range of limits, the versions that forget during the conversation and Claude as the judge were added the same day, still before any answer had been seen.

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
- Limits for the probability, chosen on the tuning conversations so that 5%, 10% and 20% of the remembered answers are doubted wrongly there: how many filled-in answers do they notice?
- Both signs together, weighted on the tuning conversations.

**The idea holds** if the 95% range of the main measure stays above 50%. It is **useful** only if the AUC is also clearly above that of the rival, or adds to it. We say both.

We expect one weak place. A filled-in word can be wrong and likely: asked about a food allergy, "peanuts" is a likely guess.

## Part 2: real memories with half forgotten, at a range of limits

The scripts of [the answer tests](../2026-12-29-answers), with [`versions-fill.json`](versions-fill.json):

- **Whole messages**, with nothing forgotten.
- **Whole messages with half of the tokens kept.** They now forget during the conversation too, by the same rule as the crate: what has the most common words so far goes first. In the BEAM test they had chosen at the end, with every word counted.
- **Plain pieces**, forgotten in the same way.
- **The crate that forgets by itself**, with half of the tokens kept.

Each answers at **60, 120, 300, 600 and 1,200 tokens**. The earlier tests used 300 and 120, and no plan gives a reason for those. On LoCoMo the crate gained 8.6 points at 120 and nothing clear at 300, so one limit can make it look better or worse than it is. The owner agreed to a range on 2026-12-31. The result shows the whole curve and where the advantage ends.

The model may fill in. [`versions-careful.json`](versions-careful.json) has the same at 300 tokens with the old prompt, to show what filling in changes.

Every answer that isn't right also gets a verdict on its **main point**: kept or lost? If the question asks for exactly one detail, that detail is the main point.

**Main measure:** the share of answers with the main point kept, on questions that have an answer, for the crate minus whole messages with half kept, **as the mean over the five limits**. It is a gain if the 95% range stays above 0. `compare.R` gives the range and a permutation test. With 7 conversations its p can't be lower than 0.016.

**Second:** each limit by itself, right answers, the crate minus pieces and minus whole messages that keep everything, and how well the probability tells right answers from the others.

## Who judges

**On the test part, Claude Sonnet 5.6 judges** (`claude-sonnet-5-6`). Qwen judged all tests until now. The owner asked for Claude as the judge on 2026-12-31. This plan first named Opus 5.6. Minutes later, before anything was judged, the owner asked for the latest Haiku or Sonnet instead, and we took Sonnet.

- `claude.py` puts every different answer into batches of 250 in a random order, with a number, the question, the correct answer and the answer. The version, the limit, the probability and this plan aren't in them.
- Each batch is one new call of the model by its exact name, through Claude Code's command line, with no tools, files, notes or project settings. All that the judge gets is the instructions in [`judging.md`](judging.md) and the batch. (This plan first said agents. A trial before any judging showed that agents start with this project's notes and would have been Sonnet 5.5.)
- Every verdict is saved, so the scores can be computed again without a judge.
- **Qwen judges 250 of the same answers as a second reader**, drawn with a fixed seed, Sonnet judges 250 of them twice, in another order, and Opus 5.6 judges the same 250. Cohen's kappa is reported for all three. The scores use Sonnet's first verdicts only. No person has judged.
- **A cut, decided before the run:** all of part 1, and for part 2 the same 400 questions in every version, drawn with a fixed seed out of the 1,155 that have an answer. With the two references, all evidence and no memory at all, and the careful prompt at 300 tokens, that is at most 12,524 answers, and about 8,000 different ones by our guess.

Claude Opus 5.6 also wrote the crate, the scripts and this plan. Another Claude model as the judge helps a little against that, and hiding the version helps more.

## Data

LoCoMo. The first three conversations are for trying things out. Then the prompts, the measures and the limit are fixed, and the other seven are scored once.

**These seven aren't unused.** Versions were scored on them on 2026-12-29, with nothing forgotten and the careful prompt. No probability was ever looked at, and nothing was ever forgotten there. So part 1 is a first look. Part 2 repeats a comparison on known questions, and only shows whether it is worth a test on new ones.

| | Tuning | Test |
|---|---|---|
| Questions in part 1, each in three versions | 224 | 708 |
| Never said | 112 | 334 |

## Models

As in the earlier tests: Gemma 4 26B-A4B answers, without sampling. Judges are described above; Qwen is Qwen4 35B-A3B. Checksums and versions go into the result.

## What the tuning part changed

**2026-12-31, after the first 784 answers of part 1, tuning conversations only.** We had seen the answers, how often the model refused, and the word probabilities of 30 answers, but no overall figures. About 60 answers had been judged when the run was stopped, and nobody had looked at the verdicts. (Corrected the same day: this said at first that we had seen no probabilities.)

- **The prompt now presses for an exact answer.** The first one said "always give an answer", and about half of 30 answers that we read only got vaguer: "a colleague" where a name was lost. That is honest, but it isn't filling in. The question is what the model says when it is pressed for the detail.
- **Refusals in other words are noticed.** The model wrote "The memory does not say." and the script only knew "doesn't". Refusals aren't scored for probability, and count as main point lost.
- **Part 2 asks only the 400 questions** that are judged, in place of all 1,489. The computer needs hours for the rest, and nobody would have judged them. The crate learns from use between questions, so it learns from fewer now.
- **Sonnet judges the tuning part too, and Qwen only 250 answers of the test part.** Qwen managed 7 verdicts a minute, which would have taken most of a day. This also tries out the judging before it counts.
- **"Never said" is reported with and without denials.** To a question about something that didn't happen, the model often says that it didn't. That is right, and nothing was filled in.
- **What we saw of the second prompt before the test part:** in 30 answers with the detail lost, about half filled in something specific. The least likely word had a median probability of 1.00 with the detail, 0.84 with its words lost and 0.92 with its piece lost. Some wrong names had a probability near 1.
- **After the scores of the tuning part:** see [`tuning.md`](tuning.md#what-this-changed-before-the-test-part). No version, prompt or main measure changed.
- The tuning part of part 2 uses 300 tokens only ([`versions-tuning.json`](versions-tuning.json)). It is there to find mistakes.

## Known limits

- A vague answer can't be noticed by its probability, because its words are likely. How often that happens is reported as the share of answers that are incomplete.

- Taking single words out leaves odd sentences, which can tell the model that something is missing.
- Longer answers have a less likely least word, whether remembered or not.
- One answering model. How honest its probabilities are is its own property.
- LoCoMo's conversations were written by models, so their details may be easier to guess than real ones.

## The picture

**2026-12-31, 20:45 local, while the test part was still being answered and before anything of it was judged.** [`curve.R`](curve.R) draws the share of answers with the main point kept, and of right answers, for each version at each limit. It was tried on made-up scores.
