use std::collections::BTreeSet;

use acton_engram::{Keyword, Vocabulary};

/// A word in more than one of this many details says little about which of them
/// an answer is from.
const ONE_IN: u32 = 100;

/// The words that show which details an answer is from.
///
/// Get this from [`Listener::telling`](crate::Listener::telling). It holds no
/// words, but numbers made from them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Telling {
    numbers: BTreeSet<u64>,
}

impl Telling {
    pub(crate) fn new(vocabulary: &Vocabulary, question: &str, answer: &str) -> Self {
        // While there are fewer details, only a word that a single one has is rare.
        let details = vocabulary.details();
        let is_rare =
            |word: &Keyword| word.details().saturating_mul(ONE_IN.min(details)) <= details;
        let asked = numbers(vocabulary, question);
        let numbers = vocabulary
            .keywords(answer)
            .into_iter()
            .filter(|word| is_rare(word) && !asked.contains(&word.number()))
            .map(Keyword::number)
            .collect();
        Self { numbers }
    }

    /// Returns whether the text has one of the words.
    #[must_use]
    pub fn is_in(&self, text: &str) -> bool {
        !self.numbers.is_disjoint(&numbers(&Vocabulary::new(), text))
    }
}

fn numbers(vocabulary: &Vocabulary, text: &str) -> BTreeSet<u64> {
    vocabulary
        .keywords(text)
        .into_iter()
        .map(Keyword::number)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_word_of_the_answer_tells() {
        let mut vocabulary = Vocabulary::new();
        vocabulary.hear(["Lee wore a red hat.", "Lee is moving to Oslo."]);
        let telling = Telling::new(&vocabulary, "Which hat did Lee wear?", "Lee wore a RED hat");
        assert!(telling.is_in("Lee wore a red hat."));
        assert!(telling.is_in("Something red."));
        assert!(!telling.is_in("Lee is moving to Oslo."));
        assert!(!telling.is_in("The hat."));
    }

    #[test]
    fn a_word_that_many_details_have_tells_nothing() {
        let mut vocabulary = Vocabulary::new();
        vocabulary.hear(["That was good."; 3]);
        vocabulary.hear(["The hat was good.", "Peanuts!"]);
        let telling = Telling::new(&vocabulary, "How was it?", "good peanuts");
        assert!(!telling.is_in("That was good."));
        assert!(telling.is_in("Peanuts!"));
    }

    #[test]
    fn one_in_a_hundred_is_rare_enough() {
        for (having, tells) in [(2, true), (3, false)] {
            let mut vocabulary = Vocabulary::new();
            vocabulary.hear(vec!["red"; having]);
            vocabulary.hear(vec!["blue"; 200 - having]);
            let telling = Telling::new(&vocabulary, "", "red");
            assert_eq!(telling.is_in("red"), tells, "{having} of 200");
        }
    }
}
