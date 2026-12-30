use core::fmt;

use crate::types::{Activity, Time};

/// Why a detail fell silent, and since when.
///
/// The first two reasons go by different clocks. Between two calls, time is taken to
/// pass before activity goes up, so end dates come first in the order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub enum FadeReason {
    /// It reached the date it stopped being true.
    EndDate {
        /// That date.
        at: Time,
    },
    /// Its strength fell to the floor.
    TooFaint {
        /// The activity at which it did.
        at: Activity,
    },
    /// The memory was to become smaller, and this detail was among those that
    /// would have become too faint first.
    NoRoom {
        /// The activity at which the memory was made smaller.
        at: Activity,
    },
}

impl fmt::Display for FadeReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EndDate { at } => write!(f, "reached its end date, {at}"),
            Self::TooFaint { at } => write!(f, "became too faint at activity {at}"),
            Self::NoRoom { at } => write!(f, "had to make room at activity {at}"),
        }
    }
}
