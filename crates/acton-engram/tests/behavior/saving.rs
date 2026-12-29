use core::error::Error;
use std::collections::BTreeSet;

use acton_engram::{
    Activity, Change, Credit, Curve, EngramId, FadeSettings, Hops, InvalidSave, Memory,
    MemoryError, MemoryId, MissedChance, NewDetail, NewEngram, Now, Probability, Rules,
    SavedMemory, Settled, Strength, Time, TokenCount, TraceId, Verdict, WakeSettings, Woken,
};

use crate::common::{
    ALONG, PLENTY, TestResult, date, day, dinner, embedding, empty, engram, engram_about, form,
    matching, memory_of, random, rules, settle, trace, trace_towards, traces,
};

const SECRET: &str = "Ana is allergic to peanuts";
const USED: Verdict = Verdict::Used(Credit::FULL);

/// The save of [`eventful_and_awake`] that an earlier build made.
const RECORDED: &[u8] = include_bytes!("../recorded/memory-9.engram");

/// Everything that changing one byte can make impossible.
const REFUSED: [&str; 49] = [
    "a credit is out of range",
    "a credit total in the rules is out of range",
    "a credit total is out of range",
    "a cue doesn't point in any direction",
    "a curve in the rules is out of range",
    "a detail is neither dormant nor silent",
    "a missed chance is out of range",
    "a probability in the rules is out of range",
    "a probability is out of range",
    "a situation has no weight",
    "a strength in the rules is out of range",
    "a strength is above its ceiling",
    "a strength is out of range",
    "a text is blank",
    "a text isn't UTF-8",
    "a time is out of range",
    "a trace is associated with itself",
    "a trace matters in a situation that isn't there",
    "a trace was used that can't exist",
    "a trace woke that isn't there",
    "an engram woke without any trace",
    "a used engram has no valid ID",
    "a value is neither there nor missing",
    "a verdict is of no known kind",
    "a viscosity is out of range",
    "a woken engram formed after the last change",
    "a woken engram has no valid ID",
    "an activity in the rules is out of range",
    "an activity is out of range",
    "an association inside an engram leads out of it",
    "an association leads to a trace that isn't there",
    "an association leads to an engram that isn't there",
    "an engram formed after the last change",
    "an engram has no details, or too many",
    "an engram has no valid ID",
    "associations are out of order",
    "it ends too early",
    "its rules can't run a memory",
    "situations are out of order",
    "something changed after the last change",
    "something follows the memory",
    "the memory has no valid ID",
    "the moment of the last change is out of range",
    "the situations of a trace are out of order",
    "the time of a woken engram is out of range",
    "the rules let waking cross too many associations",
    "the rules say that embeddings are empty",
    "used traces are out of order",
    "woken traces are out of order",
];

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
        learned_from_use: Probability::new(0.5)?,
        hops: Hops::new(2)?,
        passed_on: Probability::new(0.5)?,
        ease: 1.0,
        ..matching()?
    };
    let mut memory = empty(Rules::new(traces()?, associations, waking)?)?;
    let first = form(&mut memory, day(0)?, 1, dinner()?)?;
    settle(&mut memory, day(2)?, |_| Some(USED))?;
    let trip = engram(
        "The trip to Lisbon",
        [
            trace("the flight leaves at 7:40", 8.0)?
                .also_woken_by(embedding([0.0, 1.0])?, Probability::new(0.8)?)
                .until(date(200)?),
            NewDetail::from(trace_towards("the hotel is in Alfama", 8.0, [0.6, 0.8])?),
        ],
    )?;
    form(&mut memory, day(3)?, 2, trip)?;
    let together = settle(&mut memory, day(4)?, |trace| {
        let used = trace.number().as_u16() < if *trace.engram() == first { 1 } else { 2 };
        used.then_some(USED)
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

/// Two wakings with every kind of verdict, and what a third one came to.
fn awake(memory: &mut Memory) -> Result<([Woken; 2], Settled), Box<dyn Error>> {
    let now = day(26)?;
    let some = Verdict::Used(Credit::new(0.75)?);
    let settled = settle(memory, now, |trace| {
        Some(if trace.number().as_u16() == 1 {
            some
        } else {
            USED
        })
    })?;
    let cue = embedding(ALONG)?;
    let mut first = memory.wake(now, &cue, PLENTY)?;
    let verdicts = [
        USED,
        Verdict::Unused(MissedChance::new(0.5)?),
        Verdict::Unchecked,
        Verdict::Used(Credit::new(0.25)?),
    ];
    for (trace, verdict) in first.traces_mut().zip(verdicts.into_iter().cycle()) {
        trace.judge(verdict);
    }
    let second = memory.wake(now, &cue, TokenCount::new(20))?;
    if first.traces().count() >= verdicts.len() && first != second && settled.used().count() > 1 {
        Ok(([first, second], settled))
    } else {
        Err(format!("too little woke: {first:?}, {second:?}, {settled:?}").into())
    }
}

/// [`eventful`], with something awake.
fn eventful_and_awake() -> Result<SavedMemory, Box<dyn Error>> {
    let (mut memory, _) = eventful()?;
    let ([first, second], settled) = awake(&mut memory)?;
    Ok(memory.save_with(&[&first, &second], &[&settled])?)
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
fn unsealed(saved: SavedMemory) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut bytes = saved.into_bytes();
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
    let memory = empty(rules()?)?;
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
fn what_is_awake_comes_back_in_the_order_given() -> TestResult {
    let (mut memory, _) = eventful()?;
    let ([first, second], settled) = awake(&mut memory)?;
    for woken in [[&first, &second], [&second, &first]] {
        let saved = memory.save_with(&woken, &[&settled])?;
        let (loaded, awake, _) = Memory::load_with(&saved)?;
        assert_eq!(loaded, memory);
        assert_eq!(awake.iter().collect::<Vec<_>>(), woken);
    }
    let other = settle(&mut memory, day(27)?, |trace| {
        (trace.number().as_u16() == 0).then_some(USED)
    })?;
    let saved = memory.save_with(&[], &[&other, &settled])?;
    let (_, _, loaded) = Memory::load_with(&saved)?;
    let used = |settled: &Settled| -> Vec<(TraceId, Credit)> {
        let used = settled.used();
        used.map(|(id, credit)| (id.clone(), credit)).collect()
    };
    assert_ne!(used(&other), used(&settled));
    assert_eq!(
        loaded.iter().map(used).collect::<Vec<_>>(),
        [used(&other), used(&settled)]
    );
    Ok(())
}

/// A detail that woke by itself says so after the load, and what it earned
/// counts the same.
#[test]
fn detail_awake_without_its_gist_comes_back_without_it() -> TestResult {
    let gist = trace_towards("Dinner with Ana", 1.0, [0.0, 1.0])?;
    let (mut memory, _) = memory_of(engram_about(gist, [trace("peanuts", 1.0)?])?)?;
    let woken = memory.wake(day(1)?, &embedding(ALONG)?, PLENTY)?;
    assert!(woken.engrams().iter().all(|engram| engram.gist.is_none()));

    let saved = memory.save_with(&[&woken], &[])?;
    let (mut loaded, mut awake, _) = Memory::load_with(&saved)?;
    let again = awake.pop().ok_or("nothing was awake")?;

    assert_eq!(again, woken);
    let _ = memory.settle(day(1)?, woken)?;
    let _ = loaded.settle(day(1)?, again)?;
    assert_eq!(loaded, memory);
    Ok(())
}

#[test]
fn what_is_awake_settles_and_associates_after_the_load_as_before() -> TestResult {
    let (mut memory, _) = eventful()?;
    let ([first, second], settled) = awake(&mut memory)?;
    let saved = memory.save_with(&[&first, &second], &[&settled])?;
    let (mut loaded, awake, settled_before) = Memory::load_with(&saved)?;

    for (woken, reloaded) in [first, second].into_iter().zip(awake) {
        let now = day(28)?;
        assert_eq!(loaded.settle(now, reloaded)?, memory.settle(now, woken)?);
    }
    let [reloaded] = settled_before.as_slice() else {
        return Err("one settled waking was saved".into());
    };
    let new = |settled: &Settled| -> Result<NewEngram, Box<dyn Error>> {
        Ok(engram("The day after", [trace("we slept in", 1.0)?])?.alongside(settled))
    };
    let formed = loaded.form(day(29)?, random(9), new(reloaded)?)?;
    assert_eq!(formed, memory.form(day(29)?, random(9), new(&settled)?)?);
    let across = |change: &Change| matches!(change, Change::Associated { .. });
    assert!(formed.iter().any(across), "nothing was associated");
    assert_eq!(loaded, memory);
    Ok(())
}

#[test]
fn words_forgotten_while_awake_are_not_saved() -> TestResult {
    let (mut memory, dinner) = eventful()?;
    let (awake, settled) = awake(&mut memory)?;
    let [woken, _] = &awake;
    memory.forget(day(27)?, &dinner)?;
    let saved = memory.save_with(&[woken], &[&settled])?;
    assert!(!contains(saved.as_bytes(), SECRET));

    let (mut loaded, mut reloaded, _) = Memory::load_with(&saved)?;
    let reloaded = reloaded.pop().ok_or("nothing was awake")?;
    for (before, after) in woken.traces().zip(reloaded.traces()) {
        assert_eq!(before.id(), after.id());
        if *before.id().engram() == dinner {
            assert_eq!(after.text().as_str(), "[forgotten]");
        } else {
            assert_eq!(after, before);
        }
    }
    let [woken, _] = awake;
    let now = day(28)?;
    assert_eq!(loaded.settle(now, reloaded)?, memory.settle(now, woken)?);
    assert_eq!(loaded, memory);
    Ok(())
}

#[test]
fn what_woke_elsewhere_is_not_saved() -> TestResult {
    let (mut memory, _) = eventful()?;
    let ([woken, _], settled) = awake(&mut memory)?;
    let other = Memory::new(MemoryId::new(date(0)?, random(99))?, rules()?);
    let expected = MemoryError::WrongMemory {
        woke_in: memory.id().clone(),
    };
    assert_eq!(other.save_with(&[&woken], &[]), Err(expected.clone()));
    assert_eq!(other.save_with(&[], &[&settled]), Err(expected));
    Ok(())
}

#[test]
fn loading_only_the_memory_never_loses_what_was_awake() -> TestResult {
    let (mut memory, _) = eventful()?;
    let ([woken, _], settled) = awake(&mut memory)?;
    for saved in [
        memory.save_with(&[&woken], &[])?,
        memory.save_with(&[], &[&settled])?,
    ] {
        assert_eq!(Memory::load(&saved), Err(InvalidSave::Awake));
    }
    assert_eq!(memory.save_with(&[], &[])?, memory.save());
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
    let bytes = eventful_and_awake()?.into_bytes();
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
    let mut bytes = eventful_and_awake()?.into_bytes();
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
    let saved = seal(with_byte(&unsealed(memory.save())?, 0, 250));
    let error = Memory::load(&saved).err().ok_or("it loaded")?;
    assert_eq!(error, InvalidSave::Version { found: 250 });
    assert!(error.to_string().contains("load it with the version"));
    Ok(())
}

/// The checksum finds accidents. Bytes that someone wrote on purpose can have a
/// good one, so whatever they say must give a memory that works, or an error.
#[test]
fn contents_with_a_good_checksum_are_checked_too() -> TestResult {
    let bytes = unsealed(eventful_and_awake()?)?;
    let mut refused = BTreeSet::new();
    for position in VERSION..bytes.len() {
        for value in [0x00, 0x01, 0x7f, 0x80, 0xff] {
            let saved = seal(with_byte(&bytes, position, value));
            match Memory::load_with(&saved) {
                Ok((mut loaded, woken, settled)) => {
                    let again = loaded.save_with(
                        &woken.iter().collect::<Vec<_>>(),
                        &settled.iter().collect::<Vec<_>>(),
                    )?;
                    let (same, ..) = Memory::load_with(&again)?;
                    assert_eq!(same, loaded, "byte {position}");
                    for woken in woken {
                        let _ = loaded.settle(day(300)?, woken);
                    }
                    // A changed clock or length can refuse the call, and that's fine.
                    let _ = settle(&mut loaded, day(300)?, |_| Some(USED));
                }
                Err(InvalidSave::Impossible { what }) => {
                    refused.insert(what);
                }
                Err(other) => return Err(format!("byte {position}: {other}").into()),
            }
        }
    }
    assert_eq!(refused, BTreeSet::from(REFUSED));
    Ok(())
}

fn refusal(saved: &SavedMemory) -> Option<&'static str> {
    match Memory::load_with(saved) {
        Err(InvalidSave::Impossible { what }) => Some(what),
        _ => None,
    }
}

fn engrams_of(memory: &Memory) -> BTreeSet<EngramId> {
    let ids = memory.traces().map(|trace| trace.engram().clone());
    ids.collect()
}

/// Exchanges the IDs of two engrams, from `start` on.
fn swap(ids: &BTreeSet<EngramId>, bytes: &[u8], start: usize) -> Result<Vec<u8>, Box<dyn Error>> {
    let (Some(a), Some(b), 2) = (ids.first(), ids.last(), ids.len()) else {
        return Err("there aren't two engrams".into());
    };
    let (a, b) = (a.as_str().as_bytes(), b.as_str().as_bytes());
    let mut swapped = bytes.to_vec();
    for (position, window) in bytes.windows(a.len()).enumerate().skip(start) {
        let other = match window {
            id if id == a => b,
            id if id == b => a,
            _ => continue,
        };
        swapped.splice(position..position + a.len(), other.iter().copied());
    }
    Ok(swapped)
}

#[test]
fn engrams_out_of_order_are_refused() -> TestResult {
    let (memory, _) = eventful()?;
    let bytes = swap(&engrams_of(&memory), &unsealed(memory.save())?, 0)?;
    assert_eq!(refusal(&seal(bytes)), Some("engrams are out of order"));
    Ok(())
}

#[test]
fn woken_engrams_out_of_order_are_refused() -> TestResult {
    let (mut memory, _) = eventful()?;
    let ([woken, _], _) = awake(&mut memory)?;
    let ids = engrams_of(&memory);
    // They have different numbers of details, which is noticed while the memory
    // still has them.
    for id in &ids {
        memory.forget(day(27)?, id)?;
    }
    // A save ends in the lists of what is awake and what was settled.
    let start = unsealed(memory.save())?.len() - 2 * 8;
    let bytes = unsealed(memory.save_with(&[&woken], &[])?)?;
    let swapped = swap(&ids, &bytes, start)?;
    assert_eq!(
        refusal(&seal(swapped)),
        Some("woken engrams are out of order")
    );
    Ok(())
}

#[test]
fn own_association_outside_an_engram_is_refused() -> TestResult {
    let (memory, _) = eventful()?;
    let bytes = unsealed(memory.save())?;
    // The last association is two ends, each the place of an engram and the
    // number of a trace, and five numbers. Two empty lists follow.
    let place = bytes.len() - (2 * (8 + 2) + 5 * 8 + 2 * 8);
    assert_eq!(bytes.get(place), Some(&0), "the first of two engrams");
    assert_eq!(
        refusal(&seal(with_byte(&bytes, place, 1))),
        Some("an engram's own association is kept outside it")
    );
    Ok(())
}

#[test]
fn association_with_an_engram_that_is_not_there_is_refused() -> TestResult {
    let (memory, _) = eventful()?;
    let mut bytes = unsealed(memory.save())?;
    // The last association ends in the place of an engram, the number of a
    // trace, and five numbers that say how alive it is. Two empty lists follow.
    let place = bytes.len() - (8 + 2 + 5 * 8 + 2 * 8);
    assert_eq!(bytes.get(place), Some(&1), "the second of two engrams");
    bytes = with_byte(&bytes, place, 2);
    assert_eq!(
        refusal(&seal(bytes)),
        Some("an association leads to an engram that isn't there")
    );
    Ok(())
}

/// Puts a situation into the save of an empty memory.
#[test]
fn situation_that_no_trace_matters_in_is_refused() -> TestResult {
    let mut bytes = unsealed(empty(rules()?)?.save())?;
    // An unused memory ends in five empty lists, and situations are the first.
    let place = bytes.len() - 5 * 8;
    let number = 0_u64.to_le_bytes();
    let situation = [1.0_f32, 0.0].map(f32::to_le_bytes).concat();
    let one = [1_u64.to_le_bytes().as_slice(), &number, &situation].concat();
    bytes.splice(place..place + 8, one);
    assert_eq!(
        refusal(&seal(bytes)),
        Some("a situation is kept that no trace matters in")
    );
    Ok(())
}

/// Takes the moment of the last change out of a save.
#[test]
fn engrams_without_a_last_change_are_refused() -> TestResult {
    const LATEST: usize = 1 + 8 + 8;
    let start = Now::new(Time::from_unix_millis(0)?, Activity::NONE);
    let mut memory = empty(rules()?)?;
    // An unused memory ends in: no last change, and five empty lists.
    let place = unsealed(memory.save())?.len() - (1 + 5 * 8);
    form(&mut memory, start, 1, dinner()?)?;
    let mut bytes = unsealed(memory.save())?;
    bytes.splice(place..place + LATEST, [0]);
    assert_eq!(
        refusal(&seal(bytes)),
        Some("it holds engrams that never formed")
    );
    Ok(())
}

#[test]
fn contents_cut_off_before_a_good_checksum_are_refused() -> TestResult {
    let bytes = unsealed(eventful_and_awake()?)?;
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
    let saved = eventful_and_awake()?;
    let recorded = SavedMemory::from_bytes(RECORDED.to_vec());
    if saved != recorded {
        let path = std::env::temp_dir().join("memory-9.engram");
        std::fs::write(&path, saved.into_bytes())?;
        return Err(format!("the bytes differ; see {}", path.display()).into());
    }
    let (_, woken, settled) = Memory::load_with(&recorded)?;
    assert_eq!((woken.len(), settled.len()), (2, 1));
    Ok(())
}
