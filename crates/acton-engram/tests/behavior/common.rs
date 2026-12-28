use core::error::Error;
use core::time::Duration;

use acton_engram::{
    Activity, Change, CreditTotal, Curve, Embedding, EmbeddingLength, Engram, ExperienceId,
    FadeSettings, MatchSettings, MemoryText, NewExperience, NewPiece, Now, PieceId, PieceNumber,
    Probability, RandomBytes, Rules, Strength, Time, TokenCount, Viscosity,
};

pub type TestResult = Result<(), Box<dyn Error>>;

/// 1 January 2027, when every test begins.
const START: u64 = 1_798_761_600_000;

pub const fn random(seed: u8) -> RandomBytes {
    RandomBytes::new([seed; RandomBytes::LEN])
}

pub fn date(days: u32) -> Result<Time, Box<dyn Error>> {
    Ok(Time::from_unix_millis(START)?.after(Duration::from_hours(24) * days))
}

/// A day on which the caller has counted one unit of activity for every day so
/// far.
pub fn day(days: u32) -> Result<Now, Box<dyn Error>> {
    Ok(Now::new(date(days)?, Activity::new(f64::from(days))?))
}

/// Settings under which a piece of viscosity 1 lasts about 15 units.
pub fn rules() -> Result<Rules, Box<dyn Error>> {
    Ok(Rules::new(
        FadeSettings {
            fade_activity: Activity::new(5.0)?,
            curve: Curve::EXPONENTIAL,
            floor: Strength::new(0.05)?,
            boost: Strength::new(0.5)?,
            boost_halves_at: CreditTotal::new(5.0)?,
            missed_chance: Activity::new(2.5)?,
            ceiling: Strength::new(1.5)?,
        },
        MatchSettings {
            slope: 12.0,
            middle: 0.7,
            least_probability: Probability::new(0.1)?,
            embedding_length: EmbeddingLength::new(2)?,
        },
    )?)
}

/// A piece that costs 10 tokens and points along the first axis.
pub fn piece(text: &str, viscosity: f64) -> Result<NewPiece, Box<dyn Error>> {
    piece_towards(text, viscosity, [1.0, 0.0])
}

pub fn piece_towards(
    text: &str,
    viscosity: f64,
    embedding: [f32; 2],
) -> Result<NewPiece, Box<dyn Error>> {
    Ok(NewPiece::new(
        MemoryText::new(text)?,
        Embedding::new(embedding.to_vec())?,
        TokenCount::new(10),
        Viscosity::new(viscosity)?,
    ))
}

/// An experience whose gist costs 4 tokens.
pub fn experience(gist: &str, pieces: Vec<NewPiece>) -> Result<NewExperience, Box<dyn Error>> {
    Ok(NewExperience::new(
        MemoryText::new(gist)?,
        TokenCount::new(4),
        pieces,
    )?)
}

/// Four pieces with viscosities 16, 4, 2 and 1, so the last fades first.
pub fn dinner() -> Result<NewExperience, Box<dyn Error>> {
    experience(
        "Dinner with Ana",
        vec![
            piece("Ana is allergic to peanuts", 16.0)?,
            piece("she is moving to Lisbon in March", 4.0)?,
            piece("we ate at the Thai place on 5th", 2.0)?,
            piece("it rained and we waited 20 minutes for a table", 1.0)?,
        ],
    )
}

/// The same settings with another curve.
pub fn rules_with_curve(curve: f64) -> Result<Rules, Box<dyn Error>> {
    let rules = rules()?;
    let fading = FadeSettings {
        curve: Curve::new(curve)?,
        ..rules.fading().clone()
    };
    Ok(Rules::new(fading, rules.matching().clone())?)
}

/// A memory that formed one experience on day 0, and its ID.
pub fn memory_of(new: NewExperience) -> Result<(Engram, ExperienceId), Box<dyn Error>> {
    memory_with(rules()?, new)
}

pub fn memory_with(
    rules: Rules,
    new: NewExperience,
) -> Result<(Engram, ExperienceId), Box<dyn Error>> {
    let mut memory = Engram::new(rules);
    let changes = memory.remember(day(0)?, random(1), new)?;
    let [Change::Formed { id, .. }] = changes.as_slice() else {
        return Err(format!("expected one experience to form, got {changes:?}").into());
    };
    let id = id.clone();
    Ok((memory, id))
}

pub const fn piece_id(id: ExperienceId, number: u16) -> PieceId {
    PieceId::new(id, PieceNumber::new(number))
}

pub fn alive(memory: &Engram) -> Vec<u16> {
    memory
        .pieces()
        .map(|piece| piece.number().as_u16())
        .collect()
}
