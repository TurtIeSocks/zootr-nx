//! The gauntlet's grid: every item kind at every holder kind. A holder
//! gives one item a new game, so the cells run in rounds, each with at most
//! one cell a holder. Each holder is the one of its kind the sweep's nights
//! passed most (2026-11-13 to 2026-11-17), else one `probe ledger` lists.

use std::collections::BTreeSet;

use anyhow::{Result, bail};
use clap::ValueEnum;
use oot_api::Check;
use serde::Serialize;

use super::loads;
use zootr_content::ice_traps;
use zootr_game::known::{ItemName, item};
use zootr_ids::dungeon::Dungeon;
use zootr_logic::keys;

/// What an item kind is for, so `quick` runs one of each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    Gear,
    Quest,
    Dungeon,
    Health,
    Filler,
}

/// A kind of holder and the one check that stands for it.
#[derive(Debug)]
pub struct HolderKind {
    /// As the command line and the report spell it, like `small-chest`.
    pub name: &'static str,
    pub holder: Check,
}

const fn holder(name: &'static str, holder: Check) -> HolderKind {
    HolderKind { name, holder }
}

/// Every holder kind, as the spec lists them.
pub const HOLDERS: [HolderKind; 23] = [
    // Inside Ganon's Castle, Five Arrows: 13 passes, no fail.
    holder("small-chest", Check::GanonsCastleShadowTrialFrontChest),
    // Shadow Temple, Hover Boots: 6 of 7.
    holder("big-chest", Check::ShadowTempleB1HoverBootsChest),
    // Dodongo's Cavern: 7 of 7.
    holder("pot", Check::DodongosCavern2FBladeRoomPot1),
    // Hyrule Castle box: 1 of 1.
    holder("crate", Check::HCCourtyardCrate1),
    // Hyrule Field, adult: 1 of 1.
    holder("grass", Check::HFCowGrottoAdultGrass1),
    // Desert Colossus: 1 of 2.
    holder("rock", Check::ColossusLedgeAdultRock7),
    // Kakariko: no trigger yet.
    holder("beehive", Check::KakSkulltulaHouseGrottoAdultBeehive3),
    // Zora River: 6 of 6.
    holder("freestanding", Check::ZRNearDomainFreestandingPoH),
    // A Hyrule Field Green Rupee.
    holder("loose", Check::LHWaterTempleEntranceGreenRupee1),
    // Graveyard: no trigger yet.
    holder("skulltula", Check::GraveyardGSWall),
    // Lost Woods, sticks: 8 of 9, a drill's control.
    holder("scrub", Check::LWDekuScrubNearBridge),
    // Kokiri Shop 3: 8 of 8.
    holder("shop", Check::KFShopItem3),
    // Medigoron: 6 of 6.
    holder("merchant", Check::GCMedigoron),
    // The Lake Scientist, a drill's.
    holder("npc-gift", Check::LHLabDive),
    // Dampe's race, second prize: a minigame prize that opens.
    holder("minigame", Check::GraveyardDampeRaceHeartPieceChest),
    // Great Fairy of Wisdom: 3 of 4.
    holder("great-fairy", Check::DMCGreatFairyReward),
    // Zelda's song (Song of Time): 10 of 10.
    holder("song", Check::HFSongFromOcarinaOfTime),
    // Gerudo Valley cow: 5 of 5.
    holder("cow", Check::GVCow),
    // Granny's Odd Mushroom trade.
    holder("trade", Check::KakTradeOddMushroom),
    // No trigger yet.
    holder("running-man", Check::GVRunningManRace),
    // Forest Temple: 6 of 6.
    holder("boss-heart", Check::ForestTempleB2PhantomGanonHeart),
    // Queen Gohma's reward: no trigger yet.
    holder("dungeon-reward", Check::DekuTreeB2QueenGohma),
    // No trigger yet.
    holder("master-sword", Check::MarketToTMasterSword),
];

/// The small chests `items` puts one item kind each in: the 21 the nights
/// passed most, none ever failing.
pub const SMALL_CHESTS: [Check; ITEMS.len()] = [
    Check::GanonsCastleShadowTrialFrontChest,
    Check::GanonsCastleWaterTrialRightChest,
    Check::LLRTowerChest,
    Check::KakWindmillAdultChest,
    Check::DekuTree2FSlingshotRoomSideChest,
    Check::GerudoTrainingGroundMazeRightCentralChest,
    Check::FireTemple1FBigLavaRoomLowerOpenDoorChest,
    Check::FireTemple2FBoulderMazeShortcutChest,
    Check::GerudoTrainingGroundMazePathFirstChest,
    Check::FireTemple3FBoulderMazeLowerChest,
    Check::FireTemple3FBoulderMazeUpperChest,
    Check::FireTemple3FBoulderMazeSideRoomChest,
    Check::FireTemple3FHighestGoronChest,
    Check::ForestTemple1FFirstRoomChest,
    Check::GerudoTrainingGroundNearScarecrowChest,
    Check::GerudoTrainingGroundMazeRightKeyChest,
    Check::GerudoTrainingGroundHiddenCeilingChest,
    Check::WaterTemple1FDragonChest,
    Check::SpiritTemple3FNearFourArmosChest,
    Check::ShadowTempleB2EarlySilverRupeeChest,
    Check::ZROpenGrottoChest,
];

/// What a get should change beside landing, read after each passing
/// `items` cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// The item, or the gear it's owned as, reads got.
    Owned,
    /// Its group's cap comes from this bag.
    Capacity(&'static ItemName),
    /// Link holds some of this counted item.
    Ammo(&'static ItemName),
    /// Its progressive line stands one level higher than before.
    Level,
}

impl Effect {
    /// As a fail row names it.
    pub fn name(self) -> &'static str {
        match self {
            Effect::Owned => "owned",
            Effect::Capacity(_) => "capacity",
            Effect::Ammo(_) => "ammo",
            Effect::Level => "level",
        }
    }
}

/// A kind of item and the one item that stands for it.
#[derive(Debug)]
pub struct ItemKind {
    pub name: &'static str,
    pub group: Group,
    /// The one `quick` runs from its group.
    pub quick: bool,
    item: fn() -> String,
    /// What its get changes, none for the trap, which gives nothing.
    pub effects: &'static [Effect],
}

impl ItemKind {
    /// The item as the pool names it.
    pub fn item(&self) -> String {
        (self.item)()
    }
}

const fn kind(
    name: &'static str,
    (group, quick): (Group, bool),
    item: fn() -> String,
    effects: &'static [Effect],
) -> ItemKind {
    ItemKind {
        name,
        group,
        quick,
        item,
        effects,
    }
}

/// The effects of most kinds: the get lands as the item.
const OWNED: &[Effect] = &[Effect::Owned];

/// The dungeon whose keys stand for every dungeon's: one with a boss key.
const KEYS_OF: Dungeon = Dungeon::FireTemple;

/// Every item kind, as the spec lists them, and the slingshot, whose
/// first get brings its seed bag (#548).
pub const ITEMS: [ItemKind; 21] = [
    kind(
        "progressive",
        (Group::Gear, true),
        || item::HOOKSHOT.to_string(),
        &[Effect::Owned, Effect::Level],
    ),
    kind(
        "major",
        (Group::Gear, false),
        || item::BOOMERANG.to_string(),
        OWNED,
    ),
    kind(
        "slingshot",
        (Group::Gear, false),
        || item::RANGE_SLING_SHOT.to_string(),
        &[
            Effect::Owned,
            Effect::Capacity(item::BULLET_BAG_SMALL),
            Effect::Ammo(item::DEKU_SEED),
        ],
    ),
    kind(
        "equipment",
        (Group::Gear, false),
        || item::OBJ_ARMOR_ZORA.to_string(),
        OWNED,
    ),
    kind(
        "capacity",
        (Group::Gear, false),
        || item::WALLET_MEDIUM.to_string(),
        &[
            Effect::Owned,
            Effect::Capacity(item::WALLET_MEDIUM),
            Effect::Level,
        ],
    ),
    kind(
        "magic",
        (Group::Gear, false),
        || item::FAIRY_BLESS_MP.to_string(),
        OWNED,
    ),
    kind(
        "bottle",
        (Group::Gear, false),
        || item::BOTTLE.to_string(),
        OWNED,
    ),
    kind(
        "mask",
        (Group::Gear, false),
        || item::MASK_KEATON.to_string(),
        OWNED,
    ),
    kind(
        "song",
        (Group::Quest, true),
        || item::MELODY_ZELDA_LULLABY.to_string(),
        OWNED,
    ),
    kind(
        "dungeon-reward",
        (Group::Quest, false),
        || item::MEDAL_FOREST.to_string(),
        OWNED,
    ),
    kind(
        "trade",
        (Group::Quest, false),
        || item::POCKET_EGG.to_string(),
        OWNED,
    ),
    kind(
        "token",
        (Group::Quest, false),
        || item::TOKEN_GOLD.to_string(),
        OWNED,
    ),
    kind(
        "small-key",
        (Group::Dungeon, true),
        || keys::ring(KEYS_OF),
        OWNED,
    ),
    kind(
        "boss-key",
        (Group::Dungeon, false),
        || keys::boss(KEYS_OF),
        OWNED,
    ),
    kind(
        "map",
        (Group::Dungeon, false),
        || item::DUNGEON_MAP.to_string(),
        OWNED,
    ),
    kind(
        "heart-piece",
        (Group::Health, true),
        || item::OBJ_HEART_PIECE.to_string(),
        OWNED,
    ),
    kind(
        "heart-container",
        (Group::Health, false),
        || item::OBJ_HEART_CONTAINER.to_string(),
        OWNED,
    ),
    kind(
        "rupees",
        (Group::Filler, false),
        || item::OBJ_RUPEE_RED.to_string(),
        OWNED,
    ),
    kind(
        "ammo",
        (Group::Filler, false),
        || item::BOMB_BUNDLE_SMALL.to_string(),
        // The bundle sets no flag of its own: it lands as bombs.
        &[Effect::Ammo(item::BOMB)],
    ),
    kind(
        "bombchus",
        (Group::Filler, false),
        || item::BOMBCHU_BUNDLE_SMALL.to_string(),
        &[Effect::Owned, Effect::Ammo(item::BOMBCHU)],
    ),
    kind(
        ICE_TRAP,
        (Group::Filler, true),
        || ice_traps::POOLED.to_string(),
        &[],
    ),
];

/// One item kind at one holder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cell {
    /// Its place in [`HOLDERS`].
    pub holder_kind: usize,
    /// Its place in [`ITEMS`].
    pub item_kind: usize,
    /// The placement that holds it: its kind's, or one of
    /// [`SMALL_CHESTS`] for `items`.
    pub holder: u64,
}

impl Cell {
    fn at(holder_kind: usize, item_kind: usize) -> Self {
        Self {
            holder_kind,
            item_kind,
            holder: HOLDERS[holder_kind].holder.hash(),
        }
    }

    /// `holder-kind × item-kind`, as rows and the report name it.
    pub fn name(&self) -> String {
        let (h, i) = (HOLDERS[self.holder_kind].name, ITEMS[self.item_kind].name);
        format!("{h} × {i}")
    }
}

/// What a gauntlet runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Run {
    /// The tour, every cell, then the loads and persist.
    Full,
    /// The tour, one item kind of each group at every holder kind, then
    /// the loads' quick kinds.
    Quick,
    /// The tour alone.
    Places,
    /// Every holder kind, one item kind each.
    Holders,
    /// Every item kind, each in a small chest of its own.
    Items,
    /// Every module-made holder dealt each load kind, its map loaded.
    Loads,
    /// The `holders` row's cells got, then reloaded without a save and
    /// with one.
    Persist,
}

impl Run {
    /// Whether it loads every place first.
    pub fn tours(self) -> bool {
        matches!(self, Run::Full | Run::Quick | Run::Places)
    }

    /// The item kinds its loads deal, none for a run without loads.
    /// `quick` keeps [`loads::QUICK`].
    pub fn loads(self, quick: bool) -> &'static [&'static str] {
        match self {
            Run::Full | Run::Loads if !quick => &loads::KINDS,
            Run::Full | Run::Loads | Run::Quick => &loads::QUICK,
            Run::Places | Run::Holders | Run::Items | Run::Persist => &[],
        }
    }

    /// Its cells, before any filter.
    pub fn cells(self) -> Vec<Cell> {
        let every = || (0..HOLDERS.len()).flat_map(|h| (0..ITEMS.len()).map(move |i| (h, i)));
        match self {
            Run::Places | Run::Loads | Run::Persist => vec![],
            Run::Full => every().map(|(h, i)| Cell::at(h, i)).collect(),
            Run::Quick => (every().filter(|&(_, i)| ITEMS[i].quick))
                .map(|(h, i)| Cell::at(h, i))
                .collect(),
            // The full grid's first round: holder kind h holds item kind
            // h mod the item kinds.
            Run::Holders => (0..HOLDERS.len())
                .map(|h| Cell::at(h, h % ITEMS.len()))
                .collect(),
            Run::Items => (0..ITEMS.len())
                .map(|i| Cell {
                    holder: SMALL_CHESTS[i].hash(),
                    ..Cell::at(SMALL_CHEST, i)
                })
                .collect(),
        }
    }
}

impl Run {
    /// The cells its persist pass reloads: the `holders` row, none for a
    /// run without one.
    pub fn persists(self) -> Vec<Cell> {
        match self {
            Run::Full | Run::Persist => Run::Holders.cells(),
            _ => vec![],
        }
    }
}

/// The ice trap's item kind: it passes when its get names its disguise.
pub const ICE_TRAP: &str = "ice-trap";

/// [`HOLDERS`]' small chest, which `items` fills.
pub const SMALL_CHEST: usize = 0;

/// The place in `names` of each of `picked`, or which one isn't there.
fn places_of(picked: &[String], names: &[&str], what: &str) -> Result<BTreeSet<usize>> {
    let mut out = BTreeSet::new();
    for p in picked {
        match names.iter().position(|n| n == p) {
            Some(i) => _ = out.insert(i),
            None => bail!("no {what} kind {p}: {}", names.join(", ")),
        }
    }
    Ok(out)
}

/// `cells` with only the holder kinds and item kinds named, all of either
/// when none is.
pub fn filtered(cells: Vec<Cell>, holders: &[String], items: &[String]) -> Result<Vec<Cell>> {
    let h = places_of(holders, &HOLDERS.map(|k| k.name), "holder")?;
    let i = places_of(items, &ITEMS.map(|k| k.name), "item")?;
    let keep = |c: &Cell| {
        (h.is_empty() || h.contains(&c.holder_kind)) && (i.is_empty() || i.contains(&c.item_kind))
    };
    Ok(cells.into_iter().filter(keep).collect())
}

/// `cells` dealt into rounds, at most one a holder a round: each into the
/// first round without its holder, taken in Latin square order (holder
/// kind h holds item kind `(h + r) mod n` in round r, n item kinds), so
/// the full grid runs in n rounds and cells at holders of their own share
/// one.
pub fn rounds(cells: &[Cell]) -> Vec<Vec<Cell>> {
    let n = ITEMS.len();
    let mut ordered = cells.to_vec();
    ordered.sort_by_key(|c| ((c.item_kind + n - c.holder_kind % n) % n, c.holder_kind));
    let mut out: Vec<Vec<Cell>> = vec![];
    for c in ordered {
        match out
            .iter_mut()
            .find(|r| r.iter().all(|o| o.holder != c.holder))
        {
            Some(round) => round.push(c),
            None => out.push(vec![c]),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_full_grid_runs_every_cell_once_a_round_an_item_kind() {
        let cells = Run::Full.cells();
        assert_eq!(cells.len(), HOLDERS.len() * ITEMS.len());
        let rounds = rounds(&cells);
        assert_eq!(rounds.len(), ITEMS.len());
        let mut seen: Vec<Cell> = rounds.iter().flatten().copied().collect();
        seen.sort();
        let mut want = cells.clone();
        want.sort();
        assert_eq!(seen, want);
        for r in &rounds {
            let holders: BTreeSet<u64> = r.iter().map(|c| c.holder).collect();
            assert_eq!(holders.len(), r.len(), "a holder twice in a round");
        }
    }

    #[test]
    fn each_run_has_its_cells() {
        assert_eq!(Run::Quick.cells().len(), 115);
        assert!(Run::Places.cells().is_empty());
        let holders = Run::Holders.cells();
        assert_eq!(holders.len(), 23);
        assert_eq!(rounds(&holders).len(), 1);
        let items = Run::Items.cells();
        assert_eq!(items.len(), ITEMS.len());
        assert!(items.iter().all(|c| c.holder_kind == SMALL_CHEST));
        assert_eq!(rounds(&items).len(), 1, "a chest of its own each");
        assert!(Run::Places.tours() && !Run::Items.tours());
    }

    #[test]
    fn full_loads_every_kind_and_quick_two() {
        assert_eq!(Run::Full.loads(false), loads::KINDS);
        assert_eq!(Run::Loads.loads(true), loads::QUICK);
        assert_eq!(Run::Quick.loads(false), loads::QUICK);
        for run in [Run::Places, Run::Holders, Run::Items] {
            assert!(run.loads(false).is_empty(), "{run:?}");
        }
        assert!(Run::Loads.cells().is_empty() && !Run::Loads.tours());
    }

    #[test]
    fn full_and_persist_reload_the_holders_row() {
        assert_eq!(Run::Persist.persists(), Run::Holders.cells());
        assert_eq!(Run::Full.persists(), Run::Holders.cells());
        assert!(Run::Persist.cells().is_empty() && Run::Persist.loads(false).is_empty());
        assert!(Run::Quick.persists().is_empty() && Run::Items.persists().is_empty());
    }

    #[test]
    fn quick_runs_one_item_of_each_group() {
        let groups: Vec<Group> = ITEMS.iter().filter(|k| k.quick).map(|k| k.group).collect();
        assert_eq!(
            groups,
            [
                Group::Gear,
                Group::Quest,
                Group::Dungeon,
                Group::Health,
                Group::Filler
            ]
        );
    }

    #[test]
    fn filters_keep_a_row_or_a_column() {
        let pots = filtered(Run::Full.cells(), &["pot".into()], &[]).unwrap();
        assert_eq!(pots.len(), ITEMS.len());
        let one = filtered(Run::Full.cells(), &["pot".into()], &["song".into()]).unwrap();
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].name(), "pot × song");
        let err = filtered(Run::Full.cells(), &["fake-holder".into()], &[]).unwrap_err();
        assert!(err.to_string().contains("small-chest"), "{err}");
    }

    #[test]
    fn every_item_kind_has_its_effects_and_the_slingshot_its_seed_bag() {
        for k in &ITEMS {
            let trap = k.name == ICE_TRAP;
            assert_eq!(k.effects.is_empty(), trap, "{}", k.name);
        }
        let sling = ITEMS.iter().find(|k| k.name == "slingshot").unwrap();
        assert!(
            sling
                .effects
                .contains(&Effect::Capacity(item::BULLET_BAG_SMALL))
        );
        assert!(sling.effects.contains(&Effect::Ammo(item::DEKU_SEED)));
    }

    #[test]
    fn kinds_and_holders_are_unique() {
        let names: BTreeSet<_> = HOLDERS.iter().map(|k| k.name).collect();
        assert_eq!(names.len(), HOLDERS.len());
        let items: BTreeSet<_> = ITEMS.iter().map(|k| k.name).collect();
        assert_eq!(items.len(), ITEMS.len());
        let chests: BTreeSet<_> = SMALL_CHESTS.iter().collect();
        assert_eq!(chests.len(), SMALL_CHESTS.len());
    }
}
