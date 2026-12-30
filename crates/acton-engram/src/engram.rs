use alloc::vec::Vec;

use crate::associations::Associations;
use crate::cues::Cues;
use crate::fade_reason::FadeReason;
use crate::new_detail::NewDetail;
use crate::new_engram::NewEngram;
use crate::new_trace::NewTrace;
use crate::now::Now;
use crate::rules::{FadeSettings, Rules};
use crate::saving::{InvalidSave, Reader, Writer, impossible};
use crate::situations::Situations;
use crate::spreading;
use crate::types::{
    Activity, CreditTotal, EngramId, MemoryText, Pair, Probability, Strength, Time, TokenCount,
    TraceId, TraceNumber,
};
use crate::vitality::Vitality;
use crate::woken::WokenTrace;

/// A remembered pattern of associations, dormant until something wakes it.
///
/// The gist always has words, because its type has no silent form. A detail
/// keeps its place when it falls silent, so a trace number always leads to the
/// same trace.
#[derive(Debug, Clone, PartialEq)]
pub struct Engram {
    formed_at: Time,
    gist: Dormant,
    details: Vec<Detail>,
    within: Associations<TraceNumber>,
}

/// A trace that still has words.
#[derive(Debug, Clone, PartialEq)]
struct Dormant {
    text: MemoryText,
    tokens: TokenCount,
    cues: Cues,
    vitality: Vitality,
}

/// A detail that has words, or only the cues that used to lead to them.
#[derive(Debug, Clone, PartialEq)]
enum Detail {
    Dormant {
        trace: Dormant,
        ends_at: Option<Time>,
    },
    Silent {
        cues: Cues,
    },
}

/// A trace that has words at the moment of waking, and how likely it is to be
/// needed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Living<'memory> {
    number: TraceNumber,
    trace: &'memory Dormant,
    strength: Strength,
    probability: Probability,
}

impl Living<'_> {
    pub const fn number(&self) -> TraceNumber {
        self.number
    }

    pub const fn tokens(&self) -> TokenCount {
        self.trace.tokens
    }

    pub const fn probability(&self) -> Probability {
        self.probability
    }

    /// Copies the trace out of the memory.
    pub fn show(&self, engram: &EngramId) -> WokenTrace {
        WokenTrace::new(
            TraceId::new(engram.clone(), self.number),
            self.trace.text.clone(),
            self.probability,
            self.strength,
        )
    }
}

impl Dormant {
    fn form(new: NewTrace, now: Activity, rules: &FadeSettings) -> Self {
        let (text, cue, tokens, viscosity) = new.into_parts();
        Self {
            text,
            tokens,
            cues: Cues::new(cue),
            vitality: Vitality::form(rules.formed, CreditTotal::NONE, viscosity, now, rules),
        }
    }
}

impl Dormant {
    fn write(&self, writer: &mut Writer) {
        writer.text(self.text.as_str());
        writer.u32(self.tokens.as_u32());
        self.cues.write(writer);
        self.vitality.write(writer);
    }

    fn read(
        reader: &mut Reader<'_>,
        latest: Now,
        rules: &Rules,
        situations: &Situations,
    ) -> Result<Self, InvalidSave> {
        Ok(Self {
            text: MemoryText::new(reader.text()?).map_err(|_| impossible("a text is blank"))?,
            tokens: TokenCount::new(reader.u32()?),
            cues: Cues::read(reader, rules.waking().embedding_length, situations)?,
            vitality: Vitality::read(reader, latest.activity, rules.traces())?,
        })
    }
}

impl Detail {
    fn write(&self, writer: &mut Writer) {
        match self {
            Self::Dormant { trace, ends_at } => {
                writer.u8(DORMANT);
                trace.write(writer);
                writer.option(*ends_at, |writer, at| writer.u64(at.as_unix_millis()));
            }
            Self::Silent { cues } => {
                writer.u8(SILENT);
                cues.write(writer);
            }
        }
    }

    fn read(
        reader: &mut Reader<'_>,
        latest: Now,
        rules: &Rules,
        situations: &Situations,
    ) -> Result<Self, InvalidSave> {
        match reader.u8()? {
            DORMANT => Ok(Self::Dormant {
                trace: Dormant::read(reader, latest, rules, situations)?,
                ends_at: reader.option(read_time)?,
            }),
            SILENT => Ok(Self::Silent {
                cues: Cues::read(reader, rules.waking().embedding_length, situations)?,
            }),
            _ => Err(impossible("a detail is neither dormant nor silent")),
        }
    }

    fn form(new: NewDetail, now: Activity, rules: &FadeSettings) -> Self {
        let (trace, ends_at) = new.into_parts();
        Self::Dormant {
            trace: Dormant::form(trace, now, rules),
            ends_at,
        }
    }

    const fn cues(&self) -> &Cues {
        match self {
            Self::Dormant { trace, .. } => &trace.cues,
            Self::Silent { cues } => cues,
        }
    }

    const fn dormant(&self) -> Option<&Dormant> {
        match self {
            Self::Dormant { trace, .. } => Some(trace),
            Self::Silent { .. } => None,
        }
    }

    /// Returns the trace if it still has words at `now`.
    fn living(&self, now: Now) -> Option<&Dormant> {
        match self.silence(now) {
            Some(_) => None,
            None => self.dormant(),
        }
    }

    /// Returns why the detail has lost its words by `now` although nothing has
    /// taken them away yet.
    fn silence(&self, now: Now) -> Option<FadeReason> {
        let Self::Dormant { trace, ends_at } = self else {
            return None;
        };
        let ended = ends_at
            .filter(|ends_at| *ends_at <= now.time)
            .map(|at| FadeReason::EndDate { at });
        let at = trace.vitality.faint_at();
        let faint = (at <= now.activity).then_some(FadeReason::TooFaint { at });
        ended.or(faint)
    }
}

impl Engram {
    pub fn write(&self, writer: &mut Writer) {
        writer.u64(self.formed_at.as_unix_millis());
        self.gist.write(writer);
        writer.list(self.details.iter(), |writer, detail| detail.write(writer));
        self.within
            .write(writer, |writer, number| writer.u16(number.as_u16()));
    }

    /// Reads what [`Engram::write`] wrote. `latest` is the moment of the last
    /// change to the memory, and `situations` are those that its traces can
    /// matter in.
    pub fn read(
        reader: &mut Reader<'_>,
        latest: Now,
        rules: &Rules,
        situations: &Situations,
    ) -> Result<Self, InvalidSave> {
        let formed_at = read_time(reader)?;
        if formed_at > latest.time {
            return Err(impossible("an engram formed after the last change"));
        }
        let gist = Dormant::read(reader, latest, rules, situations)?;
        let details = reader.list(|reader| Detail::read(reader, latest, rules, situations))?;
        if details.is_empty() || details.len() > NewEngram::MOST_DETAILS {
            return Err(impossible("an engram has no details, or too many"));
        }
        let within = Associations::read(reader, latest.activity, rules.associations(), |reader| {
            Some(TraceNumber::new(reader.u16()?))
                .filter(|number| usize::from(number.as_u16()) <= details.len())
                .ok_or_else(|| impossible("an association inside an engram leads out of it"))
        })?;
        Ok(Self {
            formed_at,
            gist,
            details,
            within,
        })
    }

    /// Returns the words of a trace, or `None` if they are gone.
    pub fn text(&self, number: TraceNumber) -> Option<&MemoryText> {
        self.trace(number).map(|trace| &trace.text)
    }

    /// Returns whether the engram has a trace with this number, silent or not.
    pub fn has(&self, number: TraceNumber) -> bool {
        usize::from(number.as_u16()) <= self.details.len()
    }

    pub fn form(new: NewEngram, now: Now, rules: &Rules) -> Self {
        let within = associate_all(&new, now.activity, rules.associations());
        let (gist, details) = new.into_parts();
        Self {
            formed_at: now.time,
            gist: Dormant::form(gist, now.activity, rules.traces()),
            details: details
                .into_iter()
                .map(|detail| Detail::form(detail, now.activity, rules.traces()))
                .collect(),
            within,
        }
    }

    /// Lists the cues of every trace in order, the silent ones included.
    pub fn cues(&self) -> impl Iterator<Item = &Cues> {
        core::iter::once(&self.gist.cues).chain(self.details.iter().map(Detail::cues))
    }

    /// Returns the cues of a trace, a silent one included.
    pub fn cues_mut(&mut self, number: TraceNumber) -> Option<&mut Cues> {
        let Some(place) = place(number) else {
            return Some(&mut self.gist.cues);
        };
        Some(match self.details.get_mut(place)? {
            Detail::Dormant { trace, .. } => &mut trace.cues,
            Detail::Silent { cues } => cues,
        })
    }

    pub const fn within(&self) -> &Associations<TraceNumber> {
        &self.within
    }

    pub const fn within_mut(&mut self) -> &mut Associations<TraceNumber> {
        &mut self.within
    }

    /// Returns whether anything is left at `now`. The gist stays for as long as
    /// a detail does, even once it would be too faint by itself.
    pub fn is_alive(&self, now: Now) -> bool {
        !self.gist.vitality.is_faint(now.activity)
            || self
                .details
                .iter()
                .any(|detail| detail.living(now).is_some())
    }

    /// Returns whether every detail is silent and the gist is too faint to stay
    /// by itself.
    pub fn is_over(&self, now: Activity) -> bool {
        self.gist.vitality.is_faint(now)
            && self.details.iter().all(|detail| detail.dormant().is_none())
    }

    pub const fn gist_faint_at(&self) -> Activity {
        self.gist.vitality.faint_at()
    }

    /// Lists the details that have lost their words by `now` although nothing
    /// has taken them away yet.
    pub fn silences(&self, now: Now) -> impl Iterator<Item = (TraceNumber, FadeReason)> {
        numbered(&self.details)
            .filter_map(move |(number, detail)| Some((number, detail.silence(now)?)))
    }

    /// Takes a detail's words away and keeps its cues. Returns whether it had
    /// any words.
    pub fn silence(&mut self, number: TraceNumber) -> bool {
        let Some(detail) = place(number).and_then(|place| self.details.get_mut(place)) else {
            return false;
        };
        let Detail::Dormant { trace, .. } = detail else {
            return false;
        };
        let cues = trace.cues.clone();
        *detail = Detail::Silent { cues };
        true
    }

    /// Returns how alive a trace is, or `None` if it is silent.
    pub fn vitality(&self, number: TraceNumber) -> Option<&Vitality> {
        self.trace(number).map(|trace| &trace.vitality)
    }

    pub fn vitality_mut(&mut self, number: TraceNumber) -> Option<&mut Vitality> {
        let Some(place) = place(number) else {
            return Some(&mut self.gist.vitality);
        };
        match self.details.get_mut(place)? {
            Detail::Dormant { trace, .. } => Some(&mut trace.vitality),
            Detail::Silent { .. } => None,
        }
    }

    /// Lists the traces that have words as of the last change, in the order of
    /// their numbers, with what they cost and when they become too faint. The
    /// gist lasts at least as long as every detail.
    pub fn lasting(&self) -> impl Iterator<Item = (TraceNumber, TokenCount, Activity)> {
        let details = || {
            numbered(&self.details)
                .filter_map(|(number, detail)| Some((number, detail.dormant()?)))
                .map(|(number, trace)| (number, trace.tokens, trace.vitality.faint_at()))
        };
        let longest = details()
            .map(|(_, _, faint_at)| faint_at)
            .fold(self.gist.vitality.faint_at(), Activity::max);
        core::iter::once((TraceNumber::GIST, self.gist.tokens, longest)).chain(details())
    }

    /// Lists the traces that have words as of the last change.
    pub fn numbers(&self) -> impl Iterator<Item = TraceNumber> {
        let details = numbered(&self.details)
            .filter(|(_, detail)| detail.dormant().is_some())
            .map(|(number, _)| number);
        core::iter::once(TraceNumber::GIST).chain(details)
    }

    pub fn end_dates(&self) -> impl Iterator<Item = Time> {
        self.details.iter().filter_map(|detail| match detail {
            Detail::Dormant { ends_at, .. } => *ends_at,
            Detail::Silent { .. } => None,
        })
    }

    /// Lists when each trace with words, and each association inside the
    /// engram, becomes too faint.
    pub fn faint_moments(&self) -> impl Iterator<Item = Activity> {
        let links = self.within.iter().map(|(_, link)| link.faint_at());
        self.numbers()
            .filter_map(|number| self.vitality(number))
            .map(Vitality::faint_at)
            .chain(links)
    }

    pub const fn formed_at(&self) -> Time {
        self.formed_at
    }

    /// Returns how many details have lost their words by `now`.
    pub fn silent(&self, now: Now) -> u16 {
        count(
            self.details
                .iter()
                .filter(|detail| detail.living(now).is_none()),
        )
    }

    /// Returns the gist, given how far each trace of this engram woke.
    pub fn living_gist(&self, now: Now, awake: &[f64], rules: &Rules) -> Living<'_> {
        living(TraceNumber::GIST, &self.gist, now, awake, rules)
    }

    /// Lists the details that have words at `now`, given how far each trace of
    /// this engram woke.
    pub fn living_details<'memory>(
        &'memory self,
        now: Now,
        awake: &[f64],
        rules: &Rules,
    ) -> Vec<Living<'memory>> {
        numbered(&self.details)
            .filter_map(|(number, detail)| {
                Some(living(number, detail.living(now)?, now, awake, rules))
            })
            .collect()
    }

    fn trace(&self, number: TraceNumber) -> Option<&Dormant> {
        place(number).map_or(Some(&self.gist), |place| self.details.get(place)?.dormant())
    }
}

/// Says which kind of detail was written.
const DORMANT: u8 = 0;
const SILENT: u8 = 1;

fn read_time(reader: &mut Reader<'_>) -> Result<Time, InvalidSave> {
    Time::from_unix_millis(reader.u64()?).map_err(|_| impossible("a time is out of range"))
}

/// Associates every trace of a new engram with every other.
fn associate_all(
    new: &NewEngram,
    now: Activity,
    rules: &FadeSettings,
) -> Associations<TraceNumber> {
    let traces: Vec<_> = (0..=u16::MAX)
        .map(TraceNumber::new)
        .zip(new.traces().map(NewTrace::viscosity))
        .collect();
    let mut within = Associations::new();
    for (place, (a, thickness)) in traces.iter().enumerate() {
        for (b, other) in traces.iter().skip(place + 1) {
            if let Some(pair) = Pair::new(*a, *b) {
                within.form(pair, thickness.thicker(*other), now, rules);
            }
        }
    }
    within
}

fn living<'memory>(
    number: TraceNumber,
    trace: &'memory Dormant,
    now: Now,
    awake: &[f64],
    rules: &Rules,
) -> Living<'memory> {
    let awake = awake.get(usize::from(number.as_u16())).copied();
    let strength = trace.vitality.strength_at(now.activity, rules.traces());
    Living {
        number,
        trace,
        strength,
        probability: spreading::eased(awake.unwrap_or(0.0), strength, rules.waking().ease),
    }
}

/// Lists details with their numbers. The gist is 0, so they start at 1.
fn numbered(details: &[Detail]) -> impl Iterator<Item = (TraceNumber, &Detail)> {
    (1..=u16::MAX).map(TraceNumber::new).zip(details)
}

/// Returns a detail's place in the list, or `None` for the gist.
fn place(number: TraceNumber) -> Option<usize> {
    usize::from(number.as_u16()).checked_sub(1)
}

/// Counts traces, of which an engram never has more than a `u16` can hold.
fn count<T>(traces: impl Iterator<Item = T>) -> u16 {
    traces.fold(0, |count: u16, _| count.saturating_add(1))
}
