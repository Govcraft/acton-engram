use std::error::Error;
use std::fmt;

/// The length of every embedding in a history.
pub const DIMENSIONS: usize = 256;

/// What one person typed over many sessions.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct History {
    /// The messages, oldest first.
    pub messages: Vec<Message>,
}

/// One message.
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    /// The tokens of all conversations so far.
    pub activity: f64,
    /// The message without the details that it needs.
    pub cue: Vec<f32>,
    /// The details in it. Those from an earlier session come first.
    pub details: Vec<Detail>,
}

/// A detail as this message says it.
#[derive(Debug, Clone, PartialEq)]
pub struct Detail {
    /// Which detail of this person it is.
    pub place: usize,
    /// Whether an earlier session had it, so a memory could have supplied it.
    pub needed: bool,
    /// The tokens of its phrase.
    pub tokens: u32,
    /// The phrase around it.
    pub phrase: Vec<f32>,
}

/// The error for a history file that doesn't have the expected form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BadHistory {
    /// The line that can't be used, counted from 1.
    pub line: usize,
}

impl fmt::Display for BadHistory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "line {} of the events doesn't have the expected form, or names a vector that \
             isn't there; write both files again with the `replay-files` step",
            self.line
        )
    }
}

impl Error for BadHistory {}

/// Reads histories from the events and vectors that the script wrote.
///
/// `U` starts a person, `M` a message with its activity and cue, `N` a needed
/// detail and `F` a first one, each with its place, tokens and phrase.
///
/// # Errors
///
/// Returns [`BadHistory`] with the first line that can't be used.
pub fn read(events: &str, vectors: &[f32]) -> Result<Vec<History>, BadHistory> {
    let mut people: Vec<History> = Vec::new();
    for (number, line) in (1..).zip(events.lines()) {
        add(&mut people, line, vectors).ok_or(BadHistory { line: number })?;
    }
    Ok(people)
}

fn add(people: &mut Vec<History>, line: &str, vectors: &[f32]) -> Option<()> {
    let vector = |row: &str| {
        let start = row.parse::<usize>().ok()?.checked_mul(DIMENSIONS)?;
        let end = start.checked_add(DIMENSIONS)?;
        vectors.get(start..end).map(<[f32]>::to_vec)
    };
    let fields: Vec<&str> = line.split(' ').collect();
    match fields.as_slice() {
        ["U"] => people.push(History::default()),
        ["M", activity, cue] => people.last_mut()?.messages.push(Message {
            activity: activity.parse().ok()?,
            cue: vector(cue)?,
            details: Vec::new(),
        }),
        [kind @ ("N" | "F"), place, tokens, phrase] => {
            let message = people.last_mut()?.messages.last_mut()?;
            message.details.push(Detail {
                place: place.parse().ok()?,
                needed: *kind == "N",
                tokens: tokens.parse().ok()?,
                phrase: vector(phrase)?,
            });
        }
        _ => return None,
    }
    Some(())
}
