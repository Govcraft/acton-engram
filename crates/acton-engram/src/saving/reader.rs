use alloc::vec::Vec;

use super::{InvalidSave, impossible};
use crate::types::{Embedding, EmbeddingLength};

/// Reads values in the order in which they were written.
///
/// It never trusts a count: space is only made for what is really there.
#[derive(Debug)]
pub struct Reader<'bytes>(&'bytes [u8]);

impl<'bytes> Reader<'bytes> {
    pub const fn new(bytes: &'bytes [u8]) -> Self {
        Self(bytes)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], InvalidSave> {
        let (value, rest) = self.0.split_first_chunk().ok_or(impossible(ENDS_EARLY))?;
        self.0 = rest;
        Ok(*value)
    }

    pub fn u8(&mut self) -> Result<u8, InvalidSave> {
        self.array().map(u8::from_le_bytes)
    }

    pub fn u16(&mut self) -> Result<u16, InvalidSave> {
        self.array().map(u16::from_le_bytes)
    }

    pub fn u32(&mut self) -> Result<u32, InvalidSave> {
        self.array().map(u32::from_le_bytes)
    }

    pub fn u64(&mut self) -> Result<u64, InvalidSave> {
        self.array().map(u64::from_le_bytes)
    }

    pub fn f32(&mut self) -> Result<f32, InvalidSave> {
        self.array().map(f32::from_le_bytes)
    }

    pub fn embedding(&mut self, length: EmbeddingLength) -> Result<Embedding, InvalidSave> {
        let mut values = Vec::new();
        for _ in 0..length.as_usize() {
            values.push(self.f32()?);
        }
        Embedding::new(values).map_err(|_| impossible("a cue doesn't point in any direction"))
    }

    pub fn f64(&mut self) -> Result<f64, InvalidSave> {
        self.array().map(f64::from_le_bytes)
    }

    /// Reads how many of something there are.
    pub fn count(&mut self) -> Result<usize, InvalidSave> {
        usize::try_from(self.u64()?).map_err(|_| impossible(ENDS_EARLY))
    }

    pub fn text(&mut self) -> Result<&'bytes str, InvalidSave> {
        let length = self.count()?;
        let (text, rest) = self
            .0
            .split_at_checked(length)
            .ok_or(impossible(ENDS_EARLY))?;
        self.0 = rest;
        core::str::from_utf8(text).map_err(|_| impossible("a text isn't UTF-8"))
    }

    pub fn option<T>(
        &mut self,
        read: impl FnOnce(&mut Self) -> Result<T, InvalidSave>,
    ) -> Result<Option<T>, InvalidSave> {
        match self.u8()? {
            0 => Ok(None),
            1 => read(self).map(Some),
            _ => Err(impossible("a value is neither there nor missing")),
        }
    }

    pub fn list<T>(
        &mut self,
        mut read: impl FnMut(&mut Self) -> Result<T, InvalidSave>,
    ) -> Result<Vec<T>, InvalidSave> {
        let count = self.count()?;
        let mut values = Vec::new();
        for _ in 0..count {
            values.push(read(self)?);
        }
        Ok(values)
    }

    /// Checks that nothing is left.
    pub const fn finish(&self) -> Result<(), InvalidSave> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(impossible("something follows the memory"))
        }
    }
}

const ENDS_EARLY: &str = "it ends too early";
