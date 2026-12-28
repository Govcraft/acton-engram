use core::fmt;
use core::time::Duration;

/// A moment, in milliseconds since the Unix epoch.
///
/// The crate never reads a clock. Every call that depends on time takes one of
/// these from the caller. The latest valid time is the latest one a `UUIDv7`
/// can hold, which is in the year 10889.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Time(u64);

/// The error for a time that a `UUIDv7` can't hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidTime {
    /// The rejected number of milliseconds.
    pub unix_millis: u64,
}

impl fmt::Display for InvalidTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "time {} ms is too late; it must be at most {} ms after the Unix epoch, so check that it isn't in microseconds",
            self.unix_millis,
            Time::MAX.0
        )
    }
}

impl core::error::Error for InvalidTime {}

impl Time {
    /// The Unix epoch, which no valid time is before.
    pub(crate) const START: Self = Self(0);

    /// The latest valid time.
    pub const MAX: Self = Self((1 << 48) - 1);

    /// Makes a time from milliseconds since the Unix epoch.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidTime`] if the time is later than [`Time::MAX`].
    pub const fn from_unix_millis(unix_millis: u64) -> Result<Self, InvalidTime> {
        if unix_millis > Self::MAX.0 {
            return Err(InvalidTime { unix_millis });
        }
        Ok(Self(unix_millis))
    }

    /// Returns the milliseconds since the Unix epoch.
    #[must_use]
    pub const fn as_unix_millis(self) -> u64 {
        self.0
    }

    /// Returns how long after `earlier` this is, or zero if it isn't after it.
    #[must_use]
    pub const fn since(self, earlier: Self) -> Duration {
        Duration::from_millis(self.0.saturating_sub(earlier.0))
    }

    /// Returns the first whole millisecond at least `wait` later, or
    /// [`Time::MAX`] if that is too late to hold.
    #[must_use]
    pub fn after(self, wait: Duration) -> Self {
        let millis = wait.as_nanos().div_ceil(1_000_000);
        u64::try_from(millis)
            .ok()
            .and_then(|millis| self.0.checked_add(millis))
            .map_or(Self::MAX, |later| Self(later.min(Self::MAX.0)))
    }
}

impl fmt::Display for Time {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ms", self.0)
    }
}

impl TryFrom<u64> for Time {
    type Error = InvalidTime;

    fn try_from(unix_millis: u64) -> Result<Self, Self::Error> {
        Self::from_unix_millis(unix_millis)
    }
}

impl From<Time> for u64 {
    fn from(time: Time) -> Self {
        time.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_later_than_a_uuid_can_hold_is_rejected() {
        let too_late = Time::MAX.as_unix_millis() + 1;
        assert_eq!(
            Time::from_unix_millis(too_late),
            Err(InvalidTime {
                unix_millis: too_late
            })
        );
        assert_eq!(
            Time::from_unix_millis(too_late - 1).map(Time::as_unix_millis),
            Ok(too_late - 1)
        );
    }

    #[test]
    fn after_rounds_a_part_of_a_millisecond_up() {
        assert_eq!(Time(10).after(Duration::from_nanos(1)), Time(11));
        assert_eq!(Time(10).after(Duration::from_millis(1)), Time(11));
        assert_eq!(Time(10).after(Duration::ZERO), Time(10));
    }

    #[test]
    fn after_stops_at_the_latest_time() {
        assert_eq!(Time(10).after(Duration::MAX), Time::MAX);
        assert_eq!(Time::MAX.after(Duration::from_millis(1)), Time::MAX);
    }

    #[test]
    fn since_a_later_time_is_zero() {
        assert_eq!(Time(5).since(Time(9)), Duration::ZERO);
        assert_eq!(Time(9).since(Time(5)), Duration::from_millis(4));
    }
}
