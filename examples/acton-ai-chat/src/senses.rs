use acton_ai::memory::{CharRatioEstimator, TokenEstimator};
use acton_engram::{Embedding, EmbeddingLength, Time, TokenCount};
use chrono::{Local, TimeZone};
use engram_companion::{EmbedError, Senses, Texts};
use serde_json::{Value, json};

/// Harrier wants this in front of a question. Another model may want something else.
const QUESTION: &str = "Instruct: Given a new message in a long conversation, retrieve earlier \
    conversation content that is relevant to it\nQuery: ";

/// Embeds with any server that has the `/v1/embeddings` of OpenAI, such as
/// llama.cpp's.
#[derive(Debug)]
pub struct ModelServer {
    url: String,
    client: reqwest::Client,
    tokens: CharRatioEstimator,
}

impl ModelServer {
    pub fn new(url: &str) -> Self {
        Self {
            url: format!("{}/v1/embeddings", url.trim_end_matches('/')),
            client: reqwest::Client::new(),
            tokens: CharRatioEstimator::default(),
        }
    }

    /// Asks the server how long its embeddings are.
    pub async fn length(&self) -> Result<EmbeddingLength, EmbedError> {
        let found = self.embed(vec!["Hello".to_owned()], Texts::Said).await?;
        Ok(found
            .first()
            .ok_or("the server sent no embedding")?
            .length())
    }
}

impl Senses for ModelServer {
    async fn embed(&self, texts: Vec<String>, what: Texts) -> Result<Vec<Embedding>, EmbedError> {
        let texts: Vec<_> = match what {
            Texts::Said => texts,
            Texts::Asked => texts
                .iter()
                .map(|text| format!("{QUESTION}{text}"))
                .collect(),
        };
        let request = self.client.post(&self.url).json(&json!({ "input": texts }));
        let reply: Value = request.send().await?.error_for_status()?.json().await?;
        let rows = reply["data"].as_array().ok_or("the reply has no data")?;
        let mut found = Vec::new();
        for (place, row) in rows.iter().enumerate() {
            let index = row["index"].as_u64().map(usize::try_from).transpose()?;
            let values: Vec<f32> = serde_json::from_value(row["embedding"].clone())?;
            found.push((index.unwrap_or(place), Embedding::new(values)?));
        }
        found.sort_by_key(|(place, _)| *place);
        Ok(found.into_iter().map(|(_, embedding)| embedding).collect())
    }

    /// acton-ai's estimate. It can be off by a third, and then so is the budget.
    fn count(&self, text: &str) -> TokenCount {
        let tokens = self.tokens.estimate_string(text);
        TokenCount::new(u32::try_from(tokens).unwrap_or(u32::MAX))
    }

    fn date(&self, time: Time) -> String {
        i64::try_from(time.as_unix_millis())
            .ok()
            .and_then(|millis| Local.timestamp_millis_opt(millis).single())
            .map_or_else(
                || "a while ago".to_owned(),
                |at| at.format("%-d %B %Y").to_string(),
            )
    }
}
