use std::collections::BTreeMap;

use acton_engram::{Time, TokenCount, TraceId};

use crate::shown::{Recalled, show};

/// What woke, as text that fits a budget with its dates and names, and which
/// details it shows.
///
/// Keep it until there is an answer, for [`Listener::verdicts`] or
/// [`Listener::judge`].
///
/// [`Listener::verdicts`]: crate::Listener::verdicts
/// [`Listener::judge`]: crate::Listener::judge
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recollection {
    text: String,
    shown: BTreeMap<TraceId, String>,
    left_out: Vec<TraceId>,
}

impl Recollection {
    /// Writes as much of what woke as fits, the likeliest details first.
    ///
    /// The memory only knows what its details cost, and the dates, names and "…"
    /// cost tokens too. So wake with the whole budget, and pass it all here. What
    /// is least likely to be needed is left out until the rest fits. `count` says
    /// how many tokens a text has, and `date` writes a time in words, as in
    /// [`show`].
    pub fn fit<'text>(
        messages: impl IntoIterator<Item = impl Into<Recalled<'text>>>,
        budget: TokenCount,
        count: impl Fn(&str) -> TokenCount,
        date: impl Fn(Time) -> String,
    ) -> Self {
        let messages: Vec<Recalled<'text>> = messages.into_iter().map(Into::into).collect();
        let mut ranked: Vec<_> = messages.iter().flat_map(|one| &one.pieces).collect();
        // Of two that are as likely, the older one comes first.
        ranked.sort_by(|a, b| {
            let likelier = b.probability.as_f64().total_cmp(&a.probability.as_f64());
            likelier.then_with(|| a.id.cmp(&b.id))
        });
        let ranks: BTreeMap<_, _> = ranked.iter().map(|one| &one.id).zip(0..).collect();
        let write = |most: usize| {
            let some = messages.iter().map(|message| Recalled {
                pieces: message
                    .pieces
                    .iter()
                    .filter(|piece| ranks.get(&piece.id).is_some_and(|rank| *rank < most))
                    .cloned()
                    .collect(),
                ..message.clone()
            });
            let text = show(some, &date);
            (text.is_empty() || count(&text) <= budget).then_some(text)
        };

        // `low` fits, and one more than `high` doesn't. One more detail can make the
        // text shorter, when it closes a gap, so this can miss the very best. What
        // it finds does fit.
        let (mut low, mut high) = (0, ranked.len());
        let mut text = write(high);
        if text.is_some() {
            low = high;
        }
        while low < high {
            let middle = (low + high).div_ceil(2);
            match write(middle) {
                Some(longer) => (low, text) = (middle, Some(longer)),
                None => high = middle - 1,
            }
        }
        let (shown, left_out) = ranked.split_at(low);
        Self {
            text: text.unwrap_or_default(),
            shown: shown
                .iter()
                .map(|piece| (piece.id.clone(), piece.text.to_owned()))
                .collect(),
            left_out: left_out.iter().map(|piece| piece.id.clone()).collect(),
        }
    }

    /// Returns the text, to show to a model. It is empty if nothing fits.
    #[must_use]
    pub const fn text(&self) -> &str {
        self.text.as_str()
    }

    /// Lists the details that the text shows, with their words.
    pub fn shown(&self) -> impl Iterator<Item = (&TraceId, &str)> {
        self.shown.iter().map(|(id, text)| (id, text.as_str()))
    }

    /// Lists the details that woke but didn't fit. The model never saw them, so
    /// they can't have helped.
    #[must_use]
    pub const fn left_out(&self) -> &[TraceId] {
        self.left_out.as_slice()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shown::RecalledPiece;
    use crate::{Listener, Message};
    use acton_engram::{
        Credit, Embedding, EngramId, Probability, RandomBytes, TraceNumber, Verdict,
    };
    use std::error::Error;

    /// Three pieces of one message, of which the middle one is the likeliest.
    fn recalled() -> Result<Recalled<'static>, Box<dyn Error>> {
        let at = Time::from_unix_millis(0)?;
        let engram = EngramId::new(at, RandomBytes::new([0; 10]))?;
        let pieces = [
            (1, "It rained.", 0.2),
            (2, "Lee wore a hat.", 0.9),
            (3, "We laughed!", 0.4),
        ];
        let pieces = pieces.into_iter().map(|(number, text, probability)| {
            Ok(RecalledPiece {
                id: TraceId::new(engram.clone(), TraceNumber::new(number)),
                text,
                probability: Probability::new(probability)?,
            })
        });
        Ok(Recalled {
            at,
            speaker: Some("Ana"),
            pieces: pieces.collect::<Result<_, Box<dyn Error>>>()?,
            of: 3,
        })
    }

    fn within(budget: u32) -> Result<Recollection, Box<dyn Error>> {
        let count = |text: &str| {
            TokenCount::new(u32::try_from(text.split_whitespace().count()).unwrap_or(u32::MAX))
        };
        let budget = TokenCount::new(budget);
        Ok(Recollection::fit([recalled()?], budget, count, |_| {
            "today".to_owned()
        }))
    }

    #[test]
    fn the_unlikeliest_details_are_left_out_first() -> Result<(), Box<dyn Error>> {
        let expected = [
            (
                10,
                "[today]\nAna: It rained. Lee wore a hat. We laughed!",
                0,
            ),
            (9, "[today]\nAna: … Lee wore a hat. We laughed!", 1),
            (8, "[today]\nAna: … Lee wore a hat. …", 2),
            (7, "", 3),
            (0, "", 3),
        ];
        for (budget, text, left_out) in expected {
            let recollection = within(budget)?;
            assert_eq!(recollection.text(), text, "{budget} tokens");
            assert_eq!(recollection.left_out().len(), left_out);
            assert_eq!(recollection.shown().count(), 3 - left_out);
        }
        Ok(())
    }

    #[test]
    fn only_what_was_shown_can_have_helped() -> Result<(), Box<dyn Error>> {
        let mut listener = Listener::new();
        let message = Message::new("Ana", "It rained. Lee wore a hat. We laughed!")?;
        let embeddings = vec![Embedding::new(vec![1.0])?; 4];
        listener.hear(&message, &embeddings, &[TokenCount::new(4); 3])?;
        let verdicts = |budget| {
            let found = listener.verdicts(&within(budget)?, "What was that?", "It rained. A hat!");
            Ok::<_, Box<dyn Error>>(
                found
                    .into_iter()
                    .map(|(id, verdict)| (id.number().as_u16(), verdict))
                    .collect::<BTreeMap<_, _>>(),
            )
        };
        let (helped, unseen) = (Verdict::Used(Credit::FULL), Verdict::Used(Credit::NONE));
        assert_eq!(verdicts(10)?, BTreeMap::from([(1, helped), (2, helped)]));
        assert_eq!(verdicts(9)?, BTreeMap::from([(1, unseen), (2, helped)]));
        Ok(())
    }
}
