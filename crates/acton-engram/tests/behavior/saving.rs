use core::error::Error;

use acton_engram::{
    Activity, Change, Credit, Curve, EngramId, FadeSettings, Hops, InvalidSave, Memory,
    MissedChance, NewDetail, Now, Rules, SavedMemory, Strength, TraceId, Verdict, WakeSettings,
};

use crate::common::{
    ALONG, PLENTY, TestResult, date, day, dinner, embedding, empty, engram, form, matching, settle,
    trace, trace_towards, traces,
};

const SECRET: &str = "Ana is allergic to peanuts";
const USED: Verdict = Verdict::Used(Credit::FULL);

/// The save of [`eventful`] that an earlier build made.
const RECORDED: &[u8] = include_bytes!("../recorded/memory-1.bin");

/// How many bytes the version takes at the start, and the checksum at the end.
const VERSION: usize = 4;
const CHECKSUM: usize = 8;

/// A memory that holds one of everything: silent details, an end date, several
/// cues, credit, and associations inside and across engrams.
fn eventful() -> Result<(Memory, EngramId), Box<dyn Error>> {
    let associations = FadeSettings {
        fade_activity: Activity::new(20.0)?,
        curve: Curve::new(0.7)?,
        formed: Strength::new(0.5)?,
        ceiling: Strength::ONE,
        ..traces()?
    };
    let waking = WakeSettings {
        hops: Hops::new(2)?,
        ease: 1.0,
        ..matching()?
    };
    let mut memory = empty(Rules::new(traces()?, associations, waking)?)?;
    let first = form(&mut memory, day(0)?, 1, dinner()?)?;
    settle(&mut memory, day(2)?, |_| Some(USED))?;
    let trip = engram(
        "The trip to Lisbon",
        [
            trace("the flight leaves at 7:40", 8.0)?.until(date(200)?),
            NewDetail::from(trace_towards("the hotel is in Alfama", 8.0, [0.6, 0.8])?),
        ],
    )?;
    form(&mut memory, day(3)?, 2, trip)?;
    let together = settle(&mut memory, day(4)?, |trace| {
        (trace.number().as_u16() < 2).then_some(USED)
    })?;
    settle(&mut memory, day(5)?, |trace| {
        (trace.number().as_u16() == 2).then_some(Verdict::Unused(MissedChance::FULL))
    })?;
    let faded = memory.fade(day(25)?)?;

    // The tests are only worth something if all of that is there.
    let across = |(a, b): &(TraceId, TraceId)| a.engram() != b.engram();
    let formed =
        |change: &Change| matches!(change, Change::Associated { between, .. } if across(between));
    let ended =
        |change: &Change| matches!(change, Change::Dissociated { between, .. } if across(between));
    let silent = |change: &Change| matches!(change, Change::Silenced { .. });
    let complete = together.changes().iter().any(formed)
        && !faded.iter().any(ended)
        && faded.iter().any(silent)
        && memory.next_end_date().is_some();
    if complete {
        Ok((memory, first))
    } else {
        Err(format!("the memory lacks something: {together:?}, {faded:?}").into())
    }
}

/// Puts a checksum behind bytes, as a program that writes its own saves could.
fn seal(mut bytes: Vec<u8>) -> SavedMemory {
    let sum = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    });
    bytes.extend(sum.to_le_bytes());
    SavedMemory::from_bytes(bytes)
}

/// The version and the memory, without the checksum.
fn unsealed(memory: &Memory) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut bytes = memory.save().into_bytes();
    bytes.truncate(bytes.len().checked_sub(CHECKSUM).ok_or("too short")?);
    Ok(bytes)
}

fn with_byte(bytes: &[u8], position: usize, value: u8) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    if let Some(byte) = bytes.get_mut(position) {
        *byte = value;
    }
    bytes
}

fn contains(bytes: &[u8], text: &str) -> bool {
    bytes
        .windows(text.len())
        .any(|window| window == text.as_bytes())
}

#[test]
fn loaded_memory_equals_the_saved_one() -> TestResult {
    let (memory, _) = eventful()?;
    let saved = memory.save();
    let loaded = Memory::load(&saved)?;
    assert_eq!(loaded, memory);
    assert_eq!(loaded.save(), saved);
    Ok(())
}

#[test]
fn unused_memory_can_be_saved() -> TestResult {
    let memory = empty(crate::common::rules()?)?;
    assert_eq!(Memory::load(&memory.save())?, memory);
    Ok(())
}

#[test]
fn loaded_memory_carries_on_like_the_saved_one() -> TestResult {
    let (mut memory, first) = eventful()?;
    let mut loaded = Memory::load(&memory.save())?;
    for days in [26, 30, 60, 201, 400] {
        let now = day(days)?;
        assert_eq!(loaded.fade(now)?, memory.fade(now)?);
        assert_eq!(
            settle(&mut loaded, now, |_| Some(USED))?.changes(),
            settle(&mut memory, now, |_| Some(USED))?.changes()
        );
        assert_eq!(loaded, memory);
    }
    assert_eq!(
        loaded.forget(day(401)?, &first)?,
        memory.forget(day(401)?, &first)?
    );
    assert_eq!(loaded, memory);
    Ok(())
}

/// Clocks still can't go back after a restart.
#[test]
fn loaded_memory_remembers_when_it_last_changed() -> TestResult {
    let (memory, _) = eventful()?;
    let mut loaded = Memory::load(&memory.save())?;
    assert!(loaded.fade(day(24)?).is_err());
    Ok(())
}

#[test]
fn what_woke_before_the_save_can_be_settled_after_the_load() -> TestResult {
    let (mut memory, _) = eventful()?;
    let now: Now = day(26)?;
    let cue = embedding(ALONG)?;
    let mut before = memory.wake(now, &cue, PLENTY)?;
    let mut same = memory.wake(now, &cue, PLENTY)?;
    for trace in before.traces_mut().chain(same.traces_mut()) {
        trace.judge(USED);
    }
    let mut loaded = Memory::load(&memory.save())?;
    assert_eq!(loaded.settle(now, before)?, memory.settle(now, same)?);
    assert_eq!(loaded, memory);
    Ok(())
}

#[test]
fn saved_memory_holds_text_but_does_not_show_it() -> TestResult {
    let (memory, _) = eventful()?;
    let saved = memory.save();
    assert!(contains(saved.as_bytes(), SECRET));
    let shown = format!("{saved:?}");
    assert_eq!(
        shown,
        format!("SavedMemory({} bytes)", saved.as_bytes().len())
    );
    Ok(())
}

#[test]
fn silent_and_forgotten_words_are_not_saved() -> TestResult {
    let (mut memory, first) = eventful()?;
    assert!(!contains(memory.save().as_bytes(), "it rained"));
    memory.forget(day(26)?, &first)?;
    assert!(!contains(memory.save().as_bytes(), SECRET));
    Ok(())
}

#[test]
fn any_changed_byte_is_noticed() -> TestResult {
    let (memory, _) = eventful()?;
    let bytes = memory.save().into_bytes();
    for (position, byte) in bytes.iter().enumerate() {
        for changed in [byte ^ 1, byte ^ 0x80, !byte] {
            let saved = SavedMemory::from_bytes(with_byte(&bytes, position, changed));
            match Memory::load(&saved) {
                Err(InvalidSave::Version { .. }) if position < VERSION => {}
                Err(InvalidSave::Damaged) if position >= VERSION => {}
                other => return Err(format!("byte {position}: {other:?}").into()),
            }
        }
    }
    Ok(())
}

#[test]
fn any_missing_or_extra_bytes_are_noticed() -> TestResult {
    let (memory, _) = eventful()?;
    let mut bytes = memory.save().into_bytes();
    bytes.push(0);
    assert_eq!(
        Memory::load(&SavedMemory::from_bytes(bytes.clone())),
        Err(InvalidSave::Damaged)
    );
    bytes.pop();
    while bytes.pop().is_some() {
        let left = bytes.len();
        let loaded = Memory::load(&SavedMemory::from_bytes(bytes.clone()));
        assert_eq!(loaded, Err(InvalidSave::Damaged), "with {left} bytes left");
    }
    Ok(())
}

#[test]
fn newer_version_is_named() -> TestResult {
    let (memory, _) = eventful()?;
    let saved = seal(with_byte(&unsealed(&memory)?, 0, 9));
    let error = Memory::load(&saved).err().ok_or("it loaded")?;
    assert_eq!(error, InvalidSave::Version { found: 9 });
    assert!(error.to_string().contains("load it with the version"));
    Ok(())
}

/// The checksum finds accidents. Bytes that someone wrote on purpose can have a
/// good one, so whatever they say must give a memory that works, or an error.
#[test]
fn contents_with_a_good_checksum_are_checked_too() -> TestResult {
    let (memory, _) = eventful()?;
    let bytes = unsealed(&memory)?;
    let mut refused = 0_usize;
    for position in VERSION..bytes.len() {
        for value in [0x00, 0x01, 0x7f, 0x80, 0xff] {
            let saved = seal(with_byte(&bytes, position, value));
            match Memory::load(&saved) {
                Ok(mut loaded) => {
                    assert_eq!(Memory::load(&loaded.save())?, loaded, "byte {position}");
                    // A changed clock or length can refuse the call, and that's fine.
                    let _ = settle(&mut loaded, day(300)?, |_| Some(USED));
                }
                Err(InvalidSave::Impossible { .. }) => refused += 1,
                Err(other) => return Err(format!("byte {position}: {other}").into()),
            }
        }
    }
    assert!(refused > 100, "only {refused} changes were refused");
    Ok(())
}

#[test]
fn contents_cut_off_before_a_good_checksum_are_refused() -> TestResult {
    let (memory, _) = eventful()?;
    let bytes = unsealed(&memory)?;
    for length in VERSION..bytes.len() {
        let cut = bytes.get(..length).ok_or("too short")?.to_vec();
        assert!(
            matches!(
                Memory::load(&seal(cut)),
                Err(InvalidSave::Impossible { .. })
            ),
            "{length} bytes loaded"
        );
    }
    let mut longer = bytes;
    longer.push(0);
    assert!(matches!(
        Memory::load(&seal(longer)),
        Err(InvalidSave::Impossible { .. })
    ));
    Ok(())
}

/// Every machine must write these bytes, and every later version must either
/// read them or raise the version. To record a new form, add a file.
#[test]
fn recorded_memory_still_loads() -> TestResult {
    let (memory, _) = eventful()?;
    let recorded = SavedMemory::from_bytes(RECORDED.to_vec());
    if memory.save() != recorded {
        let path = std::env::temp_dir().join("memory-1.bin");
        std::fs::write(&path, memory.save().into_bytes())?;
        return Err(format!("the bytes differ; see {}", path.display()).into());
    }
    assert_eq!(Memory::load(&recorded)?, memory);
    Ok(())
}
