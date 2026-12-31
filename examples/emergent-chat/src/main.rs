//! An Emergent handler that remembers a chat with Engram. See the README beside it.

mod chat;
mod senses;

use std::fs;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use acton_engram::{EmbeddingLength, TokenCount};
use acton_reactive::prelude::*;
use clap::Parser;
use emergent_client::{EmergentHandler, EmergentMessage};
use engram_actor::{History, Home, MemoryActor, Settings};
use engram_companion::Companion;
use engram_conversation::{Listener, tested_rules};
use serde_json::json;

use chat::{Chat, Failure, Limits};
use senses::{EventClock, ModelServer};

const HEARD: &str = "chat.heard";
const SAID: &str = "chat.said";
const ANSWERED: &str = "chat.answered";
const UNANSWERED: &str = "chat.unanswered";
const RECALLED: &str = "memory.recalled";
const LEARNED: &str = "memory.learned";
const FAILED: &str = "memory.failed";

/// The file that holds the memory.
const JOURNAL: &str = "memory.jsonl";

/// Recalls what a message needs, and learns from the answer.
#[derive(Debug, Parser)]
#[command(version)]
struct Options {
    /// The folder of the memory. It is made if there is none.
    #[arg(long)]
    folder: PathBuf,
    /// Refuse to start if the folder already has a memory. A replay needs an empty one.
    #[arg(long)]
    new: bool,
    /// The URL of the embedding server, without `/v1/embeddings`.
    #[arg(long)]
    embeddings: String,
    /// The URL of the llama-server that answers, to count tokens as its model does.
    /// Without it, four letters count as a token.
    #[arg(long)]
    tokenizer: Option<String>,
    /// How many tokens the memory may hold.
    #[arg(long, default_value_t = 20_000)]
    room: u32,
    /// The most tokens that one message may bring back.
    #[arg(long, default_value_t = 300)]
    budget: u32,
    /// How many of the newest messages of the chat the model reads in full.
    #[arg(long, default_value_t = 8)]
    keep: usize,
}

#[tokio::main]
async fn main() -> Result<(), Failure> {
    let options = Options::parse();
    if options.new && options.folder.join(JOURNAL).exists() {
        let folder = options.folder.display();
        return Err(format!("{folder} already has a memory; delete it, or name another").into());
    }
    fs::create_dir_all(&options.folder)?;
    let mut app = ActonApp::launch_async().await;
    let mut chat = open(&mut app, &options).await?;

    let name = std::env::var("EMERGENT_NAME").unwrap_or_else(|_| "memory".to_owned());
    let mut handler = EmergentHandler::connect(&name).await?;
    let mut events = handler
        .subscribe([HEARD, SAID, ANSWERED, UNANSWERED])
        .await?;
    // One at a time and in order, because each turn changes the memory for the next.
    while let Some(event) = events.next().await {
        let done = match event.message_type().as_str() {
            HEARD => chat.heard(event.payload()).await.map(|out| (LEARNED, out)),
            SAID => chat.said(event.payload()).await.map(|out| (RECALLED, out)),
            _ => chat.ended(event.payload()).await.map(|out| (LEARNED, out)),
        };
        let (topic, payload) = done.unwrap_or_else(|error| {
            let turn = &event.payload()["turn"];
            (FAILED, json!({ "turn": turn, "error": error.to_string() }))
        });
        let message = EmergentMessage::new(topic)
            .with_causation_from_message(event.id())
            .with_correlation_id_option(event.correlation_id.as_ref())
            .with_payload(payload);
        handler.publish_ack(message).await?;
    }
    handler.disconnect().await?;
    app.shutdown_all().await?;
    Ok(())
}

async fn open(app: &mut ActorRuntime, options: &Options) -> Result<Chat<ModelServer>, Failure> {
    let room = TokenCount::new(options.room);
    let senses = ModelServer::new(&options.embeddings, options.tokenizer.as_deref());
    let length = senses.length().await?;
    let clock = EventClock::default();
    let memory = start(app, &options.folder, length, room, clock.clone()).await?;
    let heard = options.folder.join("listener");
    let listener = if heard.exists() {
        Listener::load(&fs::read(&heard)?)?
    } else {
        Listener::new()
    };
    let limits = Limits {
        budget: TokenCount::new(options.budget),
        keep: options.keep,
    };
    let companion = Companion::new(memory, listener, senses, room);
    Ok(Chat::new(companion, clock, limits, heard))
}

/// Starts the memory's actor, which reads its journal if there is one.
async fn start(
    app: &mut ActorRuntime,
    folder: &Path,
    length: EmbeddingLength,
    room: TokenCount,
    clock: EventClock,
) -> Result<ActorHandle, Failure> {
    let settings = Settings {
        rules: tested_rules(length, room)?,
        most_tickets: NonZeroUsize::new(16).ok_or("16 isn't 0")?,
        history: History::Newest {
            calls: NonZeroUsize::new(256).ok_or("256 isn't 0")?,
        },
    };
    let home = Home::new(folder.join(JOURNAL), settings).with_clock(clock);
    let mut actor = app.new_actor::<MemoryActor>();
    MemoryActor::blueprint(home)(&mut actor);
    Ok(actor.start().await)
}
