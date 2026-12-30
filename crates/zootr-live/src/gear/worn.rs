//! What Link wears: the tunic, and the boots, which the menu toggles. A
//! on the pair he wears takes them off, back to his own Kokiri Boots,
//! which no menu cell holds.

use anyhow::{Result, ensure};

use super::equip;
use crate::dev::Dev;
use crate::live::{self, Memory};
use crate::play::Input;
use zootr_game::gamedata::GameData;
use zootr_game::known::{ItemName, flag, item};
use zootr_game::saved::{BOOTS, BOOTS_ON, TUNIC};

/// The word for Link's own boots: an item call of it takes off the pair he
/// wears.
pub(super) const KOKIRI_BOOTS: &str = "kokiri-boots";
/// How an answer names Link's own boots.
const OWN: &str = "Kokiri Boots";

/// The pairs the menu puts on.
pub(super) const PAIRS: [&ItemName; 2] =
    [item::ARMOR_ADULT_HEAVY_BOOT, item::ARMOR_ADULT_HOVER_BOOT];

/// What Link wears that decides whether he sinks and breathes.
struct Worn {
    /// The Iron Boots are on.
    iron_boots: bool,
    tunic: String,
}

/// What Link wears now.
fn worn<M: Memory>(dev: &Dev<M>) -> Result<Worn> {
    Ok(Worn {
        iron_boots: iron(dev)?,
        tunic: dev.read(TUNIC)?,
    })
}

/// The pair of boots Link wears now, none for his own.
pub(super) fn boots<M: Memory>(dev: &Dev<M>) -> Result<Option<ItemName>> {
    Ok(pair(dev.read(BOOTS_ON)?, &dev.read(BOOTS)?))
}

/// Whether Link wears the Iron Boots: he sinks.
pub fn iron<M: Memory>(dev: &Dev<M>) -> Result<bool> {
    Ok(boots(dev)? == Some(*item::ARMOR_ADULT_HEAVY_BOOT))
}

/// The pair worn, none for his own, given whether one from the menu is
/// `on` and the `last` one put on there. On with none ever put on is a
/// setup's write, which wears the Iron Boots.
fn pair(on: bool, last: &str) -> Option<ItemName> {
    on.then(|| match last.is_empty() {
        true => *item::ARMOR_ADULT_HEAVY_BOOT,
        false => ItemName::of(last),
    })
}

/// Whether `names` (an item call's) are boots.
pub(super) fn is_boots(names: &[ItemName]) -> bool {
    names.iter().any(|n| PAIRS.contains(&n))
}

/// The pair to press so Link wears what an item call asks, given the pair
/// he wears (`worn`, none for his own): `own` for [`KOKIRI_BOOTS`], else
/// the first of `names`. None when he wears it already, as a second A
/// would take them off.
pub(super) fn press(own: bool, names: &[ItemName], worn: Option<ItemName>) -> Option<ItemName> {
    match own {
        true => worn,
        false => names.first().copied().filter(|&n| worn != Some(n)),
    }
}

/// How an answer names the pair worn: his own by their name.
pub(super) fn shown(worn: Option<ItemName>) -> &'static str {
    worn.map_or(OWN, |pair| pair.get())
}

/// The gear to put on or take off from the menu to `sink` or not, given
/// what Link wears. A in the menu toggles the item under the cursor, and
/// a give moves the cursor to it, so each one listed is a give and one
/// press (other machine, 2026-11-17). Writing what he wears reads back
/// set but changes nothing. The tunic goes first: a give at the floor,
/// boots on, can fail. The Zora Tunic stays on after, as nothing needs
/// it off.
fn toggles(sink: bool, worn: &Worn) -> Vec<&'static ItemName> {
    let mut toggle = Vec::new();
    if sink && worn.tunic != **item::ARMOR_ADULT_ZORA {
        toggle.push(item::ARMOR_ADULT_ZORA);
    }
    if sink != worn.iron_boots {
        toggle.push(item::ARMOR_ADULT_HEAVY_BOOT);
    }
    toggle
}

/// What [`wear`] gives Link.
pub(crate) const DIVING: [&ItemName; 2] = [item::ARMOR_ADULT_ZORA, item::ARMOR_ADULT_HEAVY_BOOT];

/// Put the Iron Boots on, with the Zora Tunic, to `sink`, else take them
/// off. The get window's last item stays as it was: the boots named there
/// hid what a crate under water gave (other machine, 2026-12-30).
pub fn wear<M: Memory, I: Input>(
    dev: &Dev<M>,
    gd: &GameData,
    input: &mut I,
    sink: bool,
) -> Result<()> {
    let shown = dev.shown()?;
    for armor in toggles(sink, &worn(dev)?) {
        let put = equip(dev, gd, input, armor);
        if dev.shown()? == **armor {
            let window = live::hash(flag::UI_MESSAGE_TARGET_ACTOR_NAME)?;
            live::set(dev.game(), dev.global(), window, &shown)?;
        }
        put?;
    }
    let boots = worn(dev)?.iron_boots;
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
        let wears = |iron_boots, tunic: &String| Worn {
            iron_boots,
            tunic: tunic.clone(),
        };
        assert_eq!(toggles(true, &wears(false, &plain)), both);
        assert_eq!(
            toggles(true, &wears(false, &zora)),
            [item::ARMOR_ADULT_HEAVY_BOOT]
        );
        assert!(
            toggles(true, &wears(true, &zora)).is_empty(),
            "a second A would take them off"
        );
        assert_eq!(
            toggles(false, &wears(true, &zora)),
            [item::ARMOR_ADULT_HEAVY_BOOT]
        );
        assert!(toggles(false, &wears(false, &plain)).is_empty());
        assert!(
            toggles(false, &wears(false, &zora)).is_empty(),
            "the tunic stays on"
        );
    }

    /// The name stays when a pair comes off, and the Bool is on for either
    /// pair (read off the menu, 2026-12-23): `kokiri-boots` answered that
    /// he still wore the pair it took off, and `hover-boots` after it that
    /// he wore them already.
    #[test]
    fn a_pair_taken_off_isnt_worn_and_the_hover_boots_arent_the_iron_ones() {
        let (iron, hover) = (item::ARMOR_ADULT_HEAVY_BOOT, item::ARMOR_ADULT_HOVER_BOOT);
        assert_eq!(pair(false, hover), None, "taken off");
        assert_eq!(pair(false, ""), None, "never worn");
        assert_eq!(pair(true, hover), Some(*hover));
        assert_eq!(pair(true, iron), Some(*iron));
        assert_eq!(pair(true, ""), Some(*iron), "a setup's write");
        assert_eq!(press(false, &[*hover], pair(false, hover)), Some(*hover));
    }

    /// A toggles, so a pair is pressed only to change what Link wears: a
    /// run's second `iron-boots` took them off while saying "equipped".
    #[test]
    fn boots_are_pressed_only_to_change_the_pair_worn() {
        let (iron, hover) = (*item::ARMOR_ADULT_HEAVY_BOOT, *item::ARMOR_ADULT_HOVER_BOOT);
        let pairs = PAIRS.map(|p| *p);
        assert_eq!(press(false, &[iron], None), Some(iron));
        assert_eq!(press(false, &[iron], Some(iron)), None, "on already");
        assert_eq!(press(false, &[hover], Some(iron)), Some(hover));
        assert_eq!(press(true, &pairs, Some(iron)), Some(iron), "off");
        assert_eq!(press(true, &pairs, Some(hover)), Some(hover), "off");
        assert_eq!(press(true, &pairs, None), None, "his own on already");
        assert!(is_boots(&pairs) && is_boots(&[iron]));
        assert!(!is_boots(&[*item::ARMOR_ADULT_ZORA]));
        assert_eq!(shown(None), "Kokiri Boots");
        assert_eq!(shown(Some(iron)), iron.get());
    }
}
