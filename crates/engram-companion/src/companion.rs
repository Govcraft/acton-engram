use std::collections::VecDeque;

use acton_engram::{Activity, Credit, EngramId, TokenCount, TraceId, Verdict};
use acton_reactive::prelude::*;
use engram_actor::{Advance, AwakeEngram, Form, MakeRoom, Settle, Ticket, Wake};
use engram_conversation::{Listener, Message, Recalled, RecalledPiece, Recollection};

use crate::error::CompanionError;
use crate::senses::{Senses, Texts};

/// A memory for an agent, in three calls. For each turn:
///
/// 1. [`recall`](Self::recall) what the message needs, and show it to the model
///    with the message.
/// 2. [`learn`](Self::learn) from the answer which details helped.
/// 3. [`hear`](Self::hear) the message, and then the answer.
///
/// Save [`listener`](Self::listener) after hearing something, beside the memory's
/// journal, and pass it to [`new`](Self::new) after a restart.
#[derive(Debug)]
pub struct Companion<S> {
    memory: ActorHandle,
    listener: Listener,
    senses: S,
    room: TokenCount,
    /// The messages that the model can still read, with the oldest first.
    in_chat: VecDeque<InChat>,
}

/// A message that is still in the chat, and what it became.
#[derive(Debug)]
struct InChat {
    engrams: Vec<EngramId>,
    tokens: TokenCount,
}

/// What the memory brought back for a question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remembered {
    question: String,
    recollection: Recollection,
    /// Details that woke and that the model could read in the chat anyway.
    in_chat: Vec<TraceId>,
    ticket: Ticket,
}

impl Remembered {
    /// Returns the text to show to the model. It is empty if nothing came back.
    #[must_use]
    pub const fn text(&self) -> &str {
        self.recollection.text()
    }

    /// Returns which details the text shows.
    #[must_use]
    pub const fn recollection(&self) -> &Recollection {
        &self.recollection
    }
}

impl<S: Senses> Companion<S> {
    /// Makes a companion for the memory of a [`MemoryActor`], whose rules should
    /// come from [`tested_rules`].
    ///
    /// `room` is how many tokens the memory may hold, and the same number belongs
    /// in the rules. `listener` is a new one for a new memory, and otherwise the
    /// one that was saved with it.
    ///
    /// [`MemoryActor`]: engram_actor::MemoryActor
    /// [`tested_rules`]: engram_conversation::tested_rules
    #[must_use]
    pub const fn new(memory: ActorHandle, listener: Listener, senses: S, room: TokenCount) -> Self {
        Self {
            memory,
            listener,
            senses,
            room,
            in_chat: VecDeque::new(),
        }
    }

    /// Returns what has to be saved beside the memory's journal.
    #[must_use]
    pub const fn listener(&self) -> &Listener {
        &self.listener
    }

    /// Remembers something that was said, and forgets the least lasting details if
    /// the memory is full.
    ///
    /// Until [`keep_in_chat`](Self::keep_in_chat) says otherwise, the message
    /// counts as one that the model can still read.
    ///
    /// # Errors
    ///
    /// Returns [`CompanionError`] if the message is blank, it can't be embedded, or
    /// the memory refuses. If the memory's actor stopped answering on the way,
    /// part of a very long message may have been remembered.
    pub async fn hear(&mut self, speaker: &str, text: &str) -> Result<(), CompanionError> {
        let message = Message::new(speaker, text)?;
        let embeddings = self
            .senses
            .embed(message.texts(), Texts::Said)
            .await
            .map_err(CompanionError::Embed)?;
        let costs: Vec<_> = message
            .pieces()
            .iter()
            .map(|piece| self.senses.count(piece))
            .collect();
        let tokens = costs
            .iter()
            .fold(TokenCount::ZERO, |sum, one| sum.saturating_add(*one));
        let engrams = self.listener.hear(&message, &embeddings, &costs)?;

        let by = Activity::new(f64::from(tokens.as_u32())).unwrap_or(Activity::NONE);
        self.memory.ask(Advance { by }).await??;
        let mut formed = Vec::new();
        for engram in engrams {
            formed.push(self.memory.ask(Form::new(engram)?).await??.id);
        }
        self.memory.ask(MakeRoom { room: self.room }).await??;
        self.in_chat.push_back(InChat {
            engrams: formed,
            tokens,
        });
        Ok(())
    }

    /// Says that the model can now only read the newest `messages` that were heard.
    /// The older ones can be recalled from then on.
    ///
    /// Call this when the chat was shortened, with 0 when a new one begins.
    pub fn keep_in_chat(&mut self, messages: usize) {
        while self.in_chat.len() > messages {
            self.in_chat.pop_front();
        }
    }

    /// Brings back what a question needs, in at most `budget` tokens with dates and
    /// names. What the model can read in the chat is left out.
    ///
    /// This changes nothing in the memory, and it is safe to never settle it.
    ///
    /// # Errors
    ///
    /// Returns [`CompanionError`] if the question can't be embedded or the memory
    /// refuses.
    pub async fn recall(
        &self,
        question: &str,
        budget: TokenCount,
    ) -> Result<Remembered, CompanionError> {
        let embedding = self
            .senses
            .embed(vec![question.to_owned()], Texts::Asked)
            .await
            .map_err(CompanionError::Embed)?
            .pop()
            .ok_or(CompanionError::NoEmbedding)?;
        // What is in the chat could take this much of the budget at most. The memory
        // chooses the likeliest details first, so with this much more, everything
        // else that it would have chosen still wakes.
        let with_chat = self
            .in_chat
            .iter()
            .fold(budget, |sum, one| sum.saturating_add(one.tokens));
        let awake = self
            .memory
            .ask(Wake {
                cue: self.listener.cue(question, &embedding),
                budget: with_chat,
            })
            .await??;
        let (readable, hidden): (Vec<_>, Vec<_>) = awake
            .engrams
            .iter()
            .partition(|engram| self.can_be_read(&engram.id));
        let recollection = Recollection::fit(
            hidden.into_iter().map(recalled),
            budget,
            |text| self.senses.count(text),
            |time| self.senses.date(time),
        );
        Ok(Remembered {
            question: question.to_owned(),
            recollection,
            in_chat: readable
                .iter()
                .flat_map(|engram| &engram.details)
                .map(|detail| detail.id.clone())
                .collect(),
            ticket: awake.ticket,
        })
    }

    /// Gives credit to the details that helped with the answer, so that they last
    /// longer and wake more easily for a question like this.
    ///
    /// What helped is judged by the words of the answer, as
    /// [`Listener::verdicts`] describes. What the model read in the chat earns
    /// nothing.
    ///
    /// # Errors
    ///
    /// Returns [`CompanionError`] if the memory refuses, such as when so many
    /// questions came in between that it dropped the ticket.
    pub async fn learn(&self, remembered: Remembered, answer: &str) -> Result<(), CompanionError> {
        let Remembered {
            question,
            recollection,
            in_chat,
            ticket,
        } = remembered;
        let mut verdicts = self.listener.verdicts(&recollection, &question, answer);
        let nothing = Verdict::Used(Credit::NONE);
        verdicts.extend(in_chat.into_iter().map(|trace| (trace, nothing)));
        let settle = Settle {
            ticket,
            verdicts,
            situation: None,
        };
        self.memory.ask(settle).await??;
        Ok(())
    }

    fn can_be_read(&self, engram: &EngramId) -> bool {
        self.in_chat.iter().any(|one| one.engrams.contains(engram))
    }
}

fn recalled(engram: &AwakeEngram) -> Recalled<'_> {
    let pieces: Vec<_> = engram
        .details
        .iter()
        .map(|detail| RecalledPiece {
            id: detail.id.clone(),
            text: detail.text.as_str(),
            probability: detail.probability,
        })
        .collect();
    let awake = u16::try_from(pieces.len()).unwrap_or(u16::MAX);
    Recalled {
        at: engram.formed_at,
        speaker: engram.gist.as_ref().map(|gist| gist.text.as_str()),
        pieces,
        of: awake
            .saturating_add(engram.silent)
            .saturating_add(engram.left_out),
    }
}
