//! A part's key, and a room with its part as files write them (room parts
//! spec).

use anyhow::{Context, Result, bail};
use schemars::JsonSchema;
use serde::Deserialize;

/// The part of a room a file means when it names none: its largest
/// (room parts spec).
pub const MAIN: Key = Key(0);

/// A part's key, by area, largest first: `a` to `z`, then `aa`, `ab` on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Key(pub u16);

impl std::fmt::Display for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (mut n, mut out) = (usize::from(self.0) + 1, vec![]);
        while n > 0 {
            n -= 1;
            out.push(b'a' + (n % 26) as u8);
            n /= 26;
        }
        out.reverse();
        f.write_str(std::str::from_utf8(&out).map_err(|_| std::fmt::Error)?)
    }
}

impl std::str::FromStr for Key {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        if s.is_empty() || !s.bytes().all(|b| b.is_ascii_lowercase()) {
            bail!("`{s}` is no part key (a, b, ..., z, aa, ab)");
        }
        let n = (s.bytes()).try_fold(0usize, |n, b| {
            n.checked_mul(26)?.checked_add(usize::from(b - b'a') + 1)
        });
        let n = n.and_then(|n| u16::try_from(n - 1).ok());
        n.map(Key)
            .with_context(|| format!("no room has a part `{s}`"))
    }
}

impl JsonSchema for Key {
    fn inline_schema() -> bool {
        true
    }
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Key".into()
    }
    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({ "type": "string", "pattern": "^[a-z]+$" })
    }
}

impl<'de> Deserialize<'de> for Key {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        String::deserialize(d)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

/// A room and part as a file writes it: `12`, or `12b` past the main part.
pub fn room_part(room: u32, part: Key) -> String {
    match part {
        MAIN => room.to_string(),
        p => format!("{room}{p}"),
    }
}

/// [`room_part`] the other way, a room written `04b` too. `None` for what
/// isn't a room and part.
pub fn read_room_part(text: &str) -> Option<(u32, Key)> {
    let at = (text.find(|c: char| !c.is_ascii_digit())).unwrap_or(text.len());
    let (room, part) = text.split_at(at);
    let part = match part {
        "" => MAIN,
        key => key.parse().ok()?,
    };
    Some((room.parse().ok()?, part))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Past `z`, part keys run on as two letters: `aa`, `ab`.
    #[test]
    fn a_part_key_runs_past_z() {
        let keys: Vec<String> = [0, 1, 25, 26, 27, 81, 701, 702]
            .map(|n| Key(n).to_string())
            .into();
        assert_eq!(keys, ["a", "b", "z", "aa", "ab", "cd", "zz", "aaa"]);
        for (n, key) in [0, 1, 25, 26, 27, 81, 701, 702].into_iter().zip(&keys) {
            assert_eq!(key.parse::<Key>().unwrap(), Key(n));
        }
        assert!("B".parse::<Key>().is_err());
        assert!("z".repeat(40).parse::<Key>().is_err());
    }

    #[test]
    fn a_room_and_part_reads_back_as_written() {
        for at in [(4, MAIN), (12, Key(1)), (0, Key(26))] {
            assert_eq!(read_room_part(&room_part(at.0, at.1)), Some(at));
        }
        assert_eq!(read_room_part("04b"), Some((4, Key(1))));
        for not in ["", "b", "4B", "4 b"] {
            assert_eq!(read_room_part(not), None, "{not}");
        }
    }
}
