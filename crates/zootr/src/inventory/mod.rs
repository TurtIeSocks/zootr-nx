//! What Link has: the item tracker's grid, filled from a save or from the
//! watcher's live changes. See `docs/research/saves.md`.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

use anyhow::{Context, Result};
use ounce_formats::{Save, murmur3};
use ounce_romfs::Romfs;
use serde::Serialize;

use crate::checks::{self, ItemCheck};
use crate::gamedata::{GameData, IS_GET};
use crate::keys;
use crate::known::{Name, flag, flow, item};
use crate::savefile::Change;

mod art;
mod edit;
mod follow;
mod glyph;
mod grid;
mod layout;
mod menu;
pub mod pickups;
pub use art::{art, icons, place};
pub use edit::{Intent, Pouch, Texts};
pub use follow::Move;
pub use glyph::Glyph;
use grid::{CHECKS_ONLY, GRID, STAND_INS, Slot};
pub use grid::{Held, below, held, section, tiers_at, tiers_of};
pub use layout::{COLUMNS, IconSize, MAX_GAP, Placement, Section, TrackerOptions};
pub use menu::menu;

const POUCH: &str = "PouchData";

const STOCK: &Name = flag::STOCK_NUM;

/// The dungeons the Dungeons section has a row for, in game order: the
/// `DungeonInfo` member, which is also the dungeon's Banc folder, its name,
/// and the short name randomizer players use.
pub(crate) const DUNGEONS: [(&Name, &str, &str); 12] = [
    (flag::INSIDE_THE_DEKU_TREE, "Deku Tree", "DT"),
    (flag::DODONGO_CAVERN, "Dodongo's Cavern", "DC"),
    (flag::INSIDE_JABU_JABU_BELLY, "Jabu-Jabu's Belly", "JB"),
    (flag::FOREST_TEMPLE, "Forest Temple", "FoT"),
    (flag::FIRE_TEMPLE, "Fire Temple", "FiT"),
    (flag::WATER_TEMPLE, "Water Temple", "WaT"),
    (flag::SHADOW_TEMPLE, "Shadow Temple", "ShT"),
    (flag::SPIRIT_TEMPLE, "Spirit Temple", "SpT"),
    (flow::BOTTOM_OF_THE_WELL, "Bottom of the Well", "BotW"),
    (flag::ICE_CAVERN, "Ice Cavern", "IC"),
    (
        flag::GERUDO_TRAINING_GROUND,
        "Gerudo Training Ground",
        "GTG",
    ),
    (flag::INSIDE_GANON_CASTLE, "Ganon's Castle", "GC"),
];

/// The Fortress's row, which shows its keys alone.
const FORTRESS: (&Name, &str, &str) = (keys::FORTRESS.name, "Gerudo Fortress", "GF");

/// The key ring's icon, which the icon builder paints: the dump has none.
pub const KEY_RING: &str = "Item_Rando_KeyRing";

/// Rows in the Dungeons section.
const ROWS: usize = DUNGEONS.len() + 1;

/// What a row keeps, one cell each: the `DungeonInfo` member that says it,
/// the item that gives it, and its name. The first is a count, the others
/// are held or not.
static KEPT: LazyLock<[(&str, &Name, &str); 4]> = LazyLock::new(|| {
    [
        (flag::SMALL_KEY_NUM, keys::SMALL, "Small Keys"),
        (keys::IS_GET_BOSS_KEY, keys::BOSS, "Boss Key"),
        (keys::IS_GET_MAP, item::DUNGEON_MAP, "Map"),
        (keys::IS_GET_COMPASS, item::DUNGEON_COMPASS, "Compass"),
    ]
});

/// One cell of a dungeon's row.
#[derive(Clone)]
struct Kept {
    label: String,
    /// The first cell's, which starts the row.
    row: Option<DungeonRow>,
    icon: &'static Name,
    /// Counts keys, where the others are held or not.
    small: bool,
    /// The member's hash, or none where the dungeon has no such item and
    /// the cell stays empty.
    key: Option<u32>,
    dungeon: &'static Name,
    /// The hash of the `IsGet` flag of the dungeon's ring, on the small
    /// keys cell of a dungeon whose keys come as one.
    ring: Option<u32>,
    /// The Bools a count above none turns on, as a key's get does: the HUD
    /// draws the count only once `IsGetSmallKeyOnce` is on (live,
    /// 2026-12-14).
    marks: Vec<u32>,
}

/// Every cell of every row, in order. A dungeon has an item when one of its
/// vanilla chests holds it. The Fortress has its keys alone.
fn kept(found: &[ItemCheck]) -> Vec<Kept> {
    let has = |area: &str, item: &str| found.iter().any(|c| c.area == area && c.item == item);
    let rows = DUNGEONS.into_iter().chain([FORTRESS]);
    rows.flat_map(|(member, name, short)| {
        KEPT.into_iter()
            .enumerate()
            .map(move |(i, (field, item, what))| {
                let fortress = member == FORTRESS.0;
                let here = match fortress {
                    true => i == 0,
                    false => has(member, item),
                };
                Kept {
                    label: format!("{name} {what}"),
                    row: (i == 0).then(|| DungeonRow {
                        short: short.into(),
                        name: name.into(),
                    }),
                    icon: item,
                    small: i == 0,
                    key: here.then(|| murmur3(keys::dungeon_flag(member, field).as_bytes())),
                    dungeon: member,
                    ring: None,
                    marks: Vec::new(),
                }
            })
    })
    .collect()
}

/// One drawn cell.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Cell {
    pub section: Section,
    pub label: String,
    /// The icon's name: the held tier, else the first.
    pub icon: String,
    /// What draws in its place when the game's art is off.
    pub glyph: Glyph,
    /// 0 when missing, else which tier is held, from 1.
    pub tier: u8,
    /// 0 where a dungeon has no such item, drawn fainter than missing.
    pub tiers: u8,
    pub count: Option<i32>,
    /// Set on a row's first cell, in a section laid out in rows.
    pub row: Option<DungeonRow>,
    /// Ours, and not in this save or seed: drawn nowhere.
    pub hidden: bool,
}

/// The dungeon a row of the Dungeons section is for.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct DungeonRow {
    /// What starts the row, such as "FoT".
    pub short: String,
    /// The full name, such as "Forest Temple".
    pub name: String,
}

#[derive(Clone, Default)]
pub struct Inventory {
    /// Each actor the grid reads, to the value that says it's held.
    keys: HashMap<&'static Name, u32>,
    /// The Dungeons section's cells.
    dungeons: Vec<Kept>,
    values: HashMap<u32, i32>,
    /// Each pouch count's `IsGet` flag, where the game has one. Its menus
    /// list only an item whose flag is on.
    owned: HashMap<u32, u32>,
    /// Counts taken from elsewhere over the save's, by actor: hearts,
    /// counted from the checks.
    counts: HashMap<&'static Name, i32>,
    /// The GameData it was built from, holding our own items.
    gd: Arc<GameData>,
}

impl Inventory {
    /// The grid for `romfs`, whose chests say which dungeon has what.
    pub fn new(romfs: &Romfs) -> Result<Self> {
        Self::build(with_ours(romfs)?, &checks::scan(romfs)?)
    }

    /// The values that say Link holds `actor`: its count or `IsGet`, and
    /// the `IsGet` kept with a count.
    pub fn hashes_of(&self, actor: &str) -> Vec<u32> {
        let key = (self.keys.iter()).find_map(|(a, &k)| (a.get() == actor).then_some(k));
        let flag = key.and_then(|k| self.owned.get(&k).copied());
        key.into_iter().chain(flag).collect()
    }

    /// The GameData it was built from: the game's own, with every item of
    /// our own a seed can add.
    pub fn gamedata(&self) -> &GameData {
        &self.gd
    }

    fn build(gd: GameData, found: &[ItemCheck]) -> Result<Self> {
        let stock: HashMap<u32, u32> = stock_keys(&gd)?.into_iter().collect();
        let key = held_key(&gd)?;
        let stand_ins = STAND_INS.iter().map(|(_, s)| s);
        let actors =
            || (GRID.iter().flat_map(|s| s.tiers.iter().chain(&s.count))).chain(stand_ins.clone());
        let keys = actors().map(|&a| (a, key(a))).collect();
        let owned = actors()
            .filter_map(|a| {
                let count = *stock.get(&murmur3(a.as_bytes()))?;
                let flag = murmur3(format!("IsGet.{a}").as_bytes());
                gd.kind(flag).map(|_| (count, flag))
            })
            .collect();
        let mut dungeons = kept(found);
        for k in dungeons.iter_mut().filter(|k| k.small) {
            let once = keys::dungeon_flag(k.dungeon, keys::IS_GET_SMALL_KEY_ONCE);
            let got = format!("{}.{}", crate::gamedata::IS_GET, keys::SMALL);
            let marks = [once, got].map(|n| murmur3(n.as_bytes()));
            k.marks = marks
                .into_iter()
                .filter(|&h| gd.kind(h).is_some())
                .collect();
        }
        Ok(Self {
            keys,
            dungeons,
            values: HashMap::new(),
            owned,
            counts: HashMap::new(),
            gd: Arc::new(gd),
        })
    }

    /// Every hash the grid reads.
    fn hashes(&self) -> impl Iterator<Item = u32> + '_ {
        let kept = self
            .dungeons
            .iter()
            .flat_map(|k| k.key.into_iter().chain(k.ring));
        self.keys.values().copied().chain(kept)
    }

    /// Takes every value from `value`, a save or values read live.
    pub fn load(&mut self, value: impl Fn(u32) -> Option<u32>) {
        self.values = (self.hashes())
            .filter_map(|k| Some((k, value(k)? as i32)))
            .collect();
    }

    /// Takes one change the watcher saw. True when the grid changed.
    pub fn change(&mut self, c: &Change) -> bool {
        if !self.hashes().any(|k| k == c.hash) {
            return false;
        }
        let Some(value) = c.value() else {
            return false;
        };
        self.values.insert(c.hash, value) != Some(value)
    }

    /// Takes `counts` over the save's. True when the grid changed.
    pub fn set_counts(&mut self, counts: impl IntoIterator<Item = (&'static Name, i32)>) -> bool {
        let counts: HashMap<_, _> = counts.into_iter().collect();
        let changed = counts != self.counts;
        self.counts = counts;
        changed
    }

    /// Reads the rings of the dungeons a seed's report lists in `listed`
    /// ([`crate::generate::Report::key_rings`]), by their names in
    /// `romfs`. Before [`Self::load`], so a save's flags are read too.
    pub fn set_rings(&mut self, romfs: &Romfs, listed: &[String]) -> Result<()> {
        if !listed.is_empty() {
            let names = crate::names::Names::load(romfs, [])?;
            self.ring(&keys::ringed(listed, |id| names.area(id)));
        }
        Ok(())
    }

    /// Reads the rings of the dungeons in `rings`, whose keys come as one.
    /// A ring shows only once Link has it, so the grid never says which
    /// dungeons deal rings. Their copy shares its name with a single key's,
    /// so its flag reads as a ring only here.
    fn ring(&mut self, rings: &[&Name]) {
        for k in self.dungeons.iter_mut().filter(|k| k.small) {
            let n = keys::DUNGEONS.iter().position(|d| d.name == k.dungeon);
            k.ring = n
                .filter(|_| rings.contains(&k.dungeon))
                .map(|i| murmur3(format!("IsGet.{}", crate::key_tints::ring(i + 1)).as_bytes()));
        }
    }

    /// Whether `slot` is of our own items and the loaded values hold none
    /// of them, as a save or seed without them.
    fn absent(&self, slot: &Slot) -> bool {
        let ours = |a: &&Name| crate::known::is_ours(a.get());
        let loaded = |a: &&Name| {
            self.keys
                .get(a)
                .is_some_and(|k| self.values.contains_key(k))
        };
        slot.tiers.iter().all(|a| ours(a) && !loaded(a))
    }

    /// The actor that holds tier `a` in the loaded save: its stand-in
    /// where the save has one ([`STAND_INS`]), else `a`.
    fn seat(&self, a: &'static Name) -> &'static Name {
        let loaded = |s: &&&Name| {
            self.keys
                .get(**s)
                .is_some_and(|k| self.values.contains_key(k))
        };
        (STAND_INS.iter())
            .find(|(tier, stand_in)| *tier == a && loaded(&stand_in))
            .map_or(a, |&(_, s)| s)
    }

    fn value(&self, actor: &'static Name) -> i32 {
        (self.keys.get(self.seat(actor)))
            .and_then(|k| self.values.get(k))
            .copied()
            .unwrap_or_default()
    }

    pub fn cells(&self) -> Vec<Cell> {
        let dungeons = self.dungeons.iter().map(|k| {
            let read = |key: u32| self.values.get(&key).copied().unwrap_or(0);
            let value = k.key.map_or(0, read);
            let ring = k.ring.is_some_and(|r| read(r) > 0);
            let (label, icon) = match (ring, &k.row) {
                (true, Some(row)) => (format!("{} Key Ring", row.name), KEY_RING.into()),
                _ => (k.label.clone(), k.icon.to_string()),
            };
            Cell {
                section: Section::Dungeons,
                label,
                icon,
                glyph: Glyph::of(k.icon),
                tier: u8::from(value > 0 || ring),
                tiers: u8::from(k.key.is_some()),
                count: (k.small && k.key.is_some()).then_some(value),
                row: k.row.clone(),
                hidden: false,
            }
        });
        GRID.iter()
            .map(|s| {
                let counted = s.count.and_then(|a| self.counts.get(a).copied());
                let tier = counted.map_or_else(|| self.tier(s), |n| usize::from(n > 0));
                let held = s.tiers[tier.saturating_sub(1)];
                let icon = s.icon.unwrap_or(held);
                Cell {
                    section: s.section,
                    label: s.label.into(),
                    icon: icon.to_string(),
                    glyph: Glyph::of(icon),
                    tier: tier as u8,
                    tiers: s.tiers.len() as u8,
                    count: counted.or_else(|| s.count.map(|a| self.value(a))),
                    row: None,
                    hidden: self.absent(s) || (s.tiers.contains(&CHECKS_ONLY) && counted.is_none()),
                }
            })
            .chain(dungeons)
            .collect()
    }
}

/// The game's GameData with every item of our own a seed can add, so the
/// grid and the goals key each by its count and `IsGet` as the game does.
/// A seed without one loads no value for it, and [`Inventory::absent`]
/// hides it.
pub fn with_ours(romfs: &Romfs) -> Result<GameData> {
    GameData::edited(romfs, |root| {
        crate::magic::meter::game_data(root)?;
        crate::bombchu_bags::game_data(root)?;
        crate::starter_bags::wallet_game_data(root)?;
        crate::power_bracelet::game_data(root)?;
        crate::bronze_scale::game_data(root)?;
        crate::rocs_feather::game_data(root)?;
        crate::souls::all_game_data(root)?;
        crate::door_keys::all_game_data(root)
    })
}

/// A save's raw scalars.
pub fn in_save(save: &Save) -> impl Fn(u32) -> Option<u32> + '_ {
    |h| save.get(h).and_then(|e| save.scalar(e))
}

/// The value that says Link holds an actor: its pouch's `StockNum`, or
/// `IsGet` for what the pouch doesn't keep.
pub fn held_key(gd: &GameData) -> Result<impl Fn(&str) -> u32 + use<>> {
    let stock: HashMap<u32, u32> = stock_keys(gd)?.into_iter().collect();
    Ok(
        move |actor: &str| match stock.get(&murmur3(actor.as_bytes())) {
            Some(&k) => k,
            None => got_key(actor),
        },
    )
}

/// Each pouch actor's hash and the hash of its `StockNum` Int.
pub fn stock_keys(gd: &GameData) -> Result<Vec<(u32, u32)>> {
    let stock = murmur3(STOCK.as_bytes());
    let mut keys = Vec::new();
    for (actor, entry) in gd.members(murmur3(POUCH.as_bytes()))? {
        let found = gd.members(entry)?.into_iter().find(|&(m, _)| m == stock);
        keys.push((
            actor,
            found
                .with_context(|| format!("{actor:08x} has no {STOCK}"))?
                .1,
        ));
    }
    Ok(keys)
}

/// The hash of `actor`'s pouch count, when it has one. Songs and the like
/// are owned by their `IsGet` alone.
pub fn stock(gd: &GameData, actor: &str) -> Result<Option<u32>> {
    let hash = murmur3(actor.as_bytes());
    Ok((stock_keys(gd)?.into_iter()).find_map(|(a, s)| (a == hash).then_some(s)))
}

/// The hash of `actor`'s `IsGet`, which says Link has had one.
pub fn got_key(actor: &str) -> u32 {
    murmur3(format!("{IS_GET}.{actor}").as_bytes())
}

/// Whether the game has an `IsGet` flag for `actor`.
pub fn has_flag(gd: &GameData, actor: &str) -> bool {
    gd.kind(got_key(actor)).is_some()
}

/// The name the save keeps `actor` under: its own, or for gear a chest or
/// a shop gives as an actor of its own, the one Link wears (the Goron
/// Bracelet's gauntlets).
pub fn kept_as<'a>(gd: &GameData, actor: &'a str) -> &'a str {
    match has_flag(gd, actor) {
        true => actor,
        false => pickups::grid_actor(actor).map_or(actor, |n| n.get()),
    }
}

/// `gd` with a pouch of no stocks and an `IsGet` flag for each of
/// `items`, so a give takes each, for a fake game.
#[cfg(any(test, feature = "fixture"))]
pub fn givable(gd: GameData, items: &[&str]) -> GameData {
    let pouched = gd.with_struct(POUCH, &[]);
    (items.iter()).fold(pouched, |gd, item| gd.with_bool(&format!("IsGet.{item}")))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::known::{actor, flag, item};

    /// Keys as if every actor were its own hash.
    pub(super) fn inventory() -> Inventory {
        inventory_of(&[])
    }

    /// `inventory`, with the dungeons that have the `(area, item)`s.
    pub(super) fn inventory_of(has: &[(&Name, &Name)]) -> Inventory {
        let keys = GRID
            .iter()
            .flat_map(|s| s.tiers.iter().chain(&s.count))
            .chain(STAND_INS.iter().map(|(_, s)| s))
            .map(|&a| (a, murmur3(a.as_bytes())))
            .collect();
        let found: Vec<_> = (has.iter())
            .map(|&(area, item)| crate::gifts::check(String::new(), area, 1, "Chest".into(), item))
            .collect();
        Inventory {
            keys,
            dungeons: kept(&found),
            ..Default::default()
        }
    }

    fn dungeon_hash(member: &str, field: &str) -> u32 {
        murmur3(keys::dungeon_flag(member, field).as_bytes())
    }

    fn cell<'a>(cells: &'a [Cell], label: &str) -> &'a Cell {
        &cells[cell_at(cells, label)]
    }

    /// Where the cell labelled `label` sits.
    pub(super) fn cell_at(cells: &[Cell], label: &str) -> usize {
        cells.iter().position(|c| c.label == label).unwrap()
    }

    #[test]
    fn a_save_fills_tiers_and_counts() {
        let held = [
            (item::BOMB_BAG_SMALL, 1),
            (item::BOMB_BAG_MEDIUM, 1),
            (item::BOMB, 25),
            (item::LONGSHOT, 1),
            (item::MELODY_SUN_SONG, 1),
            (item::SCRUB_BUSINESS_SEED, 7),
        ];
        // A type marker first, then each value as a scalar.
        let pairs: Vec<_> = std::iter::once((0, 0))
            .chain(held.iter().map(|&(a, v)| (murmur3(a.as_bytes()), v)))
            .collect();
        let save = Save::parse(Save::fixture(&pairs)).unwrap();
        let mut inv = inventory();
        inv.load(in_save(&save));
        let cells = inv.cells();

        let bombs = cell(&cells, "Bombs");
        assert_eq!(
            (bombs.tier, bombs.icon.as_str(), bombs.count),
            (2, item::BOMB.get(), Some(25))
        );
        let bag = cell(&cells, "Bomb Bag");
        assert_eq!(
            (bag.tier, bag.tiers, bag.icon.as_str()),
            (2, 3, item::BOMB_BAG_MEDIUM.get())
        );
        let hook = cell(&cells, "Hookshot");
        assert_eq!((hook.tier, hook.icon.as_str()), (2, item::LONGSHOT.get()));
        assert_eq!(cell(&cells, "Sun's Song").tier, 1);
        let seeds = cell(&cells, "Business Scrub Seeds");
        assert_eq!(
            (seeds.section, seeds.tier, seeds.count),
            (Section::Inventory, 1, Some(7))
        );

        let missing = cell(&cells, "Megaton Hammer");
        assert_eq!(
            (missing.tier, missing.icon.as_str()),
            (0, item::HAMMER.get())
        );
        assert_eq!(cell(&cells, "Slingshot").count, Some(0));
    }

    #[test]
    fn every_cell_draws_a_known_glyph() {
        let held = |names: &[&Name]| {
            let pairs: Vec<_> = std::iter::once((0, 0))
                .chain(names.iter().map(|a| (murmur3(a.as_bytes()), 1)))
                .collect();
            let save = Save::parse(Save::fixture(&pairs)).unwrap();
            let mut inv = inventory();
            inv.load(in_save(&save));
            inv.cells()
        };
        let truth = held(&[actor::ARMOR_CHILD_MASK_TRUTH]);
        assert_eq!(
            cell(&truth, "Mask of Truth").glyph,
            Glyph::of(actor::ARMOR_CHILD_MASK_TRUTH)
        );
        // A bottle slot draws a bottle whatever it holds.
        assert_eq!(cell(&truth, "Bottle").glyph, Glyph::of(item::BOTTLE));
        let map = cell(&truth, "Forest Temple Map");
        assert_eq!(map.glyph, Glyph::of(item::DUNGEON_MAP));
        assert!(truth.iter().all(|c| c.glyph != Glyph::Unknown));
    }

    /// Forest has all four, the Deku Tree a map and a compass.
    const HAS: [(&Name, &Name); 6] = [
        (flag::FOREST_TEMPLE, keys::SMALL),
        (flag::FOREST_TEMPLE, keys::BOSS),
        (flag::FOREST_TEMPLE, item::DUNGEON_MAP),
        (flag::FOREST_TEMPLE, item::DUNGEON_COMPASS),
        (flag::INSIDE_THE_DEKU_TREE, item::DUNGEON_MAP),
        (flag::INSIDE_THE_DEKU_TREE, item::DUNGEON_COMPASS),
    ];

    #[test]
    fn hearts_take_the_counts_given_and_containers_show_only_with_one() {
        let mut inv = inventory_of(&HAS);
        let cells = inv.cells();
        assert!(cell(&cells, "Heart Containers").hidden);
        assert_eq!(cell(&cells, "Heart Pieces").count, Some(0));
        let counts = [
            (actor::OBJ_HEART_PIECE, 14),
            (actor::OBJ_HEART_CONTAINER, 0),
        ];
        assert!(inv.set_counts(counts));
        assert!(!inv.set_counts(counts));
        let cells = inv.cells();
        let pieces = cell(&cells, "Heart Pieces");
        assert_eq!((pieces.tier, pieces.count), (1, Some(14)));
        let containers = cell(&cells, "Heart Containers");
        assert!(!containers.hidden);
        assert_eq!((containers.tier, containers.count), (0, Some(0)));
        assert_eq!(containers.glyph, Glyph::Heart);
    }

    #[test]
    fn a_save_fills_each_dungeons_row_and_leaves_missing_items_empty() {
        let held = [
            (dungeon_hash(flag::FOREST_TEMPLE, flag::SMALL_KEY_NUM), 3),
            (dungeon_hash(flag::FOREST_TEMPLE, keys::IS_GET_BOSS_KEY), 1),
            (
                dungeon_hash(flag::INSIDE_THE_DEKU_TREE, keys::IS_GET_MAP),
                1,
            ),
        ];
        let pairs: Vec<_> = std::iter::once((0, 0)).chain(held).collect();
        let save = Save::parse(Save::fixture(&pairs)).unwrap();
        let mut inv = inventory_of(&HAS);
        inv.load(in_save(&save));
        let cells = inv.cells();
        assert_eq!(cells.len(), GRID.len() + ROWS * KEPT.len());
        let shown = |label: &str| {
            let c = cell(&cells, label);
            assert_eq!(c.section, Section::Dungeons);
            (c.tier, c.tiers, c.count)
        };
        assert_eq!(shown("Forest Temple Small Keys"), (1, 1, Some(3)));
        assert_eq!(shown("Forest Temple Boss Key"), (1, 1, None));
        assert_eq!(shown("Forest Temple Map"), (0, 1, None));
        assert_eq!(shown("Deku Tree Map"), (1, 1, None));
        assert_eq!(shown("Deku Tree Compass"), (0, 1, None));
        // A dungeon without keys or a boss key leaves those cells empty.
        assert_eq!(shown("Deku Tree Small Keys"), (0, 0, None));
        assert_eq!(shown("Deku Tree Boss Key"), (0, 0, None));
        // The Fortress shows its keys alone.
        assert_eq!(shown("Gerudo Fortress Small Keys"), (0, 1, Some(0)));
        for what in ["Boss Key", "Map", "Compass"] {
            assert_eq!(shown(&format!("Gerudo Fortress {what}")), (0, 0, None));
        }
        let first = cells.iter().find(|c| c.section == Section::Dungeons);
        assert_eq!(first.unwrap().label, "Deku Tree Small Keys");
        // Each row's first cell names its dungeon, and no other cell does.
        let rows: Vec<_> = cells.iter().filter_map(|c| c.row.as_ref()).collect();
        assert_eq!(rows.len(), ROWS);
        let forest = cell(&cells, "Forest Temple Small Keys").row.as_ref();
        assert_eq!(
            forest.map(|r| (r.short.as_str(), r.name.as_str())),
            Some(("FoT", "Forest Temple"))
        );
        assert_eq!(cell(&cells, "Forest Temple Map").row, None);
        assert_eq!(rows.last().unwrap().short, "GF");
    }

    #[test]
    fn a_ring_shows_only_once_found_and_stays_lit_with_its_keys_spent() {
        let ring = |n| murmur3(format!("IsGet.{}", crate::key_tints::ring(n)).as_bytes());
        let forest = keys::DUNGEONS
            .iter()
            .position(|d| d.name == flag::FOREST_TEMPLE);
        let forest = ring(forest.unwrap() + 1);
        let fire = keys::DUNGEONS
            .iter()
            .position(|d| d.name == flag::FIRE_TEMPLE);
        let fire = ring(fire.unwrap() + 1);
        let grid = |rings: &[&Name], held: &[(u32, u32)]| {
            let pairs: Vec<_> = std::iter::once((0, 0))
                .chain(held.iter().copied())
                .collect();
            let save = Save::parse(Save::fixture(&pairs)).unwrap();
            let mut inv = inventory_of(&HAS);
            inv.ring(rings);
            inv.load(in_save(&save));
            inv.cells()
        };
        let plain = grid(&[], &[]);
        // Before its ring, a ring dungeon's cell is a singles one's.
        assert_eq!(grid(&[flag::FOREST_TEMPLE], &[]), plain);
        // Found, it's the ring, lit with every key spent.
        let found = grid(&[flag::FOREST_TEMPLE], &[(forest, 1)]);
        let c = cell(&found, "Forest Temple Key Ring");
        assert_eq!((c.icon.as_str(), c.tier, c.count), (KEY_RING, 1, Some(0)));
        assert_eq!(c.glyph, Glyph::SmallKey);
        // A singles dungeon's first key sets the same flag, and stays keys.
        let single = grid(&[flag::FOREST_TEMPLE], &[(fire, 1)]);
        assert_eq!(single, plain);
    }

    #[test]
    fn live_changes_move_a_dungeons_count_and_flags() {
        let mut inv = inventory_of(&HAS);
        let change = |m: &str, f: &str, kind: &str, c: &str| {
            Change::new(&GameData::default(), dungeon_hash(m, f), kind, c)
        };
        let key = change(flag::FOREST_TEMPLE, flag::SMALL_KEY_NUM, "Int", "0 -> 5");
        assert!(inv.change(&key));
        assert!(!inv.change(&key));
        let key = change(flag::FOREST_TEMPLE, flag::SMALL_KEY_NUM, "Int", "5 -> 4");
        assert!(inv.change(&key));
        let boss = change(
            flag::FOREST_TEMPLE,
            keys::IS_GET_BOSS_KEY,
            "Bool",
            "false -> true",
        );
        assert!(inv.change(&boss));
        let cells = inv.cells();
        assert_eq!(cell(&cells, "Forest Temple Small Keys").count, Some(4));
        assert_eq!(cell(&cells, "Forest Temple Boss Key").tier, 1);
        // Nothing reads a cell a dungeon leaves empty.
        let none = change(
            flag::INSIDE_THE_DEKU_TREE,
            flag::SMALL_KEY_NUM,
            "Int",
            "0 -> 1",
        );
        assert!(!inv.change(&none));
        let back = change(
            flag::FOREST_TEMPLE,
            keys::IS_GET_BOSS_KEY,
            "Bool",
            "true -> false",
        );
        assert!(inv.change(&back));
        assert_eq!(cell(&inv.cells(), "Forest Temple Boss Key").tier, 0);
    }

    #[test]
    fn live_changes_update_the_grid_once() {
        let mut inv = inventory();
        let hammer = murmur3(item::HAMMER.as_bytes());
        let change = |c: &str| Change::new(&GameData::default(), hammer, "Int", c);
        assert!(inv.change(&change("0 -> 1")));
        assert!(!inv.change(&change("0 -> 1")));
        assert_eq!(cell(&inv.cells(), "Megaton Hammer").tier, 1);
        let other = Change::new(&GameData::default(), 7, "Int", "0 -> 1");
        assert!(!inv.change(&other));
    }

    #[test]
    fn a_pouch_count_is_found_for_items_with_one_and_not_for_songs() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        assert_eq!(stock(&gd, item::BOOMERANG).unwrap(), Some(0xa1d7_6d31));
        assert_eq!(stock(&gd, item::MELODY_SUN_SONG).unwrap(), None);
        assert!(has_flag(&gd, item::MELODY_SUN_SONG));
        assert!(!has_flag(&gd, "Item_A"));
    }

    #[test]
    fn every_grid_actor_has_a_key_in_the_game() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = with_ours(&romfs).unwrap();
        let inv = Inventory::new(&romfs).unwrap();
        let missing: Vec<_> = (inv.keys.iter())
            .filter(|(_, k)| gd.entry(**k).is_none())
            .map(|(a, _)| *a)
            .collect();
        assert!(
            missing.is_empty(),
            "no {} entry for {missing:?}",
            flag::GAME_DATA
        );
        // A count without its `IsGet` leaves the menus blank, and the
        // Bronze Scale's swim reads the count. A soul or a building's key has
        // no menu and counts nothing: a small key's copy, its `IsGet` is all
        // it has.
        let counted = |a: &str| !crate::souls::is_soul(a) && !crate::door_keys::is_key(a);
        let unowned: Vec<_> = (inv.keys.iter())
            .filter(|(a, _)| crate::known::is_ours(a) && counted(a))
            .filter(|(_, k)| !inv.owned.contains_key(k))
            .map(|(a, _)| *a)
            .collect();
        assert!(unowned.is_empty(), "no count and IsGet for {unowned:?}");
        let lost: Vec<_> = (inv.dungeons.iter())
            .filter(|k| k.key.is_some_and(|k| gd.entry(k).is_none()))
            .map(|k| k.label.as_str())
            .collect();
        assert!(lost.is_empty(), "no {} entry for {lost:?}", flag::GAME_DATA);
    }

    #[test]
    fn the_vanilla_chests_say_which_dungeon_has_which_item() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let cells = Inventory::new(&romfs).unwrap().cells();
        let has = |row: &str| -> String {
            let found = KEPT.iter().map(|k| cell(&cells, &format!("{row} {}", k.2)));
            found.map(|c| if c.tiers > 0 { 'x' } else { '-' }).collect()
        };
        // Small keys, boss key, map, compass.
        for (row, expected) in [
            ("Deku Tree", "--xx"),
            ("Dodongo's Cavern", "--xx"),
            ("Jabu-Jabu's Belly", "--xx"),
            ("Forest Temple", "xxxx"),
            ("Fire Temple", "xxxx"),
            ("Water Temple", "xxxx"),
            ("Shadow Temple", "xxxx"),
            ("Spirit Temple", "xxxx"),
            ("Bottom of the Well", "x-xx"),
            ("Ice Cavern", "--xx"),
            ("Gerudo Training Ground", "x---"),
            ("Ganon's Castle", "xx--"),
            ("Gerudo Fortress", "x---"),
        ] {
            assert_eq!(has(row), expected, "{row}");
        }
    }
}
