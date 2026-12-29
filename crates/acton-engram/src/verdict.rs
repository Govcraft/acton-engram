use crate::saving::{InvalidSave, Reader, Writer, impossible};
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

/// Says which verdict was written.
const UNCHECKED: u8 = 0;
const USED: u8 = 1;
const UNUSED: u8 = 2;

impl Verdict {
    pub(crate) fn write(self, writer: &mut Writer) {
        match self {
            Self::Unchecked => writer.u8(UNCHECKED),
            Self::Used(credit) => {
                writer.u8(USED);
                writer.f64(credit.as_f64());
            }
            Self::Unused(missed) => {
                writer.u8(UNUSED);
                writer.f64(missed.as_f64());
            }
        }
    }

    pub(crate) fn read(reader: &mut Reader<'_>) -> Result<Self, InvalidSave> {
        match reader.u8()? {
            UNCHECKED => Ok(Self::Unchecked),
            USED => Credit::new(reader.f64()?)
                .map(Self::Used)
                .map_err(|_| impossible("a credit is out of range")),
            UNUSED => MissedChance::new(reader.f64()?)
                .map(Self::Unused)
                .map_err(|_| impossible("a missed chance is out of range")),
            _ => Err(impossible("a verdict is of no known kind")),
        }
    }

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
