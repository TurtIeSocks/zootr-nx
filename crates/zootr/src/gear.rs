//! What Link wears under water: the Iron Boots to sink, and the Zora
//! Tunic to breathe there (without it he drowns in about 20 s). Put on and
//! taken off from the menu, which also puts items on ZR.

use std::thread::sleep;
use std::time::Duration;

use anyhow::{Result, ensure};

use crate::dev::Dev;
use crate::gamedata::GameData;
use crate::known::{Name, actor};
use crate::live::{self, Memory};
use crate::play::Input;

/// The tunic Link wears, by its armor's name (a String64).
const TUNIC: &str = "#008d7f0c";

/// The item on ZR, an Enum of the menu's item names, at each age: the
/// `AssignableItem` Struct's `Child` and `Adult` members. The child's ZR
/// never shows in the adult's (other machine, 2026-12-02).
const ZR_CHILD: &str = "#a0029837";
const ZR_ADULT: &str = "#bc32ce24";

/// The menu's pages, left to right from the first. L and R step a page and
/// stop at either end, so L three times lands on the first wherever it
/// opened: it opens on the page last left, not the given item's (other
/// machine, 2026-12-02).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Equipment = 1,
    Items = 2,
}

/// The page `item` sits on: swords, shields, tunics, boots and gauntlets
/// on Equipment, every ZR item (masks too) on Items.
/// Matched by name, not prefix: without a dump (CI) a name reads as its hash.
fn page(item: &str) -> Page {
    use actor::*;
    let gear = [
        WEAPON_SWORD_KOKIRI,
        WEAPON_SWORD_MASTER,
        WEAPON_SWORD_BIGGORON,
        WEAPON_SWORD_GIANT,
        WEAPON_SWORD_BROKEN_GIANT,
        WEAPON_SHIELD_DEKU,
        WEAPON_SHIELD_HYLIAN,
        WEAPON_SHIELD_MIRROR,
        ARMOR_ADULT_NORMAL,
        ARMOR_ADULT_GORON,
        ARMOR_ADULT_ZORA,
        ARMOR_ADULT_HEAVY_BOOT,
        ARMOR_ADULT_HOVER_BOOT,
        ARMOR_ADULT_GAUNTLET_SILVER,
        ARMOR_ADULT_GAUNTLET_GOLD,
        ARMOR_CHILD_GAUNTLET_GORON,
    ];
    match gear.iter().any(|g| g.get() == item) {
        true => Page::Equipment,
        false => Page::Items,
    }
}

/// The buttons, each with the wait after it, that put a just-given item
/// on: open the menu, step to its page, where the cursor is on the newest
/// item, and A puts a ZR item on ZR or gear on or off. The item ring never
/// selected a bottle (12 pushes).
fn steps(item: &str) -> Vec<(&'static str, Duration)> {
    let step = Duration::from_millis(600);
    let mut steps = vec![("Plus", Duration::from_millis(2500))];
    steps.extend([("L", step); 3]);
    steps.extend(vec![("R", step); page(item) as usize]);
    steps.extend([
        ("A", Duration::from_millis(500)),
        ("Plus", Duration::from_secs(3)),
    ]);
    steps
}

/// The game's name for `item`, which may be a `--start` word
/// (`deku-shield`, `master-sword`).
pub fn named(item: &str) -> &str {
    let word = crate::starting::WORDS.iter().find(|(w, _)| *w == item);
    word.map_or(item, |&(_, actor)| actor.get())
}

/// The menu's name for what ZR holds at Link's age now (`SlingShot`,
/// `Longshot`, `Empty`).
pub fn on_zr<M: Memory>(dev: &Dev<M>, gd: &GameData) -> Result<String> {
    let zr = if dev.state()?.child {
        ZR_CHILD
    } else {
        ZR_ADULT
    };
    live::read(dev.game(), gd, dev.global(), live::hash(zr)?)
}

/// What Link wears now: whether the Iron Boots are on, and the tunic.
pub fn worn<M: Memory>(dev: &Dev<M>) -> Result<(bool, String)> {
    let (_, at, len) = live::locate(dev.game(), dev.global(), live::hash(TUNIC)?)?;
    let tunic = dev.game().read(at, len)?;
    let tunic = tunic.split(|&b| b == 0).next().unwrap_or_default();
    Ok((dev.boots()?, String::from_utf8_lossy(tunic).into_owned()))
}

/// The gear to put on or take off from the menu to `sink` or not, given
/// what Link wears. A in the menu toggles the item under the cursor, and
/// a give moves the cursor to it, so each one listed is a give and one
/// press (other machine, 2026-11-17). Writing what he wears reads back
/// set but changes nothing. The tunic goes first: a give at the floor,
/// boots on, can fail. The Zora Tunic stays on after, as nothing needs
/// it off.
pub fn toggles(sink: bool, (boots, tunic): &(bool, String)) -> Vec<&'static Name> {
    let mut toggle = Vec::new();
    if sink && *tunic != **actor::ARMOR_ADULT_ZORA {
        toggle.push(actor::ARMOR_ADULT_ZORA);
    }
    if sink != *boots {
        toggle.push(actor::ARMOR_ADULT_HEAVY_BOOT);
    }
    toggle
}

/// Give `item` (a name `give` takes or a `--start` word) and press it in
/// the menu: a ZR item goes on ZR, and gear goes on or comes off.
pub fn equip<M: Memory, I: Input>(
    dev: &Dev<M>,
    gd: &GameData,
    input: &mut I,
    item: &str,
) -> Result<()> {
    let item = named(item);
    dev.give(gd, item, 1)?;
    for (button, wait) in steps(item) {
        input.press(button)?;
        sleep(wait);
    }
    Ok(())
}

/// What [`equip`] of `item` came to: what ZR holds for a ZR item, which
/// may not be `item` (the Hookshot's slot holds the Longshot once Link has
/// it).
pub fn equipped<M: Memory>(dev: &Dev<M>, gd: &GameData, item: &str) -> Result<String> {
    let item = named(item);
    Ok(match page(item) {
        Page::Items => format!("equipped {item}: ZR holds {}", on_zr(dev, gd)?),
        Page::Equipment => format!("equipped {item}"),
    })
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
    use crate::known::item;

    fn buttons(item: &str) -> Vec<&str> {
        steps(item).into_iter().map(|(b, _)| b).collect()
    }

    #[test]
    fn the_menu_steps_to_the_items_page_wherever_it_opened() {
        let first = ["Plus", "L", "L", "L"];
        for zr in [
            item::RANGE_SLING_SHOT,
            item::HOOKSHOT,
            actor::WEAPON_RANGE_BOW,
        ] {
            assert_eq!(buttons(zr), [&first[..], &["R", "R", "A", "Plus"]].concat());
        }
        for gear in [actor::ARMOR_ADULT_HEAVY_BOOT, actor::WEAPON_SHIELD_DEKU] {
            assert_eq!(buttons(gear), [&first[..], &["R", "A", "Plus"]].concat());
        }
        assert_eq!(page(actor::ARMOR_CHILD_MASK_BUNNY), Page::Items);
    }

    #[test]
    fn zr_is_the_assignable_items_child_and_adult() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let members = gd.members(live::hash("#a3adcc39").unwrap()).unwrap();
        let member = |m: &str| {
            let m = live::hash(m).unwrap();
            members.iter().find(|&&(k, _)| k == m).map(|&(_, v)| v)
        };
        assert_eq!(member("Child"), Some(live::hash(ZR_CHILD).unwrap()));
        assert_eq!(member("Adult"), Some(live::hash(ZR_ADULT).unwrap()));
    }

    #[test]
    fn start_words_name_the_item() {
        assert_eq!(named("deku-shield"), actor::WEAPON_SHIELD_DEKU.get());
        assert_eq!(named("master-sword"), actor::WEAPON_SWORD_MASTER.get());
        assert_eq!(named(item::HOOKSHOT.get()), item::HOOKSHOT.get());
    }

    #[test]
    fn only_gear_that_must_change_is_toggled_tunic_first() {
        let zora = actor::ARMOR_ADULT_ZORA.to_string();
        let plain = "Armor_Adult_FakeTunic".to_string();
        let both = vec![actor::ARMOR_ADULT_ZORA, actor::ARMOR_ADULT_HEAVY_BOOT];
        assert_eq!(toggles(true, &(false, plain.clone())), both);
        assert_eq!(
            toggles(true, &(false, zora.clone())),
            [actor::ARMOR_ADULT_HEAVY_BOOT]
        );
        assert!(
            toggles(true, &(true, zora.clone())).is_empty(),
            "a second A would take them off"
        );
        assert_eq!(
            toggles(false, &(true, zora.clone())),
            [actor::ARMOR_ADULT_HEAVY_BOOT]
        );
        assert!(toggles(false, &(false, plain)).is_empty());
        assert!(
            toggles(false, &(false, zora)).is_empty(),
            "the tunic stays on"
        );
    }
}
