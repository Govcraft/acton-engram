# Does the lead hold on conversations we have never used?

**Written 2026-12-31, before the data was downloaded and before any answer.** The owner hasn't chosen the data yet. This plan is for REALTALK. If it becomes another set, this file says so before the run.

## Question

In [the fill-in test](../2026-12-31-filling-in/result.md), memory that forgets piece by piece gave more right answers than memory that forgets whole messages, with half of all tokens forgotten. Those seven conversations had been used before, and models had written them. Does the lead hold

1. on conversations that no version of the crate has been tried on,
2. between real people, and
3. against a stronger rival, which also [leaves out the commonest words](../2026-12-31-shorter-details/tuning.md)?

## Data

REALTALK: ten chats between real people over 21 days, with questions and the messages that each answer needs. A public copy for search tests has 679 questions; the paper's own number is higher. The authors' files state no license, so no text, name or question goes into this repository. Only numbers do, and the address and checksum of the files, so that others can get them.

Before any answer is made we look at the format and count messages, tokens and questions. Questions without an answer or without named messages are left out of the main measures. From the rest we draw 40 for each conversation with a fixed seed, or all of them where there are fewer. Pictures count as the text that comes with them.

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

## Run once

The test runs once, at a commit that is on `main`. The result reports the commit, models and checksums, seeds, settings, the scores of each answer without its text, and every change of this plan with its date.

## Known limits

- One answering model, Gemma 4 26B, and embeddings from one model.
- Claude wrote the crate, the scripts and this plan, and judges.
- Ten conversations, all between two people, over three weeks. That says little about months of use.
- The settings were found on conversations that models had written. If the lead shrinks here, that could be the reason, or it could be chance.
