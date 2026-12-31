//! An agent's memory from its three calls down to the file on disk, with made-up
//! embeddings.

use std::error::Error;
use std::future::{Future, ready};
use std::num::NonZeroUsize;
use std::path::PathBuf;

use acton_engram::{Embedding, EmbeddingLength, Time, TokenCount};
use acton_reactive::prelude::*;
use acton_test::prelude::*;
use engram_actor::{History, Home, MemoryActor, Refused, Settings, Wake};
use engram_companion::{Companion, CompanionError, EmbedError, Senses, Texts};
use engram_conversation::{Listener, tested_rules};
use tempfile::TempDir;

type Failure = Box<dyn Error + Send + Sync>;

const ROOM: TokenCount = TokenCount::new(1_000);
const PLENTY: TokenCount = TokenCount::new(100);

/// Has a place for each of these words, so texts that share one are similar.
struct Words;

fn embed(text: &str) -> Result<Embedding, EmbedError> {
    let text = text.to_lowercase();
    if text.contains("unspeakable") {
        return Err("the model is out of words".into());
    }
    let words = ["hat", "oslo", "peanut", "rain", "good", "dog"];
    let mut values = vec![0.1];
    values.extend(words.map(|word| if text.contains(word) { 1.0 } else { 0.0 }));
    Ok(Embedding::new(values)?)
}

impl Senses for Words {
    fn embed(
        &self,
        texts: Vec<String>,
        _: Texts,
    ) -> impl Future<Output = Result<Vec<Embedding>, EmbedError>> + Send {
        ready(texts.iter().map(|text| embed(text)).collect())
    }

    fn count(&self, text: &str) -> TokenCount {
        TokenCount::new(u32::try_from(text.split_whitespace().count()).unwrap_or(u32::MAX))
    }

    fn date(&self, _: Time) -> String {
        "today".to_owned()
    }
}

struct Place(TempDir);

impl Place {
    fn new() -> Result<Self, Failure> {
        Ok(Self(tempfile::tempdir()?))
    }

    fn path(&self) -> PathBuf {
        self.0.path().join("memory.jsonl")
    }

    async fn memory(&self, app: &mut ActorRuntime) -> Result<ActorHandle, Failure> {
        let many = NonZeroUsize::new(16).ok_or("16 isn't 0")?;
        let settings = Settings {
            rules: tested_rules(EmbeddingLength::new(7)?, ROOM)?,
            most_tickets: many,
            history: History::Newest { calls: many },
        };
        let mut actor = app.new_actor::<MemoryActor>();
        MemoryActor::blueprint(Home::new(self.path(), settings))(&mut actor);
        Ok(actor.start().await)
    }
}

async fn told(memory: ActorHandle) -> Result<Companion<Words>, CompanionError> {
    let mut companion = Companion::new(memory, Listener::new(), Words, ROOM);
    companion
        .hear("Ana", "It was grey. Lee wore a red hat.")
        .await?;
    companion.hear("Ben", "Is Oslo far away?").await?;
    Ok(companion)
}

#[acton_test]
async fn what_left_the_chat_comes_back() -> Result<(), Failure> {
    let (mut app, place) = (ActonApp::launch_async().await, Place::new()?);
    let mut companion = told(place.memory(&mut app).await?).await?;
    let budget = TokenCount::new(8);
    let question = "Which hat did Lee wear?";

    // The model can still read both messages, and then only the last.
    assert_eq!(companion.recall(question, budget).await?.text(), "");
    companion.keep_in_chat(1);
    let remembered = companion.recall(question, budget).await?;
    assert_eq!(remembered.text(), "[today]\nAna: … Lee wore a red hat.");
    let all = companion.recall("Which hat? In Oslo?", PLENTY).await?;
    assert!(!all.text().contains("Is Oslo far away?"), "{}", all.text());

    companion.keep_in_chat(0);
    let all = companion.recall("Which hat? In Oslo?", PLENTY).await?;
    assert!(
        all.text().contains("Ben: Is Oslo far away?"),
        "{}",
        all.text()
    );
    Ok(app.shutdown_all().await?)
}

#[acton_test]
async fn what_helped_grows_stronger_once() -> Result<(), Failure> {
    let (mut app, place) = (ActonApp::launch_async().await, Place::new()?);
    let memory = place.memory(&mut app).await?;
    let mut companion = told(memory.clone()).await?;
    companion.keep_in_chat(1);
    let remembered = companion.recall("hat? Oslo? good? rain?", PLENTY).await?;
    companion.learn(remembered.clone(), "It was red.").await?;

    let cue = companion.listener().cue("hat Oslo", &embed("hat Oslo")?);
    let awake = memory
        .ask(Wake {
            cue,
            budget: PLENTY,
        })
        .await??;
    let strength = |text: &str| {
        let mut details = awake.engrams.iter().flat_map(|engram| &engram.details);
        details
            .find(|detail| detail.text.as_str() == text)
            .map(|detail| detail.strength.as_f64())
            .ok_or_else(|| format!("{text} didn't wake"))
    };
    assert!(strength("Lee wore a red hat.")? > 1.1);
    // Ben's question woke too, but the model could read it in the chat.
    assert!(strength("Is Oslo far away?")? <= 1.0);

    let again = companion.learn(remembered, "It was red.").await;
    assert!(
        matches!(
            again,
            Err(CompanionError::Refused(Refused::AlreadySettled { .. }))
        ),
        "{again:?}"
    );
    Ok(app.shutdown_all().await?)
}

#[acton_test]
async fn a_restart_changes_nothing() -> Result<(), Failure> {
    let place = Place::new()?;
    let mut app = ActonApp::launch_async().await;
    let mut before = told(place.memory(&mut app).await?).await?;
    before.keep_in_chat(0);
    let text = before.recall("Which hat?", PLENTY).await?.text().to_owned();
    assert!(text.contains("red hat"));
    let saved = before.listener().save();
    app.shutdown_all().await?;

    let mut app = ActonApp::launch_async().await;
    let memory = place.memory(&mut app).await?;
    let after = Companion::new(memory, Listener::load(&saved)?, Words, ROOM);
    assert_eq!(after.recall("Which hat?", PLENTY).await?.text(), text);
    Ok(app.shutdown_all().await?)
}

#[acton_test]
async fn what_cannot_be_embedded_is_not_heard() -> Result<(), Failure> {
    let (mut app, place) = (ActonApp::launch_async().await, Place::new()?);
    let mut companion = told(place.memory(&mut app).await?).await?;
    let before = companion.listener().clone();
    let heard = companion.hear("Ana", "It was unspeakable.").await;
    assert!(matches!(heard, Err(CompanionError::Embed(_))), "{heard:?}");
    let heard = companion.hear("Ana", " ").await;
    assert!(
        matches!(heard, Err(CompanionError::Message(_))),
        "{heard:?}"
    );
    let recalled = companion.recall("The unspeakable?", PLENTY).await;
    assert!(matches!(recalled, Err(CompanionError::Embed(_))));
    assert_eq!(companion.listener(), &before);
    Ok(app.shutdown_all().await?)
}
