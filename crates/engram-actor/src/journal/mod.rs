//! The file that holds everything a memory was told.
//!
//! It is JSON, one object a line. The first line has the memory's ID and
//! settings. Every other line is one call: when it was made, what was asked,
//! and a fingerprint of the results of every call before it.

mod file;
mod read;
mod record;

pub use file::Journal;
pub use read::{Rebuilt, rebuild};
pub use record::EngramRecord;

use record::{EntryRecord, HeaderRecord};
