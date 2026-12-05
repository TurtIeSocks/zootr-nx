//! GameData values held through a map load: a load clears some (a
//! Business Scrub's seller flag), and the map's actors read them as they
//! spawn, so each is written before the teleport and again at every look
//! until Link lands ([`Dev::land_holding`]).

use anyhow::Result;

use super::Dev;
use crate::live::{self, Memory};

/// The GameData name and value an entry sets: `NAME=VALUE`, or a bare
/// `NAME` that sets a Bool true.
pub fn preset(entry: &str) -> (&str, &str) {
    entry.split_once('=').unwrap_or((entry, "true"))
}

/// Write each of `entries`.
pub fn hold<M: Memory>(dev: &Dev<M>, entries: &[String]) -> Result<()> {
    held(dev, entries, |_| Ok(false)).map(drop)
}

/// Write each of `entries`, and name those `differs` says the game held
/// another value for, read just before its write.
pub fn held<M: Memory>(
    dev: &Dev<M>,
    entries: &[String],
    mut differs: impl FnMut(&str) -> Result<bool>,
) -> Result<Vec<String>> {
    let mut cleared = vec![];
    for entry in entries {
        if differs(entry)? {
            cleared.push(entry.clone());
        }
        let (name, value) = preset(entry);
        live::set(dev.game(), dev.global(), live::hash(name)?, value)?;
    }
    Ok(cleared)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live::tests::{hash, ints};

    /// A dev over a game holding two Ints, `hash(2, 0)` and `hash(2, 1)`.
    fn two_ints(values: [u32; 2]) -> Dev<crate::live::tests::Fake> {
        Dev {
            game: ints(values),
            global: 0x1000,
            main: 0,
            asking: Default::default(),
        }
    }

    fn int(dev: &Dev<crate::live::tests::Fake>, i: u32) -> u32 {
        let bytes = live::value(dev.game(), dev.global(), hash(2, i)).unwrap();
        u32::from_le_bytes(bytes[..4].try_into().unwrap())
    }

    #[test]
    fn a_preset_sets_a_bool_true_unless_it_names_a_value() {
        assert_eq!(preset("Flag"), ("Flag", "true"));
        assert_eq!(preset("Depth=9"), ("Depth", "9"));
    }

    /// Each look of a load writes the entries again: one the load cleared
    /// is back, and named as cleared.
    #[test]
    fn a_hold_writes_again_what_a_load_cleared() {
        let dev = two_ints([5, 7]);
        let entries = [
            format!("#{:08x}=42", hash(2, 0)),
            format!("#{:08x}=9", hash(2, 1)),
        ];
        hold(&dev, &entries).unwrap();
        assert_eq!((int(&dev, 0), int(&dev, 1)), (42, 9));
        // The load clears the first.
        live::set(dev.game(), dev.global(), hash(2, 0), "0").unwrap();
        let mut read = vec![];
        let differs = |entry: &str| {
            read.push(entry.to_owned());
            let (name, value) = preset(entry);
            let now = live::value(dev.game(), dev.global(), live::hash(name)?)?;
            Ok(u32::from_le_bytes(now[..4].try_into()?).to_string() != value)
        };
        let cleared = held(&dev, &entries, differs).unwrap();
        assert_eq!(cleared, [entries[0].clone()]);
        assert_eq!(read, entries);
        assert_eq!((int(&dev, 0), int(&dev, 1)), (42, 9));
    }
}
