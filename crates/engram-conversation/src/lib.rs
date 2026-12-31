//! Turns a conversation into engrams, and what woke back into text.
//!
//! [`acton_engram`] remembers details that come with an embedding, a token count
//! and a viscosity. This crate makes those from what people say:
//!
//! 1. [`Message::new`] splits a message into pieces, and says which texts to
//!    embed and count.
//! 2. [`Listener::hear`] makes engrams of them, for
//!    [`Memory::form`](acton_engram::Memory::form).
//! 3. [`Listener::cue`] and [`recall`] wake what a question needs, and write it
//!    for a model to read.
//! 4. [`Listener::judge`] looks at the answer to see which details helped, so
//!    that they last longer.
//!
//! Like the memory, it has no clock, randomness, files or network, and it calls
//! no model. The caller does all of that. If the memory runs in an actor, use
//! [`Recollection::fit`] and [`Listener::verdicts`] in place of the last two.
//!
//! # Example
//!
//! ```
//! use acton_engram::{
//!     Activity, Embedding, EmbeddingLength, InvalidEmbedding, Memory, MemoryId, Now,
//!     RandomBytes, Time, TokenCount,
//! };
//! use engram_conversation::{Listener, Message, recall, tested_rules};
//!
//! // Stand-ins for an embedding model and a tokenizer.
//! fn embed(text: &str) -> Result<Embedding, InvalidEmbedding> {
//!     let has = |word| if text.contains(word) { 1.0 } else { 0.1 };
//!     Embedding::new(vec![has("hat"), has("Oslo")])
//! }
//! let count = |text: &str| TokenCount::new(text.split_whitespace().count() as u32);
//!
//! let room = TokenCount::new(20_000);
//! let rules = tested_rules(EmbeddingLength::new(2)?, room)?;
//! let start = Time::from_unix_millis(1_798_761_600_000)?;
//! let mut memory = Memory::new(MemoryId::new(start, RandomBytes::new([0; 10]))?, rules);
//! let mut listener = Listener::new();
//!
//! // Ana says something. Activity is how many tokens were said.
//! let message = Message::new("Ana", "Lee wore a red hat. She's moving to Oslo!")?;
//! let embeddings: Vec<_> = message.texts().iter().map(|text| embed(text)).collect::<Result<_, _>>()?;
//! let tokens: Vec<_> = message.pieces().iter().map(|piece| count(piece)).collect();
//! let now = Now::new(start, Activity::new(9.0)?);
//! for engram in listener.hear(&message, &embeddings, &tokens)? {
//!     memory.form(now, RandomBytes::new([1; 10]), engram)?;
//! }
//! memory.make_room(now, room)?;
//!
//! // Later, someone asks about it.
//! let question = "What did Lee wear?";
//! let cue = listener.cue(question, &embed(question)?);
//! let date = |_| "1 January 2027".to_owned();
//! let (mut woken, recollection) = recall(&memory, now, &cue, TokenCount::new(300), count, date)?;
//! println!("{}", recollection.text());
//!
//! // The model answered, so what helped now lasts longer.
//! listener.judge(&mut woken, &recollection, question, "A red hat.");
//! let settled = memory.settle(now, woken)?;
//! # let _ = settled;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod listener;
mod message;
mod pieces;
mod recall;
mod recollection;
mod settings;
mod shown;
mod telling;

pub use listener::{Listener, Unheard};
pub use message::{InvalidMessage, Message};
pub use recall::recall;
pub use recollection::Recollection;
pub use settings::tested_rules;
pub use shown::{Recalled, RecalledPiece, show};
pub use telling::Telling;
