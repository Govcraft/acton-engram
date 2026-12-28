use acton_engram::{
    Activity, Embedding, EngramError, MemoryText, NewPiece, Now, PieceNumber, TokenCount, Viscosity,
};

use crate::common::{TestResult, alive, date, day, dinner, experience, memory_of, piece, random};

#[test]
fn earlier_time_is_refused_and_changes_nothing() -> TestResult {
    let (mut memory, id) = memory_of(dinner()?)?;
    memory.fade(day(2)?)?;
    let before = memory.clone();
    let expected = EngramError::TimeWentBack {
        latest: date(2)?,
        given: date(1)?,
    };

    assert_eq!(memory.fade(day(1)?), Err(expected.clone()));
    assert_eq!(memory.forget(day(1)?, &id), Err(expected.clone()));
    assert_eq!(
        memory.remember(day(1)?, random(2), dinner()?),
        Err(expected)
    );
    assert_eq!(memory, before);
    Ok(())
}

#[test]
fn lower_activity_is_refused_and_changes_nothing() -> TestResult {
    let (mut memory, _) = memory_of(dinner()?)?;
    memory.fade(day(2)?)?;
    let before = memory.clone();
    let (latest, given) = (Activity::new(2.0)?, Activity::new(1.5)?);

    let result = memory.fade(Now::new(date(3)?, given));

    assert_eq!(result, Err(EngramError::ActivityWentBack { latest, given }));
    assert_eq!(memory, before);
    Ok(())
}

#[test]
fn repeated_random_bytes_are_refused_instead_of_overwriting() -> TestResult {
    let (mut memory, id) = memory_of(dinner()?)?;
    let before = memory.clone();
    assert_eq!(
        memory.remember(day(0)?, random(1), dinner()?),
        Err(EngramError::DuplicateId { id })
    );
    assert_eq!(memory, before);
    Ok(())
}

#[test]
fn refused_experience_does_not_fade_or_replace_anything() -> TestResult {
    let (mut memory, id) = memory_of(dinner()?)?;
    let before = memory.clone();
    let too_long = NewPiece::new(
        MemoryText::new("from another embedding model")?,
        Embedding::new(vec![1.0; 3])?,
        TokenCount::new(10),
        Viscosity::NORMAL,
    );
    let new = experience("Mixed", vec![piece("fits", 1.0)?, too_long])?.replacing(id);

    let result = memory.remember(day(100)?, random(2), new);

    assert!(matches!(
        result,
        Err(EngramError::WrongEmbeddingLength { .. })
    ));
    assert_eq!(memory, before);
    Ok(())
}

#[test]
fn piece_that_has_already_ended_is_refused() -> TestResult {
    let (mut memory, _) = memory_of(dinner()?)?;
    let over = piece("the sale ends today", 1.0)?.ending_at(date(1)?);
    let new = experience("Shop", vec![piece("on 5th", 1.0)?, over])?;
    assert_eq!(
        memory.remember(day(1)?, random(2), new),
        Err(EngramError::AlreadyEnded {
            piece: PieceNumber::new(1),
            ends_at: date(1)?,
            now: date(1)?,
        })
    );
    Ok(())
}

#[test]
fn largest_allowed_experience_can_form() -> TestResult {
    let pieces = vec![piece("one of many", 1.0)?; usize::from(u16::MAX)];
    let (memory, _) = memory_of(experience("A very long day", pieces)?)?;
    assert_eq!(alive(&memory).len(), usize::from(u16::MAX));
    Ok(())
}
