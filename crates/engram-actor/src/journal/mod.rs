//! The file that a memory is read from after a restart.
//!
//! It is JSON, one object a line. The first line has the memory's ID and
//! settings, and what the calls led to that are no longer in the file. Every
//! other line is one call: when it was made, what was asked, and a fingerprint of
//! the results of every call before it.

mod file;
mod read;
mod record;

pub use file::Journal;
pub use read::rebuild;
pub use record::EngramRecord;

use record::{EntryRecord, FormatRecord, HeaderRecord};
