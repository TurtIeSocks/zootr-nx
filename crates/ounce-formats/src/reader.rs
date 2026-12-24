//! Bounds-checked little-endian reads over a byte slice.

use anyhow::{Context, Result};

pub(crate) struct Reader<'a>(pub(crate) &'a [u8]);

/// The bytes of `b` up to its first NUL, or all of it without one.
pub fn until_nul(b: &[u8]) -> &[u8] {
    &b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())]
}

/// Writes `bytes` over `out` at `at`, which it must reach.
pub(crate) fn put(out: &mut [u8], at: usize, bytes: &[u8]) {
    out[at..at + bytes.len()].copy_from_slice(bytes);
}

impl<'a> Reader<'a> {
    pub(crate) fn bytes(&self, at: usize, n: usize) -> Result<&'a [u8]> {
        (at.checked_add(n).and_then(|end| self.0.get(at..end)))
            .with_context(|| format!("read of {n} bytes at {at:#x} past the end"))
    }
    /// The bytes from `at` up to a NUL, which must be there.
    pub(crate) fn nul_terminated(&self, at: usize) -> Result<&'a [u8]> {
        let rest = (self.0.get(at..)).with_context(|| format!("text at {at:#x} past the end"))?;
        let len = (rest.iter().position(|&b| b == 0))
            .with_context(|| format!("unterminated text at {at:#x}"))?;
        Ok(&rest[..len])
    }
    /// The text from `at` up to a NUL.
    pub(crate) fn cstr(&self, at: usize) -> Result<&'a str> {
        std::str::from_utf8(self.nul_terminated(at)?)
            .with_context(|| format!("text at {at:#x} isn't UTF-8"))
    }
    /// A string in a file's pool: its length as a u16, then its bytes.
    pub(crate) fn pool_string(&self, at: usize) -> Result<&'a [u8]> {
        // The length first: once it reads, `at + 2` can't overflow.
        let len = self.u16(at)? as usize;
        self.bytes(at + 2, len)
    }
    pub(crate) fn u8(&self, at: usize) -> Result<u8> {
        Ok(self.bytes(at, 1)?[0])
    }
    pub(crate) fn u16(&self, at: usize) -> Result<u16> {
        Ok(u16::from_le_bytes(self.bytes(at, 2)?.try_into()?))
    }
    pub(crate) fn u32(&self, at: usize) -> Result<u32> {
        Ok(u32::from_le_bytes(self.bytes(at, 4)?.try_into()?))
    }
    pub(crate) fn i32(&self, at: usize) -> Result<i32> {
        Ok(i32::from_le_bytes(self.bytes(at, 4)?.try_into()?))
    }
    pub(crate) fn u64(&self, at: usize) -> Result<u64> {
        Ok(u64::from_le_bytes(self.bytes(at, 8)?.try_into()?))
    }
    /// A u64 file offset.
    pub(crate) fn ptr(&self, at: usize) -> Result<usize> {
        Ok(self.u64(at)? as usize)
    }
    /// A u32 offset, size or count.
    pub(crate) fn offset(&self, at: usize) -> Result<usize> {
        Ok(self.u32(at)? as usize)
    }
    pub(crate) fn f32(&self, at: usize) -> Result<f32> {
        Ok(f32::from_le_bytes(self.bytes(at, 4)?.try_into()?))
    }
    /// `N` floats in a row.
    pub(crate) fn f32s<const N: usize>(&self, at: usize) -> Result<[f32; N]> {
        let bytes = self.bytes(at, 4 * N)?;
        Ok(std::array::from_fn(|i| {
            f32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().expect("four bytes"))
        }))
    }
}
