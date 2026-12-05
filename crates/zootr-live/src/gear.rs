//! What Link wears under water: the Iron Boots to sink, and the Zora
//! Tunic to breathe there (without it he drowns in about 20 s). Put on and
//! taken off from the menu, which also puts items on ZR.

use std::fmt;
use std::thread::sleep;
use std::time::Duration;

use anyhow::{Result, ensure};
use serde::Serialize;

use crate::dev::Dev;
use crate::gamedata::GameData;
use crate::known::{Name, actor, item};
use crate::live::{self, Memory};
use crate::play::Input;

/// The tunic Link wears, by its armor's name (a String64).
const TUNIC: &str = "#008d7f0c";

/// The item on ZR, an Enum of the menu's item names, at each age: the
/// `AssignableItem` Struct's `Child` and `Adult` members. The child's ZR
/// never shows in the adult's (other machine, 2026-12-02).
const ZR_CHILD: &str = "#a0029837";
const ZR_ADULT: &str = "#bc32ce24";

/// The menu's pages, left to right from the first: Collection, Equipment,
/// Items, System. Plus opens on the first. L and R step a page and stop at
/// either end, so L three times lands on the first wherever it opened: it
/// opens on the page last left, not the given item's (other machine,
/// 2026-12-02; the order, `docs/research/in-game-ui.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Collection = 0,
    Equipment = 1,
    Items = 2,
}

/// The Collection page, as the game's own `UI/Pouch/PouchTable` lists it on
/// `CollectArray`: the bags, quivers and wallets, the tokens, the fairy
/// blessings, the scales, and the gauntlets — which are not on Equipment.
const COLLECTION: [&Name; 28] = [
    item::TOKEN_GOLD,
    item::TOKEN_GERUDO,
    item::FAIRY_BLESS_MP,
    item::FAIRY_BLESS_MP_DOUBLE,
    item::FAIRY_BLESS_DEFENSE_DOUBLE,
    actor::ARMOR_ADULT_GAUNTLET_GOLD,
    actor::ARMOR_ADULT_GAUNTLET_SILVER,
    actor::ARMOR_CHILD_GAUNTLET_GORON,
    item::SCALE_GOLD,
    item::SCALE_SILVER,
    item::WALLET_LARGE,
    item::WALLET_MEDIUM,
    item::WALLET_SMALL,
    item::STICK_BAG_LARGE,
    item::STICK_BAG_MEDIUM,
    item::STICK_BAG_SMALL,
    item::NUT_BAG_LARGE,
    item::NUT_BAG_MEDIUM,
    item::NUT_BAG_SMALL,
    item::BULLET_BAG_LARGE,
    item::BULLET_BAG_MEDIUM,
    item::BULLET_BAG_SMALL,
    item::BOMB_BAG_LARGE,
    item::BOMB_BAG_MEDIUM,
    item::BOMB_BAG_SMALL,
    item::QUIVER_LARGE,
    item::QUIVER_MEDIUM,
    item::QUIVER_SMALL,
];

/// The Equipment page, as the same table lists it on `EquipmentArray`: what
/// Link wears or holds out in his free hand, every mask, the Stone of Agony
/// and the Lens of Truth. The Megaton Hammer (`item::HAMMER`) is not here:
/// its row sits on the Items page with every other ZR item.
const EQUIPMENT: [&Name; 26] = [
    actor::WEAPON_SWORD_BIGGORON,
    actor::WEAPON_SWORD_GIANT,
    actor::WEAPON_SWORD_BROKEN_GIANT,
    actor::WEAPON_SWORD_MASTER,
    actor::WEAPON_SWORD_KOKIRI,
    actor::WEAPON_SHIELD_MIRROR,
    actor::WEAPON_SHIELD_HYLIAN,
    actor::WEAPON_SHIELD_DEKU,
    actor::ARMOR_ADULT_ZORA,
    actor::ARMOR_ADULT_GORON,
    actor::OBJ_ARMOR_CHILD_NORMAL,
    actor::ARMOR_ADULT_NORMAL,
    item::AGONY_STONE,
    actor::ARMOR_GLASS_TRUTH,
    actor::ARMOR_CHILD_MASK_AMIIBO_0,
    actor::ARMOR_CHILD_MASK_AMIIBO_1,
    actor::ARMOR_CHILD_MASK_TRUTH,
    actor::ARMOR_CHILD_MASK_GORON,
    actor::ARMOR_CHILD_MASK_ZORA,
    actor::ARMOR_CHILD_MASK_GERUDO,
    actor::ARMOR_CHILD_MASK_BUNNY,
    actor::ARMOR_CHILD_MASK_SPOOKY,
    actor::ARMOR_CHILD_MASK_SKULL,
    actor::ARMOR_CHILD_MASK_KEATON,
    actor::ARMOR_ADULT_HOVER_BOOT,
    actor::ARMOR_ADULT_HEAVY_BOOT,
];

/// The page `item` sits on, by the game's own table.
/// Matched by name, not prefix: without a dump (CI) a name reads as its hash.
fn page(item: &str) -> Page {
    match COLLECTION.iter().any(|g| g.get() == item) {
        true => Page::Collection,
        false => match EQUIPMENT.iter().any(|g| g.get() == item) {
            true => Page::Equipment,
            false => Page::Items,
        },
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

/// What [`equip`] of `item` came to.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Equipped {
    pub item: String,
    /// What ZR holds, for a ZR item: it may not be `item` (the Hookshot's
    /// slot holds the Longshot once Link has it).
    pub zr: Option<String>,
}

impl fmt::Display for Equipped {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "equipped {}", self.item)?;
        match &self.zr {
            Some(zr) => write!(f, ": ZR holds {zr}"),
            None => Ok(()),
        }
    }
}

/// What [`equip`] of `item` came to.
pub fn equipped<M: Memory>(dev: &Dev<M>, gd: &GameData, item: &str) -> Result<Equipped> {
    let item = named(item);
    let zr = match page(item) {
        Page::Items => Some(on_zr(dev, gd)?),
        Page::Equipment | Page::Collection => None,
    };
    Ok(Equipped {
        item: item.into(),
        zr,
    })
}

/// [`equip`] `item`, through the weapon ring's own put-on when it is a
/// weapon, and say what came of it.
pub fn equip_item<M: Memory, I: Input>(
    dev: &Dev<M>,
    gd: &GameData,
    input: &mut I,
    item: &str,
) -> Result<Equipped> {
    match crate::dev::aim::weapon(item) {
        Some(w) => crate::dev::aim::equip(dev, gd, input, w)?,
        None => equip(dev, gd, input, item)?,
    }
    equipped(dev, gd, item)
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
    use ounce_formats::{Byml, BymlDoc};

    use super::*;
    use crate::known::field;

    fn buttons(item: &str) -> Vec<&str> {
        steps(item).into_iter().map(|(b, _)| b).collect()
    }

    #[test]
    fn the_menu_steps_to_the_items_page_wherever_it_opened() {
        let first = ["Plus", "L", "L", "L"];
        // Every ZR item, the Megaton Hammer among them.
        for zr in [
            item::RANGE_SLING_SHOT,
            item::HOOKSHOT,
            actor::WEAPON_RANGE_BOW,
            item::HAMMER,
        ] {
            assert_eq!(buttons(zr), [&first[..], &["R", "R", "A", "Plus"]].concat());
        }
        for gear in [
            actor::ARMOR_ADULT_HEAVY_BOOT,
            actor::WEAPON_SHIELD_DEKU,
            actor::ARMOR_CHILD_MASK_BUNNY,
            item::AGONY_STONE,
        ] {
            assert_eq!(buttons(gear), [&first[..], &["R", "A", "Plus"]].concat());
        }
        // The menu opens on the Collection page, so it takes no step.
        for held in [
            actor::ARMOR_ADULT_GAUNTLET_SILVER,
            item::SCALE_GOLD,
            item::QUIVER_LARGE,
        ] {
            assert_eq!(buttons(held), [&first[..], &["A", "Plus"]].concat());
        }
    }

    /// Each page list is the game's own `UI/Pouch/PouchTable` rows, so a row
    /// the table moves fails here instead of in a playtest.
    #[test]
    fn each_page_list_is_the_games_own_pouch_table() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let doc = BymlDoc::parse(&romfs.read(crate::game::POUCH_TABLE).unwrap()).unwrap();
        let get = |m: &'_ Byml, key: &Name| m.as_map().unwrap().get(&**key).cloned();
        let rows = |list: &Name| {
            let entries = get(&doc.root, list).unwrap();
            (entries.as_array().unwrap().iter())
                .flat_map(|e| get(e, field::ACTOR).unwrap().as_array().unwrap().to_vec())
                .map(|a| {
                    get(&a, field::ACTOR_SHORT)
                        .unwrap()
                        .as_string()
                        .unwrap()
                        .to_owned()
                })
                .filter(|n| !n.starts_with("Pouch_"))
                .collect::<Vec<_>>()
        };
        let ours = |want: Page| {
            let mut names: Vec<_> = (COLLECTION.iter().chain(EQUIPMENT.iter()))
                .filter(|n| page(n.get()) == want)
                .map(|n| n.get().to_owned())
                .collect();
            names.sort();
            names
        };
        let (mut equipment, mut collection) =
            (rows(field::EQUIPMENT_ARRAY), rows(field::COLLECT_ARRAY));
        equipment.sort();
        collection.sort();
        assert_eq!(equipment, ours(Page::Equipment));
        assert_eq!(collection, ours(Page::Collection));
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

    #[test]
    fn equipped_says_what_zr_holds_for_a_zr_item_only() {
        let zr_item = Equipped {
            item: item::HOOKSHOT.get().into(),
            zr: Some("Longshot".into()),
        };
        assert_eq!(
            zr_item.to_string(),
            format!("equipped {}: ZR holds Longshot", item::HOOKSHOT.get())
        );
        let gear = Equipped {
            item: actor::WEAPON_SHIELD_DEKU.get().into(),
            zr: None,
        };
        assert_eq!(
            gear.to_string(),
            format!("equipped {}", actor::WEAPON_SHIELD_DEKU.get())
        );
    }
}
