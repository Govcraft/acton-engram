use acton_engram::{Time, WokenEngram};

/// What stands for a speaker whose name was forgotten.
const NOBODY: &str = "Someone";

/// What woke of one message, ready to be shown to a model.
///
/// Make this from a [`WokenEngram`], or fill it in from anywhere else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recalled<'text> {
    /// When it was said.
    pub at: Time,
    /// Who said it, if that is still known.
    pub speaker: Option<&'text str>,
    /// The pieces that woke, in order, with their number. The first of a message
    /// is 1.
    pub pieces: Vec<(u16, &'text str)>,
    /// How many pieces the message had when it was said.
    pub of: u16,
}

impl<'text> From<&'text WokenEngram> for Recalled<'text> {
    fn from(engram: &'text WokenEngram) -> Self {
        let pieces: Vec<_> = engram
            .details
            .iter()
            .map(|detail| (detail.id().number().as_u16(), detail.text().as_str()))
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
/// ```
/// use acton_engram::Time;
/// use engram_conversation::{Recalled, show};
///
/// let recalled = Recalled {
///     at: Time::from_unix_millis(0)?,
///     speaker: Some("Ana"),
///     pieces: vec![(2, "She wore a hat."), (4, "We laughed!")],
///     of: 5,
/// };
/// assert_eq!(
///     show([recalled], |_| "1 January 1970".to_owned()),
///     "[1 January 1970]\nAna: … She wore a hat. … We laughed! …"
/// );
/// # Ok::<(), acton_engram::InvalidTime>(())
/// ```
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
    for (number, text) in &message.pieces {
        if *number != next {
            line.push_str(" …");
        }
        line.push(' ');
        line.push_str(text);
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
    use acton_engram::InvalidTime;

    #[test]
    fn a_date_is_written_once_and_empty_messages_are_left_out() -> Result<(), InvalidTime> {
        let recalled = |day, pieces: &[(u16, &'static str)], of| {
            Ok::<_, InvalidTime>(Recalled {
                at: Time::from_unix_millis(day)?,
                speaker: Some("Ana"),
                pieces: pieces.to_vec(),
                of,
            })
        };
        let messages = [
            recalled(1, &[(1, "Hi!"), (2, "It rained.")], 2)?,
            recalled(1, &[(1, "Bye.")], 3)?,
            recalled(2, &[], 4)?,
            Recalled {
                speaker: None,
                ..recalled(3, &[(3, "A hat.")], 3)?
            },
        ];
        assert_eq!(
            show(messages, |time| format!("day {}", time.as_unix_millis())),
            "[day 1]\nAna: Hi! It rained.\nAna: Bye. …\n[day 3]\nSomeone: … A hat."
        );
        assert_eq!(show(Vec::<Recalled<'_>>::new(), |_| String::new()), "");
        Ok(())
    }
}
