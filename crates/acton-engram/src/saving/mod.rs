//! Turning a memory into bytes, and back.
//!
//! The bytes are, in this order: the version, the memory, what was awake, and a
//! checksum of all that.
//! Every number is written lowest byte first, and a fraction as its exact bits.
//! Each type writes and reads its own fields, next to where they are declared.

mod invalid_save;
mod reader;
mod saved_memory;
mod writer;

pub use invalid_save::InvalidSave;
pub use reader::Reader;
pub use saved_memory::SavedMemory;
pub use writer::Writer;

/// The version that every saved memory begins with. Raise it when anything that
/// is written changes.
const VERSION: u32 = 9;

/// Says what can't be right about bytes that aren't damaged.
pub const fn impossible(what: &'static str) -> InvalidSave {
    InvalidSave::Impossible { what }
}

/// The FNV-1a hash. As a checksum, it finds accidents, not forgeries.
pub fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}
