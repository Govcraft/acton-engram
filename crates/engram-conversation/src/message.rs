use core::fmt;

use crate::pieces::pieces;

/// Something that someone said, split into pieces that can be forgotten one by
/// one.
///
/// ```
/// use engram_conversation::Message;
///
/// let message = Message::new("Ana", "I saw Dr. Lee. She's moving to Oslo!")?;
/// assert_eq!(message.pieces(), ["I saw Dr. Lee.", "She's moving to Oslo!"]);
/// assert_eq!(message.texts()[1], "Ana: I saw Dr. Lee.");
/// # Ok::<(), engram_conversation::InvalidMessage>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    speaker: String,
    pieces: Vec<String>,
}

/// The error for a message without words, or without a speaker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum InvalidMessage {
    /// The text is empty or only whitespace.
    NoText,
    /// The speaker's name is empty or only whitespace.
    NoSpeaker,
}

impl fmt::Display for InvalidMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NoText => "the message is blank; there is nothing to remember, so leave it out",
            Self::NoSpeaker => {
                "the speaker's name is blank; give each speaker a name, such as \"User\""
            }
        })
    }
}

impl core::error::Error for InvalidMessage {}

impl Message {
    /// Splits what `speaker` said.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidMessage`] if the name or the text is blank.
    pub fn new(speaker: &str, text: &str) -> Result<Self, InvalidMessage> {
        let speaker = speaker.trim();
        if speaker.is_empty() {
            return Err(InvalidMessage::NoSpeaker);
        }
        let pieces = pieces(text);
        if pieces.is_empty() {
            return Err(InvalidMessage::NoText);
        }
        Ok(Self {
            speaker: speaker.to_owned(),
            pieces,
        })
    }

    /// Returns who said it.
    #[must_use]
    pub const fn speaker(&self) -> &str {
        self.speaker.as_str()
    }

    /// Returns the pieces, in order. Count the tokens of each of these.
    #[must_use]
    pub const fn pieces(&self) -> &[String] {
        self.pieces.as_slice()
    }

    /// Returns the texts to embed: the whole message first, and then each piece.
    /// All start with the speaker's name.
    #[must_use]
    pub fn texts(&self) -> Vec<String> {
        core::iter::once(self.pieces.join(" "))
            .chain(self.pieces.iter().cloned())
            .map(|text| format!("{}: {text}", self.speaker))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_messages_are_refused() {
        assert_eq!(Message::new("Ana", " \n"), Err(InvalidMessage::NoText));
        assert_eq!(Message::new(" ", "Hi!"), Err(InvalidMessage::NoSpeaker));
    }

    #[test]
    fn the_whole_message_is_embedded_first() -> Result<(), InvalidMessage> {
        let message = Message::new(" Ana ", "Hi  Mel!\nIt rained.")?;
        assert_eq!(message.speaker(), "Ana");
        assert_eq!(
            message.texts(),
            ["Ana: Hi Mel! It rained.", "Ana: Hi Mel!", "Ana: It rained."]
        );
        Ok(())
    }
}
