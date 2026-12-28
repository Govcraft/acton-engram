use alloc::vec::Vec;
use core::fmt;

use crate::new_detail::NewDetail;
use crate::new_trace::NewTrace;
use crate::settled::Settled;
use crate::types::EngramId;

/// A pattern worth remembering: a gist, and the details associated with it.
///
/// An engram is a pattern of associations, so it can't be made from one trace
/// alone. [`NewEngram::new`] asks for a gist and a first detail. Each detail
/// must make sense beside the gist, because the others may be gone.
#[derive(Debug, Clone, PartialEq)]
pub struct NewEngram {
    gist: NewTrace,
    details: Vec<NewDetail>,
    replaces: Option<EngramId>,
    alongside: Option<Settled>,
}

/// The error for more details than one engram can hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooManyDetails;

impl fmt::Display for TooManyDetails {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "an engram can have at most {} details; split this into several engrams",
            NewEngram::MOST_DETAILS
        )
    }
}

impl core::error::Error for TooManyDetails {}

impl NewEngram {
    /// The most details that one engram can hold. Every trace is associated
    /// with every other, so the number of associations grows with the square.
    pub const MOST_DETAILS: usize = 63;

    /// Joins a gist and its first detail.
    #[must_use]
    pub fn new(gist: NewTrace, detail: impl Into<NewDetail>) -> Self {
        Self {
            gist,
            details: [detail.into()].into(),
            replaces: None,
            alongside: None,
        }
    }

    /// Adds a detail.
    ///
    /// # Errors
    ///
    /// Returns [`TooManyDetails`] if there are already
    /// [`NewEngram::MOST_DETAILS`].
    pub fn with(mut self, detail: impl Into<NewDetail>) -> Result<Self, TooManyDetails> {
        if self.details.len() >= Self::MOST_DETAILS {
            return Err(TooManyDetails);
        }
        self.details.push(detail.into());
        Ok(self)
    }

    /// Names an older engram that this one replaces. The older one is removed
    /// when this one forms.
    #[must_use]
    pub fn replacing(mut self, old: EngramId) -> Self {
        self.replaces = Some(old);
        self
    }

    /// Associates this engram with what was just used.
    ///
    /// When it forms, its gist is linked to each trace that earned credit when
    /// a [`Woken`](crate::Woken) was settled, in proportion to that credit.
    #[must_use]
    pub fn alongside(mut self, settled: &Settled) -> Self {
        self.alongside = Some(settled.clone());
        self
    }

    /// Returns the gist.
    #[must_use]
    pub const fn gist(&self) -> &NewTrace {
        &self.gist
    }

    /// Returns the details, in order. There is at least one.
    #[must_use]
    pub const fn details(&self) -> &[NewDetail] {
        self.details.as_slice()
    }

    /// Returns the older engram that this one replaces, if any.
    #[must_use]
    pub const fn replaces(&self) -> Option<&EngramId> {
        self.replaces.as_ref()
    }

    pub(crate) const fn settled(&self) -> Option<&Settled> {
        self.alongside.as_ref()
    }

    /// Lists every trace, starting with the gist.
    pub(crate) fn traces(&self) -> impl Iterator<Item = &NewTrace> {
        core::iter::once(&self.gist).chain(self.details.iter().map(NewDetail::trace))
    }

    pub(crate) fn into_parts(self) -> (NewTrace, Vec<NewDetail>) {
        (self.gist, self.details)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Embedding, MemoryText, TokenCount, Viscosity};
    use alloc::boxed::Box;
    use alloc::vec;

    #[test]
    fn engram_holds_at_most_63_details() -> Result<(), Box<dyn core::error::Error>> {
        let trace = NewTrace::new(
            MemoryText::new("Ana is allergic to peanuts")?,
            Embedding::new(vec![1.0])?,
            TokenCount::new(6),
            Viscosity::NORMAL,
        );
        let mut engram = NewEngram::new(trace.clone(), trace.clone());
        for _ in 1..NewEngram::MOST_DETAILS {
            engram = engram.with(trace.clone())?;
        }
        assert_eq!(engram.details().len(), 63);
        assert_eq!(engram.with(trace), Err(TooManyDetails));
        Ok(())
    }
}
