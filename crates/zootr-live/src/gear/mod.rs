//! What Link holds, put on from the menu: items on ZR, and gear (a mask,
//! a sword, a shield, a tunic, boots) on him. What he wears under water,
//! the Iron Boots to sink and the Zora Tunic to breathe there (without it
//! he drowns in about 20 s), is [`worn`]'s.

use std::fmt;
use std::path::Path;
use std::thread::sleep;
use std::time::Duration;

use anyhow::{Context, Result};
use ounce_formats::Romfs;
use serde::Serialize;

use crate::dev::Dev;
use crate::dev::aim::{self, Aimed, Weapon};
use crate::gamedata::GameData;
use crate::known::{Name, actor, item};
use crate::live::{self, Memory};
use crate::play::Input;
use crate::target::Target;

mod worn;
pub use worn::{KOKIRI_BOOTS, toggles, wear, worn};

/// How long an [`item`] call takes at most: the menu's walk to put it on,
/// then an aim's turns and its shot's flight.
pub const BUDGET: Duration = Duration::from_secs(60);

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

/// Give `item` (a name `give` takes or a `--start` word) and press it in
/// the menu: a ZR item goes on ZR, and gear goes on or comes off.
pub fn equip<M: Memory, I: Input>(
    dev: &Dev<M>,
    gd: &GameData,
    input: &mut I,
    item: &str,
) -> Result<()> {
    put_on(dev, gd, input, item, false)
}

/// [`equip`], with Link's count of `item` written back after the give
/// when `keep`, whatever it was: the give sets it to 1.
pub(crate) fn put_on<M: Memory, I: Input>(
    dev: &Dev<M>,
    gd: &GameData,
    input: &mut I,
    item: &str,
    keep: bool,
) -> Result<()> {
    let item = named(item);
    let stock = match keep {
        true => crate::inventory::stock(gd, item)?,
        false => None,
    };
    keeping(dev.game(), dev.global(), stock, || dev.give(gd, item, 1))?;
    for (button, wait) in steps(item) {
        input.press(button)?;
        sleep(wait);
    }
    Ok(())
}

/// Run `give`, the count at `stock` (an Int's hash, when the item has a
/// count) as it was after: whatever it was, zero included.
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
    give()?;
    live::set(mem, global, hash, &was.to_string())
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
    wield(dev, gd, input, item, false)
}

/// [`equip_item`], each give leaving Link's count as it was when `keep`.
fn wield<M: Memory, I: Input>(
    dev: &Dev<M>,
    gd: &GameData,
    input: &mut I,
    item: &str,
    keep: bool,
) -> Result<Equipped> {
    match aim::weapon(item) {
        Some(w) => aim::equip_with(dev, gd, input, w, keep)?,
        None => put_on(dev, gd, input, item, keep)?,
    }
    equipped(dev, gd, item)
}

/// How many of the closest names a word that names no item is offered.
const CLOSEST: usize = 5;

/// Why an item call pressed nothing.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "refused", rename_all = "snake_case")]
pub enum Refused {
    /// `item` names no item `find` knows. `closest` are the nearest that do.
    Unnamed { item: String, closest: Vec<String> },
    /// `item` names an item, but none the menu puts on: a song, a wallet,
    /// a bag, a key and the like, which Link holds without wielding.
    OffMenu { item: String },
    /// Link doesn't hold `item`. `held` is what he holds that the menu
    /// puts on.
    Unheld { item: String, held: Vec<String> },
    /// `item` doesn't fire at a target. `aimed` are those that do.
    Unaimed { item: String, aimed: Vec<String> },
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Unnamed { item, closest } if closest.is_empty() => {
                write!(f, "{item} names no item, and none is close")
            }
            Self::Unnamed { item, closest } => {
                write!(f, "{item} names no item. Closest: {}", closest.join(", "))
            }
            Self::OffMenu { item } => write!(
                f,
                "{item} isn't put on from the menu: item takes what goes on ZR, \
                 a mask, a trade item, a sword, a shield, a tunic or boots"
            ),
            Self::Unheld { item, held } if held.is_empty() => {
                write!(
                    f,
                    "Link doesn't hold {item}. He holds nothing the menu puts on"
                )
            }
            Self::Unheld { item, held } => {
                write!(f, "Link doesn't hold {item}. He holds {}", held.join(", "))
            }
            Self::Unaimed { item, aimed } => {
                write!(f, "{item} can't be aimed. These can: {}", aimed.join(", "))
            }
        }
    }
}

impl std::error::Error for Refused {}

/// The top tier held of each of `cells`, given whether each tier is held,
/// cell by cell.
fn tops(cells: &[Vec<&'static Name>], held: &[bool]) -> Vec<&'static Name> {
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
pub fn menu_held<M: Memory>(dev: &Dev<M>, gd: &GameData) -> Result<Vec<&'static Name>> {
    let key = crate::inventory::held_key(gd)?;
    let cells = crate::inventory::menu();
    let keys: Vec<_> = cells.iter().flatten().map(|a| key(a.get())).collect();
    let on = live::nonzero(dev.game(), dev.global(), &keys)?;
    Ok(tops(&cells, &on))
}

/// The menu's names `typed` may mean, any of which Link may hold: what a
/// name `give` takes, a `--start` word, a progressive line's word or id
/// (each of its levels), or [`KOKIRI_BOOTS`] (either pair, to take off)
/// names. A word that names none as typed is read as [`spelled`]. Refused
/// with the closest of `items` (what `find` lists) when it names none, and
/// as off the menu when what it names isn't put on from there.
fn names_of(typed: &str, items: &[String]) -> Result<Vec<String>, Refused> {
    let spelled = spelled(typed);
    let word = match knows(typed, items) {
        true => typed,
        false => &spelled,
    };
    let named: Vec<&str> = match line(word) {
        Some(line) => (line.levels.iter())
            .flat_map(|&(drop, pouch)| [drop.get(), pouch.get()])
            .collect(),
        None if word == KOKIRI_BOOTS => worn::PAIRS.iter().map(|p| p.get()).collect(),
        None if knows(word, items) => vec![named(word)],
        None => vec![],
    };
    if !named.is_empty() {
        let menu = crate::inventory::menu().concat();
        let on: Vec<String> = (named.into_iter())
            .filter(|n| menu.iter().any(|m| m.get() == *n))
            .map(str::to_owned)
            .collect();
        return match on.is_empty() {
            true => Err(Refused::OffMenu { item: typed.into() }),
            false => Ok(on),
        };
    }
    let closest = crate::find::ranked(typed, items.iter().map(String::as_str));
    Err(Refused::Unnamed {
        item: typed.into(),
        closest: (closest.into_iter().take(CLOSEST))
            .map(str::to_owned)
            .collect(),
    })
}

/// The progressive line `word` (its word or id) names.
fn line(word: &str) -> Option<&'static crate::progressive::Line> {
    crate::progressive::by_word(word).or_else(|| crate::progressive::by_id(word))
}

/// Whether `word` names an item as [`names_of`] reads it.
fn knows(word: &str, items: &[String]) -> bool {
    line(word).is_some()
        || word == KOKIRI_BOOTS
        || named(word) != word
        || items.iter().any(|i| i == word)
}

/// `typed` as the words spell items: lower case, a hyphen for each space
/// or underscore, no apostrophe (`Iron Boots`, `zelda's lullaby`).
fn spelled(typed: &str) -> String {
    (typed.trim().to_lowercase().chars())
        .filter(|&c| c != '\'')
        .map(|c| match c {
            ' ' | '_' => '-',
            c => c,
        })
        .collect()
}

/// The one of `names` (what `typed` names) that Link holds, refused with
/// what he holds otherwise, naming it as typed.
fn check_held(
    typed: &str,
    names: &[String],
    held: &[&'static Name],
) -> Result<&'static Name, Refused> {
    let found = held.iter().find(|h| names.iter().any(|n| n == h.get()));
    found.copied().ok_or_else(|| Refused::Unheld {
        item: typed.into(),
        held: held.iter().map(|h| h.get().to_owned()).collect(),
    })
}

/// The hash of Link's count of `item` and its value as read: `None` for
/// what has no count.
fn stock<M: Memory>(dev: &Dev<M>, gd: &GameData, item: &str) -> Result<Option<(u32, String)>> {
    let Some(hash) = crate::inventory::stock(gd, item)? else {
        return Ok(None);
    };
    Ok(Some((
        hash,
        live::read(dev.game(), gd, dev.global(), hash)?,
    )))
}

/// How many of `item` Link holds: `None` for what has no count.
pub(crate) fn count<M: Memory>(dev: &Dev<M>, gd: &GameData, item: &str) -> Result<Option<i32>> {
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
    names: &[String],
) -> Result<Equipped> {
    let item = check_held(typed, names, &menu_held(dev, gd)?)?;
    wield(dev, gd, input, item.get(), true)
}

/// The weapons among `names`.
fn weapons(names: &[String]) -> impl Iterator<Item = Weapon> + '_ {
    names.iter().filter_map(|n| aim::weapon(n))
}

/// The weapon of `names` that ZR, holding `ring`, holds already. Known for
/// a weapon alone: the menu's names of the other ZR items aren't.
fn already_on(names: &[String], ring: Option<Weapon>) -> Option<Weapon> {
    ring.filter(|&r| weapons(names).any(|w| w == r))
}

/// The weapon of `names` (what `typed` names), refused with those there
/// are.
fn aimable(typed: &str, names: &[String]) -> Result<Weapon, Refused> {
    weapons(names).next().ok_or_else(|| Refused::Unaimed {
        item: typed.into(),
        aimed: (Weapon::ALL.iter())
            .map(|w| w.item().get().to_owned())
            .collect(),
    })
}

/// The menu's names `name` may mean, as [`item`] reads it from `items`
/// (what `find` lists) before the game is read: refused as it refuses
/// them, and when `aimed` unless one is a weapon.
pub fn wieldable(name: &str, items: &[String], aimed: bool) -> Result<Vec<String>, Refused> {
    let names = names_of(name, items)?;
    if aimed {
        aimable(name, &names)?;
    }
    Ok(names)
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
        Some(w) => w.item().get().to_owned(),
        None => equip_held(dev, gd, input, name, &names)?.item,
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

/// [`item`] of boots (`name`, meaning `names`): press the pair that makes
/// Link wear what it asks, none when he does already, and read the pair he
/// wears after. A toggles, so naming the pair he wears changes nothing,
/// and [`KOKIRI_BOOTS`] takes them off.
fn boots<M: Memory, I: Input>(
    dev: &Dev<M>,
    gd: &GameData,
    input: &mut I,
    name: &str,
    names: &[String],
) -> Result<Wielded> {
    let own = spelled(name) == KOKIRI_BOOTS;
    let pressed = worn::press(own, names, &worn::boots(dev)?);
    if let Some(pair) = &pressed {
        equip_held(dev, gd, input, name, std::slice::from_ref(pair))?;
    }
    let now = worn::shown(&worn::boots(dev)?).to_owned();
    Ok(Wielded {
        item: pressed.clone().unwrap_or_else(|| now.clone()),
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

    /// What `word` names, `find` listing it.
    fn names(word: &str) -> Vec<String> {
        names_of(word, &[word.to_owned()]).unwrap()
    }

    #[test]
    fn an_item_he_doesnt_hold_is_refused_with_what_he_does() {
        let held = [item::LONGSHOT, item::BOOMERANG];
        let boomerang = names(item::BOOMERANG.get());
        assert_eq!(
            check_held("boomerang", &boomerang, &held),
            Ok(item::BOOMERANG)
        );
        let refused = check_held("hookshot", &names("hookshot"), &held).unwrap_err();
        assert_eq!(
            refused,
            Refused::Unheld {
                item: "hookshot".into(),
                held: vec![item::LONGSHOT.get().into(), item::BOOMERANG.get().into()],
            }
        );
        assert_eq!(
            refused.to_string(),
            format!(
                "Link doesn't hold hookshot. He holds {}, {}",
                item::LONGSHOT.get(),
                item::BOOMERANG.get()
            )
        );
        let none = check_held("hookshot", &names("hookshot"), &[]).unwrap_err();
        assert!(
            none.to_string()
                .ends_with("He holds nothing the menu puts on")
        );
        let json = serde_json::to_value(&none).unwrap();
        assert_eq!(json["refused"], "unheld");
    }

    #[test]
    fn a_progressive_word_is_held_by_whichever_level_he_holds() {
        let line = crate::progressive::named(item::LONGSHOT).unwrap();
        for word in [line.word(), line.id()] {
            let names = names(&word);
            let held = [item::BOOMERANG, item::LONGSHOT];
            assert_eq!(check_held(&word, &names, &held), Ok(item::LONGSHOT));
        }
    }

    #[test]
    fn a_word_that_names_no_item_is_refused_with_the_closest() {
        let items = ["Item_FakeBomb", "Item_FakeBombBag", "Item_FakeHook"].map(String::from);
        let refused = names_of("bomb", &items).unwrap_err();
        let Refused::Unnamed { item, closest } = &refused else {
            panic!("{refused:?}");
        };
        assert_eq!(item, "bomb");
        assert_eq!(closest, &["Item_FakeBomb", "Item_FakeBombBag"]);
        assert!(
            refused
                .to_string()
                .starts_with("bomb names no item. Closest: ")
        );
        assert_eq!(
            serde_json::to_value(&refused).unwrap()["refused"],
            "unnamed"
        );
        let none = names_of("Fake", &[]).unwrap_err();
        assert_eq!(none.to_string(), "Fake names no item, and none is close");
    }

    /// Checks what each of `items` (what `find` lists) resolves to against
    /// what the menu puts on: never unnamed, only menu names when taken,
    /// and taken whenever the start word, line or name itself is one the
    /// menu puts on. The words refused as off the menu.
    fn taken_as_the_menu_has_it(items: &[String]) -> Vec<String> {
        let menu: Vec<&str> = (crate::inventory::menu().concat().into_iter())
            .map(|n| n.get())
            .collect();
        let line =
            |w: &str| crate::progressive::by_word(w).or_else(|| crate::progressive::by_id(w));
        let mut off = vec![];
        for word in items {
            let own: Vec<&str> = match line(word) {
                Some(l) => (l.levels.iter())
                    .flat_map(|&(d, p)| [d.get(), p.get()])
                    .collect(),
                None => (crate::starting::WORDS.iter())
                    .find(|(w, _)| w == word)
                    .map_or(vec![word.as_str()], |(_, a)| vec![a.get()]),
            };
            let on: Vec<&str> = own.into_iter().filter(|n| menu.contains(n)).collect();
            match names_of(word, items) {
                Ok(names) => {
                    assert!(!names.is_empty(), "{word}");
                    for n in &names {
                        assert!(menu.contains(&n.as_str()), "{word} gave {n}, off the menu");
                    }
                    for n in &on {
                        assert!(names.iter().any(|x| x == n), "{word} lost {n}: {names:?}");
                    }
                }
                Err(Refused::OffMenu { .. }) => {
                    assert!(on.is_empty(), "{word} names {on:?}, on the menu");
                    off.push(word.clone());
                }
                Err(other) => panic!("{word}: {other}"),
            }
        }
        off
    }

    #[test]
    fn every_word_and_id_find_offers_is_taken_as_the_menu_has_it() {
        let menu = crate::inventory::menu().concat();
        let offered = (crate::starting::word_list().into_iter())
            .chain(crate::progressive::ids())
            .chain(menu.iter().map(|n| n.get().to_owned()));
        let items: Vec<String> = offered.collect();
        let off = taken_as_the_menu_has_it(&items);
        // Every cell of the menu is reached by its own name.
        for n in &menu {
            assert!(!off.contains(&n.get().to_owned()), "{n}");
        }
        for word in ["deku-sticks", "slingshot", "deku-shield"] {
            assert!(!off.contains(&word.to_owned()), "{word}");
        }
        for word in ["bomb-bag", "nut-bag"] {
            assert!(off.contains(&word.to_owned()), "{word}: {off:?}");
        }
    }

    #[test]
    fn every_name_finds_item_list_holds_is_taken_as_the_menu_has_it() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let items = crate::find::items(&romfs).unwrap();
        assert!(items.len() > 100, "{}", items.len());
        let off = taken_as_the_menu_has_it(&items);
        assert!(off.len() < items.len(), "{off:?}");
    }

    /// The words a player writes for the boots: `find`'s, or plain names in
    /// any case (a run's `iron boots` and `kokiri-boots` read unnamed).
    #[test]
    fn the_boots_answer_to_the_words_a_player_writes() {
        let iron = vec![actor::ARMOR_ADULT_HEAVY_BOOT.get().to_owned()];
        for word in ["iron-boots", "iron boots", "Iron Boots", "iron_boots"] {
            assert_eq!(names_of(word, &[]), Ok(iron.clone()), "{word}");
        }
        let hover = vec![actor::ARMOR_ADULT_HOVER_BOOT.get().to_owned()];
        assert_eq!(names_of("Hover Boots", &[]), Ok(hover));
        let pairs: Vec<String> = worn::PAIRS.iter().map(|p| p.get().to_owned()).collect();
        for word in ["kokiri-boots", "Kokiri Boots"] {
            assert_eq!(names_of(word, &[]), Ok(pairs.clone()), "{word}");
        }
        assert_eq!(
            names_of("Zelda's Lullaby", &[]),
            Err(Refused::OffMenu {
                item: "Zelda's Lullaby".into()
            }),
            "named as typed"
        );
        assert_eq!(
            names(actor::ARMOR_ADULT_HEAVY_BOOT.get()),
            [actor::ARMOR_ADULT_HEAVY_BOOT.get()],
            "find's own name, as it was"
        );
    }

    #[test]
    fn a_word_off_the_menu_is_refused_saying_why() {
        let refused = names_of("bomb-bag", &[]).unwrap_err();
        assert_eq!(
            refused,
            Refused::OffMenu {
                item: "bomb-bag".into()
            }
        );
        assert!(
            refused
                .to_string()
                .starts_with("bomb-bag isn't put on from the menu: ")
        );
        assert_eq!(
            serde_json::to_value(&refused).unwrap()["refused"],
            "off_menu"
        );
    }

    #[test]
    fn a_refusal_names_the_item_as_it_was_typed() {
        let held = [actor::WEAPON_RANGE_SLING_SHOT];
        let sling = names("slingshot");
        assert_eq!(
            check_held("slingshot", &sling, &held),
            Ok(actor::WEAPON_RANGE_SLING_SHOT),
            "a start word"
        );
        let typed = |word: &str| match check_held(word, &names(word), &held).unwrap_err() {
            Refused::Unheld { item, .. } => item,
            other => panic!("{other:?}"),
        };
        assert_eq!(typed("hookshot"), "hookshot");
        assert_eq!(typed("deku-sticks"), "deku-sticks");
        assert_eq!(typed(item::HOOKSHOT.get()), item::HOOKSHOT.get());
    }

    #[test]
    fn zr_holds_a_weapon_already_by_its_ring_name() {
        let on = |word: &str, ring: &str| already_on(&names(word), Weapon::on_ring(ring));
        assert_eq!(on("slingshot", "SlingShot"), Some(Weapon::Slingshot));
        assert_eq!(on(item::LONGSHOT.get(), "Longshot"), Some(Weapon::Longshot));
        assert_eq!(on("bow", "SlingShot"), None);
        assert_eq!(on("deku-sticks", "Empty"), None, "no ring name known");
    }

    #[test]
    fn an_item_that_cant_be_aimed_is_refused_with_those_that_can() {
        assert_eq!(
            aimable("slingshot", &names("slingshot")),
            Ok(Weapon::Slingshot)
        );
        let refused = aimable("deku-shield", &names("deku-shield")).unwrap_err();
        let Refused::Unaimed { item, aimed } = &refused else {
            panic!("{refused:?}");
        };
        assert_eq!(item, "deku-shield");
        assert_eq!(aimed.len(), 5);
        assert!(aimed.contains(&self::item::LONGSHOT.get().to_owned()));
        assert!(
            refused
                .to_string()
                .starts_with("deku-shield can't be aimed. These can: ")
        );
        assert_eq!(
            serde_json::to_value(&refused).unwrap()["refused"],
            "unaimed"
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
        let iron = actor::ARMOR_ADULT_HEAVY_BOOT.get();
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
            item: actor::WEAPON_SHIELD_DEKU.get().into(),
            zr: None,
        };
        assert_eq!(
            gear.to_string(),
            format!("equipped {}", actor::WEAPON_SHIELD_DEKU.get())
        );
    }
}
