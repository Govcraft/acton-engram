use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

use acton_engram::{MemoryId, Now, TraceId};
use serde::Serialize;

use super::read::{Lines, parse};
use super::{EntryRecord, HeaderRecord, rebuild};
use crate::command::Command;
use crate::digest::Digest;
use crate::error::{JournalError, Refused};
use crate::home::{History, Settings};
use crate::state::State;

/// An open journal. Nobody else can open it until this is dropped.
#[derive(Debug)]
pub struct Journal {
    path: PathBuf,
    file: File,
    /// Held for its lock. The journal itself can't carry the lock, because
    /// removing words replaces the file.
    _lock: File,
    /// How many calls the journal holds.
    calls: usize,
}

impl Journal {
    /// Opens the journal at `path`, or makes one with an ID from `new_id`.
    pub fn open(
        path: &Path,
        settings: &Settings,
        new_id: impl FnOnce() -> Result<MemoryId, Refused>,
    ) -> Result<(Self, State), Refused> {
        let lock = lock(path)?;
        let exists = path
            .try_exists()
            .map_err(|error| JournalError::file(path, &error))?;
        if !exists {
            let header = HeaderRecord::new(&new_id()?, settings);
            replace(path, |file| write_line(file, &header)).map_err(at(path))?;
        }
        let rebuilt = rebuild(path)?;
        if rebuilt.settings != *settings {
            return Err(JournalError::OtherSettings {
                path: path.to_owned(),
            }
            .into());
        }
        // Removes what a crash left half written.
        let file = open_to_append(path).map_err(at(path))?;
        file.set_len(rebuilt.complete).map_err(at(path))?;
        file.sync_all().map_err(at(path))?;
        let mut journal = Self {
            path: path.to_owned(),
            file,
            _lock: lock,
            calls: rebuilt.calls,
        };
        let keep = rebuilt.state.memory().traces().collect();
        if !rebuilt.worded.is_subset(&keep) {
            journal.forget(settings, &rebuilt.state)?;
        }
        Ok((journal, rebuilt.state))
    }

    /// Writes a call at the end of the journal. The operating system has it when
    /// this returns, so it outlives the process. Only [`Journal::sync`] makes it
    /// outlive the machine.
    pub fn append(
        &mut self,
        after: Digest,
        now: Now,
        command: &Command,
    ) -> Result<(), JournalError> {
        write_line(&mut self.file, &EntryRecord::new(after, now, command))
            .map_err(at(&self.path))?;
        self.calls += 1;
        Ok(())
    }

    /// Makes room for another call, if the settings say that there are enough.
    pub fn make_room(&mut self, settings: &Settings, state: &State) -> Result<(), Refused> {
        match settings.history {
            History::Newest { calls } if self.calls >= calls.get() => self.shorten(settings, state),
            _ => Ok(()),
        }
    }

    /// Removes what the memory has lost, as far as the settings allow.
    pub fn forget(&mut self, settings: &Settings, state: &State) -> Result<(), Refused> {
        match settings.history {
            History::Newest { .. } => self.shorten(settings, state),
            History::Everything => Ok(self.remove_words(&state.memory().traces().collect())?),
        }
    }

    /// Replaces every call by what they led to.
    fn shorten(&mut self, settings: &Settings, state: &State) -> Result<(), Refused> {
        let header = HeaderRecord::going_on_from(state, settings)?;
        replace(&self.path, |file| write_line(file, &header)).map_err(at(&self.path))?;
        self.file = open_to_append(&self.path).map_err(at(&self.path))?;
        self.calls = 0;
        Ok(())
    }

    /// Waits until everything is on the disk.
    pub fn sync(&self) -> Result<(), JournalError> {
        self.file.sync_data().map_err(at(&self.path))
    }

    /// Replaces the journal with one that has only the words in `keep`.
    fn remove_words(&mut self, keep: &BTreeSet<TraceId>) -> Result<(), JournalError> {
        remove_words(&self.path, keep)?;
        self.file = open_to_append(&self.path).map_err(at(&self.path))?;
        Ok(())
    }
}

fn remove_words(path: &Path, keep: &BTreeSet<TraceId>) -> Result<(), JournalError> {
    let mut lines = Lines::open(path)?;
    let mut kept = Vec::new();
    while let Some(line) = lines.next()? {
        // The first line has the settings, and no words.
        if line.number == 1 {
            kept.extend(line.bytes);
            continue;
        }
        let mut entry: EntryRecord = parse(path, &line)?;
        let before = entry.worded().map_err(unreadable(path, line.number))?;
        if before.iter().all(|trace| keep.contains(trace)) {
            kept.extend(line.bytes);
        } else {
            entry
                .remove_words(|trace| keep.contains(trace))
                .map_err(unreadable(path, line.number))?;
            write_line(&mut kept, &entry).map_err(at(path))?;
        }
    }
    replace(path, |file| file.write_all(&kept)).map_err(at(path))
}

fn unreadable<E: std::error::Error>(path: &Path, line: usize) -> impl Fn(E) -> JournalError {
    move |error| JournalError::unreadable(path, line, &error)
}

fn at(path: &Path) -> impl Fn(io::Error) -> JournalError {
    move |error| JournalError::file(path, &error)
}

fn write_line(file: &mut impl Write, record: &impl Serialize) -> io::Result<()> {
    // One write, so that a crash can only leave a line cut off at its end.
    let mut line = serde_json::to_vec(record)?;
    line.push(b'\n');
    file.write_all(&line)
}

/// Writes a whole file and puts it at `path` in one step. After a crash, the old
/// file or the new one is there, and never a part of one.
fn replace(
    path: &Path,
    write: impl FnOnce(&mut BufWriter<File>) -> io::Result<()>,
) -> io::Result<()> {
    let new = beside(path, ".new");
    let mut file = BufWriter::new(
        private()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&new)?,
    );
    write(&mut file)?;
    file.into_inner()?.sync_all()?;
    fs::rename(&new, path)?;
    sync_folder(path)
}

/// Makes the folder remember which file is at `path`.
#[cfg(unix)]
fn sync_folder(path: &Path) -> io::Result<()> {
    let folder = path
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    File::open(folder)?.sync_all()
}

#[cfg(not(unix))]
fn sync_folder(_path: &Path) -> io::Result<()> {
    Ok(())
}

fn open_to_append(path: &Path) -> io::Result<File> {
    OpenOptions::new().append(true).open(path)
}

fn lock(path: &Path) -> Result<File, JournalError> {
    let lock = beside(path, ".lock");
    let file = private()
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock)
        .map_err(at(&lock))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(JournalError::InUse {
            path: path.to_owned(),
        }),
        Err(TryLockError::Error(error)) => Err(JournalError::file(&lock, &error)),
    }
}

fn beside(path: &Path, ending: &str) -> PathBuf {
    let mut name = OsString::from(path);
    name.push(ending);
    name.into()
}

/// New files can only be read by the user who runs the actor.
fn private() -> OpenOptions {
    let mut options = OpenOptions::new();
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
}
