//! Gives an agent a memory in three calls.
//!
//! [`Companion`] connects the crates that do the work. `engram-conversation` turns
//! messages into engrams and back into text, and the actor of `engram-actor` keeps
//! them on disk. The agent brings an embedding model and a tokenizer, as
//! [`Senses`].
//!
//! ```no_run
//! # use acton_engram::{Embedding, Time, TokenCount};
//! # use acton_reactive::prelude::ActorHandle;
//! # use engram_companion::{Companion, CompanionError, EmbedError, Senses, Texts};
//! # use engram_conversation::Listener;
//! # struct Mine;
//! # impl Senses for Mine {
//! #     async fn embed(&self, _: Vec<String>, _: Texts) -> Result<Vec<Embedding>, EmbedError> {
//! #         Ok(Vec::new())
//! #     }
//! #     fn count(&self, _: &str) -> TokenCount { TokenCount::ZERO }
//! #     fn date(&self, _: Time) -> String { String::new() }
//! # }
//! # async fn ask_the_model(memory: &str, message: &str) -> String { String::new() }
//! # async fn example(memory: ActorHandle, senses: Mine) -> Result<(), CompanionError> {
//! let room = TokenCount::new(20_000);
//! let mut companion = Companion::new(memory, Listener::new(), senses, room);
//!
//! let message = "Where should we eat with Ana?";
//! let remembered = companion.recall(message, TokenCount::new(300)).await?;
//! let answer = ask_the_model(remembered.text(), message).await;
//! companion.learn(remembered, &answer).await?;
//! companion.hear("Ben", message).await?;
//! companion.hear("Assistant", &answer).await?;
//! # Ok(())
//! # }
//! ```
//!
//! The memory needs rules that fit the embedding model. Start with
//! [`tested_rules`](engram_conversation::tested_rules).

mod companion;
mod error;
mod senses;

pub use companion::{Companion, Remembered};
pub use error::CompanionError;
pub use senses::{EmbedError, Senses, Texts};
