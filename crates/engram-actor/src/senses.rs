//! What the memory itself never reads: the time, and random bytes.

use std::fmt;

use acton_engram::{RandomBytes, Time};

/// Tells the real time.
///
/// It may go back, as computers correct their clocks. The actor then stays at
/// the latest time it has seen until the clock catches up.
pub trait WallClock: fmt::Debug + Send + Sync {
    /// Returns the time now.
    fn time(&self) -> Time;
}

/// Draws random bytes, which make IDs unique.
pub trait Randomness: fmt::Debug + Send + Sync {
    /// Draws ten new bytes.
    ///
    /// # Errors
    ///
    /// Returns [`NoRandomness`] if there are none to be had.
    fn draw(&self) -> Result<RandomBytes, NoRandomness>;
}

/// The error for a source of random bytes that gave none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoRandomness;

impl fmt::Display for NoRandomness {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the source of random bytes gave none; nothing was recorded, so try again")
    }
}

impl std::error::Error for NoRandomness {}

/// The computer's own clock.
#[derive(Debug, Clone, Copy, Default)]
pub struct ComputerClock;

impl WallClock for ComputerClock {
    fn time(&self) -> Time {
        let since_epoch = std::time::UNIX_EPOCH.elapsed().unwrap_or_default();
        u64::try_from(since_epoch.as_millis())
            .ok()
            .and_then(|millis| Time::from_unix_millis(millis).ok())
            .unwrap_or(Time::MAX)
    }
}

/// The operating system's random bytes.
#[derive(Debug, Clone, Copy, Default)]
pub struct ComputerRandomness;

impl Randomness for ComputerRandomness {
    fn draw(&self) -> Result<RandomBytes, NoRandomness> {
        let mut bytes = [0; RandomBytes::LEN];
        getrandom::fill(&mut bytes).map_err(|_| NoRandomness)?;
        Ok(RandomBytes::new(bytes))
    }
}
