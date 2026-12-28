//! How calls are written down. Reading a record gives back exactly the values
//! that it was made from.

use std::error::Error;
use std::fmt;
use std::num::NonZeroUsize;

use acton_engram::{
    Activity, Credit, CreditTotal, Curve, Embedding, EmbeddingLength, EngramId, FadeSettings, Hops,
    MemoryId, MemoryText, MissedChance, NewDetail, NewEngram, NewTrace, Now, Probability,
    RandomBytes, Rules, Strength, Time, TokenCount, TraceId, TraceNumber, Verdict, Viscosity,
    WakeSettings,
};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde::{Deserialize, Serialize};

use crate::command::Command;
use crate::digest::Digest;
use crate::home::Settings;
use crate::messages::Settle;
use crate::types::Ticket;

/// The number that the first line begins with. Change it when a journal
/// written by this version can't be read by the last one.
const FORMAT: u32 = 1;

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

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeaderRecord {
    format: u32,
    memory: String,
    most_tickets: NonZeroUsize,
    traces: FadeRecord,
    associations: FadeRecord,
    waking: WakingRecord,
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
struct WakingRecord {
    slope: f64,
    middle: f64,
    hops: u8,
    ease: f64,
    least_probability: f64,
    missed_chance: f64,
    embedding_length: usize,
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
                slope: waking.slope,
                middle: waking.middle,
                hops: waking.hops.as_u8(),
                ease: waking.ease,
                least_probability: waking.least_probability.as_f64(),
                missed_chance: waking.missed_chance.as_f64(),
                embedding_length: waking.embedding_length.as_usize(),
            },
        }
    }

    pub fn read(&self) -> Result<(MemoryId, Settings), BadRecord> {
        if self.format != FORMAT {
            return Err(BadRecord(format!(
                "it has format {}, and this version reads format {FORMAT}",
                self.format
            )));
        }
        let waking = WakeSettings {
            slope: self.waking.slope,
            middle: self.waking.middle,
            hops: Hops::new(self.waking.hops).map_err(bad)?,
            ease: self.waking.ease,
            least_probability: Probability::new(self.waking.least_probability).map_err(bad)?,
            missed_chance: Activity::new(self.waking.missed_chance).map_err(bad)?,
            embedding_length: EmbeddingLength::new(self.waking.embedding_length).map_err(bad)?,
        };
        let rules =
            Rules::new(self.traces.read()?, self.associations.read()?, waking).map_err(bad)?;
        let settings = Settings {
            rules,
            most_tickets: self.most_tickets,
        };
        Ok((MemoryId::parse(&self.memory).map_err(bad)?, settings))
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
    },
    Form {
        random: String,
        engram: EngramRecord,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        alongside: Option<String>,
    },
    Forget {
        id: String,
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
            after: format!("{:016x}", after.as_u64()),
            time: now.time.as_unix_millis(),
            activity: now.activity.as_f64(),
            call: command.into(),
        }
    }

    pub fn read(&self) -> Result<(Digest, Now, Command), BadRecord> {
        let after = u64::from_str_radix(&self.after, 16).map_err(bad)?;
        Ok((Digest::from_u64(after), self.now()?, self.call.read()?))
    }

    fn now(&self) -> Result<Now, BadRecord> {
        let time = Time::from_unix_millis(self.time).map_err(bad)?;
        Ok(Now::new(time, Activity::new(self.activity).map_err(bad)?))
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
            Command::Forget { id } => Self::Forget {
                id: id.as_str().to_owned(),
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
            Self::Settle { ticket, verdicts } => Command::Settle(Settle {
                ticket: Ticket::parse(ticket).map_err(bad)?,
                verdicts: verdicts
                    .iter()
                    .map(JudgedRecord::read)
                    .collect::<Result<_, _>>()?,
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
            Self::Forget { id } => Command::Forget {
                id: EngramId::parse(id).map_err(bad)?,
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
    cues: Vec<String>,
    tokens: u32,
    viscosity: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ends_at: Option<u64>,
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
            cues: trace.cues().map(write_embedding).collect(),
            tokens: trace.tokens().as_u32(),
            viscosity: trace.viscosity().as_f64(),
            ends_at: ends_at.map(Time::as_unix_millis),
        }
    }

    fn read(&self) -> Result<NewTrace, BadRecord> {
        let mut cues = self.cues.iter().map(|cue| read_embedding(cue));
        let first = cues
            .next()
            .ok_or_else(|| BadRecord("a trace has no cues".to_owned()))??;
        let mut trace = NewTrace::new(
            MemoryText::new(self.text.as_deref().unwrap_or(REMOVED)).map_err(bad)?,
            first,
            TokenCount::new(self.tokens),
            Viscosity::new(self.viscosity).map_err(bad)?,
        );
        for cue in cues {
            trace = trace.also_woken_by(cue?);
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
