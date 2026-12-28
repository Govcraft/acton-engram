use acton_engram::Change;

use crate::common::{TestResult, alive, day, dinner, experience, memory_of, piece, random};

#[test]
fn forgetting_removes_every_piece_at_once() -> TestResult {
    let (mut memory, id) = memory_of(dinner()?)?;
    assert_eq!(
        memory.forget(day(1)?, &id)?,
        vec![Change::Forgotten { id: id.clone() }]
    );
    assert_eq!(alive(&memory), Vec::<u16>::new());
    assert_eq!(memory.forget(day(1)?, &id)?, vec![], "it is already gone");
    Ok(())
}

#[test]
fn newer_experience_takes_the_place_of_the_one_it_replaces() -> TestResult {
    let (mut memory, old) = memory_of(experience("Ana's city", vec![piece("Porto", 16.0)?])?)?;
    let moved = experience("Ana's city", vec![piece("Lisbon", 16.0)?])?.replacing(old.clone());

    let changes = memory.remember(day(1)?, random(2), moved)?;

    let [
        Change::Formed { id, .. },
        Change::Superseded { old: gone, by },
    ] = changes.as_slice()
    else {
        return Err(format!("unexpected changes {changes:?}").into());
    };
    assert_eq!((gone, by), (&old, id));
    assert!(memory.pieces().all(|piece| piece.experience() == id));
    Ok(())
}

#[test]
fn replacing_an_experience_that_has_faded_just_forms_the_new_one() -> TestResult {
    let (mut memory, old) = memory_of(experience("Ana's city", vec![piece("Porto", 1.0)?])?)?;
    memory.fade(day(20)?)?;
    let moved = experience("Ana's city", vec![piece("Lisbon", 1.0)?])?.replacing(old);

    let changes = memory.remember(day(20)?, random(2), moved)?;

    assert!(matches!(changes.as_slice(), [Change::Formed { .. }]));
    Ok(())
}
