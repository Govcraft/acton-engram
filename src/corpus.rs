use std::fs;
use std::io::Write;
use std::path::Path;

use rand::seq::SliceRandom;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

use crate::corpus_error::CorpusError;
use crate::types::{PassageId, PassageText};

/// A passage-question-answer triple from SQuAD.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SquadTriple {
    pub id: PassageId,
    pub squad_id: String,
    pub passage: PassageText,
    pub question: String,
    pub answer: String,
    pub answer_start: usize,
}

impl SquadTriple {
    /// Byte offset of the answer in the passage.
    ///
    /// SQuAD counts characters, while token offsets count bytes. The two
    /// differ once a passage contains a non-ASCII character.
    pub fn answer_byte_start(&self) -> usize {
        let passage = self.passage.as_str();
        passage
            .char_indices()
            .nth(self.answer_start)
            .map_or(passage.len(), |(byte, _)| byte)
    }
}

// --- Raw SQuAD JSON structures (private) ---

#[derive(Deserialize)]
struct RawSquad {
    data: Vec<RawArticle>,
}

#[derive(Deserialize)]
struct RawArticle {
    paragraphs: Vec<RawParagraph>,
}

#[derive(Deserialize)]
struct RawParagraph {
    context: String,
    qas: Vec<RawQa>,
}

#[derive(Deserialize)]
struct RawQa {
    id: String,
    question: String,
    answers: Vec<RawAnswer>,
    is_impossible: bool,
}

#[derive(Deserialize)]
struct RawAnswer {
    text: String,
    answer_start: usize,
}

/// Loads and parses a SQuAD 2.0 JSON file, filtering to answerable questions.
///
/// Returns one SquadTriple per answerable question with at least one answer.
pub fn load_squad_json(path: &Path) -> Result<Vec<SquadTriple>, CorpusError> {
    let content = fs::read_to_string(path).map_err(|e| CorpusError::Io {
        path: path.to_path_buf(),
        kind: e.kind(),
        message: e.to_string(),
    })?;

    let raw: RawSquad = serde_json::from_str(&content).map_err(|e| CorpusError::JsonParse {
        path: path.to_path_buf(),
        message: e.to_string(),
    })?;

    let mut triples = Vec::new();

    for article in &raw.data {
        for paragraph in &article.paragraphs {
            for qa in &paragraph.qas {
                if qa.is_impossible {
                    continue;
                }
                let Some(first_answer) = qa.answers.first() else {
                    continue;
                };

                let passage = match PassageText::new(paragraph.context.clone()) {
                    Ok(p) => p,
                    Err(_) => continue,
                };

                triples.push(SquadTriple {
                    id: PassageId::from_squad_id(&qa.id),
                    squad_id: qa.id.clone(),
                    passage,
                    question: qa.question.clone(),
                    answer: first_answer.text.clone(),
                    answer_start: first_answer.answer_start,
                });
            }
        }
    }

    if triples.is_empty() {
        return Err(CorpusError::EmptyCorpus);
    }

    Ok(triples)
}

/// Takes a deterministic random sample of `n` triples.
pub fn sample_corpus(
    triples: &[SquadTriple],
    n: usize,
    seed: u64,
) -> Result<Vec<SquadTriple>, CorpusError> {
    if n > triples.len() {
        return Err(CorpusError::InsufficientSamples {
            requested: n,
            available: triples.len(),
        });
    }

    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let mut indices: Vec<usize> = (0..triples.len()).collect();
    indices.shuffle(&mut rng);
    indices.truncate(n);

    Ok(indices.into_iter().map(|i| triples[i].clone()).collect())
}

/// Writes processed triples to a JSON file.
pub fn save_processed(triples: &[SquadTriple], path: &Path) -> Result<(), CorpusError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| CorpusError::Io {
            path: parent.to_path_buf(),
            kind: e.kind(),
            message: e.to_string(),
        })?;
    }

    let json = serde_json::to_string_pretty(triples).map_err(|e| CorpusError::JsonParse {
        path: path.to_path_buf(),
        message: e.to_string(),
    })?;

    let mut file = fs::File::create(path).map_err(|e| CorpusError::Io {
        path: path.to_path_buf(),
        kind: e.kind(),
        message: e.to_string(),
    })?;

    file.write_all(json.as_bytes()).map_err(|e| CorpusError::Io {
        path: path.to_path_buf(),
        kind: e.kind(),
        message: e.to_string(),
    })?;

    Ok(())
}

/// Reads processed triples from a JSON file.
pub fn load_processed(path: &Path) -> Result<Vec<SquadTriple>, CorpusError> {
    let content = fs::read_to_string(path).map_err(|e| CorpusError::Io {
        path: path.to_path_buf(),
        kind: e.kind(),
        message: e.to_string(),
    })?;

    serde_json::from_str(&content).map_err(|e| CorpusError::JsonParse {
        path: path.to_path_buf(),
        message: e.to_string(),
    })
}

/// Downloads SQuAD JSON from a URL to a local path.
/// Skips download if file already exists (idempotent).
pub fn download_squad(url: &str, dest: &Path) -> Result<(), CorpusError> {
    if dest.exists() {
        return Ok(());
    }

    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| CorpusError::Io {
            path: parent.to_path_buf(),
            kind: e.kind(),
            message: e.to_string(),
        })?;
    }

    let response = ureq::get(url).call().map_err(|e| CorpusError::Download {
        url: url.to_owned(),
        message: e.to_string(),
    })?;

    let body = response
        .into_body()
        .read_to_vec()
        .map_err(|e| CorpusError::Download {
            url: url.to_owned(),
            message: e.to_string(),
        })?;

    fs::write(dest, &body).map_err(|e| CorpusError::Io {
        path: dest.to_path_buf(),
        kind: e.kind(),
        message: e.to_string(),
    })?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINI_SQUAD: &str = r#"
    {
        "data": [
            {
                "title": "Test",
                "paragraphs": [
                    {
                        "context": "The Normans were the people who in the 10th and 11th centuries gave their name to Normandy.",
                        "qas": [
                            {
                                "id": "56ddde6b9a695914005b9628",
                                "question": "In what century did the Normans first gain their name?",
                                "answers": [
                                    {
                                        "text": "10th and 11th centuries",
                                        "answer_start": 39
                                    }
                                ],
                                "is_impossible": false
                            },
                            {
                                "id": "56ddde6b9a695914005b9629",
                                "question": "What is impossible?",
                                "answers": [],
                                "is_impossible": true
                            }
                        ]
                    }
                ]
            }
        ]
    }
    "#;

    fn parse_mini_squad() -> Vec<SquadTriple> {
        let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
        let path = dir.path().join("squad.json");
        fs::write(&path, MINI_SQUAD).unwrap_or_else(|e| panic!("{e}"));
        load_squad_json(&path).unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn parse_filters_impossible() {
        let triples = parse_mini_squad();
        assert_eq!(triples.len(), 1);
        assert_eq!(triples[0].squad_id, "56ddde6b9a695914005b9628");
    }

    #[test]
    fn parse_extracts_answer() {
        let triples = parse_mini_squad();
        assert_eq!(triples[0].answer, "10th and 11th centuries");
        assert_eq!(triples[0].answer_start, 39);
    }

    #[test]
    fn parse_extracts_question() {
        let triples = parse_mini_squad();
        assert!(triples[0]
            .question
            .contains("century did the Normans"));
    }

    #[test]
    fn answer_byte_start_accounts_for_multibyte_characters() {
        let mut triple = parse_mini_squad().remove(0);
        assert_eq!(triple.answer_byte_start(), 39);

        triple.passage =
            PassageText::new("Café in Paris".to_owned()).unwrap_or_else(|e| panic!("{e}"));
        triple.answer = "Paris".to_owned();
        triple.answer_start = 8;
        assert_eq!(triple.answer_byte_start(), 9);
        assert!(triple.passage.as_str()[9..].starts_with("Paris"));
    }

    #[test]
    fn sample_deterministic() {
        let triples = parse_mini_squad();
        // With only 1 triple, sample of 1 is always that triple
        let s1 = sample_corpus(&triples, 1, 42).unwrap_or_else(|e| panic!("{e}"));
        let s2 = sample_corpus(&triples, 1, 42).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(s1[0].squad_id, s2[0].squad_id);
    }

    #[test]
    fn sample_insufficient() {
        let triples = parse_mini_squad();
        let result = sample_corpus(&triples, 100, 42);
        assert!(matches!(
            result,
            Err(CorpusError::InsufficientSamples { .. })
        ));
    }

    #[test]
    fn round_trip_save_load() {
        let triples = parse_mini_squad();
        let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
        let path = dir.path().join("processed.json");

        save_processed(&triples, &path).unwrap_or_else(|e| panic!("{e}"));
        let loaded = load_processed(&path).unwrap_or_else(|e| panic!("{e}"));

        assert_eq!(triples.len(), loaded.len());
        assert_eq!(triples[0].squad_id, loaded[0].squad_id);
        assert_eq!(triples[0].answer, loaded[0].answer);
    }
}
