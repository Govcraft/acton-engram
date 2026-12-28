use acton_engram::Change;

use crate::common::{TestResult, day, dinner, engram, memory_of, random, trace};

#[test]
fn forgetting_removes_every_trace_at_once() -> TestResult {
    let (mut memory, id) = memory_of(dinner()?)?;
    assert_eq!(
        memory.forget(day(1)?, &id)?,
        vec![Change::Forgotten { id: id.clone() }]
    );
    assert_eq!(memory.traces().count(), 0);
    assert_eq!(memory.forget(day(1)?, &id)?, vec![], "it is already gone");
    Ok(())
}

#[test]
fn newer_engram_takes_the_place_of_the_one_it_replaces() -> TestResult {
    let (mut memory, old) = memory_of(engram("Ana's city", [trace("Porto", 16.0)?])?)?;
    let moved = engram("Ana's city", [trace("Lisbon", 16.0)?])?.replacing(old.clone());

    let changes = memory.form(day(1)?, random(2), moved)?;

    let [
        Change::Formed { id, details: 1 },
        Change::Superseded { old: gone, by },
    ] = changes.as_slice()
    else {
        return Err(format!("unexpected changes {changes:?}").into());
    };
    assert_eq!((gone, by), (&old, id));
    assert!(memory.traces().all(|trace| trace.engram() == id));
    Ok(())
}

#[test]
fn replacing_an_engram_that_has_faded_just_forms_the_new_one() -> TestResult {
    let (mut memory, old) = memory_of(engram("Ana's city", [trace("Porto", 1.0)?])?)?;
    memory.fade(day(20)?)?;
    let moved = engram("Ana's city", [trace("Lisbon", 1.0)?])?.replacing(old);

    let changes = memory.form(day(20)?, random(2), moved)?;

    assert!(matches!(changes.as_slice(), [Change::Formed { .. }]));
    Ok(())
}
