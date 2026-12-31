//! An actor that owns one [`acton_engram::Memory`].
//!
//! `acton-engram` is plain Rust with no clock, randomness or files. This crate
//! adds an owner that has all three, on top of
//! [`acton_reactive`](https://docs.rs/acton-reactive). One actor runs one
//! memory, such as that of a person or a project. Memories share nothing, so any
//! number of them can run side by side.
//!
//! # Messages
//!
//! | Message | Reply | What it does |
//! |---|---|---|
//! | [`Form`] | [`Formed`] | Forms an engram |
//! | [`Wake`] | [`Awake`] | Wakes what a cue brings back, and gives a [`Ticket`] |
//! | [`Settle`] | [`Settlement`] | Uses the ticket to credit what helped |
//! | [`Forget`] | [`Changes`] | Removes an engram, and its words from the disk |
//! | [`Advance`] | [`Changes`] | Adds activity, and carries out the fading |
//! | [`MakeRoom`] | [`Changes`] | Forgets the weakest details until the rest fits |
//! | [`WeighSituation`] | [`Changes`] | Says how much a trace matters in a situation |
//!
//! Every reply is a [`Result`], whose error is [`Refused`]. The actor finishes
//! each message before it takes the next.
//!
//! # Tickets
//!
//! What woke can't be copied, so that nothing is credited twice. Messages between
//! actors have to be copied. The actor therefore keeps what woke, sends a copy of
//! the text, and gives a [`Ticket`] for the rest. The first use of a ticket
//! counts, and later ones are refused.
//!
//! A ticket that is never used leaves the memory as it was. The actor keeps the
//! newest ones, up to [`Settings::most_tickets`]. Tickets still work after a
//! restart.
//!
//! # The journal
//!
//! Everything the memory is told goes into a file before it is carried out: the
//! settings first, and then each call with its time, activity and random bytes.
//! After a restart the actor makes the same calls again, which gives the same
//! memory. A change is on the disk before the caller gets an answer. Each line
//! also has a fingerprint of all the results before it, so a version of
//! `acton-engram` that would remember something else is noticed, and not used.
//!
//! [`Settings::history`] says how much of this stays:
//!
//! | | [`History::Newest`] | [`History::Everything`] |
//! |---|---|---|
//! | Meant for | A memory in daily use | An experiment that others can repeat |
//! | The file holds | A copy of the memory, and the newest calls | Every call |
//! | Its size | Follows the size of the memory | Only grows |
//! | Opening it | Repeats the newest calls | Repeats every call, so it takes longer the longer the memory has been in use |
//! | Embeddings of what was forgotten | Leave with the words | Stay, because earlier results depend on them. Part of a text can sometimes be guessed from its embedding |
//!
//! [`replay`] turns either file into a memory with no actor involved.
//!
//! What to know before relying on it:
//!
//! - **The file isn't encrypted.** The copy of the memory is written as base64, so
//!   searching the file for a word finds nothing, but anyone who can read the
//!   file can read the memory.
//! - **What fades leaves later than what is forgotten.** An engram that is
//!   forgotten is gone from the file before the caller of [`Forget`] gets an
//!   answer. What faded, or was replaced by a newer engram, goes when the file is
//!   next rewritten: at the next [`Forget`], when the journal is next opened, or
//!   when [`History::Newest`] makes a new copy.
//! - **Rewriting isn't wiping.** The old file is deleted. Its contents can stay on
//!   the disk until something else is written there, and in any backup.
//! - **An answer can be lost.** If [`ask`](acton_reactive::prelude::ActorHandleInterface::ask)
//!   times out, or the answer is [`Refused::Journal`], the message may still have
//!   been carried out. Settling again is safe. Forming again can make a second
//!   engram.
//!
//! # Example
//!
//! ```
//! use std::num::NonZeroUsize;
//!
//! use acton_engram::{
//!     Activity, CreditTotal, Curve, Embedding, EmbeddingLength, FadeSettings, Hops,
//!     MemoryText, NewEngram, NewTrace, Probability, Matching, Rivals, Rules, Strength, TokenCount,
//!     Viscosity, WakeSettings,
//! };
//! use acton_reactive::prelude::*;
//! use engram_actor::{Advance, Form, History, Home, MemoryActor, Settings, Settle, Wake};
//!
//! #[acton_actor]
//! struct Memories;
//!
//! # fn rules() -> anyhow::Result<Rules> {
//! #     let traces = FadeSettings {
//! #         fade_activity: Activity::new(8_000.0)?,
//! #         curve: Curve::EXPONENTIAL,
//! #         formed: Strength::ONE,
//! #         floor: Strength::new(0.05)?,
//! #         boost: Strength::new(0.5)?,
//! #         boost_halves_at: CreditTotal::new(5.0)?,
//! #         ceiling: Strength::new(1.5)?,
//! #     };
//! #     let associations = FadeSettings {
//! #         formed: Strength::new(0.5)?,
//! #         ceiling: Strength::ONE,
//! #         ..traces.clone()
//! #     };
//! #     let matching = Matching {
//! #         slope: 12.0,
//! #         middle: 0.7,
//! #         rivals: Rivals::NONE,
//! #     };
//! #     let waking = WakeSettings {
//! #         traces: matching,
//! #         situations: matching,
//! #         learned_from_use: Probability::new(0.5)?,
//! #         hops: Hops::new(1)?,
//! #         passed_on: Probability::new(1.0)?,
//! #         ease: 0.0,
//! #         thrift: 1.0,
//! #         least_probability: Probability::new(0.1)?,
//! #         missed_chance: Activity::NONE,
//! #         embedding_length: EmbeddingLength::new(2)?,
//! #     };
//! #     Ok(Rules::new(traces, associations, waking)?)
//! # }
//! #[acton_main]
//! async fn main() -> anyhow::Result<()> {
//!     # let folder = tempfile::tempdir()?;
//!     # let path = folder.path().join("ana.jsonl");
//!     // `rules()` is yours to write. The example in acton-engram shows every setting.
//!     let settings = Settings {
//!         rules: rules()?,
//!         most_tickets: NonZeroUsize::new(16).unwrap_or(NonZeroUsize::MIN),
//!         history: History::Newest {
//!             calls: NonZeroUsize::new(256).unwrap_or(NonZeroUsize::MIN),
//!         },
//!     };
//!     let ana = MemoryActor::blueprint(Home::new(path, settings));
//!
//!     // The supervisor starts the memory again if it ever stops.
//!     let mut app = ActonApp::launch_async().await;
//!     let memories = app
//!         .new_supervisor::<Memories>(SupervisionStrategy::OneForOne)
//!         .start()
//!         .await;
//!     let config = ActorConfig::for_supervised_child("ana", memories.clone(), Some(app.broker()))?;
//!     let mut child = memories.supervise_with::<MemoryActor, _>(&app, config, ana).await?;
//!     let memory = child.wait_running().await?;
//!
//!     let dinner = NewTrace::new(
//!         MemoryText::new("Dinner at the Thai place on 5th")?,
//!         Embedding::new(vec![1.0, 0.1])?,
//!         TokenCount::new(9),
//!         Viscosity::new(4.0)?,
//!     );
//!     let allergy = NewTrace::new(
//!         MemoryText::new("Ana is allergic to peanuts")?,
//!         Embedding::new(vec![0.1, 1.0])?,
//!         TokenCount::new(6),
//!         Viscosity::new(16.0)?,
//!     );
//!     memory.ask(Form::new(NewEngram::new(dinner, allergy))?).await??;
//!
//!     // A message of 350 tokens arrives, about booking a table.
//!     memory.ask(Advance { by: Activity::new(350.0)? }).await??;
//!     let cue = Embedding::new(vec![1.0, 0.0])?;
//!     let awake = memory.ask(Wake { cue, budget: TokenCount::new(100) }).await??;
//!     assert_eq!(awake.engrams[0].details[0].text.as_str(), "Ana is allergic to peanuts");
//!
//!     // Show the text to the model, and then settle what woke.
//!     memory.ask(Settle::unchecked(awake.ticket)).await??;
//!     app.shutdown_all().await
//! }
//! ```

mod actor;
mod command;
mod digest;
mod error;
mod home;
mod journal;
mod keeper;
mod messages;
mod replies;
mod senses;
mod state;
mod tickets;
mod types;

use std::path::Path;

use acton_engram::Memory;

pub use actor::MemoryActor;
pub use error::{JournalError, Refused};
pub use home::{History, Home, Settings};
pub use messages::{
    Advance, AlreadyAlongside, Forget, Form, MakeRoom, Settle, Wake, WeighSituation,
};
pub use replies::{Awake, AwakeEngram, AwakeTrace, Changes, Formed, Settlement};
pub use senses::{ComputerClock, ComputerRandomness, NoRandomness, Randomness, WallClock};
pub use types::{InvalidTicket, Ticket};

/// Rebuilds a memory from a journal, by calling `acton-engram` directly with
/// every call in it.
///
/// With [`History::Everything`] that is all that ever happened to the memory.
/// Otherwise it goes on from the copy that the journal begins with.
///
/// It only reads, so it also works on a copy, or while an actor has the journal
/// open.
///
/// # Errors
///
/// Returns [`JournalError`] if the file can't be read, or if the results aren't
/// the ones that were recorded.
pub fn replay(path: impl AsRef<Path>) -> Result<Memory, JournalError> {
    journal::rebuild(path.as_ref()).map(|rebuilt| rebuilt.state.into_memory())
}
