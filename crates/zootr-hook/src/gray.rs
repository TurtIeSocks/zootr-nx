//! The name of the gray look a seed gives who stays while their soul is
//! missing: the hash of the condition they're gray on, in hex, after
//! [`PREFIX`].

/// How the gray's name starts.
pub const PREFIX: &str = "Rando_Gray_";

/// The hash of the condition the color named `name` is a gray for, if it
/// is one.
pub fn reason(name: &[u8]) -> Option<u32> {
    let hex = name.strip_prefix(PREFIX.as_bytes())?;
    if hex.len() != 8 {
        return None;
    }
    hex.iter().try_fold(0, |hash, c| {
        let digit = match c {
            b'0'..=b'9' => c - b'0',
            b'a'..=b'f' => c - b'a' + 10,
            _ => return None,
        };
        Some(hash << 4 | u32::from(digit))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_gray_has_a_reason() {
        assert_eq!(reason(b"Rando_Gray_01ab23cd"), Some(0x01ab_23cd));
        for other in ["Rando_Gray_01ab23c", "Rando_Gray_01ab23cg", "Fake_Color"] {
            assert_eq!(reason(other.as_bytes()), None, "{other}");
        }
    }
}
