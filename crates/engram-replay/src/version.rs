use std::error::Error;
use std::fmt;
use std::str::FromStr;

use crate::recording::Piece;

/// One way to remember, with all its settings.
#[derive(Debug, Clone, PartialEq)]
pub struct Version {
    /// What the results are filed under.
    pub name: String,
    /// How it works.
    pub kind: Kind,
    /// How steeply the probability rises with similarity.
    pub slope: f64,
    /// The similarity at which the probability is one half.
    pub middle: f64,
    /// How much tokens count when choosing: by probability ÷ tokens^thrift.
    pub thrift: f64,
    /// Traces with a lower probability stay out.
    pub least: f64,
    /// Whether gists cost nothing, to see what paying for them does.
    pub free_gists: bool,
    /// Whether a detail that is told again, and that the memory still has, is
    /// recognized instead of stored a second time.
    pub once: bool,
    /// Whether a message is kept as one text with everything in it, found by the
    /// message itself, and shown or dropped as a whole.
    pub whole: bool,
}

/// How a version remembers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// Details ranked by similarity alone. Nothing fades.
    Plain,
    /// The `acton-engram` crate.
    Engram {
        /// The most associations that waking crosses.
        hops: u8,
        /// The most of its waking that a trace passes on.
        passed_on: f64,
        /// The strength of a new association inside an engram.
        link: f64,
        /// What use adds to an association. 0 associates nothing by use.
        boost: f64,
        /// How much strength matters to waking.
        ease: f64,
        /// How long a trace lasts, or nothing if traces don't fade.
        trace_fade: Option<f64>,
        /// How long an association lasts, or nothing if none fade.
        link_fade: Option<f64>,
        /// Whether everything that wakes earns full credit.
        full_credit: bool,
        /// How many of the best matches a match is judged against, their usual
        /// similarity, and its usual spread.
        rivals: (u16, f64, f64),
        /// The slope and the middle for situations.
        situations: (f64, f64),
        /// How much a trace learns from being used.
        learned: f64,
        /// How much a new detail matters for the message that it formed after.
        formed: f64,
        /// The most tokens that all the words may cost together, as a share of
        /// what the details of the whole conversation cost.
        room: Option<f64>,
    },
    /// The same associations in a graph that never fades.
    Graph {
        /// The chance to go on along a link.
        go_on: f64,
    },
    /// `SurrealDB`'s recipe.
    Recipe {
        /// The days in which strength halves, or nothing if it doesn't.
        half_life: Option<f64>,
    },
}

/// The error for a version that can't be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadVersion {
    text: String,
}

impl fmt::Display for BadVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "can't read the version {:?}; write a name, one of plain, engram, graph or recipe, \
             and then settings such as slope=5.9 and hops=1",
            self.text
        )
    }
}

impl Error for BadVersion {}

impl FromStr for Version {
    type Err = BadVersion;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        read(text).ok_or_else(|| BadVersion {
            text: text.to_owned(),
        })
    }
}

/// Reads a version. Every setting has to be known and used, so that a typing
/// mistake can't go unnoticed.
fn read(text: &str) -> Option<Version> {
    let mut words = text.split_whitespace();
    let name = words.next()?.to_owned();
    let kind = words.next()?;
    let mut settings = Settings(
        words
            .map(|word| {
                let (key, value) = word.split_once('=')?;
                Some((key, value.parse().ok()?))
            })
            .collect::<Option<_>>()?,
    );
    let slope = settings.take("slope")?;
    let middle = settings.take("middle")?;
    let kind = match kind {
        "plain" => Kind::Plain,
        "graph" => Kind::Graph {
            go_on: settings.take("go_on")?,
        },
        "recipe" => Kind::Recipe {
            half_life: settings.take("half_life"),
        },
        "engram" => Kind::Engram {
            hops: match settings.take("hops") {
                None | Some(0.0) => 0,
                Some(1.0) => 1,
                Some(2.0) => 2,
                Some(_) => return None,
            },
            passed_on: settings.take("passed_on").unwrap_or(0.5),
            link: settings.take("link").unwrap_or(0.5),
            boost: settings.take("boost").unwrap_or(0.0),
            ease: settings.take("ease").unwrap_or(0.0),
            trace_fade: settings.take("trace_fade"),
            link_fade: settings.take("link_fade"),
            full_credit: settings.take("full_credit").is_some(),
            rivals: match settings.take("rivals") {
                None => (0, 0.0, 1.0),
                Some(50.0) => (50, settings.take("usual")?, settings.take("spread")?),
                Some(_) => return None,
            },
            situations: (
                settings.take("situation_slope").unwrap_or(slope),
                settings.take("situation_middle").unwrap_or(middle),
            ),
            learned: settings.take("learned").unwrap_or(0.0),
            formed: settings.take("formed").unwrap_or(0.0),
            room: settings.take("room"),
        },
        _ => return None,
    };
    let version = Version {
        name,
        kind,
        slope,
        middle,
        thrift: settings.take("thrift").unwrap_or(1.0),
        least: settings.take("least").unwrap_or(0.001),
        free_gists: settings.take("free_gists").is_some(),
        once: settings.take("once").is_some(),
        whole: settings.take("whole").is_some(),
    };
    let a_list = matches!(version.kind, Kind::Plain | Kind::Recipe { .. });
    if version.whole && (version.once || !a_list) {
        return None;
    }
    settings.0.is_empty().then_some(version)
}

struct Settings<'text>(Vec<(&'text str, f64)>);

impl Settings<'_> {
    fn take(&mut self, key: &str) -> Option<f64> {
        let place = self.0.iter().position(|(name, _)| *name == key)?;
        Some(self.0.swap_remove(place).1)
    }
}

impl Version {
    /// The probability that something this similar to the cue is needed.
    #[must_use]
    pub fn probability(&self, similarity: f64) -> f64 {
        1.0 / (1.0 + (-self.slope * (similarity - self.middle)).exp())
    }

    /// The gist, at the price this version pays for it.
    pub(crate) const fn gist(&self, gist: Piece) -> Piece {
        let tokens = if self.free_gists { 0 } else { gist.tokens };
        Piece { tokens, ..gist }
    }
}

#[cfg(test)]
mod tests {
    use super::{Kind, Version};

    #[test]
    fn version_with_an_unknown_setting_is_refused() {
        let good = "search plain slope=5 middle=1";
        assert!(good.parse::<Version>().is_ok_and(|v| v.kind == Kind::Plain));
        assert!(
            "whole engram slope=5 middle=1 hops=0"
                .parse::<Version>()
                .is_ok()
        );
        assert!(format!("{good} hop=1").parse::<Version>().is_err());
        assert!("search plain slope=5".parse::<Version>().is_err());
    }

    #[test]
    fn only_a_list_can_keep_whole_messages() {
        let whole =
            |kind: &str| format!("whole {kind} slope=5 middle=1 whole=1").parse::<Version>();
        assert!(whole("plain").is_ok_and(|version| version.whole));
        assert!(whole("recipe").is_ok_and(|version| version.whole));
        assert!(whole("engram").is_err());
        assert!(whole("plain once=1").is_err());
        assert!(whole("graph go_on=0.5").is_err());
    }
}
