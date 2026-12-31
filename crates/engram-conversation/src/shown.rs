use acton_engram::{Probability, Time, TraceId, WokenEngram};

/// What stands for a speaker whose name was forgotten.
const NOBODY: &str = "Someone";

/// What woke of one message, ready to be shown to a model.
///
/// Make this from a [`WokenEngram`], or fill it in from anywhere else.
#[derive(Debug, Clone, PartialEq)]
pub struct Recalled<'text> {
    /// When it was said.
    pub at: Time,
    /// Who said it, if that is still known.
    pub speaker: Option<&'text str>,
    /// The pieces that woke, in order.
    pub pieces: Vec<RecalledPiece<'text>>,
    /// How many pieces the message had when it was said.
    pub of: u16,
}

/// One piece that woke.
#[derive(Debug, Clone, PartialEq)]
pub struct RecalledPiece<'text> {
    /// Which trace it is. Its number says where it was in the message, and the
    /// first is 1.
    pub id: TraceId,
    /// What it says.
    pub text: &'text str,
    /// How likely it was to be needed.
    pub probability: Probability,
}

impl<'text> From<&'text WokenEngram> for Recalled<'text> {
    fn from(engram: &'text WokenEngram) -> Self {
        let pieces: Vec<_> = engram
            .details
            .iter()
            .map(|detail| RecalledPiece {
                id: detail.id().clone(),
                text: detail.text().as_str(),
                probability: detail.probability(),
            })
            .collect();
        let awake = u16::try_from(pieces.len()).unwrap_or(u16::MAX);
        Self {
            at: engram.formed_at,
            speaker: engram.gist.as_ref().map(|gist| gist.text().as_str()),
            pieces,
            of: awake
                .saturating_add(engram.silent)
                .saturating_add(engram.left_out),
        }
    }
}

/// Writes what woke as the model should read it, with "…" where something is
/// missing.
///
/// Pass the messages with the oldest first, as
/// [`Woken::engrams`](acton_engram::Woken::engrams) has them. `date` writes when
/// something was said, in whatever way and time zone fits the reader. A date is
/// only written when it differs from the one before. A message of which nothing
/// but the speaker woke is left out.
///
/// To keep the text within a budget, use [`Recollection::fit`] instead.
///
/// [`Recollection::fit`]: crate::Recollection::fit
pub fn show<'text>(
    messages: impl IntoIterator<Item = impl Into<Recalled<'text>>>,
    date: impl Fn(Time) -> String,
) -> String {
    let mut lines = Vec::new();
    let mut last = None;
    for message in messages {
        let message: Recalled<'_> = message.into();
        if message.pieces.is_empty() {
            continue;
        }
        let date = date(message.at);
        if last.as_ref() != Some(&date) {
            lines.push(format!("[{date}]"));
            last = Some(date);
        }
        lines.push(line(&message));
    }
    lines.join("\n")
}

fn line(message: &Recalled<'_>) -> String {
    let mut line = format!("{}:", message.speaker.unwrap_or(NOBODY));
    let mut next = 1;
    for piece in &message.pieces {
        let number = piece.id.number().as_u16();
        if number != next {
            line.push_str(" …");
        }
        line.push(' ');
        line.push_str(piece.text);
        next = number.saturating_add(1);
    }
    if next <= message.of {
        line.push_str(" …");
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;
    use acton_engram::{EngramId, RandomBytes, TraceNumber};
    use std::error::Error;

    fn recalled(
        day: u64,
        pieces: &[(u16, &'static str)],
        of: u16,
    ) -> Result<Recalled<'static>, Box<dyn Error>> {
        let at = Time::from_unix_millis(day)?;
        let engram = EngramId::new(at, RandomBytes::new([0; 10]))?;
        let pieces = pieces.iter().map(|(number, text)| RecalledPiece {
            id: TraceId::new(engram.clone(), TraceNumber::new(*number)),
            text,
            probability: Probability::ZERO,
        });
        Ok(Recalled {
            at,
            speaker: Some("Ana"),
            pieces: pieces.collect(),
            of,
        })
    }

    fn shown(messages: Vec<Recalled<'_>>) -> String {
        show(messages, |time| format!("day {}", time.as_unix_millis()))
    }

    #[test]
    fn what_is_missing_leaves_a_mark() -> Result<(), Box<dyn Error>> {
        let some = recalled(1, &[(2, "She wore a hat."), (5, "We laughed!")], 6)?;
        assert_eq!(
            shown(vec![some]),
            "[day 1]\nAna: … She wore a hat. … We laughed! …"
        );
        let all = recalled(1, &[(1, "Hi!"), (2, "It rained.")], 2)?;
        assert_eq!(shown(vec![all]), "[day 1]\nAna: Hi! It rained.");
        Ok(())
    }

    #[test]
    fn a_date_is_written_once_and_empty_messages_are_left_out() -> Result<(), Box<dyn Error>> {
        let messages = vec![
            recalled(1, &[(1, "Hi!")], 1)?,
            recalled(1, &[(1, "Bye.")], 1)?,
            recalled(2, &[], 4)?,
            Recalled {
                speaker: None,
                ..recalled(3, &[(1, "A hat.")], 1)?
            },
        ];
        assert_eq!(
            shown(messages),
            "[day 1]\nAna: Hi!\nAna: Bye.\n[day 3]\nSomeone: A hat."
        );
        assert_eq!(shown(Vec::new()), "");
        Ok(())
    }
}
