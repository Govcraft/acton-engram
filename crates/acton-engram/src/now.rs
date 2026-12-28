use core::fmt;

use crate::types::{Activity, Time};

/// The moment of a call, read from the caller's two clocks.
///
/// Neither may go back from one call to the next. Both may stand still.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Now {
    /// The real time. New IDs and end dates go by it.
    pub time: Time,
    /// How much has happened. Fading goes by it.
    pub activity: Activity,
}

impl Now {
    /// Joins the readings of the two clocks.
    #[must_use]
    pub const fn new(time: Time, activity: Activity) -> Self {
        Self { time, activity }
    }
}

impl fmt::Display for Now {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} and activity {}", self.time, self.activity)
    }
}
