use acton_engram::{Embedding, Memory, MemoryError, Now, Time, TokenCount, Woken};

use crate::recollection::Recollection;

/// Wakes what a cue brings back, and writes it so that all of it fits the
/// budget, also the dates and names.
///
/// `count` says how many tokens a text has, and `date` writes a time in words, as
/// in [`show`](crate::show). Judge and settle what woke once there is an answer.
///
/// # Errors
///
/// Returns [`MemoryError`] if a clock went back, or if `cue` has the wrong
/// length. Make it with [`Listener::cue`](crate::Listener::cue).
pub fn recall(
    memory: &Memory,
    now: Now,
    cue: &Embedding,
    budget: TokenCount,
    count: impl Fn(&str) -> TokenCount,
    date: impl Fn(Time) -> String,
) -> Result<(Woken, Recollection), MemoryError> {
    let woken = memory.wake(now, cue, budget)?;
    let recollection = Recollection::fit(woken.engrams(), budget, count, date);
    Ok((woken, recollection))
}
