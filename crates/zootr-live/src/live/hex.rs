//! Bytes as hex, the way the bridge sends and answers them.

use anyhow::{Context, Result, bail};

const DIGITS: &[u8; 16] = b"0123456789abcdef";

/// `bytes` as lowercase hex, two digits each.
pub(crate) fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(DIGITS[usize::from(b >> 4)].into());
        out.push(DIGITS[usize::from(b & 0xf)].into());
    }
    out
}

/// Bytes from the game's hex, taken a byte at a time so nothing in the
/// text can panic it.
pub(super) fn unhex(text: &str) -> Result<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        bail!("odd hex from the game: {text:.40}");
    }
    let nibble = |c: u8| (c as char).to_digit(16).context("bad hex from the game");
    let (pairs, _) = text.as_bytes().as_chunks::<2>();
    (pairs.iter())
        .map(|&[hi, lo]| -> Result<u8> { Ok(((nibble(hi)? << 4) | nibble(lo)?) as u8) })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trips() {
        let bytes = [0, 1, 0x7f, 0x80, 0xff];
        assert_eq!(unhex(&hex(&bytes)).unwrap(), bytes);
        assert!(unhex("abc").is_err());
        assert!(unhex("+f").is_err());
        assert!(unhex("0\u{e9}0").is_err());
        assert_eq!(unhex("AbcD").unwrap(), [0xab, 0xcd]);
    }
}
