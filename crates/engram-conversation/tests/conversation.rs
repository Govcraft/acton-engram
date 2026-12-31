//! A whole conversation through this crate and a memory, with made-up
//! embeddings.

use std::error::Error;

use acton_engram::{
    Activity, Credit, Embedding, EmbeddingLength, Memory, MemoryId, Now, RandomBytes, Time,
    TokenCount,
};
use engram_conversation::{Listener, Message, recall, tested_rules};

const START: u64 = 1_798_761_600_000;
const DAY: u64 = 86_400_000;

/// Has a place for each of these words, so texts that share one are similar.
fn embed(text: &str) -> Result<Embedding, Box<dyn Error>> {
    let text = text.to_lowercase();
    let words = ["hat", "oslo", "peanut", "rain", "good", "dog"];
    let mut values = vec![0.1];
    values.extend(words.map(|word| if text.contains(word) { 1.0 } else { 0.0 }));
    Ok(Embedding::new(values)?)
}

fn count(text: &str) -> TokenCount {
    TokenCount::new(u32::try_from(text.split_whitespace().count()).unwrap_or(u32::MAX))
}

fn date(time: Time) -> String {
    format!("day {}", (time.as_unix_millis() - START) / DAY)
}

struct Agent {
    memory: Memory,
    listener: Listener,
    said: f64,
    room: TokenCount,
    formed: u8,
}

impl Agent {
    fn new(room: u32) -> Result<Self, Box<dyn Error>> {
        let room = TokenCount::new(room);
        let rules = tested_rules(EmbeddingLength::new(7)?, room)?;
        let id = MemoryId::new(Time::from_unix_millis(START)?, RandomBytes::new([0; 10]))?;
        Ok(Self {
            memory: Memory::new(id, rules),
            listener: Listener::new(),
            said: 0.0,
            room,
            formed: 0,
        })
    }

    fn now(&self, day: u64) -> Result<Now, Box<dyn Error>> {
        let time = Time::from_unix_millis(START + day * DAY)?;
        Ok(Now::new(time, Activity::new(self.said)?))
    }

    fn hear(&mut self, day: u64, speaker: &str, text: &str) -> Result<(), Box<dyn Error>> {
        let message = Message::new(speaker, text)?;
        let embeddings = message
            .texts()
            .iter()
            .map(|text| embed(text))
            .collect::<Result<Vec<_>, _>>()?;
        let tokens: Vec<_> = message.pieces().iter().map(|one| count(one)).collect();
        self.said += f64::from(count(text).as_u32());
        let now = self.now(day)?;
        for engram in self.listener.hear(&message, &embeddings, &tokens)? {
            self.formed += 1;
            let random = RandomBytes::new([self.formed; 10]);
            self.memory.form(now, random, engram)?;
        }
        self.memory.make_room(now, self.room)?;
        Ok(())
    }

    fn ask(
        &mut self,
        day: u64,
        question: &str,
        answer: &str,
        budget: u32,
    ) -> Result<(String, usize), Box<dyn Error>> {
        let now = self.now(day)?;
        let cue = self.listener.cue(question, &embed(question)?);
        let budget = TokenCount::new(budget);
        let (mut woken, recollection) = recall(&self.memory, now, &cue, budget, count, date)?;
        let text = recollection.text().to_owned();
        assert!(count(&text) <= budget, "{text}");
        self.listener
            .judge(&mut woken, &recollection, question, answer);
        let settled = self.memory.settle(now, woken)?;
        let sure = settled.used().filter(|(_, credit)| *credit == Credit::FULL);
        Ok((text, sure.count()))
    }
}

#[test]
fn a_question_brings_back_the_detail_it_needs() -> Result<(), Box<dyn Error>> {
    let mut agent = Agent::new(1_000)?;
    agent.hear(0, "Ana", "It rained all day. Lee wore a red hat.")?;
    agent.hear(0, "Ben", "That sounds good.")?;
    agent.hear(3, "Ana", "Lee is moving to Oslo. We should bring a dog!")?;
    let (text, helped) = agent.ask(4, "Which hat did Lee wear?", "A red one.", 9)?;
    assert_eq!(text, "[day 0]\nAna: … Lee wore a red hat.");
    assert_eq!(helped, 1);
    // An answer with no word from the memory shows nothing that helped.
    let (_, helped) = agent.ask(4, "Which hat did Lee wear?", "I don't know.", 9)?;
    assert_eq!(helped, 0);
    Ok(())
}

#[test]
fn small_talk_goes_first_and_leaves_a_mark() -> Result<(), Box<dyn Error>> {
    let mut agent = Agent::new(40)?;
    let small_talk = "That sounds good. That sounds very good.";
    for day in 0..5 {
        agent.hear(day, "Ben", small_talk)?;
    }
    agent.hear(5, "Ana", "That sounds good. Peanuts make Lee ill.")?;
    for day in 6..15 {
        agent.hear(day, "Ben", small_talk)?;
    }
    let (text, _) = agent.ask(16, "Do peanuts make Lee ill?", "Yes", 12)?;
    assert_eq!(text, "[day 5]\nAna: … Peanuts make Lee ill.");
    assert!(agent.memory.tokens() <= agent.room);
    Ok(())
}

#[test]
fn a_budget_that_is_too_small_shows_nothing() -> Result<(), Box<dyn Error>> {
    let mut agent = Agent::new(1_000)?;
    agent.hear(0, "Ana", "Lee wore a red hat.")?;
    assert_eq!(agent.ask(1, "Which hat?", "Red", 6)?.0, "");
    assert_eq!(
        agent.ask(1, "Which hat?", "Red", 8)?.0,
        "[day 0]\nAna: Lee wore a red hat."
    );
    Ok(())
}
