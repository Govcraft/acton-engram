use crate::new_trace::NewTrace;
use crate::types::Time;

/// A detail of a [`NewEngram`](crate::NewEngram): a trace that can also have an
/// end date.
///
/// Any [`NewTrace`] becomes a detail by itself. [`NewTrace::until`] makes one
/// that ends.
#[derive(Debug, Clone, PartialEq)]
pub struct NewDetail {
    trace: NewTrace,
    ends_at: Option<Time>,
}

impl NewDetail {
    pub(crate) const fn ending(trace: NewTrace, ends_at: Time) -> Self {
        Self {
            trace,
            ends_at: Some(ends_at),
        }
    }

    /// Returns the trace.
    #[must_use]
    pub const fn trace(&self) -> &NewTrace {
        &self.trace
    }

    /// Returns when the detail stops being true, if that is known.
    #[must_use]
    pub const fn ends_at(&self) -> Option<Time> {
        self.ends_at
    }

    pub(crate) fn into_parts(self) -> (NewTrace, Option<Time>) {
        (self.trace, self.ends_at)
    }
}

impl From<NewTrace> for NewDetail {
    fn from(trace: NewTrace) -> Self {
        Self {
            trace,
            ends_at: None,
        }
    }
}
