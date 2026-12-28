//! Made-up conversations in which it is known which piece each question needs.
//!
//! The other simulations check that the memory follows its rules. These measure
//! whether a rule helps to find the needed piece. Their answers depend on the
//! [`Pattern`] of needs, which is made up too, so they show when a rule helps
//! and not that it helps with real conversations.

mod conversation;
mod estimate;
mod pattern;
mod score;

pub use conversation::Conversation;
pub use estimate::Estimate;
pub use pattern::Pattern;
pub use score::{Arm, Checks, Score, score};
