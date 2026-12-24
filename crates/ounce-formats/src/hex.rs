//! Bytes as hex digits and back.

const DIGITS: &[u8; 16] = b"0123456789abcdef";

/// `bytes` as lowercase hex, two digits each.
pub fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(DIGITS[usize::from(b >> 4)].into());
        out.push(DIGITS[usize::from(b & 0xf)].into());
    }
    out
}

/// The bytes `text` spells in hex of either case, two digits each. `None`
/// for anything else.
pub fn unhex(text: &str) -> Option<Vec<u8>> {
    // Read by the byte, so no text can panic it.
    let (pairs, []) = text.as_bytes().as_chunks::<2>() else {
        return None;
    };
    let nibble = |c: u8| (c as char).to_digit(16);
    (pairs.iter())
        .map(|&[hi, lo]| Some(((nibble(hi)? << 4) | nibble(lo)?) as u8))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trips() {
        let bytes = [0, 1, 0x7f, 0x80, 0xff];
        assert_eq!(unhex(&hex(&bytes)).unwrap(), bytes);
        assert_eq!(unhex("abc"), None);
        assert_eq!(unhex("+f"), None);
        assert_eq!(unhex("0\u{e9}0"), None);
        assert_eq!(unhex("AbcD").unwrap(), [0xab, 0xcd]);
    }
}
