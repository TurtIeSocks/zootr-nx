//! What Link holds, put on from the menu: items on ZR, and gear (a mask,
//! a sword, a shield, a tunic, boots) on him. What he wears under water,
//! the Iron Boots to sink and the Zora Tunic to breathe there (without it
//! he drowns in about 20 s), is [`mod@worn`]'s.

use std::fmt;
use std::path::Path;
use std::thread::sleep;
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use ounce_romfs::Romfs;
use serde::Serialize;

use crate::ap::live::SCREEN_PLAY;
use crate::dev::Dev;
use crate::dev::aim::{self, Aimed, Weapon};
use crate::live::{self, Memory};
use crate::play::Input;
use crate::target::Target;
use zootr_game::gamedata::GameData;
use zootr_game::known::{ItemName, item};
use zootr_game::saved::{SCREEN, ZR_ADULT, ZR_CHILD};
use zootr_ids::vocab::Item;

mod names;
mod worn;
pub use names::{Refused, wieldable};
use names::{already_on, check_held, spelled, weapons};
pub use worn::{KOKIRI_BOOTS, iron, toggles, wear, worn};

/// How long an [`item()`] call takes at most: the menu's walk to put it on,
/// then an aim's turns and its shot's flight.
pub const BUDGET: Duration = Duration::from_secs(60);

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
const COLLECTION: [&ItemName; 28] = [
    item::TOKEN_GOLD,
    item::TOKEN_GERUDO,
    item::FAIRY_BLESS_MP,
    item::FAIRY_BLESS_MP_DOUBLE,
    item::FAIRY_BLESS_DEFENSE_DOUBLE,
    item::ARMOR_ADULT_GAUNTLET_GOLD,
    item::ARMOR_ADULT_GAUNTLET_SILVER,
    item::ARMOR_CHILD_GAUNTLET_GORON,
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
const EQUIPMENT: [&ItemName; 26] = [
    item::WEAPON_SWORD_BIGGORON,
    item::WEAPON_SWORD_GIANT,
    item::WEAPON_SWORD_BROKEN_GIANT,
    item::WEAPON_SWORD_MASTER,
    item::WEAPON_SWORD_KOKIRI,
    item::WEAPON_SHIELD_MIRROR,
    item::WEAPON_SHIELD_HYLIAN,
    item::WEAPON_SHIELD_DEKU,
    item::ARMOR_ADULT_ZORA,
    item::ARMOR_ADULT_GORON,
    item::OBJ_ARMOR_CHILD_NORMAL,
    item::ARMOR_ADULT_NORMAL,
    item::AGONY_STONE,
    item::ARMOR_GLASS_TRUTH,
    item::ARMOR_CHILD_MASK_AMIIBO_0,
    item::ARMOR_CHILD_MASK_AMIIBO_1,
    item::ARMOR_CHILD_MASK_TRUTH,
    item::ARMOR_CHILD_MASK_GORON,
    item::ARMOR_CHILD_MASK_ZORA,
    item::ARMOR_CHILD_MASK_GERUDO,
    item::ARMOR_CHILD_MASK_BUNNY,
    item::ARMOR_CHILD_MASK_SPOOKY,
    item::ARMOR_CHILD_MASK_SKULL,
    item::ARMOR_CHILD_MASK_KEATON,
    item::ARMOR_ADULT_HOVER_BOOT,
    item::ARMOR_ADULT_HEAVY_BOOT,
];

/// The page `item` sits on, by the game's own table.
/// Matched by name, not prefix: without a dump (CI) a name reads as its hash.
fn page(item: &ItemName) -> Page {
    match COLLECTION.contains(&item) {
        true => Page::Collection,
        false => match EQUIPMENT.contains(&item) {
            true => Page::Equipment,
            false => Page::Items,
        },
    }
}

/// The buttons, each with the wait after it, that put a just-given item
/// on: open the menu, step to its page, where the cursor is on the newest
/// item, and A puts a ZR item on ZR or gear on or off. The item ring never
/// selected a bottle (12 pushes).
fn steps(item: &ItemName) -> Vec<(&'static str, Duration)> {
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

/// The item `word` names, by its name or a `--start` word (`deku-shield`,
/// `master-sword`).
pub fn named(word: &str) -> ItemName {
    let slot = Item::from_word(word).and_then(Item::slot);
    slot.copied().unwrap_or_else(|| ItemName::of(word))
}

/// The menu's name for what ZR holds at Link's age now (`SlingShot`,
/// `Longshot`, `Empty`).
pub fn on_zr<M: Memory>(dev: &Dev<M>, gd: &GameData) -> Result<String> {
    let zr = if dev.state()?.child {
        ZR_CHILD
    } else {
        ZR_ADULT
    };
    Ok(gd.name(dev.read(zr)?))
}

/// Give `item` and press it in the menu: a ZR item goes on ZR, and gear goes on or comes off.
pub fn equip<M: Memory, I: Input>(
    dev: &Dev<M>,
    gd: &GameData,
    input: &mut I,
    item: &ItemName,
) -> Result<()> {
    put_on(dev, gd, input, item, false)
}

/// [`equip`], with Link's count of `item` written back after the give
/// when `keep`, whatever it was: the give sets it to 1.
pub(crate) fn put_on<M: Memory, I: Input>(
    dev: &Dev<M>,
    gd: &GameData,
    input: &mut I,
    item: &ItemName,
    keep: bool,
) -> Result<()> {
    let stock = match keep {
        true => zootr_game::gamedata::stock(gd, item)?,
        false => None,
    };
    keeping(dev.game(), dev.global(), stock, || {
        dev.give_item(gd, item, 1)
    })?;
    walk(input, item, || {
        Ok(dev.read(SCREEN)? != live::hash(SCREEN_PLAY)?)
    })
}

/// Press the menu's buttons for `item`, `menu` saying whether one is up.
/// It must open at the first press and be gone after the last. One left up
/// by a walk that failed is closed.
fn walk<I: Input>(input: &mut I, item: &ItemName, menu: impl Fn() -> Result<bool>) -> Result<()> {
    let mut press = || {
        for (i, (button, wait)) in steps(item).into_iter().enumerate() {
            input.press(button)?;
            sleep(wait);
            ensure!(i > 0 || menu()?, "the menu didn't open");
        }
        ensure!(!menu()?, "the menu stayed open");
        Ok(())
    };
    let walked = press();
    if walked.is_err() && menu().unwrap_or(false) {
        // The walk's own error says more than this press's would.
        let _ = input.press("Plus");
    }
    walked
}

/// Run `give`, the count at `stock` (an Int's hash, when the item has a
/// count) as it was after, a failed give too: whatever it was, zero
/// included.
fn keeping<M: Memory>(
    mem: &M,
    global: u64,
    stock: Option<u32>,
    give: impl FnOnce() -> Result<()>,
) -> Result<()> {
    let Some(hash) = stock else {
        return give();
    };
    let was = live::value(mem, global, hash)?;
    let was = i32::from_le_bytes(was.as_slice().try_into().context("a count is 4 bytes")?);
    let given = give();
    let kept = live::set(mem, global, hash, &was.to_string());
    given.and(kept)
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
pub fn equipped<M: Memory>(dev: &Dev<M>, gd: &GameData, item: &ItemName) -> Result<Equipped> {
    let zr = match page(item) {
        Page::Items => Some(on_zr(dev, gd)?),
        Page::Equipment | Page::Collection => None,
    };
    Ok(Equipped {
        item: item.to_string(),
        zr,
    })
}

/// [`equip`] `item`, through the weapon ring's own put-on when it is a
/// weapon, and say what came of it.
pub fn equip_item<M: Memory, I: Input>(
    dev: &Dev<M>,
    gd: &GameData,
    input: &mut I,
    item: &ItemName,
) -> Result<Equipped> {
    wield(dev, gd, input, item, false)
}

/// [`equip_item`], each give leaving Link's count as it was when `keep`.
fn wield<M: Memory, I: Input>(
    dev: &Dev<M>,
    gd: &GameData,
    input: &mut I,
    item: &ItemName,
    keep: bool,
) -> Result<Equipped> {
    match aim::weapon(item) {
        Some(w) => aim::equip_with(dev, gd, input, w, keep)?,
        None => put_on(dev, gd, input, item, keep)?,
    }
    equipped(dev, gd, item)
}

/// The top tier held of each of `cells`, given whether each tier is held,
/// cell by cell.
fn tops(cells: &[Vec<&'static ItemName>], held: &[bool]) -> Vec<&'static ItemName> {
    let mut held = held.iter().copied();
    (cells.iter())
        .filter_map(|cell| {
            let on: Vec<_> = (cell.iter())
                .filter(|_| held.next().unwrap_or(false))
                .collect();
            on.last().map(|&&n| n)
        })
        .collect()
}

/// What Link holds that the menu puts on, each cell's top tier, read in
/// one request.
pub fn menu_held<M: Memory>(dev: &Dev<M>, gd: &GameData) -> Result<Vec<&'static ItemName>> {
    let key = zootr_game::gamedata::held_key(gd)?;
    let cells = zootr_edits::inventory::menu();
    let keys: Vec<_> = cells.iter().flatten().map(|a| key(a)).collect();
    let on = live::nonzero(dev.game(), dev.global(), &keys)?;
    Ok(tops(&cells, &on))
}

/// The hash of Link's count of `item` and its value as read: `None` for
/// what has no count.
fn stock<M: Memory>(dev: &Dev<M>, gd: &GameData, item: &ItemName) -> Result<Option<(u32, String)>> {
    let Some(hash) = zootr_game::gamedata::stock(gd, item)? else {
        return Ok(None);
    };
    Ok(Some((
        hash,
        live::read(dev.game(), gd, dev.global(), hash)?,
    )))
}

/// How many of `item` Link holds: `None` for what has no count.
pub(crate) fn count<M: Memory>(
    dev: &Dev<M>,
    gd: &GameData,
    item: &ItemName,
) -> Result<Option<i32>> {
    let Some((_, n)) = stock(dev, gd, item)? else {
        return Ok(None);
    };
    let n = n
        .parse()
        .with_context(|| format!("{item}'s count reads {n}"))?;
    Ok(Some(n))
}

/// [`equip_item`] of the one of `names` (what `typed` names) Link holds,
/// refused with what he holds otherwise. The give that moves the menu's
/// cursor to it keeps his count.
pub fn equip_held<M: Memory, I: Input>(
    dev: &Dev<M>,
    gd: &GameData,
    input: &mut I,
    typed: &str,
    names: &[ItemName],
) -> Result<Equipped> {
    let item = check_held(typed, names, &menu_held(dev, gd)?)?;
    wield(dev, gd, input, item, true)
}

/// What an item call came to.
#[derive(Debug, Serialize)]
pub struct Wielded {
    pub item: String,
    /// Whether the menu put it on: not when ZR held it already.
    pub equipped: bool,
    /// What ZR holds after, for a ZR item.
    pub zr: Option<String>,
    /// The pair of boots Link wears after, for boots: `Kokiri Boots` for
    /// his own.
    pub boots: Option<String>,
    /// With a target, whether the evidence says the shot hit, and the shot.
    pub hit: Option<bool>,
    pub aimed: Option<Aimed>,
}

impl fmt::Display for Wielded {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match (&self.boots, self.equipped) {
            (Some(boots), true) => write!(f, "pressed {}: Link wears {boots}", self.item)?,
            (Some(boots), false) => write!(f, "Link wears {boots} already")?,
            (None, true) => write!(f, "equipped {}", self.item)?,
            (None, false) => write!(f, "{} was on ZR", self.item)?,
        }
        if let Some(zr) = &self.zr {
            write!(f, ": ZR holds {zr}")?;
        }
        if let Some(aimed) = &self.aimed {
            write!(f, "\n{aimed}")?;
        }
        Ok(())
    }
}

/// Put `name` (a name `give` or `--start` takes) on if Link holds it and
/// ZR doesn't already, and with `at`, aim it there and fire. Boots are
/// [`boots`]'s. Nothing is given that he lacks.
pub fn item<M: Memory, I: Input>(
    dev: &Dev<M>,
    gd: &GameData,
    input: &mut I,
    romfs: &Romfs,
    game: &Path,
    name: &str,
    at: Option<&Target>,
) -> Result<Wielded> {
    let names = wieldable(name, &crate::find::items(romfs)?, at.is_some())?;
    if worn::is_boots(&names) {
        return boots(dev, gd, input, name, &names);
    }
    let ring = match weapons(&names).next() {
        Some(_) => Weapon::on_ring(&on_zr(dev, gd)?),
        None => None,
    };
    let on = already_on(&names, ring);
    let item = match on {
        Some(w) => *w.item(),
        None => {
            let held = check_held(name, &names, &menu_held(dev, gd)?)?;
            wield(dev, gd, input, held, true)?;
            *held
        }
    };
    // Whatever ZR holds now: nothing left to equip, so nothing to give.
    let aimed = match at {
        Some(at) => Some(aim::aim(dev, gd, input, romfs, game, at, None)?),
        None => None,
    };
    let Equipped { item, zr } = equipped(dev, gd, &item)?;
    Ok(Wielded {
        item,
        equipped: on.is_none(),
        zr,
        boots: None,
        hit: aimed.as_ref().map(Aimed::hit),
        aimed,
    })
}

/// [`item()`] of boots (`name`, meaning `names`): press the pair that makes
/// Link wear what it asks, none when he does already, and read the pair he
/// wears after. A toggles, so naming the pair he wears changes nothing,
/// and [`KOKIRI_BOOTS`] takes them off.
fn boots<M: Memory, I: Input>(
    dev: &Dev<M>,
    gd: &GameData,
    input: &mut I,
    name: &str,
    names: &[ItemName],
) -> Result<Wielded> {
    let own = spelled(name) == KOKIRI_BOOTS;
    let pressed = worn::press(own, names, worn::boots(dev)?);
    if let Some(pair) = &pressed {
        equip_held(dev, gd, input, name, std::slice::from_ref(pair))?;
    }
    let now = worn::shown(worn::boots(dev)?).to_owned();
    Ok(Wielded {
        item: pressed.map_or_else(|| now.clone(), |pair| pair.to_string()),
        equipped: pressed.is_some(),
        zr: None,
        boots: Some(now),
        hit: None,
        aimed: None,
    })
}

#[cfg(test)]
mod tests {
    use ounce_formats::{Byml, BymlDoc};

    use super::*;
    use crate::nav::sim;
    use zootr_game::known::{Name, field};

    fn buttons(item: &ItemName) -> Vec<&'static str> {
        steps(item).into_iter().map(|(b, _)| b).collect()
    }

    #[test]
    fn the_menu_steps_to_the_items_page_wherever_it_opened() {
        let first = ["Plus", "L", "L", "L"];
        // Every ZR item, the Megaton Hammer among them.
        for zr in [
            item::RANGE_SLING_SHOT,
            item::HOOKSHOT,
            item::WEAPON_RANGE_BOW,
            item::HAMMER,
        ] {
            assert_eq!(buttons(zr), [&first[..], &["R", "R", "A", "Plus"]].concat());
        }
        for gear in [
            item::ARMOR_ADULT_HEAVY_BOOT,
            item::WEAPON_SHIELD_DEKU,
            item::ARMOR_CHILD_MASK_BUNNY,
            item::AGONY_STONE,
        ] {
            assert_eq!(buttons(gear), [&first[..], &["R", "A", "Plus"]].concat());
        }
        // The menu opens on the Collection page, so it takes no step.
        for held in [
            item::ARMOR_ADULT_GAUNTLET_SILVER,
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
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let doc = BymlDoc::parse(&romfs.read(zootr_game::game::POUCH_TABLE).unwrap()).unwrap();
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
                .filter(|n| page(n) == want)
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
    fn a_menu_that_never_opens_is_no_equip() {
        let (_, mut hands) = sim::start([0.0; 3], 0.0);
        let shield = item::WEAPON_SHIELD_DEKU;
        assert!(walk(&mut hands, shield, || Ok(false)).is_err());
        assert_eq!(hands.0.borrow().presses, ["Plus"]);
    }

    #[test]
    fn a_menu_left_open_is_closed_and_is_no_equip() {
        let (_, mut hands) = sim::start([0.0; 3], 0.0);
        let held = item::SCALE_GOLD;
        assert!(walk(&mut hands, held, || Ok(true)).is_err());
        let mut want = buttons(held);
        want.push("Plus");
        assert_eq!(hands.0.borrow().presses, want);
    }

    #[test]
    fn zr_is_the_assignable_items_child_and_adult() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let members = gd.members(live::hash("#a3adcc39").unwrap()).unwrap();
        let member = |m: &str| {
            let m = live::hash(m).unwrap();
            members.iter().find(|&&(k, _)| k == m).map(|&(_, v)| v)
        };
        assert_eq!(member("Child"), Some(ZR_CHILD.id()));
        assert_eq!(member("Adult"), Some(ZR_ADULT.id()));
    }

    #[test]
    fn start_words_name_the_item() {
        assert_eq!(named("deku-shield"), *item::WEAPON_SHIELD_DEKU);
        assert_eq!(named("master-sword"), *item::WEAPON_SWORD_MASTER);
        assert_eq!(named(item::HOOKSHOT.get()), *item::HOOKSHOT);
    }

    #[test]
    fn what_he_holds_is_each_cells_top_tier_held() {
        let cells = vec![
            vec![item::HOOKSHOT, item::LONGSHOT],
            vec![item::DEKU_STICK],
            vec![item::BOOMERANG],
        ];
        let held = tops(&cells, &[true, true, false, true]);
        assert_eq!(held, [item::LONGSHOT, item::BOOMERANG]);
        assert_eq!(
            tops(&cells, &[true, false, true, false]),
            [item::HOOKSHOT, item::DEKU_STICK]
        );
    }

    #[test]
    fn a_give_leaves_the_count_as_it_was_at_every_count() {
        use crate::live::tests::{hash, ints};
        let stock = hash(2, 0);
        fn count(mem: &crate::live::tests::Fake, stock: u32) -> i32 {
            let bytes = live::value(mem, 0x1000, stock).unwrap();
            i32::from_le_bytes(bytes[..].try_into().unwrap())
        }
        for was in [0, 1, 30, -1] {
            let mem = ints([was as u32, 0]);
            let mut gave = false;
            let give = || {
                gave = true;
                // The grant sets the count to 1, as the game's does.
                live::set(&mem, 0x1000, stock, "1")
            };
            keeping(&mem, 0x1000, Some(stock), give).unwrap();
            assert!(gave);
            assert_eq!(count(&mem, stock), was);
        }
        // An item with no count: the give stands.
        let mem = ints([5, 0]);
        keeping(&mem, 0x1000, None, || live::set(&mem, 0x1000, stock, "1")).unwrap();
        assert_eq!(count(&mem, stock), 1);
    }

    #[test]
    fn wielded_says_what_zr_holds_and_the_hit_as_a_field() {
        let put_on = Wielded {
            item: item::BOOMERANG.get().into(),
            equipped: true,
            zr: Some("Boomerang".into()),
            boots: None,
            hit: None,
            aimed: None,
        };
        assert_eq!(
            put_on.to_string(),
            format!("equipped {}: ZR holds Boomerang", item::BOOMERANG.get())
        );
        let json = serde_json::to_value(&put_on).unwrap();
        assert_eq!(json["zr"], "Boomerang");
        assert!(json["hit"].is_null());
        let held = Wielded {
            equipped: false,
            hit: Some(true),
            ..put_on
        };
        assert_eq!(
            held.to_string(),
            format!("{} was on ZR: ZR holds Boomerang", item::BOOMERANG.get())
        );
        assert_eq!(serde_json::to_value(&held).unwrap()["hit"], true);
    }

    #[test]
    fn wielded_boots_say_the_pair_link_wears_after() {
        let iron = item::ARMOR_ADULT_HEAVY_BOOT.get();
        let off = Wielded {
            item: iron.into(),
            equipped: true,
            zr: None,
            boots: Some("Kokiri Boots".into()),
            hit: None,
            aimed: None,
        };
        assert_eq!(
            off.to_string(),
            format!("pressed {iron}: Link wears Kokiri Boots")
        );
        let on = Wielded {
            item: iron.into(),
            equipped: false,
            boots: Some(iron.into()),
            ..off
        };
        assert_eq!(on.to_string(), format!("Link wears {iron} already"));
        assert_eq!(serde_json::to_value(&on).unwrap()["boots"], iron);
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
            item: item::WEAPON_SHIELD_DEKU.get().into(),
            zr: None,
        };
        assert_eq!(
            gear.to_string(),
            format!("equipped {}", item::WEAPON_SHIELD_DEKU.get())
        );
    }
}
