use acton_engram::{
    Activity, Embedding, MemoryError, MemoryId, MemoryText, NewTrace, Now, Probability, TokenCount,
    TraceNumber, Viscosity,
};

use crate::common::{
    ALONG, PLENTY, TestResult, date, day, dinner, embedding, engram, form, memory_of, random,
    rules, trace,
};

#[test]
fn earlier_time_is_refused_and_changes_nothing() -> TestResult {
    let (mut memory, id) = memory_of(dinner()?)?;
    let (mut twin, _) = memory_of(dinner()?)?;
    memory.fade(day(2)?)?;
    twin.fade(day(2)?)?;
    let expected = MemoryError::TimeWentBack {
        latest: date(2)?,
        given: date(1)?,
    };

    assert_eq!(memory.fade(day(1)?), Err(expected.clone()));
    assert_eq!(memory.forget(day(1)?, &id), Err(expected.clone()));
    assert_eq!(
        memory.form(day(1)?, random(2), dinner()?),
        Err(expected.clone())
    );
    assert_eq!(
        memory.wake(day(1)?, &embedding(ALONG)?, PLENTY),
        Err(expected)
    );
    assert_eq!(memory, twin);
    Ok(())
}

#[test]
fn lower_activity_is_refused_and_changes_nothing() -> TestResult {
    let (mut memory, _) = memory_of(dinner()?)?;
    let (mut twin, _) = memory_of(dinner()?)?;
    memory.fade(day(2)?)?;
    twin.fade(day(2)?)?;
    let (latest, given) = (Activity::new(2.0)?, Activity::new(1.5)?);

    let result = memory.fade(Now::new(date(3)?, given));

    assert_eq!(result, Err(MemoryError::ActivityWentBack { latest, given }));
    assert_eq!(memory, twin);
    Ok(())
}

#[test]
fn what_could_not_be_settled_comes_back_and_can_be_settled_later() -> TestResult {
    let (mut memory, _) = memory_of(dinner()?)?;
    let (mut twin, _) = memory_of(dinner()?)?;
    memory.fade(day(2)?)?;
    twin.fade(day(2)?)?;
    let woken = memory.wake(day(2)?, &embedding(ALONG)?, PLENTY)?;

    let Err(unsettled) = memory.settle(day(1)?, woken) else {
        return Err("the clock went back".into());
    };

    assert!(matches!(
        unsettled.error(),
        MemoryError::TimeWentBack { .. }
    ));
    assert_eq!(memory, twin);
    let settled = memory.settle(day(3)?, unsettled.into_woken())?;
    assert_eq!(settled.used().count(), 5, "the gist and four details");
    Ok(())
}

#[test]
fn what_woke_in_one_memory_cannot_change_another() -> TestResult {
    let (mut memory, _) = memory_of(dinner()?)?;
    let mut other = acton_engram::Memory::new(MemoryId::new(date(0)?, random(9))?, rules()?);
    form(&mut other, day(0)?, 1, dinner()?)?;
    let woken = other.wake(day(0)?, &embedding(ALONG)?, PLENTY)?;
    let expected = MemoryError::WrongMemory {
        woke_in: other.id().clone(),
    };

    let Err(unsettled) = memory.settle(day(0)?, woken) else {
        return Err("it woke in another memory".into());
    };
    assert_eq!(unsettled.error(), &expected);

    let settled = other.settle(day(0)?, unsettled.into_woken())?;
    let new = engram("Lunch", [trace("soup", 1.0)?])?.alongside(&settled);
    assert_eq!(memory.form(day(0)?, random(2), new), Err(expected));
    assert_eq!(memory, memory_of(dinner()?)?.0);
    Ok(())
}

#[test]
fn repeated_random_bytes_are_refused_instead_of_overwriting() -> TestResult {
    let (mut memory, id) = memory_of(dinner()?)?;
    assert_eq!(
        memory.form(day(0)?, random(1), dinner()?),
        Err(MemoryError::DuplicateId { id })
    );
    assert_eq!(memory, memory_of(dinner()?)?.0);
    Ok(())
}

#[test]
fn refused_engram_does_not_fade_or_replace_anything() -> TestResult {
    let (mut memory, id) = memory_of(dinner()?)?;
    let too_long = Embedding::new(vec![1.0; 3])?;
    let own_cue = NewTrace::new(
        MemoryText::new("from another embedding model")?,
        too_long.clone(),
        TokenCount::new(10),
        Viscosity::NORMAL,
    );
    let other_cue = trace("a second cue from another model", 1.0)?
        .also_woken_by(too_long, Probability::new(1.0)?);
    for bad in [own_cue, other_cue] {
        let new = engram("Mixed", [trace("fits", 1.0)?, bad])?.replacing(id.clone());
        assert!(matches!(
            memory.form(day(100)?, random(2), new),
            Err(MemoryError::WrongEmbeddingLength { .. })
        ));
    }
    assert_eq!(memory, memory_of(dinner()?)?.0);
    Ok(())
}

#[test]
fn detail_that_has_already_ended_is_refused() -> TestResult {
    let (mut memory, _) = memory_of(dinner()?)?;
    let over = trace("the sale ends today", 1.0)?.until(date(1)?);
    let new = engram("Shop", [trace("on 5th", 1.0)?.into(), over])?;
    assert_eq!(
        memory.form(day(1)?, random(2), new),
        Err(MemoryError::AlreadyEnded {
            detail: TraceNumber::new(2),
            ends_at: date(1)?,
            now: date(1)?,
        })
    );
    Ok(())
}
