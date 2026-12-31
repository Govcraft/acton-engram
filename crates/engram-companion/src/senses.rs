use std::error::Error;
use std::future::Future;

use acton_engram::{Embedding, Time, TokenCount};

/// Why texts couldn't be embedded, in the words of whoever does it.
pub type EmbedError = Box<dyn Error + Send + Sync>;

/// What the texts to embed are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Texts {
    /// Something that was said, to be remembered.
    Said,
    /// A question, to find what it needs. Many embedding models want a certain
    /// phrase in front of it.
    Asked,
}

/// What the companion can't do itself, because it takes a model or a calendar.
pub trait Senses: Send + Sync {
    /// Embeds every text, in order. All embeddings need the same length.
    ///
    /// # Errors
    ///
    /// Returns whatever went wrong. Nothing is remembered then.
    fn embed(
        &self,
        texts: Vec<String>,
        what: Texts,
    ) -> impl Future<Output = Result<Vec<Embedding>, EmbedError>> + Send;

    /// Counts the tokens of a text as the model that answers would. An estimate
    /// is fine, but then the budget is one too.
    fn count(&self, text: &str) -> TokenCount;

    /// Writes when something was said, such as "7 May 2027".
    fn date(&self, time: Time) -> String;
}
