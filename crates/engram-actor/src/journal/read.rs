use std::collections::BTreeSet;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

use acton_engram::TraceId;

use super::{EntryRecord, FormatRecord, HeaderRecord};
use crate::error::JournalError;
use crate::home::Settings;
use crate::state::State;

/// What a journal leads to.
#[derive(Debug)]
pub struct Rebuilt {
    pub settings: Settings,
    pub state: State,
    /// How many bytes the complete lines take. Anything after them was being
    /// written when the power went or the process ended.
    pub complete: u64,
    /// The traces whose words are in the file.
    pub worded: BTreeSet<TraceId>,
    /// How many calls the file holds.
    pub calls: usize,
}

/// Plays a journal from its start.
pub fn rebuild(path: &Path) -> Result<Rebuilt, JournalError> {
    let mut lines = Lines::open(path)?;
    let header: HeaderRecord = match lines.next()? {
        Some(line) => {
            // Another version's settings may look different, so ask for the
            // version before reading them.
            parse::<FormatRecord>(path, &line)?
                .check()
                .map_err(|error| unreadable(path, 1, &error))?;
            parse(path, &line)?
        }
        None => return Err(unreadable(path, 1, &Empty)),
    };
    let (settings, mut state) = header.read().map_err(|error| unreadable(path, 1, &error))?;
    let mut worded: BTreeSet<_> = state.memory().traces().collect();
    let mut calls = 0;
    while let Some(line) = lines.next()? {
        let entry: EntryRecord = parse(path, &line)?;
        let at_line = |error| unreadable(path, line.number, &error);
        worded.extend(entry.worded().map_err(at_line)?);
        let (after, now, command) = entry.read().map_err(at_line)?;
        if after != state.digest() {
            return Err(JournalError::Diverged {
                path: path.to_owned(),
                line: line.number,
            });
        }
        state.replay(now, command);
        calls += 1;
    }
    Ok(Rebuilt {
        settings,
        state,
        complete: lines.read,
        worded,
        calls,
    })
}

/// The error for a file with no complete line.
#[derive(Debug)]
struct Empty;

impl std::fmt::Display for Empty {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the file has no settings")
    }
}

impl std::error::Error for Empty {}

fn unreadable(path: &Path, line: usize, error: &dyn std::error::Error) -> JournalError {
    JournalError::unreadable(path, line, error)
}

/// Reads one line as a record.
pub fn parse<T: serde::de::DeserializeOwned>(path: &Path, line: &Line) -> Result<T, JournalError> {
    serde_json::from_slice(&line.bytes).map_err(|error| unreadable(path, line.number, &error))
}

/// One complete line, with its line break.
pub struct Line {
    pub number: usize,
    pub bytes: Vec<u8>,
}

/// The complete lines of a file.
pub struct Lines<'a> {
    path: &'a Path,
    file: BufReader<File>,
    number: usize,
    read: u64,
}

impl<'a> Lines<'a> {
    pub fn open(path: &'a Path) -> Result<Self, JournalError> {
        let file = File::open(path).map_err(|error| JournalError::file(path, &error))?;
        Ok(Self {
            path,
            file: BufReader::new(file),
            number: 0,
            read: 0,
        })
    }

    pub fn next(&mut self) -> Result<Option<Line>, JournalError> {
        let mut bytes = Vec::new();
        let read = self
            .file
            .read_until(b'\n', &mut bytes)
            .map_err(|error| JournalError::file(self.path, &error))?;
        if bytes.last() != Some(&b'\n') {
            return Ok(None);
        }
        self.number += 1;
        self.read += read as u64;
        Ok(Some(Line {
            number: self.number,
            bytes,
        }))
    }
}
