//! Landing by age: a door in a map with no era is one copy for both ages,
//! so where its target's landing differs by age, the seed marks it with a
//! marker event, [`MARKER`] and the target's slot. On Link's update the
//! hook writes the landing for Link's age over the reserved map change
//! (`game/landing.rs`). Each slot's landings are unsaved GameData the
//! seed adds, at [`key`]. Far, as the redirect.

use crate::saved::{self, Saved, String64, UInt64};

/// The marker event's name, before its slot.
pub const MARKER: &[u8] = b"Rando_Landing_";

/// One text of a landing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Field {
    Map,
    Spot,
    Next,
    Init,
}

impl Field {
    pub const ALL: [Self; 4] = [Self::Map, Self::Spot, Self::Next, Self::Init];
}

/// Where slot `slot`'s entries start, for the child's landing or the
/// adult's: its texts, then its flag.
fn start(slot: u32, child: bool) -> Saved<String64> {
    let landing = slot.wrapping_mul(2).wrapping_add(!child as u32);
    saved::LANDINGS.nth(landing.wrapping_mul(Field::ALL.len() as u32 + 1))
}

/// Slot `slot`'s `field` in GameData, for the child's landing or the adult's.
pub fn key(slot: u32, child: bool, field: Field) -> Saved<String64> {
    start(slot, child).nth(field as u32)
}

/// The id of the flag that says its first-time event has played, 0 for none.
pub fn flag(slot: u32, child: bool) -> Saved<UInt64> {
    Saved::at(start(slot, child).nth(Field::ALL.len() as u32).id())
}

/// The slot a reserved boot event marks, if it's a marker: [`MARKER`],
/// then the slot's digits, then the end of the text.
pub fn slot_of(text: &[u8]) -> Option<u32> {
    let digits = text.strip_prefix(MARKER)?;
    let end = digits.iter().position(|&b| b == 0).unwrap_or(digits.len());
    let digits = &digits[..end];
    if digits.is_empty() || digits.len() > 3 {
        return None;
    }
    digits.iter().try_fold(0u32, |n, &d| {
        d.is_ascii_digit().then(|| n * 10 + u32::from(d - b'0'))
    })
}

/// The event a redirect boots: the first-time one while it has one and
/// its flag is unset, else the next one.
pub fn event(has_init: bool, flag_set: Option<bool>) -> Field {
    match (has_init, flag_set) {
        (true, Some(false)) => Field::Init,
        _ => Field::Next,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_marker_names_its_slot_and_nothing_else_does() {
        assert_eq!(slot_of(b"Rando_Landing_3\0junk"), Some(3));
        assert_eq!(slot_of(b"Rando_Landing_12"), Some(12));
        for not in [
            &b"Rando_Landing_\0"[..],
            b"Rando_Landing_3x\0",
            b"Rando_Landing_1234\0",
            b"Rando_Door_101_Arrive\0",
            b"\0",
        ] {
            assert_eq!(slot_of(not), None, "{}", String::from_utf8_lossy(not));
        }
    }

    #[test]
    fn every_slot_and_age_has_its_own_keys() {
        let mut keys: Vec<u32> = (0..9)
            .flat_map(|s| [true, false].map(|c| (s, c)))
            .flat_map(|(s, c)| {
                let texts = Field::ALL.map(|f| key(s, c, f).id());
                texts.into_iter().chain([flag(s, c).id()])
            })
            .collect();
        let n = keys.len();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), n);
        assert_eq!(key(0, true, Field::Map), saved::LANDINGS);
    }

    #[test]
    fn the_first_time_event_plays_only_while_its_flag_is_unset() {
        assert_eq!(event(true, Some(false)), Field::Init);
        assert_eq!(event(true, Some(true)), Field::Next);
        assert_eq!(event(true, None), Field::Next);
        assert_eq!(event(false, Some(false)), Field::Next);
    }
}
