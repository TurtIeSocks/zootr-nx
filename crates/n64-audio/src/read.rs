//! Big-endian reads that refuse to run past what they read.

use anyhow::{Context, Result};

/// Bytes of the ROM, and what they are, for the error.
pub(crate) struct Reader<'a> {
    data: &'a [u8],
    what: &'static str,
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8], what: &'static str) -> Reader<'a> {
        Reader { data, what }
    }

    /// The `len` bytes at `at`.
    pub fn slice(&self, at: usize, len: usize) -> Result<&'a [u8]> {
        at.checked_add(len)
            .and_then(|end| self.data.get(at..end))
            .with_context(|| {
                let held = self.data.len();
                format!("{at:#x} is past the {}'s {held:#x} bytes", self.what)
            })
    }

    fn bytes<const N: usize>(&self, at: usize) -> Result<[u8; N]> {
        Ok(self.slice(at, N)?.try_into()?)
    }

    pub fn u8(&self, at: usize) -> Result<u8> {
        Ok(self.bytes::<1>(at)?[0])
    }

    pub fn u16(&self, at: usize) -> Result<u16> {
        Ok(u16::from_be_bytes(self.bytes(at)?))
    }

    pub fn i16(&self, at: usize) -> Result<i16> {
        Ok(i16::from_be_bytes(self.bytes(at)?))
    }

    pub fn u32(&self, at: usize) -> Result<u32> {
        Ok(u32::from_be_bytes(self.bytes(at)?))
    }
}

/// The `len` bytes of `data` at `at`, zeros where it has none: what the
/// console finds in memory it hasn't filled.
pub(crate) fn padded(data: &[u8], at: usize, len: usize) -> Vec<u8> {
    let held = data.get(at..).unwrap_or_default();
    let mut bytes = held[..held.len().min(len)].to_vec();
    bytes.resize(len, 0);
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_read_past_the_end_says_of_what() {
        let r = Reader::new(&[1, 2, 3, 4], "font");
        assert_eq!((r.u16(1).unwrap(), r.u32(0).unwrap()), (0x203, 0x102_0304));
        let said = |e: anyhow::Error| e.to_string();
        assert_eq!(
            said(r.u16(3).unwrap_err()),
            "0x3 is past the font's 0x4 bytes"
        );
        assert!(r.u8(usize::MAX).is_err());
    }

    #[test]
    fn padding_starts_where_the_data_stops() {
        assert_eq!(padded(&[1, 2, 3], 1, 4), [2, 3, 0, 0]);
        assert_eq!(padded(&[1, 2, 3], 0, 2), [1, 2]);
        assert_eq!(padded(&[1, 2, 3], 9, 2), [0, 0]);
    }
}
