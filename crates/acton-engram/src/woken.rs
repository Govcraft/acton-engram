use alloc::vec::Vec;

use crate::engram::Engram;
use crate::new_engram::NewEngram;
use crate::rules::Rules;
use crate::saving::{InvalidSave, Reader, Writer, impossible};
use crate::store::Store;
use crate::types::{
    Embedding, EngramId, MemoryId, MemoryText, Probability, Strength, Time, TokenCount, TraceId,
    TraceNumber,
};
use crate::verdict::Verdict;

/// The part of a memory that a cue triggered back into existence.
///
/// This is the only way to see what a memory holds. It is also the only way to
/// strengthen a trace: judge the traces here, then pass the whole value to
/// [`Memory::settle`](crate::Memory::settle). It can't be copied and settling
/// uses it up, so nothing is credited twice.
///
/// Dropping it instead leaves the memory as it was.
#[derive(Debug, PartialEq)]
#[must_use = "settle this in its memory, or what helped won't last longer"]
pub struct Woken {
    memory: MemoryId,
    cue: Embedding,
    engrams: Vec<WokenEngram>,
    tokens: TokenCount,
}

impl Woken {
    pub(crate) fn new(memory: MemoryId, cue: Embedding, engrams: Vec<WokenEngram>) -> Self {
        let tokens = engrams.iter().fold(TokenCount::ZERO, |total, engram| {
            total.saturating_add(engram.tokens)
        });
        Self {
            memory,
            cue,
            engrams,
            tokens,
        }
    }

    /// Writes everything except the words, which the memory still has or has
    /// lost for good.
    pub(crate) fn write(&self, writer: &mut Writer) {
        writer.embedding(&self.cue);
        writer.list(self.engrams.iter(), |writer, engram| engram.write(writer));
    }

    /// Reads what [`Woken::write`] wrote. `store` is what the memory held when it
    /// was saved, and `latest` when it had last changed.
    pub(crate) fn read(
        reader: &mut Reader<'_>,
        memory: &MemoryId,
        rules: &Rules,
        store: &Store,
        latest: Time,
    ) -> Result<Self, InvalidSave> {
        let cue = reader.embedding(rules.waking().embedding_length)?;
        let engrams = reader.list(|reader| WokenEngram::read(reader, store, latest))?;
        if engrams.is_sorted_by(|a, b| a.id < b.id) {
            Ok(Self::new(memory.clone(), cue, engrams))
        } else {
            Err(impossible("woken engrams are out of order"))
        }
    }

    /// Returns the engrams that woke, oldest first.
    #[must_use]
    pub const fn engrams(&self) -> &[WokenEngram] {
        self.engrams.as_slice()
    }

    /// Returns what all the woken text costs together.
    #[must_use]
    pub const fn tokens(&self) -> TokenCount {
        self.tokens
    }

    /// Lists every woken trace. A gist comes before the details of its engram.
    pub fn traces(&self) -> impl Iterator<Item = &WokenTrace> {
        self.engrams.iter().flat_map(WokenEngram::traces)
    }

    /// Lists every woken trace, to be [judged](WokenTrace::judge).
    pub fn traces_mut(&mut self) -> impl Iterator<Item = &mut WokenTrace> {
        self.engrams
            .iter_mut()
            .flat_map(|engram| engram.gist.iter_mut().chain(&mut engram.details))
    }

    pub(crate) const fn cue(&self) -> &Embedding {
        &self.cue
    }

    pub(crate) const fn memory(&self) -> &MemoryId {
        &self.memory
    }
}

/// What woke of one engram, as far as the budget allowed.
///
/// Show the model what woke, how long ago the engram formed and how many details
/// are silent. Tell it that a missing detail is an answer in
/// itself, and never save what it rebuilds as the memory.
#[derive(Debug, PartialEq)]
#[non_exhaustive]
pub struct WokenEngram {
    /// The engram.
    pub id: EngramId,
    /// When it formed.
    pub formed_at: Time,
    /// What it was about, if that woke. It gets the tokens that details leave, so
    /// a detail can wake without it.
    pub gist: Option<WokenTrace>,
    /// The details that woke, in their original order. There can be none.
    pub details: Vec<WokenTrace>,
    /// How many of its details have lost their words for good.
    pub silent: u16,
    /// How many of its details still have words but didn't wake, because they
    /// were unlikely to be needed or didn't fit the budget.
    pub left_out: u16,
    /// What all that woke of it costs together.
    pub tokens: TokenCount,
}

impl WokenEngram {
    fn write(&self, writer: &mut Writer) {
        writer.text(self.id.as_str());
        writer.u64(self.formed_at.as_unix_millis());
        writer.option(self.gist.as_ref(), |writer, gist| gist.write(writer));
        writer.list(self.details.iter(), |writer, detail| {
            writer.u16(detail.id.number().as_u16());
            detail.write(writer);
        });
        writer.u16(self.silent);
        writer.u16(self.left_out);
        writer.u32(self.tokens.as_u32());
    }

    fn read(reader: &mut Reader<'_>, store: &Store, latest: Time) -> Result<Self, InvalidSave> {
        let id = EngramId::parse(reader.text()?)
            .map_err(|_| impossible("a woken engram has no valid ID"))?;
        let formed_at = Time::from_unix_millis(reader.u64()?)
            .map_err(|_| impossible("the time of a woken engram is out of range"))?;
        if formed_at > latest {
            return Err(impossible("a woken engram formed after the last change"));
        }
        let engram = store.engram(&id);
        let gist = reader.option(|reader| {
            WokenTrace::read(reader, TraceId::new(id.clone(), TraceNumber::GIST), engram)
        })?;
        let details = reader.list(|reader| {
            let number = TraceNumber::new(reader.u16()?);
            WokenTrace::read(reader, TraceId::new(id.clone(), number), engram)
        })?;
        if !gist.iter().chain(&details).is_sorted_by(|a, b| a.id < b.id) {
            return Err(impossible("woken traces are out of order"));
        }
        if gist.is_none() && details.is_empty() {
            return Err(impossible("an engram woke without any trace"));
        }
        Ok(Self {
            id,
            formed_at,
            gist,
            details,
            silent: reader.u16()?,
            left_out: reader.u16()?,
            tokens: TokenCount::new(reader.u32()?),
        })
    }

    /// Lists the gist, if it woke, and then the details.
    pub fn traces(&self) -> impl Iterator<Item = &WokenTrace> {
        self.gist.iter().chain(&self.details)
    }
}

/// One woken trace.
#[derive(Debug, PartialEq)]
pub struct WokenTrace {
    id: TraceId,
    text: MemoryText,
    probability: Probability,
    strength: Strength,
    verdict: Verdict,
}

impl WokenTrace {
    fn write(&self, writer: &mut Writer) {
        writer.f64(self.probability.as_f64());
        writer.f64(self.strength.as_f64());
        self.verdict.write(writer);
    }

    /// Reads what [`WokenTrace::write`] wrote, and takes the words from `engram`,
    /// if the memory still has it.
    fn read(
        reader: &mut Reader<'_>,
        id: TraceId,
        engram: Option<&Engram>,
    ) -> Result<Self, InvalidSave> {
        let number = id.number();
        let exists = engram.map_or_else(
            || usize::from(number.as_u16()) <= NewEngram::MOST_DETAILS,
            |engram| engram.has(number),
        );
        if !exists {
            return Err(impossible("a trace woke that isn't there"));
        }
        Ok(Self {
            id,
            text: engram
                .and_then(|engram| engram.text(number))
                .map_or_else(MemoryText::lost, MemoryText::clone),
            probability: Probability::new(reader.f64()?)
                .map_err(|_| impossible("a probability is out of range"))?,
            strength: Strength::new(reader.f64()?)
                .map_err(|_| impossible("a strength is out of range"))?,
            verdict: Verdict::read(reader)?,
        })
    }

    pub(crate) const fn new(
        id: TraceId,
        text: MemoryText,
        probability: Probability,
        strength: Strength,
    ) -> Self {
        Self {
            id,
            text,
            probability,
            strength,
            verdict: Verdict::Unchecked,
        }
    }

    /// Returns which trace this is.
    #[must_use]
    pub const fn id(&self) -> &TraceId {
        &self.id
    }

    /// Returns what it says.
    #[must_use]
    pub const fn text(&self) -> &MemoryText {
        &self.text
    }

    /// Returns how likely it was to be needed when it woke.
    #[must_use]
    pub const fn probability(&self) -> Probability {
        self.probability
    }

    /// Returns how strong it was when it woke.
    #[must_use]
    pub const fn strength(&self) -> Strength {
        self.strength
    }

    /// Returns what it turned out to be worth, as far as anyone has said.
    #[must_use]
    pub const fn verdict(&self) -> Verdict {
        self.verdict
    }

    /// Says what the trace turned out to be worth. A later verdict replaces an
    /// earlier one.
    pub const fn judge(&mut self, verdict: Verdict) {
        self.verdict = verdict;
    }
}
