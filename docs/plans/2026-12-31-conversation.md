# A conversation as engrams

`acton-engram` takes details with their embeddings, token counts and
viscosities. Something has to make those from what people say. So far only the
Python scripts of the experiments did. Every agent needs it, so it becomes a
crate: `engram-conversation`. An optional memory for acton-ai would use it.

## What it does

1. **Splits a message into details.** The same rule as
   [`pieces.py`](../../experiments/2026-12-29-answers/pieces.py): a piece ends
   where a sentence ends, and a long sentence is split before a clause.
2. **Says which texts to embed and count.** First the whole message, then every
   piece, all with the speaker's name in front.
3. **Makes the engrams**, once the caller has the embeddings and counts:
   - Each piece is a detail. Its viscosity is from `Vocabulary`, so pieces with
     rare words stay longest.
   - The whole message is the cue of the gist. The gist's text is only the
     speaker's name, and costs nothing. So no words of the message stay behind
     when its details are forgotten.
   - A message with more than 63 pieces becomes several engrams.
4. **Adds weighted keywords to embeddings**, of details and of questions. Every
   word has a place, found by its hash, and weighs as much as it is rare in this
   memory so far. Keywords are 15% of the similarity.
5. **Shows what woke** as the model reads it: dates, speakers, and "…" where
   something is missing. If that is too long, the details least likely to be
   needed are left out until it fits. The scripts woke the memory again with a
   smaller budget instead, up to nine times. One waking finds as much, is about
   four times as fast, and also works through an actor.
6. **Judges what helped.** A detail helped if the answer has a rare word from it
   that the question doesn't have. This never relies on what a model reports. A
   detail that didn't fit earns nothing, because the model never saw it.

## What it doesn't do

- It has no clock, randomness, files or network, and calls no model. The caller
  embeds, counts tokens and writes dates in words. Like the memory, it can run
  in a simulation.
- It doesn't own the memory. It works with `Memory` directly and with the actor
  of `engram-actor`.

## Why the keywords can be this simple

The experiments weighed keywords with a word list made from other conversations,
and reduced words to stems with an English stemmer. A library can't assume
either. We compared simpler ways on LoCoMo's 3 tuning conversations, without a
model answering, with half of all tokens forgotten. The number is the share of
needed pieces that were shown.

| Keywords | 120 tokens | 300 tokens |
|---|---|---|
| Word list from elsewhere, stems (the experiments) | 32.5% | 43.9% |
| Rarity in this memory so far, stems | 33.0% | 44.4% |
| **Rarity in this memory so far, plain words** | 32.3% | 42.7% |
| The same with 256 places instead of 1,024 | 32.4% | 42.0% |
| The same with 64 places | 31.8% | 41.3% |
| Every word weighs the same | 30.4% | 41.4% |
| No keywords | 31.2% | 42.1% |

This is exploration on conversations that were used many times before. The
differences are small and could be chance. What it does show is that a memory
needs no word list from elsewhere. We take plain words, because a stemmer works
for one language, and 1,024 places, as in every test so far.

## One change to the memory

The speaker's name is in the gist, and a gist only woke if it was likely enough
by itself. So now and then a detail came back without a name. Now a gist that
costs no tokens always comes with its details. This doesn't change what the
experiments found: their gists were never shown.

## How we know it is right

Checked on LoCoMo's 3 tuning conversations, with real embeddings and Gemma's
tokenizer, by a program that isn't in the repository because the data can't be:

- All 1,451 messages split into the same pieces as with `pieces.py`.
- For 385 questions at 120 and 300 tokens, the text shown for the pieces that
  woke equals that of the experiments' script. There is one difference on
  purpose. The script wrote "… …" where pieces are missing inside a message, in
  every test so far, and the crate writes "…".
- No text went over its budget, dates and names included.
- The crate showed 32.1% of the needed pieces at 120 tokens and 42.3% at 300.
  The script, with the same keywords, showed 32.3% and 42.7%. The two hash words
  differently, and the script hears a repeated text only once.
- With `tested_rules`, nothing fades by itself before the room was filled 16
  times. Fading as slowly as the experiments did makes no difference (less than
  0.2 points at either budget, while the crate still woke several times).

Whether a word is rare enough to tell is decided with whole numbers. A first
version compared logarithms, and a Mac decided differently from Linux.

In the repository, tests cover each rule, and a whole conversation runs through
the crate and a `Memory` with made-up embeddings.

## Known limits

- The rules for sentences and clauses are for English. Other languages with
  spaces between words get larger pieces, and text without spaces gets very
  large ones.
- A word that only one detail has counts as rare, also when little was said. So
  early on, a common word in an answer can credit a detail that didn't help.
- Small talk at the very start lasts, because every word is still rare then.
