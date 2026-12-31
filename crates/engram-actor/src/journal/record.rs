//! How calls are written down. Reading a record gives back exactly the values
//! that it was made from.

use std::error::Error;
use std::fmt;
use std::num::NonZeroUsize;

use acton_engram::{
    Activity, Credit, CreditTotal, Curve, Embedding, EmbeddingLength, EngramId, FadeSettings, Hops,
    Matching, Memory, MemoryError, MemoryId, MemoryText, MissedChance, NewDetail, NewEngram,
    NewTrace, Now, Probability, RandomBytes, Rivals, Rules, SavedMemory, Strength, Time,
    TokenCount, TraceId, TraceNumber, Verdict, Viscosity, WakeSettings,
};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde::{Deserialize, Serialize};

use crate::command::Command;
use crate::digest::Digest;
use crate::home::{History, Settings};
use crate::messages::Settle;
use crate::state::State;
use crate::tickets::Tickets;
use crate::types::Ticket;

/// The number that the first line begins with. Change it when a journal written
/// by this version can't be read by the last one, or when the same calls lead to
/// something else.
const FORMAT: u32 = 12;

/// Stands in for words that were removed. Nothing ever shows it, because only
/// words that no waking can bring back are removed.
const REMOVED: &str = "[removed]";

/// The error for a record that doesn't hold what it should.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadRecord(String);

impl fmt::Display for BadRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Error for BadRecord {}

fn bad(error: impl Error) -> BadRecord {
    BadRecord(error.to_string())
}

/// The part of the first line that every version writes the same way.
#[derive(Debug, Deserialize)]
pub struct FormatRecord {
    format: u32,
}

impl FormatRecord {
    /// Checks that this version can read the rest of the journal.
    pub fn check(&self) -> Result<(), BadRecord> {
        if self.format == FORMAT {
            return Ok(());
        }
        Err(BadRecord(format!(
            "it has format {}, and this version reads format {FORMAT}",
            self.format
        )))
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeaderRecord {
    format: u32,
    memory: String,
    most_tickets: NonZeroUsize,
    traces: FadeRecord,
    associations: FadeRecord,
    waking: WakingRecord,
    history: HistoryRecord,
    /// What the calls led to that are no longer in the journal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    saved: Option<SavedRecord>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum HistoryRecord {
    Everything,
    Newest(NonZeroUsize),
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedRecord {
    /// The fingerprint of every call so far, in hexadecimal.
    after: String,
    /// The moment of the last call.
    time: u64,
    activity: f64,
    tickets: Vec<TicketRecord>,
    /// What `Memory::save_with` returned, with what the tickets stand for.
    memory: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TicketRecord {
    ticket: String,
    settled: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FadeRecord {
    fade_activity: f64,
    curve: f64,
    formed: f64,
    floor: f64,
    boost: f64,
    boost_halves_at: f64,
    ceiling: f64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RivalsRecord {
    most: u16,
    usual: f64,
    usual_spread: f64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MatchingRecord {
    slope: f64,
    middle: f64,
    rivals: RivalsRecord,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WakingRecord {
    traces: MatchingRecord,
    situations: MatchingRecord,
    learned_from_use: f64,
    hops: u8,
    passed_on: f64,
    ease: f64,
    thrift: f64,
    least_probability: f64,
    missed_chance: f64,
    embedding_length: usize,
}

impl From<&Matching> for MatchingRecord {
    fn from(matching: &Matching) -> Self {
        Self {
            slope: matching.slope,
            middle: matching.middle,
            rivals: RivalsRecord {
                most: matching.rivals.most,
                usual: matching.rivals.usual,
                usual_spread: matching.rivals.usual_spread,
            },
        }
    }
}

impl MatchingRecord {
    const fn read(&self) -> Matching {
        Matching {
            slope: self.slope,
            middle: self.middle,
            rivals: Rivals {
                most: self.rivals.most,
                usual: self.rivals.usual,
                usual_spread: self.rivals.usual_spread,
            },
        }
    }
}

impl HeaderRecord {
    pub fn new(id: &MemoryId, settings: &Settings) -> Self {
        let waking = settings.rules.waking();
        Self {
            format: FORMAT,
            memory: id.as_str().to_owned(),
            most_tickets: settings.most_tickets,
            traces: settings.rules.traces().into(),
            associations: settings.rules.associations().into(),
            waking: WakingRecord {
                traces: (&waking.traces).into(),
                situations: (&waking.situations).into(),
                learned_from_use: waking.learned_from_use.as_f64(),
                hops: waking.hops.as_u8(),
                passed_on: waking.passed_on.as_f64(),
                ease: waking.ease,
                thrift: waking.thrift,
                least_probability: waking.least_probability.as_f64(),
                missed_chance: waking.missed_chance.as_f64(),
                embedding_length: waking.embedding_length.as_usize(),
            },
            history: match settings.history {
                History::Everything => HistoryRecord::Everything,
                History::Newest { calls } => HistoryRecord::Newest(calls),
            },
            saved: None,
        }
    }

    /// Makes the first line of a journal that goes on from `state`.
    pub fn going_on_from(state: &State, settings: &Settings) -> Result<Self, MemoryError> {
        let header = Self::new(state.memory().id(), settings);
        let Some(latest) = state.latest() else {
            return Ok(header);
        };
        let memory = state.tickets().save(state.memory())?;
        let tickets = state.tickets().list();
        Ok(Self {
            saved: Some(SavedRecord {
                after: write_digest(state.digest()),
                time: latest.time.as_unix_millis(),
                activity: latest.activity.as_f64(),
                tickets: tickets
                    .map(|(ticket, settled)| TicketRecord {
                        ticket: ticket.as_str().to_owned(),
                        settled,
                    })
                    .collect(),
                memory: BASE64_STANDARD.encode(memory.as_bytes()),
            }),
            ..header
        })
    }

    /// Returns the settings, and where the calls in the journal begin.
    pub fn read(&self) -> Result<(Settings, State), BadRecord> {
        FormatRecord {
            format: self.format,
        }
        .check()?;
        let waking = WakeSettings {
            traces: self.waking.traces.read(),
            situations: self.waking.situations.read(),
            learned_from_use: Probability::new(self.waking.learned_from_use).map_err(bad)?,
            hops: Hops::new(self.waking.hops).map_err(bad)?,
            passed_on: Probability::new(self.waking.passed_on).map_err(bad)?,
            ease: self.waking.ease,
            thrift: self.waking.thrift,
            least_probability: Probability::new(self.waking.least_probability).map_err(bad)?,
            missed_chance: Activity::new(self.waking.missed_chance).map_err(bad)?,
            embedding_length: EmbeddingLength::new(self.waking.embedding_length).map_err(bad)?,
        };
        let rules =
            Rules::new(self.traces.read()?, self.associations.read()?, waking).map_err(bad)?;
        let settings = Settings {
            rules,
            most_tickets: self.most_tickets,
            history: match self.history {
                HistoryRecord::Everything => History::Everything,
                HistoryRecord::Newest(calls) => History::Newest { calls },
            },
        };
        let id = MemoryId::parse(&self.memory).map_err(bad)?;
        let state = match &self.saved {
            None => State::new(id, settings.clone()),
            Some(saved) => saved.read(&id, &settings)?,
        };
        Ok((settings, state))
    }
}

impl SavedRecord {
    fn read(&self, id: &MemoryId, settings: &Settings) -> Result<State, BadRecord> {
        let bytes = BASE64_STANDARD.decode(&self.memory).map_err(bad)?;
        let (memory, woken, settled) =
            Memory::load_with(&SavedMemory::from_bytes(bytes)).map_err(bad)?;
        if memory.id() != id || *memory.rules() != settings.rules {
            return Err(BadRecord(
                "the saved memory isn't the one that the settings are for".to_owned(),
            ));
        }
        let tickets = self
            .tickets
            .iter()
            .map(|record| Ok((Ticket::parse(&record.ticket).map_err(bad)?, record.settled)))
            .collect::<Result<_, BadRecord>>()?;
        let tickets = Tickets::restore(settings.most_tickets, tickets, woken, settled)
            .ok_or_else(|| BadRecord("the tickets aren't those of the saved memory".to_owned()))?;
        let latest = read_now(self.time, self.activity)?;
        Ok(State::restore(
            memory,
            tickets,
            latest,
            read_digest(&self.after)?,
        ))
    }
}

impl From<&FadeSettings> for FadeRecord {
    fn from(settings: &FadeSettings) -> Self {
        Self {
            fade_activity: settings.fade_activity.as_f64(),
            curve: settings.curve.as_f64(),
            formed: settings.formed.as_f64(),
            floor: settings.floor.as_f64(),
            boost: settings.boost.as_f64(),
            boost_halves_at: settings.boost_halves_at.as_f64(),
            ceiling: settings.ceiling.as_f64(),
        }
    }
}

impl FadeRecord {
    fn read(&self) -> Result<FadeSettings, BadRecord> {
        Ok(FadeSettings {
            fade_activity: Activity::new(self.fade_activity).map_err(bad)?,
            curve: Curve::new(self.curve).map_err(bad)?,
            formed: Strength::new(self.formed).map_err(bad)?,
            floor: Strength::new(self.floor).map_err(bad)?,
            boost: Strength::new(self.boost).map_err(bad)?,
            boost_halves_at: CreditTotal::new(self.boost_halves_at).map_err(bad)?,
            ceiling: Strength::new(self.ceiling).map_err(bad)?,
        })
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntryRecord {
    /// The fingerprint of everything before this call, in hexadecimal.
    after: String,
    time: u64,
    activity: f64,
    call: CallRecord,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum CallRecord {
    Wake {
        ticket: String,
        cue: String,
        budget: u32,
    },
    Settle {
        ticket: String,
        verdicts: Vec<JudgedRecord>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        situation: Option<String>,
    },
    Form {
        random: String,
        engram: EngramRecord,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        alongside: Option<String>,
    },
    WeighSituation {
        engram: String,
        trace: u16,
        situation: SituationRecord,
    },
    Forget {
        id: String,
    },
    MakeRoom {
        room: u32,
    },
    Advance,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct JudgedRecord {
    engram: String,
    trace: u16,
    verdict: VerdictRecord,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum VerdictRecord {
    Unchecked,
    Used(f64),
    Unused(f64),
}

impl EntryRecord {
    pub fn new(after: Digest, now: Now, command: &Command) -> Self {
        Self {
            after: write_digest(after),
            time: now.time.as_unix_millis(),
            activity: now.activity.as_f64(),
            call: command.into(),
        }
    }

    pub fn read(&self) -> Result<(Digest, Now, Command), BadRecord> {
        Ok((read_digest(&self.after)?, self.now()?, self.call.read()?))
    }

    fn now(&self) -> Result<Now, BadRecord> {
        read_now(self.time, self.activity)
    }

    /// Lists the traces whose words this call would leave in the journal.
    pub fn worded(&self) -> Result<Vec<TraceId>, BadRecord> {
        let CallRecord::Form { random, engram, .. } = &self.call else {
            return Ok(Vec::new());
        };
        let id = EngramId::new(self.now()?.time, read_random(random)?).map_err(bad)?;
        Ok(engram
            .traces()
            .zip(0..=u16::MAX)
            .filter(|(trace, _)| trace.text.is_some())
            .map(|(_, number)| TraceId::new(id.clone(), TraceNumber::new(number)))
            .collect())
    }

    /// Removes the words of every trace that isn't kept.
    pub fn remove_words(&mut self, keep: impl Fn(&TraceId) -> bool) -> Result<(), BadRecord> {
        let removed: Vec<_> = self
            .worded()?
            .into_iter()
            .filter(|trace| !keep(trace))
            .map(|trace| trace.number().as_u16())
            .collect();
        if let CallRecord::Form { engram, .. } = &mut self.call {
            for (trace, number) in engram.traces_mut().zip(0..=u16::MAX) {
                if removed.contains(&number) {
                    trace.text = None;
                }
            }
        }
        Ok(())
    }
}

impl From<&Command> for CallRecord {
    fn from(command: &Command) -> Self {
        match command {
            Command::Wake {
                ticket,
                cue,
                budget,
            } => Self::Wake {
                ticket: ticket.as_str().to_owned(),
                cue: write_embedding(cue),
                budget: budget.as_u32(),
            },
            Command::Settle(settle) => Self::Settle {
                ticket: settle.ticket.as_str().to_owned(),
                verdicts: settle.verdicts.iter().map(JudgedRecord::from).collect(),
                situation: settle.situation.as_ref().map(write_embedding),
            },
            Command::Form {
                random,
                engram,
                alongside,
            } => Self::Form {
                random: BASE64_STANDARD.encode(random.as_bytes()),
                engram: (&**engram).into(),
                alongside: alongside.as_ref().map(|ticket| ticket.as_str().to_owned()),
            },
            Command::WeighSituation {
                trace,
                situation,
                weight,
            } => Self::WeighSituation {
                engram: trace.engram().as_str().to_owned(),
                trace: trace.number().as_u16(),
                situation: SituationRecord::new(situation, *weight),
            },
            Command::Forget { id } => Self::Forget {
                id: id.as_str().to_owned(),
            },
            Command::MakeRoom { room } => Self::MakeRoom {
                room: room.as_u32(),
            },
            Command::Advance => Self::Advance,
        }
    }
}

impl CallRecord {
    fn read(&self) -> Result<Command, BadRecord> {
        Ok(match self {
            Self::Wake {
                ticket,
                cue,
                budget,
            } => Command::Wake {
                ticket: Ticket::parse(ticket).map_err(bad)?,
                cue: read_embedding(cue)?,
                budget: TokenCount::new(*budget),
            },
            Self::Settle {
                ticket,
                verdicts,
                situation,
            } => Command::Settle(Settle {
                ticket: Ticket::parse(ticket).map_err(bad)?,
                verdicts: verdicts
                    .iter()
                    .map(JudgedRecord::read)
                    .collect::<Result<_, _>>()?,
                situation: situation.as_deref().map(read_embedding).transpose()?,
            }),
            Self::Form {
                random,
                engram,
                alongside,
            } => Command::Form {
                random: read_random(random)?,
                engram: Box::new(engram.read()?),
                alongside: alongside
                    .as_deref()
                    .map(Ticket::parse)
                    .transpose()
                    .map_err(bad)?,
            },
            Self::WeighSituation {
                engram,
                trace,
                situation,
            } => {
                let engram = EngramId::parse(engram).map_err(bad)?;
                let (situation, weight) = situation.read()?;
                Command::WeighSituation {
                    trace: TraceId::new(engram, TraceNumber::new(*trace)),
                    situation,
                    weight,
                }
            }
            Self::Forget { id } => Command::Forget {
                id: EngramId::parse(id).map_err(bad)?,
            },
            Self::MakeRoom { room } => Command::MakeRoom {
                room: TokenCount::new(*room),
            },
            Self::Advance => Command::Advance,
        })
    }
}

impl From<&(TraceId, Verdict)> for JudgedRecord {
    fn from((trace, verdict): &(TraceId, Verdict)) -> Self {
        Self {
            engram: trace.engram().as_str().to_owned(),
            trace: trace.number().as_u16(),
            verdict: match verdict {
                Verdict::Unchecked => VerdictRecord::Unchecked,
                Verdict::Used(credit) => VerdictRecord::Used(credit.as_f64()),
                Verdict::Unused(missed) => VerdictRecord::Unused(missed.as_f64()),
            },
        }
    }
}

impl JudgedRecord {
    fn read(&self) -> Result<(TraceId, Verdict), BadRecord> {
        let engram = EngramId::parse(&self.engram).map_err(bad)?;
        let verdict = match self.verdict {
            VerdictRecord::Unchecked => Verdict::Unchecked,
            VerdictRecord::Used(credit) => Verdict::Used(Credit::new(credit).map_err(bad)?),
            VerdictRecord::Unused(missed) => {
                Verdict::Unused(MissedChance::new(missed).map_err(bad)?)
            }
        };
        Ok((TraceId::new(engram, TraceNumber::new(self.trace)), verdict))
    }
}

/// An engram as it was given, without what it was associated with.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EngramRecord {
    gist: TraceRecord,
    details: Vec<TraceRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    replaces: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TraceRecord {
    /// The words, unless they were removed because the memory lost them.
    text: Option<String>,
    cue: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    situations: Vec<SituationRecord>,
    tokens: u32,
    viscosity: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ends_at: Option<u64>,
}

/// A situation in which a trace matters, and how much.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SituationRecord {
    cue: String,
    weight: f64,
}

impl SituationRecord {
    fn new(situation: &Embedding, weight: Probability) -> Self {
        Self {
            cue: write_embedding(situation),
            weight: weight.as_f64(),
        }
    }

    fn read(&self) -> Result<(Embedding, Probability), BadRecord> {
        let weight = Probability::new(self.weight).map_err(bad)?;
        Ok((read_embedding(&self.cue)?, weight))
    }
}

impl From<&NewEngram> for EngramRecord {
    fn from(engram: &NewEngram) -> Self {
        Self {
            gist: TraceRecord::new(engram.gist(), None),
            details: engram
                .details()
                .iter()
                .map(|detail| TraceRecord::new(detail.trace(), detail.ends_at()))
                .collect(),
            replaces: engram.replaces().map(|id| id.as_str().to_owned()),
        }
    }
}

impl EngramRecord {
    pub fn read(&self) -> Result<NewEngram, BadRecord> {
        let mut details = self.details.iter().map(TraceRecord::read_detail);
        let first = details
            .next()
            .ok_or_else(|| BadRecord("the engram has no details".to_owned()))??;
        let mut engram = NewEngram::new(self.gist.read()?, first);
        for detail in details {
            engram = engram.with(detail?).map_err(bad)?;
        }
        Ok(match &self.replaces {
            Some(old) => engram.replacing(EngramId::parse(old).map_err(bad)?),
            None => engram,
        })
    }

    fn traces(&self) -> impl Iterator<Item = &TraceRecord> {
        std::iter::once(&self.gist).chain(&self.details)
    }

    fn traces_mut(&mut self) -> impl Iterator<Item = &mut TraceRecord> {
        std::iter::once(&mut self.gist).chain(&mut self.details)
    }
}

impl TraceRecord {
    fn new(trace: &NewTrace, ends_at: Option<Time>) -> Self {
        Self {
            text: Some(trace.text().as_str().to_owned()),
            cue: write_embedding(trace.cue()),
            situations: trace
                .situations()
                .iter()
                .map(|(situation, weight)| SituationRecord::new(situation, *weight))
                .collect(),
            tokens: trace.tokens().as_u32(),
            viscosity: trace.viscosity().as_f64(),
            ends_at: ends_at.map(Time::as_unix_millis),
        }
    }

    fn read(&self) -> Result<NewTrace, BadRecord> {
        let mut trace = NewTrace::new(
            MemoryText::new(self.text.as_deref().unwrap_or(REMOVED)).map_err(bad)?,
            read_embedding(&self.cue)?,
            TokenCount::new(self.tokens),
            Viscosity::new(self.viscosity).map_err(bad)?,
        );
        for situation in &self.situations {
            let (situation, weight) = situation.read()?;
            trace = trace.also_woken_by(situation, weight);
        }
        Ok(trace)
    }

    fn read_detail(&self) -> Result<NewDetail, BadRecord> {
        let trace = self.read()?;
        Ok(match self.ends_at {
            Some(ends_at) => trace.until(Time::from_unix_millis(ends_at).map_err(bad)?),
            None => trace.into(),
        })
    }
}

fn write_digest(digest: Digest) -> String {
    format!("{:016x}", digest.as_u64())
}

fn read_digest(text: &str) -> Result<Digest, BadRecord> {
    u64::from_str_radix(text, 16)
        .map(Digest::from_u64)
        .map_err(bad)
}

fn read_now(time: u64, activity: f64) -> Result<Now, BadRecord> {
    let time = Time::from_unix_millis(time).map_err(bad)?;
    Ok(Now::new(time, Activity::new(activity).map_err(bad)?))
}

/// Writes the exact bits, four bytes a number, lowest byte first.
fn write_embedding(embedding: &Embedding) -> String {
    let bytes: Vec<u8> = embedding
        .as_slice()
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect();
    BASE64_STANDARD.encode(bytes)
}

fn read_embedding(text: &str) -> Result<Embedding, BadRecord> {
    let bytes = BASE64_STANDARD.decode(text).map_err(bad)?;
    let (numbers, []) = bytes.as_chunks() else {
        return Err(BadRecord("an embedding is cut off".to_owned()));
    };
    Embedding::new(numbers.iter().copied().map(f32::from_le_bytes).collect()).map_err(bad)
}

fn read_random(text: &str) -> Result<RandomBytes, BadRecord> {
    let bytes = BASE64_STANDARD.decode(text).map_err(bad)?;
    <[u8; RandomBytes::LEN]>::try_from(bytes)
        .map(RandomBytes::new)
        .map_err(|_| BadRecord("there aren't ten random bytes".to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::collection::vec;
    use proptest::option;
    use proptest::prelude::*;

    fn time() -> impl Strategy<Value = Time> {
        (0..=Time::MAX.as_unix_millis())
            .prop_filter_map("a valid time", |millis| Time::from_unix_millis(millis).ok())
    }

    fn random() -> impl Strategy<Value = RandomBytes> {
        any::<[u8; RandomBytes::LEN]>().prop_map(RandomBytes::new)
    }

    fn activity() -> impl Strategy<Value = Activity> {
        (0.0..=f64::MAX).prop_filter_map("a valid activity", |value| Activity::new(value).ok())
    }

    fn embedding() -> impl Strategy<Value = Embedding> {
        vec(proptest::num::f32::ANY, 1..6)
            .prop_filter_map("a valid embedding", |values| Embedding::new(values).ok())
    }

    fn engram_id() -> impl Strategy<Value = EngramId> {
        (time(), random()).prop_filter_map("a valid ID", |(time, random)| {
            EngramId::new(time, random).ok()
        })
    }

    fn ticket() -> impl Strategy<Value = Ticket> {
        (time(), random()).prop_filter_map("a valid ticket", |(time, random)| {
            Ticket::new(time, random).ok()
        })
    }

    fn weight() -> impl Strategy<Value = Probability> {
        (0.0..=1.0).prop_filter_map("a valid weight", |value| Probability::new(value).ok())
    }

    fn trace() -> impl Strategy<Value = NewTrace> {
        let viscosity = (f64::MIN_POSITIVE..=f64::MAX)
            .prop_filter_map("a valid viscosity", |value| Viscosity::new(value).ok());
        let text = any::<String>().prop_filter_map("some words", |text| MemoryText::new(text).ok());
        let cues = (embedding(), vec((embedding(), weight()), 0..3));
        (text, cues, any::<u32>(), viscosity).prop_map(
            |(text, (first, more), tokens, viscosity)| {
                let trace = NewTrace::new(text, first, TokenCount::new(tokens), viscosity);
                more.into_iter().fold(trace, |trace, (situation, weight)| {
                    trace.also_woken_by(situation, weight)
                })
            },
        )
    }

    fn detail() -> impl Strategy<Value = NewDetail> {
        (trace(), option::of(time())).prop_map(|(trace, ends_at)| match ends_at {
            Some(ends_at) => trace.until(ends_at),
            None => trace.into(),
        })
    }

    fn engram() -> impl Strategy<Value = NewEngram> {
        let details = (detail(), vec(detail(), 0..4));
        (trace(), details, option::of(engram_id())).prop_filter_map(
            "a valid engram",
            |(gist, (first, more), replaces)| {
                let engram = more
                    .into_iter()
                    .try_fold(NewEngram::new(gist, first), NewEngram::with)
                    .ok()?;
                Some(match replaces {
                    Some(old) => engram.replacing(old),
                    None => engram,
                })
            },
        )
    }

    fn verdict() -> impl Strategy<Value = Verdict> {
        prop_oneof![
            Just(Verdict::Unchecked),
            (0.0..=1.0).prop_filter_map("a valid credit", |value| {
                Credit::new(value).ok().map(Verdict::Used)
            }),
            (0.0..=1.0).prop_filter_map("a valid chance", |value| {
                MissedChance::new(value).ok().map(Verdict::Unused)
            }),
        ]
    }

    fn command() -> impl Strategy<Value = Command> {
        let judged = (engram_id(), any::<u16>(), verdict()).prop_map(|(id, number, verdict)| {
            (TraceId::new(id, TraceNumber::new(number)), verdict)
        });
        prop_oneof![
            (ticket(), embedding(), any::<u32>()).prop_map(|(ticket, cue, budget)| Command::Wake {
                ticket,
                cue,
                budget: TokenCount::new(budget),
            }),
            (ticket(), vec(judged, 0..4), option::of(embedding())).prop_map(
                |(ticket, verdicts, situation)| {
                    Command::Settle(Settle {
                        ticket,
                        verdicts,
                        situation,
                    })
                }
            ),
            (random(), engram(), option::of(ticket())).prop_map(|(random, engram, alongside)| {
                Command::Form {
                    random,
                    engram: Box::new(engram),
                    alongside,
                }
            }),
            (engram_id(), any::<u16>(), embedding(), weight()).prop_map(
                |(id, number, situation, weight)| Command::WeighSituation {
                    trace: TraceId::new(id, TraceNumber::new(number)),
                    situation,
                    weight,
                }
            ),
            engram_id().prop_map(|id| Command::Forget { id }),
            any::<u32>().prop_map(|room| Command::MakeRoom {
                room: TokenCount::new(room),
            }),
            Just(Command::Advance),
        ]
    }

    proptest! {
        #[test]
        fn every_call_reads_back_exactly(
            digest in any::<u64>(),
            (time, activity) in (time(), activity()),
            command in command(),
        ) {
            let (digest, now) = (Digest::from_u64(digest), Now::new(time, activity));
            let line = serde_json::to_string(&EntryRecord::new(digest, now, &command))?;
            prop_assert!(!line.contains('\n'), "a call has to fit on one line");
            let read = serde_json::from_str::<EntryRecord>(&line)?.read();
            prop_assert_eq!(read, Ok((digest, now, command)));
        }

        #[test]
        fn embedding_keeps_every_bit(embedding in embedding()) {
            let bits = |embedding: &Embedding| -> Vec<u32> {
                embedding.as_slice().iter().map(|value| value.to_bits()).collect()
            };
            let read = read_embedding(&write_embedding(&embedding));
            prop_assert_eq!(read.as_ref().map(bits), Ok(bits(&embedding)));
        }
    }

    #[test]
    fn journal_from_a_newer_version_is_not_guessed_at() -> Result<(), Box<dyn Error>> {
        let recorded = include_str!("../../tests/recorded/every-call.jsonl");
        let header = recorded.lines().next().unwrap_or_default();
        let newer = header.replace("\"format\":12", "\"format\":13");
        let read = serde_json::from_str::<HeaderRecord>(&newer)?.read();
        assert_eq!(
            read.err(),
            Some(BadRecord(
                "it has format 13, and this version reads format 12".to_owned()
            ))
        );
        Ok(())
    }
}
