use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use acton_engram::{Embedding, EmbeddingLength, Time, TokenCount};
use chrono::DateTime;
use engram_actor::WallClock;
use engram_companion::{EmbedError, Senses, Texts};
use serde_json::{Value, json};

/// Harrier wants this in front of a question. Another model may want something else.
const QUESTION: &str = "Instruct: Given a new message in a long conversation, retrieve earlier \
    conversation content that is relevant to it\nQuery: ";

/// Embeds with any server that has the `/v1/embeddings` of `OpenAI`, such as
/// llama.cpp's.
#[derive(Debug)]
pub struct ModelServer {
    url: String,
    client: reqwest::Client,
}

impl ModelServer {
    pub fn new(url: &str) -> Self {
        Self {
            url: format!("{}/v1/embeddings", url.trim_end_matches('/')),
            client: reqwest::Client::new(),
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

    /// About four letters make a token. It can be off by a third, and then so is
    /// the budget.
    fn count(&self, text: &str) -> TokenCount {
        TokenCount::new(u32::try_from(text.len().div_ceil(4)).unwrap_or(u32::MAX))
    }

    /// The date in UTC, so that a replay on another computer shows the same one.
    fn date(&self, time: Time) -> String {
        i64::try_from(time.as_unix_millis())
            .ok()
            .and_then(DateTime::from_timestamp_millis)
            .map_or_else(
                || "a while ago".to_owned(),
                |at| at.format("%-d %B %Y").to_string(),
            )
    }
}

/// The time that the events say it is.
///
/// The memory never reads the computer's clock here. That is why a replay gives
/// the same memory, however much later it runs. Every reading is a millisecond
/// after the last. Otherwise a question and its answer would be equally old, and
/// their random IDs would decide which is shown first.
#[derive(Debug, Clone, Default)]
pub struct EventClock(Arc<AtomicU64>);

impl EventClock {
    pub fn set(&self, unix_millis: u64) {
        self.0.store(unix_millis, Ordering::SeqCst);
    }
}

impl WallClock for EventClock {
    fn time(&self) -> Time {
        Time::from_unix_millis(self.0.fetch_add(1, Ordering::SeqCst)).unwrap_or(Time::MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_as_old_as_what_came_before() {
        let clock = EventClock::default();
        clock.set(5);
        let read = [clock.time(), clock.time()].map(Time::as_unix_millis);
        assert_eq!(read, [5, 6]);
    }
}
