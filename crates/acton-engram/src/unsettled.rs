use alloc::boxed::Box;
use core::fmt;

use crate::error::MemoryError;
use crate::woken::Woken;

/// The error for a [`Woken`] that couldn't be settled. It gives the woken
/// traces back, so that they can still be settled once the cause is fixed.
#[derive(Debug, PartialEq)]
pub struct Unsettled(Box<(MemoryError, Woken)>);

impl Unsettled {
    pub(crate) fn new(error: MemoryError, woken: Woken) -> Self {
        Self(Box::new((error, woken)))
    }

    /// Returns why nothing was settled.
    #[must_use]
    pub const fn error(&self) -> &MemoryError {
        &self.0.0
    }

    /// Gives back what woke.
    pub fn into_woken(self) -> Woken {
        self.0.1
    }
}

impl fmt::Display for Unsettled {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "couldn't settle what woke: {}", self.error())
    }
}

impl core::error::Error for Unsettled {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        Some(self.error())
    }
}
