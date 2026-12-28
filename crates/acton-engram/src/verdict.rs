use crate::types::{Credit, MissedChance, Probability};

/// What a woken trace turned out to be worth.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Verdict {
    /// Nobody checked. The trace earns credit equal to its probability.
    #[default]
    Unchecked,
    /// The answer was checked, and the trace helped this much.
    Used(Credit),
    /// The answer was checked, and the trace had this much of a chance to help
    /// and didn't.
    Unused(MissedChance),
}

impl Verdict {
    /// Returns the credit that a trace with this verdict earns.
    pub(crate) fn credit(self, probability: Probability) -> Credit {
        match self {
            Self::Unchecked => Credit::from(probability),
            Self::Used(credit) => credit,
            Self::Unused(_) => Credit::NONE,
        }
    }

    /// Returns the chance that a trace with this verdict missed.
    pub(crate) const fn missed(self) -> MissedChance {
        match self {
            Self::Unchecked | Self::Used(_) => MissedChance::NONE,
            Self::Unused(missed) => missed,
        }
    }
}
