use std::fmt;

/// Which pieces of a topic its questions need.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pattern {
    /// Three pieces in ten are useful, forever.
    Lasting,
    /// Three pieces in ten are useful, and each stops being useful at a random
    /// moment, after 300 messages on average.
    Changing,
    /// Newer pieces are needed more. The chance falls by about 63% every 150
    /// messages.
    Recent,
    /// Every piece is as likely to be needed as any other.
    Even,
    /// Like [`Pattern::Changing`], but three pieces in a hundred are critical.
    /// They get the highest viscosity and are needed rarely, for one question
    /// in ten, while their topic keeps coming up without needing them.
    Critical,
}

impl Pattern {
    /// Every pattern.
    pub const ALL: [Self; 5] = [
        Self::Lasting,
        Self::Changing,
        Self::Recent,
        Self::Even,
        Self::Critical,
    ];
}

impl fmt::Display for Pattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Lasting => "lasting",
            Self::Changing => "changing",
            Self::Recent => "recent",
            Self::Even => "even",
            Self::Critical => "critical",
        })
    }
}
