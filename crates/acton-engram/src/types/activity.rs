use core::cmp::Ordering;
use core::fmt;

/// A reading of how much has happened, on a scale the caller chooses.
///
/// Traces fade as activity goes up, not as real time passes. A project that
/// nobody touches for a month then forgets nothing. One unit can be a message,
/// a token, a new memory or a mix of them. The memory only compares readings,
/// so it works the same for all of these. To fade with real time instead, pass
/// the time here too.
///
/// The same type holds a reading and an amount between two readings.
#[derive(Debug, Clone, Copy)]
pub struct Activity(f64);

/// The error for an activity that is negative or not finite.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InvalidActivity {
    /// The rejected value.
    pub value: f64,
}

impl fmt::Display for InvalidActivity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "activity {} is invalid; it must be a finite number that is at least 0",
            self.value
        )
    }
}

impl core::error::Error for InvalidActivity {}

impl Activity {
    /// No activity.
    pub const NONE: Self = Self(0.0);

    /// The highest valid reading.
    pub const MAX: Self = Self(f64::MAX);

    /// Makes an activity.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidActivity`] if the value isn't finite and at least 0.
    pub fn new(value: f64) -> Result<Self, InvalidActivity> {
        if value.is_finite() && value >= 0.0 {
            // Adding 0 turns -0 into 0, so that equal activities compare equal.
            Ok(Self(value + 0.0))
        } else {
            Err(InvalidActivity { value })
        }
    }

    /// Returns the value.
    #[must_use]
    pub const fn as_f64(self) -> f64 {
        self.0
    }

    /// Returns how much has happened since `earlier`, or [`Activity::NONE`] if
    /// this isn't after it.
    #[must_use]
    pub fn since(self, earlier: Self) -> Self {
        Self((self.0 - earlier.0).max(0.0))
    }

    /// Returns the reading once `more` has happened, stopping at
    /// [`Activity::MAX`].
    #[must_use]
    pub fn after(self, more: Self) -> Self {
        Self((self.0 + more.0).min(Self::MAX.0))
    }

    /// Multiplies by a factor that must be at least 0, stopping at
    /// [`Activity::MAX`].
    pub(crate) fn times(self, factor: f64) -> Self {
        Self((self.0 * factor).min(Self::MAX.0))
    }
}

impl PartialEq for Activity {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Activity {}

impl PartialOrd for Activity {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Activity {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}

impl fmt::Display for Activity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl TryFrom<f64> for Activity {
    type Error = InvalidActivity;

    fn try_from(value: f64) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negative_or_infinite_activity_is_rejected() {
        for value in [-0.001, f64::INFINITY, f64::NAN] {
            assert!(Activity::new(value).is_err(), "{value} was accepted");
        }
        assert_eq!(Activity::new(-0.0), Ok(Activity::NONE));
    }

    #[test]
    fn activity_never_leaves_its_range() {
        assert_eq!(Activity::MAX.after(Activity::MAX), Activity::MAX);
        assert_eq!(Activity::MAX.times(2.0), Activity::MAX);
        assert_eq!(Activity::NONE.since(Activity::MAX), Activity::NONE);
    }
}
