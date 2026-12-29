//! Item checks found in the game's actor placement (Banc) files.
//!
//! Every placed actor with a `Dynamic.Drop__DropActor` param hands out that
//! actor when opened or broken: chests, pots, grass, rocks, hives. The same
//! actor (same `Hash`) can appear in both a `_Child_` and an `_Adult_` file,
//! so one check may span several files.

use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result};
use ounce_formats::Byml;
use ounce_romfs::Romfs;

use crate::known::{ActorName, AreaName, ItemName, Name, actor, field, item};
use crate::per_dump::PerDump;
use crate::world::{Presence, presence_of};

mod banc;
mod fields;
mod filler;
mod parsed;
mod placement;
mod sizes;
pub use banc::*;
pub use fields::{FieldEdit, parse_field, set_fields};
pub use filler::Filler;
pub(crate) use parsed::banc;
pub use placement::*;
pub use sizes::{LOOKED, LOOKS, Size, host, is_big, plain, resize_chests, shrunk, size_of};

/// The field naming what a placement drops.
pub const DROP_ACTOR: &Name = field::DROP_DROP_ACTOR;
/// The field naming the event its opening plays.
const GET_EVENT: &Name = field::GET_EVENT_NAME;
/// The field naming the item a [`Swap`] checks Link for.
pub const CHECK_ACTOR: &Name = field::DROP_CHECK_ACTOR;
/// The field naming what it drops once he has that.
pub const SUBSTITUTE: &Name = field::DROP_DROP_ACTOR_SUBSTITUTE;
/// The only chest whose params declare `CHECK_ACTOR` and `SUBSTITUTE`. Every
/// other chest ignores them. It's small: there's no big one.
const SUBSTITUTE_CHEST: &ActorName = actor::OBJ_T_BOX_A_06;
/// The small chest a `SUBSTITUTE_CHEST` is built on.
const PLAIN_CHEST: &ActorName = actor::OBJ_T_BOX_A_01;
const NO_BAKE: &str = "_NoBake";
/// The scrub that sells, and how each one's actor name starts.
const SCRUB: &ActorName = actor::ENEMY_SCRUB_BUSINESS;
/// The prefix every chest's actor name starts with.
pub const CHEST: &str = "Obj_TBox_";
/// What a chest placed with no `DROP_ACTOR` gives: seen live in Gerudo
/// Training Ground's lobby and hammer room (2026-11-25). Three such chests.
const BARE_CHEST_DROP: &ItemName = item::T_BOX_RUPEE_RED;
/// The ice-trap chest: it breathes ice on Link and breaks, never opening.
/// Placed with no `DROP_ACTOR`. Dealt, it becomes a plain chest.
pub const TRAP_CHEST: &ActorName = actor::OBJ_T_BOX_A_04;

/// A placed actor that hands out an item, or a gift.
#[derive(Clone)]
pub struct ItemCheck {
    /// romfs-relative Banc file, or a gift's flow.
    pub file: String,
    /// The area it's placed in, or its giver stands in.
    pub area: AreaName,
    /// Placement hash, stable across the child and adult copies of a map.
    pub hash: u64,
    /// The placement itself, when it's a copy that counts as the check
    /// `hash` ([`Self::placement`]).
    pub copy: Option<u64>,
    /// The placed actor, e.g. a chest's actor, or a gift's giver.
    pub holder: String,
    /// The item it adds to the pool, e.g. the Kokiri Sword's actor: its drop, or
    /// its substitute when it checks for something else, as the Gerudo
    /// Training Ground's arrow chests do with a Red Rupee stand-in.
    pub item: ItemName,
    /// What chose `item`, when the game puts nothing the pool can hold here.
    pub filler: Option<Filler>,
    /// Event played on opening, when the holder names one.
    pub get_event: Option<String>,
    /// Dropped instead when Link already has `Drop__CheckActor`.
    pub substitute: Option<ItemName>,
    /// The flag the holder needs to exist at all, if any.
    pub presence: Option<Presence>,
    /// Whether a logic module makes the placement appear or watches it.
    pub watched: Watched,
    /// How the room of an enemy takes it away for good, if it does.
    pub cleared: Option<Cleared>,
    /// The dungeon room the placement names, if any: the room a hand key
    /// table counts by (`key_rooms`).
    pub room: Option<u32>,
}

impl ItemCheck {
    /// The placement that stands there, which the room rules are keyed by:
    /// the copy's own, else the check's.
    pub fn placement(&self) -> u64 {
        self.copy.unwrap_or(self.hash)
    }
}

/// A check an event hands out, rather than a placed actor.
pub fn event_check(
    file: String,
    area: &AreaName,
    hash: u64,
    holder: String,
    item: &ItemName,
) -> ItemCheck {
    ItemCheck {
        file,
        area: *area,
        hash,
        copy: None,
        holder,
        item: *item,
        filler: None,
        get_event: None,
        substitute: None,
        presence: None,
        watched: Watched::No,
        cleared: None,
        room: None,
    }
}

/// A plain chest holding `item`, as tests deal to.
#[cfg(any(test, feature = "fixture"))]
pub fn chest(hash: u64, item: &ItemName) -> ItemCheck {
    let holder = crate::known::actor::OBJ_T_BOX_A_02.to_string();
    event_check(
        "Banc/FakeArea/Map.bcett.byml.zs".into(),
        &AreaName::of("FakeArea"),
        hash,
        holder,
        item,
    )
}

/// Whether a logic module makes a placement appear or watches it, and so
/// whether the seed can place copies of it (`pickups::steps`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Watched {
    #[default]
    No,
    /// Only by quiet groups: each copy gets duplicates of them, which run
    /// it as the originals run the holder (`pickups::groups`).
    Quiet,
    /// By a group that writes or plays, which the seed can't run twice.
    Loud,
}

/// How a room takes one of its enemies away for good.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cleared {
    /// The flag that does, set once the fight is won.
    pub flag: String,
    /// The logic graph that hears the enemy die, the node it hears that
    /// from, and that node's output.
    pub graph: String,
    pub node: usize,
    pub output: String,
}

/// Whether `holder`, a placed actor's name, is a chest.
pub fn is_chest(holder: &str) -> bool {
    holder.starts_with(CHEST)
}

/// What placed `holder` drops when its params name nothing: a chest gives
/// [`BARE_CHEST_DROP`], anything else isn't a check.
fn bare_drop(holder: &str) -> Option<&'static str> {
    is_chest(holder).then(|| BARE_CHEST_DROP.get())
}

/// Every check a placed actor makes.
pub fn scan(romfs: &Romfs) -> Result<Vec<ItemCheck>> {
    Ok(scan_rooms(romfs)?.0)
}

/// [`scan`], and the room each placed scrub names, by its hash: a scrub
/// drops nothing, so its check is built from a table instead. Kept per
/// dump: a seed asks for every check more than once.
pub fn scan_rooms(romfs: &Romfs) -> Result<(Vec<ItemCheck>, HashMap<u64, u32>)> {
    static KEPT: PerDump<(Vec<ItemCheck>, HashMap<u64, u32>)> = PerDump::new();
    KEPT.get(romfs, || read_rooms(romfs))
}

/// [`scan_rooms`], read anew.
fn read_rooms(romfs: &Romfs) -> Result<(Vec<ItemCheck>, HashMap<u64, u32>)> {
    let mut out = Vec::new();
    let mut rooms = HashMap::new();
    for (file, doc) in bancs(romfs)? {
        let doc = doc?;
        for actor in actors(&doc.root)? {
            let Some(dynamic) = actor.as_map()?.get(DYNAMIC) else {
                continue;
            };
            let holder = str_field(actor, GYAML).unwrap_or_default();
            let Some(drop) = str_field(dynamic, DROP_ACTOR).or_else(|| bare_drop(holder)) else {
                let scrub = hash_of(actor).filter(|_| holder.starts_with(SCRUB.get()));
                if let (Some(hash), Some(room)) = (scrub, room_of(actor)) {
                    rooms.insert(hash, room);
                }
                continue;
            };
            let substitute = str_field(dynamic, SUBSTITUTE);
            let item = match (str_field(dynamic, CHECK_ACTOR), substitute) {
                (Some(check), Some(then)) if check != drop => then,
                _ => drop,
            };
            out.push(ItemCheck {
                file: file.clone(),
                area: AreaName::of(area_of(&file)),
                hash: hash_of(actor).context("actor without Hash")?,
                copy: None,
                holder: holder.to_owned(),
                item: ItemName::of(item),
                filler: None,
                get_event: str_field(dynamic, GET_EVENT).map(str::to_owned),
                substitute: substitute.map(ItemName::of),
                presence: presence_of(actor),
                watched: Watched::No,
                cleared: None,
                room: room_of(actor),
            });
        }
    }
    Ok((out, rooms))
}

/// Where trap chest `hash` is placed once dealt: a plain chest never opens
/// under a trap's own hash (`trap_chests`).
pub fn untrapped(hash: u64) -> u64 {
    copy_hash(hash, 1)
}

/// What a placed actor drops.
#[derive(Clone, Debug, PartialEq)]
pub struct Dropped {
    pub item: ItemName,
    pub swap: Option<Swap>,
}

/// Once Link has `check`, drop `then` instead.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swap {
    pub check: ItemName,
    pub then: ItemName,
}

impl From<ItemName> for Dropped {
    fn from(item: ItemName) -> Self {
        Self { item, swap: None }
    }
}

impl From<&ItemName> for Dropped {
    fn from(item: &ItemName) -> Self {
        Self::from(*item)
    }
}

/// The item the seed puts at `hash`, else `vanilla`.
pub fn item_at<'a>(
    drops: &'a HashMap<u64, Dropped>,
    hash: u64,
    vanilla: &'a ItemName,
) -> &'a ItemName {
    drops.get(&hash).map_or(vanilla, |d| &d.item)
}

/// Point each actor whose hash is in `drops` at its new item. A moved item
/// loses its event when `shows_off` says the event only poses with the old
/// one. A drop with a swap becomes a `SUBSTITUTE_CHEST`, and one without
/// loses any vanilla swap, its `SUBSTITUTE_CHEST` turning back into the
/// plain chest it's built on. Returns the hashes changed in this document.
pub fn set_drops(
    root: &mut Byml,
    drops: &HashMap<u64, Dropped>,
    mut shows_off: impl FnMut(&str) -> bool,
) -> Result<Vec<u64>> {
    let mut changed = Vec::new();
    for actor in actors_mut(root)? {
        let Some(hash) = hash_of(actor) else {
            continue;
        };
        let Some(Dropped { item, swap }) = drops.get(&hash) else {
            continue;
        };
        let gyaml = str_field(actor, GYAML).unwrap_or_default();
        let bake = if gyaml.ends_with(NO_BAKE) {
            NO_BAKE
        } else {
            ""
        };
        // Both swap for the plain chest when they hold an item of their own.
        let trap = gyaml == TRAP_CHEST.get();
        let guarded = gyaml.starts_with(SUBSTITUTE_CHEST.get()) || trap;
        let bare = bare_drop(gyaml).is_some();
        // A chest drops the get copy of an item its own actor can't turn.
        let dropped = if is_chest(gyaml) {
            crate::copies::chest_drop(item)
        } else {
            *item
        };
        let Some(dynamic) = actor.as_mut_map()?.get_mut(DYNAMIC) else {
            continue;
        };
        if str_field(dynamic, DROP_ACTOR).is_none() && !bare {
            continue;
        }
        let posed = str_field(dynamic, DROP_ACTOR) != Some(item.get())
            && str_field(dynamic, GET_EVENT).is_some_and(&mut shows_off);
        let dynamic = dynamic.as_mut_map()?;
        if posed {
            dynamic.remove(&**GET_EVENT);
        }
        dynamic.insert(DROP_ACTOR.get().into(), Byml::String(dropped.get().into()));
        let chest = match swap {
            Some(Swap { check, then }) => {
                dynamic.insert(CHECK_ACTOR.get().into(), Byml::String(check.get().into()));
                dynamic.insert(SUBSTITUTE.get().into(), Byml::String(then.get().into()));
                Some(SUBSTITUTE_CHEST)
            }
            None => {
                dynamic.remove(&**CHECK_ACTOR);
                dynamic.remove(&**SUBSTITUTE);
                guarded.then_some(PLAIN_CHEST)
            }
        };
        if let Some(chest) = chest {
            actor
                .as_mut_map()?
                .insert(GYAML.into(), format!("{chest}{bake}").into());
        }
        if trap {
            rehash(actor, untrapped(hash))?;
        }
        changed.push(hash);
    }
    Ok(changed)
}

/// Gate each placement in `gone` on its flag, so it's gone once the flag
/// is set. Returns the hashes changed in this document.
pub fn gone_once(root: &mut Byml, gone: &[(u64, String)]) -> Result<Vec<u64>> {
    let mut changed = Vec::new();
    for actor in actors_mut(root)? {
        let Some(hash) = hash_of(actor) else {
            continue;
        };
        for (_, flag) in gone.iter().filter(|g| g.0 == hash) {
            gate(actor, flag, true)?;
            changed.push(hash);
        }
    }
    Ok(changed)
}

/// Remove the drop of each actor whose hash is in `hashes`, so it drops
/// nothing. Returns the hashes changed in this document.
pub fn clear_drops(root: &mut Byml, hashes: &[u64]) -> Result<Vec<u64>> {
    clear_dynamic(root, |h| hashes.contains(h), DROP_ACTOR)
}

/// Remove the drop table of each actor whose hash is in `hashes`, so it
/// drops only its drop. Returns the hashes changed in this document.
pub fn clear_tables(root: &mut Byml, hashes: &HashSet<u64>) -> Result<Vec<u64>> {
    clear_dynamic(root, |h| hashes.contains(h), field::DROP_DROP_TABLE)
}

/// Remove `key` from the `Dynamic` of each actor whose hash is `of`.
/// Returns the hashes changed in this document.
fn clear_dynamic(root: &mut Byml, of: impl Fn(&u64) -> bool, key: &Name) -> Result<Vec<u64>> {
    let mut changed = Vec::new();
    for actor in actors_mut(root)? {
        let Some(hash) = hash_of(actor).filter(&of) else {
            continue;
        };
        let Some(dynamic) = actor.as_mut_map()?.get_mut(DYNAMIC) else {
            continue;
        };
        if dynamic.as_mut_map()?.remove(&**key).is_some() {
            changed.push(hash);
        }
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use oot_api::Check;

    use super::*;
    use crate::known::{actor, area};

    fn chest(item: &str, event: &str) -> Byml {
        chest_in(
            actor::OBJ_T_BOX_A_02_NO_BAKE,
            [(DROP_ACTOR, item), (GET_EVENT, event)],
        )
    }

    fn chest_in<const N: usize>(gyaml: &str, dynamic: [(&str, &str); N]) -> Byml {
        let dynamic = Byml::from_iter(dynamic.map(|(k, v)| (k, v.into())));
        let actor = Byml::from_iter([
            ("Hash", Byml::from(1u64)),
            (GYAML, gyaml.into()),
            (DYNAMIC, dynamic),
        ]);
        Byml::from_iter([("Actors", Byml::from(vec![actor]))])
    }

    /// The params of the first actor in `root`.
    fn params(root: &Byml) -> &Byml {
        &actors(root).unwrap()[0].as_map().unwrap()[DYNAMIC]
    }

    pub(super) fn gyamls(root: &Byml) -> Vec<&str> {
        actors(root)
            .unwrap()
            .iter()
            .filter_map(|a| str_field(a, GYAML))
            .collect()
    }

    #[test]
    fn a_banc_path_names_its_area_folder() {
        let rel = "Banc/FakeArea/FakeMap_Child_Static.bcett.byml.zs";
        assert_eq!(banc_area(rel), Some("FakeArea"));
        assert_eq!(area_of(rel), "FakeArea");
        assert!(is_child(rel));
        assert_eq!(banc_area("loose"), None);
        assert_eq!(area_of("loose"), "?");
    }

    #[test]
    fn a_cleared_drop_leaves_the_actor_dropping_nothing() {
        let mut root = chest("Item_A", "Flag");
        assert!(clear_drops(&mut root, &[2]).unwrap().is_empty());
        assert_eq!(clear_drops(&mut root, &[1]).unwrap(), [1]);
        let dynamic = params(&root);
        assert_eq!(str_field(dynamic, DROP_ACTOR), None);
        assert_eq!(str_field(dynamic, GET_EVENT), Some("Flag"));
        assert!(clear_drops(&mut root, &[1]).unwrap().is_empty());
    }

    fn event_after(item: &str, event: &str, new: &str) -> Option<String> {
        let new = ItemName::of(new);
        let mut root = chest(item, event);
        let drops = HashMap::from([(1, Dropped::from(new))]);
        assert_eq!(set_drops(&mut root, &drops, |e| e == "Pose").unwrap(), [1]);
        let dynamic = params(&root);
        assert_eq!(str_field(dynamic, DROP_ACTOR), Some(new.get()));
        str_field(dynamic, GET_EVENT).map(str::to_owned)
    }

    #[test]
    fn a_moved_item_loses_an_event_that_only_poses_with_the_old_one() {
        assert_eq!(event_after("Sword", "Pose", "Bomb"), None);
        assert_eq!(
            event_after("Sword", "Pose", "Sword").as_deref(),
            Some("Pose")
        );
        assert_eq!(
            event_after("Sword", "Flag", "Bomb").as_deref(),
            Some("Flag")
        );
    }

    #[test]
    fn a_chest_dealt_the_master_sword_drops_its_get_copy_and_a_pot_the_sword() {
        needs_names!();
        let sword = item::WEAPON_SWORD_MASTER;
        let dropped = |gyaml: &str| {
            let mut root = chest_in(gyaml, [(DROP_ACTOR, "Item_A")]);
            let drops = HashMap::from([(1, Dropped::from(sword))]);
            set_drops(&mut root, &drops, |_| false).unwrap();
            let dynamic = params(&root);
            str_field(dynamic, DROP_ACTOR).map(ItemName::of)
        };
        let get = Some(crate::copies::chest_drop(sword));
        assert_ne!(get, Some(*sword));
        assert_eq!(dropped(actor::OBJ_T_BOX_A_02_NO_BAKE), get);
        let pot = actor::OBJ_GORON_CITY_LARGE_POT_A_01;
        assert_eq!(dropped(pot), Some(*sword));
    }

    #[test]
    fn a_drop_with_a_swap_names_its_check_and_substitute_in_a_chest_that_reads_them() {
        needs_names!();
        let fields = |swap| {
            let mut root = chest("Item_A", "Flag");
            let drop = Dropped {
                item: ItemName::of("Item_B"),
                swap,
            };
            set_drops(&mut root, &HashMap::from([(1, drop)]), |_| false).unwrap();
            let actor = &actors(&root).unwrap()[0];
            let dynamic = params(&root);
            [
                (actor, GYAML),
                (dynamic, CHECK_ACTOR),
                (dynamic, SUBSTITUTE),
            ]
            .map(|(m, k)| str_field(m, k).map(str::to_owned))
        };
        assert_eq!(
            fields(None),
            [Some(actor::OBJ_T_BOX_A_02_NO_BAKE.to_string()), None, None]
        );
        let swap = Swap {
            check: ItemName::of("Item_D"),
            then: ItemName::of("Item_C"),
        };
        assert_eq!(
            fields(Some(swap)),
            [
                Some(actor::OBJ_T_BOX_A_06_NO_BAKE.to_string()),
                Some("Item_D".into()),
                Some("Item_C".into())
            ]
        );
    }

    #[test]
    fn a_drop_without_a_swap_clears_a_vanilla_one() {
        needs_names!();
        let mut root = chest_in(
            actor::OBJ_T_BOX_A_06_NO_BAKE,
            [
                (DROP_ACTOR, "Item_A"),
                (CHECK_ACTOR, "Item_A"),
                (SUBSTITUTE, "Item_B"),
            ],
        );
        let drops = HashMap::from([(1, Dropped::from(ItemName::of("Item_C")))]);
        set_drops(&mut root, &drops, |_| false).unwrap();
        let dynamic = params(&root);
        assert_eq!(gyamls(&root), [actor::OBJ_T_BOX_A_01_NO_BAKE]);
        assert_eq!(
            [DROP_ACTOR, CHECK_ACTOR, SUBSTITUTE].map(|k| str_field(dynamic, k)),
            [Some("Item_C"), None, None]
        );
    }

    #[test]
    fn a_chest_placed_without_a_drop_takes_one_and_a_trap_chest_turns_plain_elsewhere() {
        needs_names!();
        let drops = HashMap::from([(1, Dropped::from(ItemName::of("Item_A")))]);
        let set = |gyaml| {
            let mut root = chest_in(gyaml, [("DefaultDungeonRoomIndex", "0")]);
            let changed = set_drops(&mut root, &drops, |_| false).unwrap();
            let actor = &actors(&root).unwrap()[0];
            let drop = str_field(params(&root), DROP_ACTOR).map(str::to_owned);
            (changed, drop, gyamls(&root).concat(), hash_of(actor))
        };
        let plain = |hash| {
            let item = Some("Item_A".into());
            (vec![1], item, actor::OBJ_T_BOX_A_01.to_string(), Some(hash))
        };
        assert_eq!(set(actor::OBJ_T_BOX_A_01), plain(1));
        // A trap chest's own hash never opens: it moves to a fresh one.
        let fresh = untrapped(1);
        assert_eq!(set(actor::OBJ_T_BOX_A_04), plain(fresh));
    }

    #[test]
    fn a_chest_guarding_its_drop_pools_the_substitute() {
        let areas = [area::GERUDO_TRAINING_GROUND, area::BOTTOM_OF_THE_WELL];
        let Some((_dir, romfs)) = crate::game::dev_dump_maps("guarded-chests", &areas) else {
            return;
        };
        let checks = scan(&romfs).unwrap();
        let gerudo = checks
            .iter()
            .find(|c| c.hash == Check::GerudoTrainingGroundMazeRightSideChest);
        assert_eq!(gerudo.unwrap().item, item::T_BOX_ARROW_BUNDLE_SMALL);
        let shield = checks
            .iter()
            .find(|c| c.hash == Check::BotWB1FireKeeseChest);
        assert_eq!(shield.unwrap().item, item::T_BOX_SHIELD_DEKU);
    }

    #[test]
    fn chests_placed_without_a_drop_are_checks_with_a_red_rupee() {
        let areas = [area::GERUDO_TRAINING_GROUND, area::FOREST_TEMPLE];
        let Some((_dir, romfs)) = crate::game::dev_dump_maps("bare-chests", &areas) else {
            return;
        };
        let checks = scan(&romfs).unwrap();
        let item = |hash| checks.iter().find(|c| c.hash == hash).map(|c| c.item);
        let red = Some(*item::T_BOX_RUPEE_RED);
        // Gerudo Training Ground's lobby left chest and the Forest Temple's
        // falling ceiling room chest.
        assert_eq!(
            [
                Check::GerudoTrainingGroundLobbyLeftChest,
                Check::ForestTemple1FFallingCeilingRoomChest
            ]
            .map(|p| p.hash())
            .map(item),
            [red, red]
        );
        // The hammer room's clear chest gives arrows once Link has a bow.
        assert_eq!(
            item(Check::GerudoTrainingGroundHammerRoomClearChest.hash()),
            Some(*item::T_BOX_ARROW_BUNDLE_MEDIUM)
        );
        // Its ice-trap chest: the break drops a rupee.
        let traps = checks
            .iter()
            .filter(|c| c.holder == **actor::OBJ_T_BOX_A_04);
        assert_eq!(
            traps.map(|c| c.item).collect::<Vec<_>>(),
            [*item::T_BOX_RUPEE_RED]
        );
    }
}
