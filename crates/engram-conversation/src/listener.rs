use core::fmt;
use std::collections::BTreeMap;

use acton_engram::{
    Credit, Embedding, EmbeddingLength, InvalidVocabulary, Keyword, MemoryText, NewDetail,
    NewEngram, NewTrace, TokenCount, TraceId, Verdict, Viscosity, Vocabulary, Woken,
};

use crate::message::Message;
use crate::recollection::Recollection;
use crate::telling::Telling;

/// How many places the keywords of a text get. Two words can share one.
const PLACES: usize = 1024;
/// How much of the similarity comes from keywords. The rest is from the
/// embedding model.
const SHARE: f64 = 0.15;

/// Turns what is said into engrams, for one memory.
///
/// Keep it beside its memory, and [save](Self::save) both together. It knows
/// how rare every word is so far, which decides two things: how long a detail
/// lasts, and how much a word counts when a question looks for a detail.
///
/// ```
/// use acton_engram::{Embedding, TokenCount};
/// use engram_conversation::{Listener, Message};
///
/// # fn embed(text: &str) -> Result<Embedding, acton_engram::InvalidEmbedding> {
/// #     Embedding::new(vec![text.len() as f32, 1.0])
/// # }
/// let mut listener = Listener::new();
/// let message = Message::new("Ana", "I saw Dr. Lee. She's moving to Oslo!")?;
/// let embeddings = message
///     .texts()
///     .iter()
///     .map(|text| embed(text))
///     .collect::<Result<Vec<_>, _>>()?;
/// let tokens = [TokenCount::new(5), TokenCount::new(6)];
/// let engrams = listener.hear(&message, &embeddings, &tokens)?;
/// assert_eq!(engrams[0].details().len(), 2);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Listener {
    vocabulary: Vocabulary,
}

/// The error for a message that comes with the wrong number of embeddings or
/// token counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Unheard {
    /// There has to be one embedding for each of [`Message::texts`].
    Embeddings {
        /// How many there should be.
        needed: usize,
        /// How many there were.
        given: usize,
    },
    /// There has to be one token count for each of [`Message::pieces`].
    Tokens {
        /// How many there should be.
        needed: usize,
        /// How many there were.
        given: usize,
    },
}

impl fmt::Display for Unheard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Embeddings { needed, given } => write!(
                f,
                "the message needs {needed} embeddings but got {given}; embed every text of Message::texts"
            ),
            Self::Tokens { needed, given } => write!(
                f,
                "the message needs {needed} token counts but got {given}; count every piece of Message::pieces"
            ),
        }
    }
}

impl core::error::Error for Unheard {}

impl Listener {
    /// Makes a listener for a memory in which nothing was said yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            vocabulary: Vocabulary::new(),
        }
    }

    /// Returns how long the embeddings of the memory are, when those of the
    /// embedding model have this length. Give this to the memory's rules.
    #[must_use]
    pub fn length(model: EmbeddingLength) -> EmbeddingLength {
        EmbeddingLength::new(model.as_usize() + PLACES).unwrap_or(model)
    }

    /// Hears a message, and makes engrams of it for
    /// [`Memory::form`](acton_engram::Memory::form).
    ///
    /// That is one engram, unless the message has more pieces than an engram can
    /// hold. Its gist wakes when a question is about the message as a whole. It
    /// only holds the speaker's name and costs nothing, so when the pieces are
    /// forgotten, none of the words stay behind in it.
    ///
    /// `embeddings` are those of [`Message::texts`], and `tokens` what each of
    /// [`Message::pieces`] costs. Hear every message once, in order.
    ///
    /// # Errors
    ///
    /// Returns [`Unheard`] if there are too few or too many of either. The
    /// message then doesn't count as heard.
    pub fn hear(
        &mut self,
        message: &Message,
        embeddings: &[Embedding],
        tokens: &[TokenCount],
    ) -> Result<Vec<NewEngram>, Unheard> {
        let pieces = message.pieces();
        let wrong = Unheard::Embeddings {
            needed: pieces.len() + 1,
            given: embeddings.len(),
        };
        let (whole, embeddings) = embeddings.split_first().ok_or(wrong)?;
        if embeddings.len() != pieces.len() {
            return Err(wrong);
        }
        if tokens.len() != pieces.len() {
            return Err(Unheard::Tokens {
                needed: pieces.len(),
                given: tokens.len(),
            });
        }

        let texts = message.texts();
        let viscosities = self.vocabulary.hear(pieces.iter().map(String::as_str));
        let (Some(name), Some(about)) = (memory_text(message.speaker()), texts.first()) else {
            return Ok(Vec::new());
        };
        let gist = NewTrace::new(
            name,
            self.cue(about, whole),
            TokenCount::ZERO,
            Viscosity::NORMAL,
        );
        let details: Vec<NewTrace> = pieces
            .iter()
            .zip(&texts[1..])
            .zip(embeddings.iter().zip(tokens).zip(viscosities))
            .filter_map(|((piece, text), ((embedding, tokens), viscosity))| {
                let cue = self.cue(text, embedding);
                Some(NewTrace::new(memory_text(piece)?, cue, *tokens, viscosity))
            })
            .collect();
        Ok(details
            .chunks(NewEngram::MOST_DETAILS)
            .filter_map(|some| engram(&gist, some))
            .collect())
    }

    /// Makes the cue for a question, to wake what it needs.
    ///
    /// `embedding` is what the model makes of the question. Many models want a
    /// question to be marked as one before they embed it.
    #[must_use]
    pub fn cue(&self, text: &str, embedding: &Embedding) -> Embedding {
        let mut keywords = vec![0.0; PLACES];
        for word in self.vocabulary.keywords(text) {
            let (place, weight) = placed(word);
            keywords[place] += weight;
        }
        let model = embedding.as_slice().iter().copied().map(f64::from);
        let joined = scaled(model.collect(), 1.0 - SHARE)
            .chain(scaled(keywords, SHARE))
            .collect();
        // The part from the model is never all zeros, so this always succeeds.
        Embedding::new(joined).unwrap_or_else(|_| embedding.clone())
    }

    /// Returns the words that only the memory can have told the model: those of
    /// the answer that are rare and that the question didn't have.
    #[must_use]
    pub fn telling(&self, question: &str, answer: &str) -> Telling {
        Telling::new(&self.vocabulary, question, answer)
    }

    /// Judges which details helped with the answer.
    ///
    /// A detail that was shown helped if it has a [telling](Self::telling) word,
    /// and then it gets full credit. One that didn't fit gets none, because the
    /// model never saw it. The rest aren't in the list, so they stay unchecked and
    /// get as much credit as they were likely to be needed.
    ///
    /// This looks at the words alone, so it misses a detail that the answer puts in
    /// other words. It never asks a model what it used.
    #[must_use]
    pub fn verdicts(
        &self,
        recollection: &Recollection,
        question: &str,
        answer: &str,
    ) -> Vec<(TraceId, Verdict)> {
        let telling = self.telling(question, answer);
        let helped = recollection
            .shown()
            .filter(|(_, text)| telling.is_in(text))
            .map(|(id, _)| (id.clone(), Verdict::Used(Credit::FULL)));
        let unseen = recollection
            .left_out()
            .iter()
            .map(|id| (id.clone(), Verdict::Used(Credit::NONE)));
        helped.chain(unseen).collect()
    }

    /// Judges what woke by these [verdicts](Self::verdicts). Settle it afterwards.
    pub fn judge(
        &self,
        woken: &mut Woken,
        recollection: &Recollection,
        question: &str,
        answer: &str,
    ) {
        let mut verdicts: BTreeMap<_, _> = self
            .verdicts(recollection, question, answer)
            .into_iter()
            .collect();
        for trace in woken.traces_mut() {
            if let Some(verdict) = verdicts.remove(trace.id()) {
                trace.judge(verdict);
            }
        }
    }

    /// Copies what it has heard into bytes. They hold no words, but someone can
    /// check whether a word that they guess was said.
    #[must_use]
    pub fn save(&self) -> Vec<u8> {
        self.vocabulary.save()
    }

    /// Makes a listener from the bytes of [`Listener::save`].
    ///
    /// # Errors
    ///
    /// Returns [`InvalidVocabulary`] if the bytes are damaged or from another
    /// version.
    pub fn load(bytes: &[u8]) -> Result<Self, InvalidVocabulary> {
        Vocabulary::load(bytes).map(|vocabulary| Self { vocabulary })
    }
}

fn engram(gist: &NewTrace, details: &[NewTrace]) -> Option<NewEngram> {
    let (first, rest) = details.split_first()?;
    let first = NewEngram::new(gist.clone(), first.clone());
    rest.iter()
        .cloned()
        .map(NewDetail::from)
        .try_fold(first, NewEngram::with)
        .ok()
}

fn memory_text(text: &str) -> Option<MemoryText> {
    MemoryText::new(text).ok()
}

/// Where a word goes, and its weight there. Half of the words weigh below 0, so
/// two that share a place cancel out as often as they add up.
fn placed(word: Keyword) -> (usize, f64) {
    let number = word.number();
    let place = usize::try_from(number % PLACES as u64).unwrap_or_default();
    let up = number >> 63 == 0;
    (place, if up { word.rarity() } else { -word.rarity() })
}

/// Scales numbers until their squares add up to `share`, unless all are 0.
fn scaled(numbers: Vec<f64>, share: f64) -> impl Iterator<Item = f32> {
    let squares: f64 = numbers.iter().map(|number| number * number).sum();
    let scale = if squares > 0.0 {
        (share / squares).sqrt()
    } else {
        0.0
    };
    #[expect(
        clippy::cast_possible_truncation,
        reason = "an embedding holds single precision"
    )]
    numbers
        .into_iter()
        .map(move |number| (number * scale) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::error::Error;

    fn heard(listener: &mut Listener, text: &str) -> Result<Vec<NewEngram>, Box<dyn Error>> {
        let message = Message::new("Ana", text)?;
        let embeddings = vec![Embedding::new(vec![3.0, 4.0])?; message.texts().len()];
        let tokens = vec![TokenCount::new(5); message.pieces().len()];
        Ok(listener.hear(&message, &embeddings, &tokens)?)
    }

    fn similarity(a: &Embedding, b: &Embedding) -> f64 {
        let pairs = a.as_slice().iter().zip(b.as_slice());
        pairs.map(|(a, b)| f64::from(a * b)).sum()
    }

    #[test]
    fn a_message_becomes_an_engram() -> Result<(), Box<dyn Error>> {
        let engrams = heard(&mut Listener::new(), "I saw Lee. Lee wore a red hat.")?;
        assert_eq!(engrams.len(), 1);
        let texts: Vec<_> = engrams[0]
            .details()
            .iter()
            .map(|one| one.trace().text().as_str())
            .collect();
        assert_eq!(texts, ["I saw Lee.", "Lee wore a red hat."]);
        // No word of the message is left in the gist, and it is free.
        assert_eq!(engrams[0].gist().text().as_str(), "Ana");
        assert_eq!(engrams[0].gist().tokens(), TokenCount::ZERO);
        Ok(())
    }

    #[test]
    fn a_very_long_message_becomes_several_engrams() -> Result<(), Box<dyn Error>> {
        let engrams = heard(&mut Listener::new(), &"One more. ".repeat(130))?;
        let details: Vec<_> = engrams
            .iter()
            .map(|engram| engram.details().len())
            .collect();
        assert_eq!(details, [63, 63, 4]);
        Ok(())
    }

    #[test]
    fn rare_words_make_a_detail_last() -> Result<(), Box<dyn Error>> {
        let mut listener = Listener::new();
        for _ in 0..5 {
            heard(&mut listener, "That sounds good.")?;
        }
        let engrams = heard(&mut listener, "That sounds good. Peanuts make Lee ill.")?;
        let viscosity = |place: usize| engrams[0].details()[place].trace().viscosity();
        assert!(viscosity(1) > viscosity(0));
        Ok(())
    }

    #[test]
    fn what_is_missing_is_refused_and_not_heard() -> Result<(), Box<dyn Error>> {
        let mut listener = Listener::new();
        let message = Message::new("Ana", "I saw Lee. Lee wore a red hat.")?;
        let embeddings = vec![Embedding::new(vec![1.0])?; 3];
        let tokens = [TokenCount::new(5); 2];
        let embeddings_wrong = |given| Unheard::Embeddings { needed: 3, given };
        assert_eq!(
            listener.hear(&message, &[], &tokens),
            Err(embeddings_wrong(0))
        );
        assert_eq!(
            listener.hear(&message, &embeddings[..2], &tokens),
            Err(embeddings_wrong(2))
        );
        assert_eq!(
            listener.hear(&message, &embeddings, &tokens[..1]),
            Err(Unheard::Tokens {
                needed: 2,
                given: 1
            })
        );
        assert_eq!(listener, Listener::new());
        Ok(())
    }

    #[test]
    fn keywords_are_a_fixed_share_of_a_cue() -> Result<(), Box<dyn Error>> {
        let mut listener = Listener::new();
        heard(&mut listener, "Lee wore a red hat.")?;
        let embedding = Embedding::new(vec![3.0, 4.0])?;
        let hat = listener.cue("hat", &embedding);
        assert_eq!(hat.length(), Listener::length(embedding.length()));
        assert!((similarity(&hat, &hat) - 1.0).abs() < 1e-6);
        // The model finds these the same, and they share no word.
        let other = listener.cue("Oslo", &embedding);
        assert!((similarity(&hat, &other) - 0.85).abs() < 1e-6);
        // Without any word, only the embedding counts.
        let wordless = listener.cue("?!", &embedding);
        assert!((similarity(&wordless, &wordless) - 0.85).abs() < 1e-6);
        Ok(())
    }

    #[test]
    fn a_rare_word_counts_more_than_a_common_one() -> Result<(), Box<dyn Error>> {
        let mut listener = Listener::new();
        for _ in 0..9 {
            heard(&mut listener, "That was good.")?;
        }
        heard(&mut listener, "Peanuts, that was it.")?;
        let embedding = Embedding::new(vec![1.0])?;
        let both = listener.cue("good peanuts", &embedding);
        let rare = similarity(&both, &listener.cue("peanuts", &embedding));
        let common = similarity(&both, &listener.cue("good", &embedding));
        assert!(rare > common, "{rare} {common}");
        Ok(())
    }

    #[test]
    fn a_saved_listener_goes_on_as_before() -> Result<(), Box<dyn Error>> {
        let mut listener = Listener::new();
        heard(&mut listener, "Lee wore a red hat.")?;
        let mut loaded = Listener::load(&listener.save())?;
        assert_eq!(loaded, listener);
        assert_eq!(
            heard(&mut loaded, "A blue hat.")?,
            heard(&mut listener, "A blue hat.")?
        );
        Ok(())
    }
}
