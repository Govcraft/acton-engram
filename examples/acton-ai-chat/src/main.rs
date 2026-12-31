//! A chat on acton-ai that remembers earlier chats. See the README beside it.

mod senses;

use std::error::Error;
use std::fs;
use std::num::NonZeroUsize;
use std::path::PathBuf;

use acton_ai::prelude::{ActonAI, Conversation};
use acton_engram::{EmbeddingLength, TokenCount};
use acton_reactive::prelude::*;
use engram_actor::{History, Home, MemoryActor, Settings};
use engram_companion::Companion;
use engram_conversation::{Listener, tested_rules};
use tokio::io::{AsyncBufReadExt, BufReader, stdin};

use senses::ModelServer;

/// How much the memory may hold, and how much of it one question may bring back.
const ROOM: TokenCount = TokenCount::new(20_000);
const BUDGET: TokenCount = TokenCount::new(300);

const PROMPT: &str = "You are a helpful assistant who remembers earlier chats.";
const REMEMBERED: &str = "This is what you still remember of earlier chats. \"…\" is where you \
    forgot something. If you need a detail that is missing, say what you remember.";

type Failure = Box<dyn Error + Send + Sync>;

#[tokio::main]
async fn main() -> Result<(), Failure> {
    let mut arguments = std::env::args().skip(1);
    let (Some(folder), Some(url)) = (arguments.next(), arguments.next()) else {
        return Err("usage: acton-ai-chat <folder> <URL of the embedding server>".into());
    };
    let folder = PathBuf::from(folder);
    fs::create_dir_all(&folder)?;

    let mut app = ActonAI::builder()
        .app_name("engram-chat")
        .from_config()?
        .launch()
        .await?;
    let senses = ModelServer::new(&url);
    let length = senses.length().await?;
    let memory = open(app.runtime_mut(), folder.join("memory.jsonl"), length).await?;
    let heard = folder.join("listener");
    let listener = match fs::read(&heard) {
        Ok(bytes) => Listener::load(&bytes)?,
        Err(_) => Listener::new(),
    };
    let mut companion = Companion::new(memory, listener, senses, ROOM);
    let chat = app.conversation().system(PROMPT).build().await;

    println!("Say something. An empty line ends the chat.");
    let mut lines = BufReader::new(stdin()).lines();
    while let Some(line) = lines.next_line().await? {
        if line.trim().is_empty() {
            break;
        }
        println!("{}\n", turn(&chat, &mut companion, &line).await?);
        fs::write(&heard, companion.listener().save())?;
    }
    app.shutdown().await?;
    Ok(())
}

/// Starts the memory's actor, which reads its journal if there is one.
async fn open(
    runtime: &mut ActorRuntime,
    journal: PathBuf,
    length: EmbeddingLength,
) -> Result<ActorHandle, Failure> {
    let settings = Settings {
        rules: tested_rules(length, ROOM)?,
        most_tickets: NonZeroUsize::new(16).ok_or("16 isn't 0")?,
        history: History::Newest {
            calls: NonZeroUsize::new(256).ok_or("256 isn't 0")?,
        },
    };
    let mut actor = runtime.new_actor::<MemoryActor>();
    MemoryActor::blueprint(Home::new(journal, settings))(&mut actor);
    Ok(actor.start().await)
}

/// What is remembered goes into the system prompt, which the next turn replaces.
/// In a message it would stay in the chat, and cost its tokens again each turn.
async fn turn(
    chat: &Conversation,
    companion: &mut Companion<ModelServer>,
    message: &str,
) -> Result<String, Failure> {
    let remembered = companion.recall(message, BUDGET).await?;
    let prompt = if remembered.text().is_empty() {
        PROMPT.to_owned()
    } else {
        format!("{PROMPT}\n\n{REMEMBERED}\n\n{}", remembered.text())
    };
    chat.set_system_prompt(prompt).await;
    let answer = chat.send(message).await?.text;
    companion.learn(remembered, &answer).await?;
    companion.hear("User", message).await?;
    companion.hear("Assistant", &answer).await?;
    Ok(answer)
}
