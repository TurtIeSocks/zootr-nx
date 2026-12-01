//! Landing by age: a door in a map with no era is one copy for both ages,
//! so where its target's landing differs by age, the seed marks it with a
//! marker event, [`MARKER`] and the target's slot. On Link's update the
//! hook writes the landing for Link's age over the reserved map change
//! (`game/landing.rs`). Each slot's landings are unsaved GameData the
//! seed adds, at [`key`]. Far, as the redirect.

/// Where the landings' GameData hashes start: murmur3 of `Rando_Landing`,
/// so the hook needs no name hashing.
pub const LANDING_KEY: u32 = 0xdf6d_a98f;

/// The marker event's name, before its slot.
pub const MARKER: &[u8] = b"Rando_Landing_";

/// The reserved event starter, a GameData String64: the arrival point
/// again, which starts the arrival event. A redirect writes it with the
/// others, or the arrival hangs.
pub const STARTER: u32 = 0x3ad1_fd51;

/// One field of a landing. String64s but [`Field::Flag`], the hash of
/// the first-time event's flag as a UInt64 (0 for none).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Field {
    Map,
    Spot,
    Next,
    Init,
    Flag,
}

impl Field {
    pub const ALL: [Self; 5] = [Self::Map, Self::Spot, Self::Next, Self::Init, Self::Flag];
}

/// The GameData hash of slot `slot`'s `field`, for the child's landing or
/// the adult's.
#[cfg_attr(target_os = "none", unsafe(link_section = ".far3"))]
pub fn key(slot: u32, child: bool, field: Field) -> u32 {
    let landing = slot.wrapping_mul(2).wrapping_add(!child as u32);
    LANDING_KEY
        .wrapping_add(landing.wrapping_mul(Field::ALL.len() as u32))
        .wrapping_add(field as u32)
}

/// The slot a reserved boot event marks, if it's a marker: [`MARKER`],
/// then the slot's digits, then the end of the text.
#[cfg_attr(target_os = "none", unsafe(link_section = ".far3"))]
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
#[cfg_attr(target_os = "none", unsafe(link_section = ".far3"))]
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
            .flat_map(|(s, c)| Field::ALL.map(|f| key(s, c, f)))
            .collect();
        let n = keys.len();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), n);
        assert_eq!(key(0, true, Field::Map), LANDING_KEY);
    }

    #[test]
    fn the_first_time_event_plays_only_while_its_flag_is_unset() {
        assert_eq!(event(true, Some(false)), Field::Init);
        assert_eq!(event(true, Some(true)), Field::Next);
        assert_eq!(event(true, None), Field::Next);
        assert_eq!(event(false, Some(false)), Field::Next);
    }
}
