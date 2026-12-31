//! Splits a message into pieces small enough to be forgotten one by one.

/// A sentence with at most this many words stays whole.
const LONG: usize = 12;
/// No piece of a split sentence has fewer words.
const SHORT: usize = 4;
/// Text without sentences, such as code, is cut after this many words.
const LONGEST: usize = 40;

/// A full stop after one of these doesn't end a sentence.
const TITLES: [&str; 6] = ["Dr", "Mr", "Mrs", "Ms", "St", "vs"];
/// These start a clause after a comma, semicolon or colon.
const AFTER_COMMA: [&str; 13] = [
    "and", "but", "so", "because", "which", "who", "where", "when", "while", "though", "although",
    "then", "or",
];
/// These start a clause anywhere.
const ANYWHERE: [&str; 4] = ["because", "although", "while", "whereas"];

/// Splits text where a sentence ends, and a long sentence before its clauses.
///
/// Names, numbers, dates and amounts have no such place inside them, so they stay
/// whole. Joined with spaces, the pieces have all the words of the text, in
/// order. The words that start a clause are English. In another language, long
/// sentences stay whole.
pub fn pieces(text: &str) -> Vec<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    split(&words, |before, _| ends_sentence(before))
        .into_iter()
        .flat_map(clauses)
        .flat_map(|piece| piece.chunks(LONGEST))
        .map(|piece| piece.join(" "))
        .collect()
}

/// Splits between two words wherever `here` says so. It gets the word before and
/// all the words after.
fn split<'words, 'text>(
    words: &'words [&'text str],
    here: impl Fn(&str, &[&str]) -> bool,
) -> Vec<&'words [&'text str]> {
    let mut found = Vec::new();
    let mut start = 0;
    for place in 1..words.len() {
        if here(words[place - 1], &words[place..]) {
            found.push(&words[start..place]);
            start = place;
        }
    }
    if start < words.len() {
        found.push(&words[start..]);
    }
    found
}

/// Splits a long sentence, and joins what would be too short.
fn clauses<'words, 'text>(sentence: &'words [&'text str]) -> Vec<&'words [&'text str]> {
    if sentence.len() <= LONG {
        return vec![sentence];
    }
    let mut found = Vec::new();
    let (mut start, mut end) = (0, 0);
    for clause in split(sentence, starts_clause) {
        end += clause.len();
        let rest = sentence.len() - end;
        if end - start >= SHORT && (rest == 0 || rest >= SHORT) {
            found.push(&sentence[start..end]);
            start = end;
        }
    }
    if start < sentence.len() {
        found.push(&sentence[start..]);
    }
    found
}

fn ends_sentence(word: &str) -> bool {
    let Some(before) = word.strip_suffix('.') else {
        return word.ends_with(['!', '?']);
    };
    // Only what follows the last sign counts, as in "(Dr." or "U.S.".
    let last = before
        .rsplit(|letter: char| !is_word(letter))
        .next()
        .unwrap_or_default();
    let initial = last.len() == 1 && last.chars().all(|letter| letter.is_ascii_uppercase());
    !initial && !TITLES.contains(&last)
}

fn starts_clause(before: &str, after: &[&str]) -> bool {
    let Some(next) = after.first() else {
        return false;
    };
    let first = next.split(|letter| !is_word(letter)).next();
    let is_one_of = |starts: &[&str]| {
        first.is_some_and(|first| starts.iter().any(|s| first.eq_ignore_ascii_case(s)))
    };
    let after_comma = before.ends_with([',', ';', ':']) && is_one_of(&AFTER_COMMA);
    let dash = after.len() > 1 && matches!(*next, "-" | "–" | "—");
    after_comma || before.ends_with(';') || is_one_of(&ANYWHERE) || dash
}

fn is_word(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_'
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// The checks of `pieces.py`, which this has to equal, and the places where
    /// the two could differ.
    #[test]
    fn a_message_splits_where_the_script_splits_it() {
        assert_eq!(
            pieces("Hi Mel! I saw Dr. Lee on 7 May, 2023."),
            ["Hi Mel!", "I saw Dr. Lee on 7 May, 2023."]
        );
        assert_eq!(
            pieces(
                "We drove to Lake Tahoe with the kids on Friday, and Sam caught a trout that weighed 3.5 pounds."
            ),
            [
                "We drove to Lake Tahoe with the kids on Friday,",
                "and Sam caught a trout that weighed 3.5 pounds."
            ]
        );
        let short_end = "We drove all the way to Lake Tahoe with the kids and the dog, and swam.";
        assert_eq!(pieces(short_end), [short_end]);
    }

    #[test]
    fn initials_and_titles_do_not_end_a_sentence() {
        assert_eq!(
            pieces("J. Smith met (Mrs. Hall in the U.S. today."),
            ["J. Smith met (Mrs. Hall in the U.S. today."]
        );
        // Here the last part isn't an initial or a title by itself.
        assert_eq!(pieces("Size XL. Ask Drs. Lee").len(), 3);
    }

    #[test]
    fn a_long_sentence_splits_at_a_dash_or_a_reason() {
        let words = "one two three four five six";
        for (between, second) in [
            ("-", "- "),
            ("because", "because "),
            ("Whereas", "Whereas "),
        ] {
            assert_eq!(
                pieces(&format!("{words} {between} {words}")),
                [words.to_owned(), format!("{second}{words}")]
            );
        }
        assert_eq!(pieces(&format!("{words} -{words} seven")).len(), 1);
        assert_eq!(pieces(&format!("{words} and {words}")).len(), 1);
        assert_eq!(pieces(&format!("{words}; {words} seven")).len(), 2);
    }

    #[test]
    fn text_without_sentences_is_cut() {
        let long = vec!["word"; 90].join(" ");
        let words: Vec<_> = pieces(&long)
            .iter()
            .map(|one| one.split(' ').count())
            .collect();
        assert_eq!(words, [40, 40, 10]);
        assert_eq!(pieces(" \n\t"), Vec::<String>::new());
    }

    proptest! {
        #[test]
        fn no_word_is_lost(text in "([a-zA-Z]{1,4}[.,;!?]? |and |because |- |\\PC){0,80}") {
            let words: Vec<_> = text.split_whitespace().collect();
            prop_assert_eq!(pieces(&text).join(" "), words.join(" "));
        }
    }
}
