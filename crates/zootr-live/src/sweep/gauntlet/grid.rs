//! The gauntlet's grid: every item kind at every holder kind. A holder
//! gives one item a new game, so the cells run in rounds, each with at most
//! one cell a holder. Each row names a check of its kind the sweep is known
//! to take, and a run's seed picks another ([`super::cast`]).

use std::collections::BTreeSet;

use anyhow::{Result, bail};
use clap::ValueEnum;
use oot_api::Check;

use super::cast::BUG_ROCK;
use super::loads;
use zootr_content::ice_traps;
use zootr_game::known::{ItemName, item, ours};
use zootr_ids::dungeon::Dungeon;
use zootr_logic::holders::silver;
use zootr_logic::keys::{self, maps};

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
pub const HOLDERS: [HolderKind; 42] = [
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
    // Kokiri Forest.
    holder("bush", Check::KFRockCircleChildBush3),
    // Desert Colossus: 1 of 2.
    holder("rock", Check::ColossusLedgeAdultRock7),
    // Hyrule Field, west.
    holder(BUG_ROCK, Check::HFWestChildRock3),
    // Goron City, the maze.
    holder("boulder", Check::GCMazeBoulder3),
    // Gerudo Valley.
    holder("red-boulder", Check::GVNearPillarRedBoulder1),
    // Zora's Fountain, open on its sides: most in Goron City's maze are
    // walled in by the rocks round them.
    holder("silver-rock", Check::ZFAdultSilverRock1),
    // Outside Ganon's Castle.
    holder("gold-rock", Check::OGCGoldRock),
    // Kokiri Forest.
    holder("tree", Check::KFNearMidosHouseChildTree1),
    // Kokiri Forest: read, then cut down.
    holder("sign", Check::KFSariasHouseChildSign2),
    // Kakariko, in the Skulltula House's grotto.
    holder("beehive", Check::KakSkulltulaHouseGrottoAdultBeehive3),
    // Zora River: 6 of 6.
    holder("freestanding", Check::ZRNearDomainFreestandingPoH),
    // A Hyrule Field Green Rupee.
    holder("loose", Check::LHWaterTempleEntranceGreenRupee1),
    // Spirit Temple, on the floor of its hall.
    holder(
        "silver-rupee",
        Check::SpiritTempleSilverRupeeHallSilverRupee3,
    ),
    // Graveyard, out at night.
    holder("skulltula", Check::GraveyardGSWall),
    // Death Mountain Trail.
    holder("small-enemy", Check::DMTChildRedTektite1),
    // Sacred Forest Meadow, at the gate.
    holder("tough-enemy", Check::SFMGateChildWolfos),
    // Spirit Temple, the lobby.
    holder("flying-pot", Check::SpiritTemple1FLobbyFlyingPot1),
    // Dodongo's Cavern, one of a pair.
    holder("mini-boss", Check::ShadowTempleB1DeadHand),
    // Inside Ganon's Castle, at the fountain.
    holder("fairy", Check::GanonsCastleFairyFountainFairy1),
    // Kakariko, called by a song at its Gossip Stone.
    holder("song-fairy", Check::KakGossipStone1ChildFairy),
    // Kakariko, by the same stone's flowers.
    holder("butterfly", Check::KakNearGossipStoneChildButterfly),
    // The fishing pond. Any of its fish may bite, so all hold the item.
    holder("fish", Check::LHChildPondBass1),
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
    holder("running-man", Check::GVRunningManRace),
    holder("beggar", Check::MarketBeggar),
    // Richard, taken home.
    holder("lost-dog", Check::MarketLostDog),
    // Forest Temple: 6 of 6.
    holder("boss-heart", Check::ForestTempleB2PhantomGanonHeart),
    holder("dungeon-reward", Check::DekuTreeB2QueenGohma),
    holder("master-sword", Check::MarketToTMasterSword),
];

/// The small chests `items` puts one item kind each in: the ones the
/// nights passed most, none ever failing.
const SMALL_CHESTS: [Check; ITEMS.len()] = [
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
    Check::SFMNearFTGrottoChest,
    Check::DekuTreeB1BasementChest,
    Check::KakOpenGrottoChest,
    Check::LWLedgeNearBridgeChest,
    Check::DMCUpperGrottoChest,
    Check::DMCNearGCGrottoChest,
    Check::HFStoneBridgeChest,
    Check::HFSouthChest,
    Check::LHSouthwestShoreChest,
    Check::LHGrottoChest,
    Check::KFStormsGrottoChest,
    Check::GCMazeChest2,
    Check::KFMidosTopLeftChest,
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
    /// The count it goes to ([`counter`](crate::sweep::watch::counter))
    /// rose by this.
    Adds(u32),
}

impl Effect {
    /// As a fail row names it.
    pub fn name(self) -> &'static str {
        match self {
            Effect::Owned => "owned",
            Effect::Capacity(_) => "capacity",
            Effect::Ammo(_) => "ammo",
            Effect::Level => "level",
            Effect::Adds(_) => "count",
        }
    }
}

/// A kind of item and the one item that stands for it.
#[derive(Debug)]
pub struct ItemKind {
    pub name: &'static str,
    /// `quick` runs it: one kind each of gear, quest, dungeon, health and
    /// filler.
    pub quick: bool,
    item: fn() -> ItemName,
    /// What its get changes, none for the trap, which gives nothing.
    pub effects: &'static [Effect],
}

impl ItemKind {
    /// The item as the pool names it.
    pub fn item(&self) -> ItemName {
        (self.item)()
    }
}

const fn kind(
    name: &'static str,
    quick: bool,
    item: fn() -> ItemName,
    effects: &'static [Effect],
) -> ItemKind {
    ItemKind {
        name,
        quick,
        item,
        effects,
    }
}

/// The effects of most kinds: the get lands as the item.
const OWNED: &[Effect] = &[Effect::Owned];

/// The dungeon whose keys and map stand for every dungeon's: one with a
/// boss key.
const KEYS_OF: Dungeon = Dungeon::FireTemple;

/// The dungeon whose small keys the seed deals as one ring.
pub(super) const RING_OF: Dungeon = Dungeon::WaterTemple;

/// The silver rupee puzzle dealt a rupee at a time, and the one whose five
/// come as a pouch.
const RUPEE_OF: usize = 2;
pub(super) const POUCH_OF: usize = 17;

/// [`KEYS_OF`]'s own map, as a seed deals it: the game's plain one is the
/// map of the dungeon Link stands in, so it gives nothing anywhere else.
fn map_of() -> ItemName {
    maps::copy_for(maps::Kind::Map, KEYS_OF).unwrap_or(*item::DUNGEON_MAP)
}

/// Every item kind, as the spec lists them, and the slingshot, whose
/// first get brings its seed bag (#548).
pub const ITEMS: [ItemKind; 34] = [
    kind(
        "progressive",
        true,
        || *item::HOOKSHOT,
        &[Effect::Owned, Effect::Level],
    ),
    kind("major", false, || *item::BOOMERANG, OWNED),
    kind(
        "slingshot",
        false,
        || *item::RANGE_SLING_SHOT,
        &[
            Effect::Owned,
            Effect::Capacity(item::BULLET_BAG_SMALL),
            Effect::Ammo(item::DEKU_SEED),
        ],
    ),
    kind("equipment", false, || *item::OBJ_ARMOR_ZORA, OWNED),
    kind(
        "capacity",
        false,
        || *item::WALLET_MEDIUM,
        &[
            Effect::Owned,
            Effect::Capacity(item::WALLET_MEDIUM),
            Effect::Level,
        ],
    ),
    kind("magic", false, || *item::FAIRY_BLESS_MP, OWNED),
    kind("bottle", false, || *item::BOTTLE, OWNED),
    kind("mask", false, || *item::MASK_KEATON, OWNED),
    kind("song", true, || *item::MELODY_ZELDA_LULLABY, OWNED),
    kind("dungeon-reward", false, || *item::MEDAL_FOREST, OWNED),
    kind("trade", false, || *item::POCKET_EGG, OWNED),
    kind("token", false, || *item::TOKEN_GOLD, OWNED),
    kind(
        "small-key",
        true,
        || keys::ring(KEYS_OF),
        &[Effect::Adds(1)],
    ),
    kind("boss-key", false, || keys::boss_copy(KEYS_OF), OWNED),
    kind("map", false, map_of, OWNED),
    kind("heart-piece", true, || *item::OBJ_HEART_PIECE, OWNED),
    kind(
        "heart-container",
        false,
        || *item::OBJ_HEART_CONTAINER,
        OWNED,
    ),
    kind("rupees", false, || *item::OBJ_RUPEE_RED, OWNED),
    kind(
        "ammo",
        false,
        || *item::BOMB_BUNDLE_SMALL,
        // The bundle sets no flag of its own: it lands as bombs.
        &[Effect::Ammo(item::BOMB)],
    ),
    kind(
        "bombchus",
        false,
        || *item::BOMBCHU_BUNDLE_SMALL,
        &[Effect::Owned, Effect::Ammo(item::BOMBCHU)],
    ),
    kind("soul", false, || *ours::name::SOUL_SARIA, OWNED),
    kind(
        "ability",
        false,
        || *ours::name::KOKIRIS_FEATHER,
        &[Effect::Owned, Effect::Level],
    ),
    kind("door-key", false, || *ours::name::KEY_WINDMILL, OWNED),
    kind("fairy", false, || *item::OBJ_FAIRY, OWNED),
    // Link's meter is full, so nothing rises.
    kind("magic-jar", false, || *item::OBJ_MAGIC_JAR_SMALL, &[]),
    kind("green-rupee", false, || *item::OBJ_RUPEE_GREEN, OWNED),
    kind(
        "arrows",
        false,
        || *item::T_BOX_ARROW_BUNDLE_LARGE,
        &[Effect::Ammo(item::ARROW_NORMAL)],
    ),
    kind(
        "stick-bag",
        false,
        || *item::STICK_BAG_SMALL,
        &[Effect::Owned, Effect::Level],
    ),
    kind(
        "bombchu-bag",
        false,
        || *ours::name::BOMBCHU_BAG_SMALL,
        &[Effect::Owned, Effect::Level],
    ),
    kind(
        "key-ring",
        false,
        || keys::ring(RING_OF),
        &[Effect::Adds(RING_OF.keys())],
    ),
    kind(
        "silver-rupee",
        false,
        || silver::rupee(RUPEE_OF),
        &[Effect::Adds(1)],
    ),
    kind(
        "silver-pouch",
        false,
        || silver::pouch(POUCH_OF),
        &[Effect::Adds(silver::PER_PUZZLE as u32)],
    ),
    kind(
        "triforce-piece",
        false,
        || *ours::name::TRIFORCE_PIECE,
        &[Effect::Adds(1)],
    ),
    kind(ICE_TRAP, true, ice_traps::pooled, &[]),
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

/// The item kind holder kind `h` holds in the `holders` run.
pub(super) fn led(h: usize) -> usize {
    h % ITEMS.len()
}

impl Cell {
    fn at(holder_kind: usize, item_kind: usize) -> Self {
        Self {
            holder_kind,
            item_kind,
            holder: HOLDERS[holder_kind].holder.hash(),
        }
    }

    /// Whether it's its holder kind's cell of the `holders` run: the one
    /// an enemy is beaten in by Link's sword, when it's the named one
    /// ([`Cell::is_named`]). A sword can't reach every enemy.
    pub fn leads(&self) -> bool {
        self.item_kind == led(self.holder_kind)
    }

    /// Whether it's at the check its holder kind's row names.
    pub fn is_named(&self) -> bool {
        self.holder == HOLDERS[self.holder_kind].holder.hash()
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
    /// Every cell, over as many nights as it takes: what failed last
    /// first, until `--until`.
    Night,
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
            Run::Places | Run::Holders | Run::Items | Run::Persist | Run::Night => &[],
        }
    }

    /// Its cells, before any filter.
    pub fn cells(self) -> Vec<Cell> {
        let every = || (0..HOLDERS.len()).flat_map(|h| (0..ITEMS.len()).map(move |i| (h, i)));
        match self {
            Run::Places | Run::Loads | Run::Persist => vec![],
            Run::Full | Run::Night => every().map(|(h, i)| Cell::at(h, i)).collect(),
            Run::Quick => (every().filter(|&(_, i)| ITEMS[i].quick))
                .map(|(h, i)| Cell::at(h, i))
                .collect(),
            // The full grid's first round: holder kind h holds item kind
            // h mod the item kinds.
            Run::Holders => (0..HOLDERS.len()).map(|h| Cell::at(h, led(h))).collect(),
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
const SMALL_CHEST: usize = 0;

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

/// The places in [`ITEMS`] of the item kinds named.
pub(super) fn item_kinds(named: &[String]) -> Result<BTreeSet<usize>> {
    places_of(named, &ITEMS.map(|k| k.name), "item")
}

/// `cells` with only the holder kinds and item kinds named, all of either
/// when none is.
pub fn filtered(cells: Vec<Cell>, holders: &[String], items: &[String]) -> Result<Vec<Cell>> {
    let h = places_of(holders, &HOLDERS.map(|k| k.name), "holder")?;
    let i = item_kinds(items)?;
    let keep = |c: &Cell| {
        (h.is_empty() || h.contains(&c.holder_kind)) && (i.is_empty() || i.contains(&c.item_kind))
    };
    Ok(cells.into_iter().filter(keep).collect())
}

/// Where `c` comes in Latin square order: its round of the full grid, then
/// its holder kind.
pub fn turn(c: &Cell) -> (usize, usize) {
    let n = ITEMS.len();
    ((c.item_kind + n - c.holder_kind % n) % n, c.holder_kind)
}

/// `cells` dealt into rounds, at most one a holder a round: each into the
/// first round without its holder, taken in Latin square order (holder
/// kind h holds item kind `(h + r) mod n` in round r, n item kinds), so
/// the full grid runs in n rounds and cells at holders of their own share
/// one.
pub fn rounds(cells: &[Cell]) -> Vec<Vec<Cell>> {
    let mut ordered = cells.to_vec();
    ordered.sort_by_key(turn);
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
        assert_eq!(Run::Quick.cells().len(), 210);
        assert!(Run::Places.cells().is_empty());
        let holders = Run::Holders.cells();
        assert_eq!(holders.len(), 42);
        assert!(holders.iter().all(Cell::leads));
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
    fn quick_runs_one_item_of_each_sort() {
        let names: Vec<_> = ITEMS.iter().filter(|k| k.quick).map(|k| k.name).collect();
        assert_eq!(
            names,
            ["progressive", "song", "small-key", "heart-piece", ICE_TRAP]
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
            let none = [ICE_TRAP, "magic-jar"].contains(&k.name);
            assert_eq!(k.effects.is_empty(), none, "{}", k.name);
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
