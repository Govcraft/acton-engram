use std::collections::{BTreeMap, VecDeque};
use std::error::Error;
use std::fs;
use std::path::PathBuf;

use acton_engram::{TokenCount, Verdict};
use engram_companion::{Companion, CompanionError, Remembered, Senses};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::senses::EventClock;

pub type Failure = Box<dyn Error + Send + Sync>;

const USER: &str = "User";
const ASSISTANT: &str = "Assistant";

/// How much of a chat the model reads, and where the memory keeps what it heard.
#[derive(Debug)]
pub struct Limits {
    /// The most tokens that one message may bring back.
    pub budget: TokenCount,
    /// How many of the newest messages the model reads in full.
    pub keep: usize,
}

/// `chat.said`. Other fields go along to `memory.recalled` untouched.
#[derive(Debug, Deserialize)]
struct Said {
    chat: String,
    turn: String,
    at: u64,
    text: String,
}

/// `chat.heard`: a message that wants no answer, such as one from an old chat.
#[derive(Debug, Deserialize)]
struct Heard {
    chat: String,
    turn: String,
    at: u64,
    speaker: String,
    text: String,
}

/// `chat.answered`, and without a text `chat.unanswered`.
#[derive(Debug, Deserialize)]
struct Ended {
    turn: String,
    text: Option<String>,
}

/// A turn that has no answer yet.
#[derive(Debug)]
struct Open {
    said: Said,
    remembered: Remembered,
}

/// A message as the model reads it.
#[derive(Debug, Clone, Serialize)]
struct Line {
    role: &'static str,
    content: String,
}

/// The one owner of a memory, and of the end of the chat that the model can still
/// read. It has both, because nothing is recalled that can still be read.
#[derive(Debug)]
pub struct Chat<S> {
    companion: Companion<S>,
    clock: EventClock,
    limits: Limits,
    heard: PathBuf,
    name: Option<String>,
    lines: VecDeque<Line>,
    open: BTreeMap<String, Open>,
}

impl<S: Senses> Chat<S> {
    /// `heard` is the file that the listener is saved in after each turn.
    pub const fn new(
        companion: Companion<S>,
        clock: EventClock,
        limits: Limits,
        heard: PathBuf,
    ) -> Self {
        Self {
            companion,
            clock,
            limits,
            heard,
            name: None,
            lines: VecDeque::new(),
            open: BTreeMap::new(),
        }
    }

    /// Recalls what a message needs. Returns the payload of `memory.recalled`.
    pub async fn said(&mut self, payload: &Value) -> Result<Value, Failure> {
        let said = Said::deserialize(payload)?;
        self.turn_to(&said.chat);
        self.clock.set(said.at);
        let remembered = self
            .companion
            .recall(&said.text, self.limits.budget)
            .await?;

        let mut recalled = payload.as_object().cloned().unwrap_or_else(Map::new);
        recalled.insert("remembered".to_owned(), json!(remembered.text()));
        recalled.insert("history".to_owned(), json!(self.lines));
        self.open
            .insert(said.turn.clone(), Open { said, remembered });
        Ok(Value::Object(recalled))
    }

    /// Learns from an answer and remembers the turn. Returns the payload of
    /// `memory.learned`.
    pub async fn ended(&mut self, payload: &Value) -> Result<Value, Failure> {
        let ended = Ended::deserialize(payload)?;
        let Open { said, remembered } = self.open.remove(&ended.turn).ok_or(
            "this turn isn't open; the memory was started again, or another chat began, before its answer came",
        )?;
        self.clock.set(said.at);
        let mut helped = Vec::new();
        if let Some(answer) = &ended.text {
            helped = self.helped(&remembered, &said.text, answer);
            self.companion.learn(remembered, answer).await?;
        }
        self.hear(USER, said.text).await?;
        if let Some(answer) = ended.text {
            self.hear(ASSISTANT, answer).await?;
        }
        self.save()?;
        Ok(json!({ "chat": said.chat, "turn": ended.turn, "helped": helped }))
    }

    /// Remembers a message without recalling anything for it. Returns the payload of
    /// `memory.learned`.
    pub async fn heard(&mut self, payload: &Value) -> Result<Value, Failure> {
        let heard = Heard::deserialize(payload)?;
        self.turn_to(&heard.chat);
        self.clock.set(heard.at);
        self.hear(&heard.speaker, heard.text).await?;
        self.save()?;
        Ok(json!({ "chat": heard.chat, "turn": heard.turn, "helped": [] }))
    }

    /// A new chat begins with nothing to read, so all that was said before can be
    /// recalled.
    fn turn_to(&mut self, chat: &str) {
        if self.name.as_deref() != Some(chat) {
            self.name = Some(chat.to_owned());
            self.lines.clear();
            self.open.clear();
            self.companion.keep_in_chat(0);
        }
    }

    async fn hear(&mut self, speaker: &str, content: String) -> Result<(), CompanionError> {
        self.companion.hear(speaker, &content).await?;
        let role = if speaker == ASSISTANT {
            "assistant"
        } else {
            "user"
        };
        self.lines.push_back(Line { role, content });
        while self.lines.len() > self.limits.keep {
            self.lines.pop_front();
        }
        self.companion.keep_in_chat(self.lines.len());
        Ok(())
    }

    /// The details that `learn` gives credit to.
    fn helped(&self, remembered: &Remembered, question: &str, answer: &str) -> Vec<String> {
        let recollection = remembered.recollection();
        let verdicts: BTreeMap<_, _> = self
            .companion
            .listener()
            .verdicts(recollection, question, answer)
            .into_iter()
            .collect();
        recollection
            .shown()
            .filter(|(id, _)| matches!(verdicts.get(id), Some(Verdict::Used(_))))
            .map(|(_, text)| text.to_owned())
            .collect()
    }

    /// Writes a new file first, so that a crash can't leave half of one.
    fn save(&self) -> Result<(), std::io::Error> {
        let new = self.heard.with_extension("new");
        fs::write(&new, self.companion.listener().save())?;
        fs::rename(new, &self.heard)
    }
}
