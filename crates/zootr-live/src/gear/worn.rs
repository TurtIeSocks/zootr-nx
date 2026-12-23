//! What Link wears: the tunic, and the boots, which the menu toggles. A
//! on the pair he wears takes them off, back to his own Kokiri Boots,
//! which no menu cell holds.

use anyhow::{Result, ensure};

use super::equip;
use crate::dev::Dev;
use crate::live::{self, Memory};
use crate::play::Input;
use zootr_game::gamedata::GameData;
use zootr_game::known::{ItemName, item};

/// The tunic Link wears, by its armor's name (a String64).
const TUNIC: &str = "#008d7f0c";
/// The last pair of boots Link put on from the menu, by its armor's name
/// (a String64), empty before the first. It stays when they come off:
/// [`BOOTS_ON`] says whether he wears them.
const BOOTS: &str = "#d107a85d";
/// Whether Link wears a pair from the menu (a Bool), the Iron or the Hover
/// Boots alike. A member of `PlayerStatus` no name table names, found by
/// putting them on from the menu (2026-11-17, both pairs 2026-12-23).
const BOOTS_ON: &str = "#a6719419";

/// The word for Link's own boots: an item call of it takes off the pair he
/// wears.
pub const KOKIRI_BOOTS: &str = "kokiri-boots";
/// How an answer names Link's own boots.
const OWN: &str = "Kokiri Boots";

/// The pairs the menu puts on.
pub(super) const PAIRS: [&ItemName; 2] =
    [item::ARMOR_ADULT_HEAVY_BOOT, item::ARMOR_ADULT_HOVER_BOOT];

/// A String64 of `PlayerStatus`, up to its first zero.
fn string64<M: Memory>(dev: &Dev<M>, name: &str) -> Result<String> {
    let (_, at, len) = live::locate(dev.game(), dev.global(), live::hash(name)?)?;
    let bytes = dev.game().read(at, len)?;
    let bytes = bytes.split(|&b| b == 0).next().unwrap_or_default();
    Ok(String::from_utf8_lossy(bytes).into_owned())
}

/// What Link wears now: whether the Iron Boots are on, and the tunic.
pub fn worn<M: Memory>(dev: &Dev<M>) -> Result<(bool, String)> {
    Ok((iron(dev)?, string64(dev, TUNIC)?))
}

/// The pair of boots Link wears now, empty for his own.
pub(super) fn boots<M: Memory>(dev: &Dev<M>) -> Result<String> {
    Ok(pair(dev.flag(BOOTS_ON)?, string64(dev, BOOTS)?))
}

/// Whether Link wears the Iron Boots: he sinks.
pub fn iron<M: Memory>(dev: &Dev<M>) -> Result<bool> {
    Ok(boots(dev)? == **item::ARMOR_ADULT_HEAVY_BOOT)
}

/// The pair worn, empty for his own, given whether one from the menu is
/// `on` and the `last` one put on there. On with none ever put on is a
/// setup's write, which wears the Iron Boots.
fn pair(on: bool, last: String) -> String {
    match (on, last.is_empty()) {
        (false, _) => String::new(),
        (true, true) => item::ARMOR_ADULT_HEAVY_BOOT.to_string(),
        (true, false) => last,
    }
}

/// Whether `names` (an item call's) are boots.
pub(super) fn is_boots(names: &[String]) -> bool {
    names.iter().any(|n| PAIRS.iter().any(|p| p.get() == n))
}

/// The pair to press so Link wears what an item call asks, given the pair
/// he wears (`worn`, empty for his own): `own` for [`KOKIRI_BOOTS`], else
/// the first of `names`. None when he wears it already, as a second A
/// would take them off.
pub(super) fn press(own: bool, names: &[String], worn: &str) -> Option<String> {
    match own {
        true => (!worn.is_empty()).then(|| worn.to_owned()),
        false => names.first().filter(|n| *n != worn).cloned(),
    }
}

/// How an answer names the pair worn: his own by their name.
pub(super) fn shown(worn: &str) -> &str {
    match worn.is_empty() {
        true => OWN,
        false => worn,
    }
}

/// The gear to put on or take off from the menu to `sink` or not, given
/// what Link wears. A in the menu toggles the item under the cursor, and
/// a give moves the cursor to it, so each one listed is a give and one
/// press (other machine, 2026-11-17). Writing what he wears reads back
/// set but changes nothing. The tunic goes first: a give at the floor,
/// boots on, can fail. The Zora Tunic stays on after, as nothing needs
/// it off.
pub fn toggles(sink: bool, (boots, tunic): &(bool, String)) -> Vec<&'static ItemName> {
    let mut toggle = Vec::new();
    if sink && *tunic != **item::ARMOR_ADULT_ZORA {
        toggle.push(item::ARMOR_ADULT_ZORA);
    }
    if sink != *boots {
        toggle.push(item::ARMOR_ADULT_HEAVY_BOOT);
    }
    toggle
}

/// Put the Iron Boots on, with the Zora Tunic, to `sink`, else take them
/// off.
pub fn wear<M: Memory, I: Input>(
    dev: &Dev<M>,
    gd: &GameData,
    input: &mut I,
    sink: bool,
) -> Result<()> {
    for armor in toggles(sink, &worn(dev)?) {
        equip(dev, gd, input, armor)?;
    }
    let (boots, _) = worn(dev)?;
    let stayed = if boots { "on" } else { "off" };
    ensure!(boots == sink, "the Iron Boots stayed {stayed}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_gear_that_must_change_is_toggled_tunic_first() {
        let zora = item::ARMOR_ADULT_ZORA.to_string();
        let plain = "Armor_Adult_FakeTunic".to_string();
        let both = vec![item::ARMOR_ADULT_ZORA, item::ARMOR_ADULT_HEAVY_BOOT];
        assert_eq!(toggles(true, &(false, plain.clone())), both);
        assert_eq!(
            toggles(true, &(false, zora.clone())),
            [item::ARMOR_ADULT_HEAVY_BOOT]
        );
        assert!(
            toggles(true, &(true, zora.clone())).is_empty(),
            "a second A would take them off"
        );
        assert_eq!(
            toggles(false, &(true, zora.clone())),
            [item::ARMOR_ADULT_HEAVY_BOOT]
        );
        assert!(toggles(false, &(false, plain)).is_empty());
        assert!(
            toggles(false, &(false, zora)).is_empty(),
            "the tunic stays on"
        );
    }

    /// The name stays when a pair comes off, and the Bool is on for either
    /// pair (read off the menu, 2026-12-23): `kokiri-boots` answered that
    /// he still wore the pair it took off, and `hover-boots` after it that
    /// he wore them already.
    #[test]
    fn a_pair_taken_off_isnt_worn_and_the_hover_boots_arent_the_iron_ones() {
        let iron = item::ARMOR_ADULT_HEAVY_BOOT.to_string();
        let hover = item::ARMOR_ADULT_HOVER_BOOT.to_string();
        assert_eq!(pair(false, hover.clone()), "", "taken off");
        assert_eq!(pair(false, String::new()), "", "never worn");
        assert_eq!(pair(true, hover.clone()), hover);
        assert_eq!(pair(true, iron.clone()), iron);
        assert_eq!(pair(true, String::new()), iron, "a setup's write");
        let asked = [hover.clone()];
        assert_eq!(
            press(false, &asked, &pair(false, hover.clone())),
            Some(hover)
        );
    }

    /// A toggles, so a pair is pressed only to change what Link wears: a
    /// run's second `iron-boots` took them off while saying "equipped".
    #[test]
    fn boots_are_pressed_only_to_change_the_pair_worn() {
        let iron = item::ARMOR_ADULT_HEAVY_BOOT.get();
        let hover = item::ARMOR_ADULT_HOVER_BOOT.get();
        let pairs: Vec<String> = PAIRS.iter().map(|p| p.get().to_owned()).collect();
        let asked = |n: &str| vec![n.to_owned()];
        assert_eq!(press(false, &asked(iron), ""), Some(iron.into()));
        assert_eq!(press(false, &asked(iron), iron), None, "on already");
        assert_eq!(press(false, &asked(hover), iron), Some(hover.into()));
        assert_eq!(press(true, &pairs, iron), Some(iron.into()), "off");
        assert_eq!(press(true, &pairs, hover), Some(hover.into()), "off");
        assert_eq!(press(true, &pairs, ""), None, "his own on already");
        assert!(is_boots(&pairs) && is_boots(&asked(iron)));
        assert!(!is_boots(&asked(item::ARMOR_ADULT_ZORA.get())));
        assert_eq!(shown(""), "Kokiri Boots");
        assert_eq!(shown(iron), iron);
    }
}
