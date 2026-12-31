use acton_engram::{Embedding, Memory, MemoryError, Now, Time, TokenCount, Woken};

use crate::shown::show;

/// Wakes what a cue brings back, and writes it so that all of it fits the
/// budget, also the dates and names.
///
/// The memory only knows what its details cost. So this wakes a few times, with
/// less each time that the written text is still too long. Waking changes
/// nothing, so that is safe. `count` says how many tokens a text has, and `date`
/// writes a time in words, as in [`show`].
///
/// Judge and settle what this returns, once there is an answer. The text is
/// empty if nothing woke.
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
) -> Result<(Woken, String), MemoryError> {
    let wake = |tokens: u32| {
        let woken = memory.wake(now, cue, TokenCount::new(tokens))?;
        let text = show(woken.engrams(), &date);
        let fits = text.is_empty() || count(&text) <= budget;
        Ok::<_, MemoryError>((fits, woken, text))
    };
    let (fits, woken, text) = wake(budget.as_u32())?;
    if fits {
        return Ok((woken, text));
    }
    // `low` fits and `high` doesn't. A bit more doesn't always give a longer
    // text, so this can miss the very best, but what it finds does fit.
    let (mut low, mut high) = (0, budget.as_u32());
    let (_, mut woken, mut text) = wake(low)?;
    while high - low > 1 {
        let middle = u32::midpoint(low, high);
        let (fits, more, longer) = wake(middle)?;
        if fits {
            (low, woken, text) = (middle, more, longer);
        } else {
            high = middle;
        }
    }
    Ok((woken, text))
}
