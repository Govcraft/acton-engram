# Does the lead hold on conversations we have never used?

**Written 2026-12-31, before the data was downloaded and before any answer.** The owner chose REALTALK the same day. [What the data changed](#what-the-data-changed) in this plan was also written before any answer.

## Question

In [the fill-in test](../2026-12-31-filling-in/result.md), memory that forgets piece by piece gave more right answers than memory that forgets whole messages, with half of all tokens forgotten. Those seven conversations had been used before, and models had written them. Does the lead hold

1. on conversations that no version of the crate has been tried on,
2. between real people, and
3. against a stronger rival, which also [leaves out the commonest words](../2026-12-31-shorter-details/tuning.md)?

## Data

REALTALK: ten chats between real people over 21 days, with questions and the messages that each answer needs. It is at `github.com/danny911kr/REALTALK`, under Apache 2.0, and we use commit `48b3ab88`. The checksums are in [`data.py`](../2026-12-29-answers/data.py). These are the private chats of real people, so no text, name or question goes into this repository, only numbers.

Before any answer is made we look at the format and count messages, tokens and questions. Questions without an answer or without named messages are left out of the main measures. From the rest we draw 40 for each conversation with a fixed seed, or all of them where there are fewer. Pictures count as the caption that comes with them.

**Nothing is tuned here.** Every setting stays as it was at the end of the shorter-details run. If the loader has a mistake, we fix it, say so, and start again.

## Versions

Half of all tokens are forgotten, during the conversation, the most common words first. "Shorter" means that words in more than 5% of the pieces so far are left out.

| Version | Forgets | Words | Limits |
|---|---|---|---|
| The crate, shorter | pieces, by itself | shorter | 60, 120, 300, 600, 1,200 |
| Whole messages, shorter | whole messages | shorter | the same five |
| Plain pieces, shorter | pieces, by the same rule | shorter | the same five |
| Whole messages, nothing forgotten | nothing | all | the same five |
| The crate | pieces, by itself | all | 300 |
| Whole messages | whole messages | all | 300 |

The settings are in [`versions.json`](versions.json) and [`versions-all-words.json`](versions-all-words.json).

Two references: the needed messages in full, and no memory at all. The model may fill in what it doesn't find, with the prompt of the fill-in test. Four versions at five limits, two at one limit and the two references make 24 answers for each question, so at most 9,600 in all.

## Measures

**Two main measures**, each for the crate minus whole messages, both shorter, as the mean over the five limits:

- the share of right answers,
- the share of answers with the main point kept.

Conversations are the unit: a bootstrap over conversations for the 95% range, a sign-flip permutation test for p, and Holm's correction for the two. With ten conversations p can't be lower than 0.002.

**It is a gain** if the corrected p is below 0.05 and the range stays above 0. If only one of the two passes, we say which one. **If neither passes, the lead isn't confirmed**, and the README says so next to the older results.

**Second measures**, without a claim: each limit by itself, wrong answers, the crate minus plain pieces, the crate minus whole messages that forgot nothing, and both without leaving words out at 300 tokens. Plain pieces matter most among these. In the fill-in test most of the gain came from the pieces, and 3 points from the rest of the crate.

**How large a lead can this see?** In the fill-in test the range for right answers was about 9 points wide with seven conversations. If ten new ones vary as much, a true lead of about 6 points is found in four of five runs. On the three tuning conversations the lead over the shorter rival was 9 points. A lead below 6 may be missed.

## Judges

Sonnet 5.6, by [the same instructions](../2026-12-31-filling-in/judging.md), with no tools, notes or project settings, and without seeing the version or the limit. **All answers to one question go into the same batch**, in a random order. `claude.py batches … together` does that. Until now they were spread over batches, and the same answers judged twice moved a share by up to 2.6 points.

Sonnet reads 250 answers twice and Opus 5.6 reads the same 250. Cohen's kappa is reported for both. No person judges.

## What the data changed

**2026-12-31, after counting, before any answer.** Nobody has read the chats. A script counted, and showed the form of the fields.

- **The license.** This plan first said that the authors state none. They do, since October 2026.
- **Which questions can be drawn.** Of 728 questions, 15 name evidence that can't be found or read, or none at all. The other 713 can be drawn, at least 66 in each chat, so 40 from each of ten chats make 400. For a range of messages, only its two ends have to be found, and a gap inside it is skipped. (This said 712 for some minutes, because the first count dropped a question with such a gap.)
- **Evidence of moved pictures.** 137 references point to messages that aren't there. Most were pictures without text, which the authors moved to a message beside them. We take that neighbor if exactly one of the two has a picture. In a check against the authors' raw sheets this was right in all 127 cases that it covers. It only decides which questions can be drawn and what the first reference shows. No memory sees it.
- **Who sent a picture.** 36 of 314 pictures that could be traced are at a message of the other person. So the text says "an image was shared", without a name.
- **Dates.** Each message has a time of its own, and many sessions run past midnight. So the day shown is the message's, and not its session's.

## What went wrong, and what is repeated

**2026-12-31, after the scores of the first run had been seen.** It ran at commit `b96fd6e`. Afterwards we found that `answers.py` cut file names at their last dot. "Plain pieces, shorter" and "whole messages, shorter" have a dot in their names and shared one file, that of whole messages. So plain pieces showed the wrong places, and all their scores are void. We checked that the other versions used the right files, and [the audit](../2026-12-31-audit/README.md) found the same with its own code: all their answers fit what they should remember, and all answers of plain pieces fit the memory of whole messages.

- **The main comparison isn't touched, and it isn't repeated.** Its scores, from the first run and the first verdicts, are the result: right answers +0.7 points [−3.0, 4.6], p 0.66, and main point +1.2 [−2.9, 5.8], p 0.53. **By the rule above, the lead isn't confirmed.** [The scores](../2026-12-31-audit/raw/realtalk-first-run.csv) are in the repository.
- **Plain pieces are answered again** with the names fixed, at the same five limits. The other versions have to give the same answers as before, which we check.
- **All answers are judged a second time**, together with the new ones, because all answers to a question belong in one batch. The comparison with plain pieces uses this second round. For the main comparison it only shows how much the judge moves it.
- **An exploration of why** follows, without a claim: how long the messages are, and how much of what was needed was shown ([`shown.py`](shown.py)).

**The repeat is done.** [The result](result.md) has both rounds.

**The share of 5% had no basis when this ran.** It was chosen from scores that the same mistake had spoiled. In the repeat of that run, 5% was ahead again. Both sides of the main comparison use it, so that comparison is fair. It could have come out differently at another share.

## Run once

The test runs once, at a commit that is on `main`, with [`run.sh`](run.sh). The result reports the commit, models and checksums, seeds, settings, the scores of each answer without its text, and every change of this plan with its date.

## Known limits

- One answering model, Gemma 4 26B, and embeddings from one model.
- Claude wrote the crate, the scripts and this plan, and judges.
- Ten conversations, all between two people, over three weeks. That says little about months of use.
- The settings were found on conversations that models had written. If the lead shrinks here, that could be the reason, or it could be chance.
