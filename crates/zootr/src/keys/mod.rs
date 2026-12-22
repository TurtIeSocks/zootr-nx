//! Keys Link starts with, so the chests that held them become checks. A
//! small-key door spends its dungeon's counter and a boss door reads its
//! boss key flag, so a new game that fills both opens every door.

use std::sync::LazyLock;

use anyhow::{Context, Result};
use oot_api::Check;

use crate::checks::ItemCheck;
use crate::known::{Name, actor, flag, flow, item, map};
use crate::map_copies;
use crate::names::Names;
use crate::rng::Rng;
use crate::rules::{Ctx, Need};
use crate::settings::{BossKeys, DungeonKeys, FortressKeys, Id, Setting};
use crate::{key_rooms, key_tints};

pub mod doors;
mod modes;
pub mod worst;
pub use modes::{KeyMode, KeyModes};

pub const SMALL: &Name = item::DUNGEON_SMALL_KEY;
pub const BOSS: &Name = item::DUNGEON_BOSS_KEY;
/// What a key chest brings to the pool: the key itself stays out of it.
pub const INSTEAD: &Name = actor::T_BOX_RUPEE_RED;

/// A place that counts keys, as its `DungeonInfo` member and Banc folder
/// name: how many small keys it has, which is how many small-key doors,
/// and the boss room its boss key opens, if it has one.
pub struct Dungeon {
    pub name: &'static Name,
    pub keys: u32,
    pub boss_room: Option<&'static Name>,
}

impl Dungeon {
    const fn new(name: &'static Name, keys: u32, boss_room: Option<&'static Name>) -> Self {
        Dungeon {
            name,
            keys,
            boss_room,
        }
    }
}

/// Each dungeon with keys.
pub const DUNGEONS: [Dungeon; 8] = [
    Dungeon::new(flow::BOTTOM_OF_THE_WELL, 2, None),
    Dungeon::new(flag::FOREST_TEMPLE, 5, Some(map::PHANTOM_GANON_STAGE)),
    Dungeon::new(flag::FIRE_TEMPLE, 8, Some(map::VOLVAGIA_STAGE)),
    Dungeon::new(flag::WATER_TEMPLE, 4, Some(map::MORPHA_STAGE)),
    Dungeon::new(flag::SHADOW_TEMPLE, 5, Some(map::BONGO_BONGO_STAGE)),
    Dungeon::new(flag::SPIRIT_TEMPLE, 5, Some(map::TWINROVA_STAGE)),
    Dungeon::new(flag::GERUDO_TRAINING_GROUND, 9, None),
    Dungeon::new(flag::INSIDE_GANON_CASTLE, 1, Some(map::GANONDORF_STAGE)),
];

/// Dungeon `n` of [`DUNGEONS`], counting from 1.
pub fn dungeon(n: usize) -> &'static Dungeon {
    // Through a const reference, which is 'static, since indexing the
    // const itself would borrow a temporary.
    const ALL: &[Dungeon] = &DUNGEONS;
    &ALL[n - 1]
}

/// How many small key copies Keysanity deals dungeon `n`: one for each of
/// its keys, the chests' and the two lying in the open (Bottom of the
/// Well's and the Shadow Temple's), and logic asks for them all.
pub(crate) fn copies_of(n: usize) -> u32 {
    dungeon(n).keys
}

/// The dungeon whose maps `rel`, a Banc file, is under, by its number in
/// [`DUNGEONS`], counting from 1.
pub fn dungeon_of(rel: &str) -> Option<usize> {
    dungeon_in(rel.strip_prefix("Banc/")?.split('/').next()?)
}

/// The dungeon `area`, a Banc folder, is, by its number in [`DUNGEONS`].
pub fn dungeon_in(area: &str) -> Option<usize> {
    DUNGEONS.iter().position(|d| d.name == area).map(|i| i + 1)
}

/// The two keys lying in the open, by placement, and the Bool their
/// room's logic module sets once Link takes what lies there. The module
/// deletes the spot's actor once it's set, whatever the seed put there.
pub const LOOSE: [(Check, &Name); 2] = [
    (
        Check::BotWB1FreestandingKey,
        flag::BOTTOM_OF_THE_WELL_LEVEL_ROOM_03_GET_SMALL_KEY,
    ),
    (
        Check::ShadowTempleB3FreestandingKey,
        flag::SHADOW_TEMPLE_LEVEL_ROOM_13_GET_KEY,
    ),
];

/// The Bool set once the loose key spot placed as `hash` is taken.
pub fn loose_taken(hash: u64) -> Option<&'static str> {
    LOOSE.iter().find(|(h, _)| *h == hash).map(|(_, f)| f.get())
}

/// Whether dungeon `n` has a boss key.
pub fn has_boss(n: usize) -> bool {
    dungeon(n).boss_room.is_some()
}

/// Whether dungeon `n`'s boss key goes with its small keys (`keys`)
/// rather than `boss-keys`: Ganon's Castle's, until it has a setting of
/// its own.
fn boss_with_smalls(n: usize) -> bool {
    *dungeon(n).name == *flag::INSIDE_GANON_CASTLE
}

/// Where dungeon `n`'s boss key is, with small keys as `keys` says and
/// the temples' boss keys as `bosses` does. `None`: a goal gives it
/// (Ganon's Castle's, `ganons-boss-key`), so it's out of the pool and its
/// chest is a check.
fn boss_of(n: usize, keys: DungeonKeys, bosses: BossKeys, ganon_goal: bool) -> Option<BossKeys> {
    match boss_with_smalls(n) {
        true if ganon_goal => None,
        true => Some(BossKeys::following(keys)),
        false => Some(bosses),
    }
}

/// Ganon's Castle's number in [`DUNGEONS`], whose boss key can come from
/// a goal.
pub fn castle() -> usize {
    dungeon_in(flag::INSIDE_GANON_CASTLE.get()).expect("Ganon's Castle has keys")
}

/// Whether the boss key chest in `area`, a dungeon's Banc folder, goes
/// with the small keys' setting rather than `boss-keys`.
pub fn boss_chest_with_smalls(area: &str) -> bool {
    dungeon_in(area).is_some_and(boss_with_smalls)
}

/// The dungeons `listed` by their names, as [`KeyModes::rings`] lists them
/// in a seed's report, `area` naming each.
pub fn ringed(listed: &[String], area: impl Fn(&str) -> String) -> Vec<&'static Name> {
    (DUNGEONS.iter())
        .filter(|d| listed.contains(&area(d.name.get())))
        .map(|d| d.name)
        .collect()
}

/// Whether `item` is a ring, small key or boss key copy, the Fortress key
/// copy, a map or compass copy, or a silver rupee or pouch copy, which the
/// hook credits as Link gets it.
pub fn is_shuffled(item: &str) -> bool {
    crate::silver::is_copy(item)
        || RINGS.iter().any(|s| s == item)
        || BOSSES.iter().any(|s| s == item)
        || item == key_tints::fortress()
        || map_copies::is_copy(item)
}

/// Each dungeon's ring copy and boss key copy, by its number less one.
static RINGS: LazyLock<Vec<String>> =
    LazyLock::new(|| (1..=DUNGEONS.len()).map(key_tints::ring).collect());
static BOSSES: LazyLock<Vec<String>> =
    LazyLock::new(|| (1..=DUNGEONS.len()).map(key_tints::boss).collect());

/// What `check` gives logic when it keeps its vanilla item: a dungeon key
/// counts as its dungeon's copy, the item the key needs ask for.
pub fn held(check: &ItemCheck) -> &str {
    let copies: &[String] = match check.item.as_str() {
        i if i == SMALL => &RINGS,
        i if i == BOSS => &BOSSES,
        i => return i,
    };
    match dungeon_in(&check.area) {
        Some(n) => &copies[n - 1],
        None => &check.item,
    }
}

/// With Keysanity, every small key copy, one for each key chest, and
/// every boss key. `fill::start` hands these over with keys from the start.
pub static SINGLES: LazyLock<Vec<&'static str>> =
    LazyLock::new(|| KeyModes::roll(DungeonKeys::Singles, 0).dealt());

/// The Fortress key copy, as a ring or a single key.
static FORTRESS_COPY: LazyLock<String> = LazyLock::new(key_tints::fortress);

/// Each copy `modes` deals, the dungeons' and the Fortress's, takes the
/// place of a key chest's or a thief's Red Rupee, but for those `placed`
/// already holds. With nothing left to deal (an AP seed fixes every
/// check), the copies not placed here went to other worlds.
pub fn deal_copies(items: &mut [&str], modes: &KeyModes, placed: &[&str]) -> Result<()> {
    if items.is_empty() {
        return Ok(());
    }
    let keys = modes.dealt().into_iter().chain(modes.fortress_dealt());
    swap_in(items, keys, placed, "key chests for the dungeons' keys")
}

/// Each of `copies` takes the place of one of `items`' Red Rupees
/// (`INSTEAD`), but for those `placed` already holds. `what` names the
/// checks that brought the rupees, for the error when too few did.
pub fn swap_in(
    items: &mut [&str],
    copies: impl IntoIterator<Item = &'static str>,
    placed: &[&str],
    what: &str,
) -> Result<()> {
    let mut placed = placed.to_vec();
    for copy in copies {
        if let Some(i) = placed.iter().position(|p| *p == copy) {
            placed.swap_remove(i);
            continue;
        }
        let rupee = items.iter().position(|i| *INSTEAD == **i);
        let rupee = rupee.with_context(|| format!("too few {what}"))?;
        items[rupee] = copy;
    }
    Ok(())
}

/// A `keys:<dungeon>:<n>` word's dungeon, by its number in [`DUNGEONS`],
/// and its count, from what follows `keys:`: the dungeon's area folder
/// (`gerudo-training-ground`) and how many of its small keys.
pub(crate) fn word(rest: &str) -> Result<(usize, u32)> {
    let (folder, count) = (rest.rsplit_once(':'))
        .with_context(|| format!("`keys:{rest}` isn't `keys:<dungeon>:<n>`"))?;
    let node = crate::rules::vocab::node(folder)?;
    let n = dungeon_in(&node).with_context(|| format!("no dungeon with keys is `{folder}`"))?;
    let count: u32 = (count.parse()).with_context(|| format!("`{count}` isn't a key count"))?;
    let all = copies_of(n);
    anyhow::ensure!(count <= all, "`keys:{rest}`: {count} of {all} keys");
    Ok((n, count))
}

/// `count` of dungeon `n`'s small keys as its mode deals them: its ring,
/// or that many copies. Nothing for none. With keys from the start, Link
/// starts with every copy ([`crate::fill::start`]), so the need is met.
/// With Keys left open, each value's ask behind its word ([`Ctx::each_open`]),
/// and under Mixed each of the dungeon's modes behind its part's word. In
/// their chests, less any a door the new game opens saves ([`doors::spent`]).
pub(crate) fn smalls(n: usize, count: u32, ctx: &Ctx) -> Option<Need> {
    if count == 0 {
        return None;
    }
    let own = || match ctx.keys.setting() {
        DungeonKeys::Vanilla => in_chests(n, count, ctx),
        _ => rings_of(n, ctx.keys.mode(n).count(count)),
    };
    let mode = |mode: KeyMode| rings_of(n, mode.count(count));
    let ask = |keys| match keys {
        DungeonKeys::Vanilla => in_chests(n, count, ctx),
        DungeonKeys::Rings => rings_of(n, 1),
        DungeonKeys::Mixed => (ctx.each_open(Id::Part(Setting::Keys, n), mode)).unwrap_or_else(own),
        _ => rings_of(n, count),
    };
    Some(ctx.each_open(Setting::Keys, ask).unwrap_or_else(own))
}

/// `count` of dungeon `n`'s keys left in their chests, less any a door
/// the new game opens saves: it does with chests shuffled
/// ([`doors::opened`]), and a player's choice where the toggle is open.
fn in_chests(n: usize, count: u32, ctx: &Ctx) -> Need {
    let saved = rings_of(n, count - doors::spent(n));
    match (doors::spent(n), ctx.setting(Setting::Chests)) {
        (0, _) | (_, Need::Never) => rings_of(n, count),
        (_, Need::Always) => saved,
        (_, open) => Need::Any(vec![Need::All(vec![open, saved]), rings_of(n, count)]),
    }
}

/// `count` of dungeon `n`'s ring copy.
fn rings_of(n: usize, count: u32) -> Need {
    Need::Items {
        actors: vec![key_tints::ring(n)],
        count,
    }
}

/// With keys dealt as copies or left in their chests, what logic adds to
/// `check`: the small keys its room needs in the worst order Link could
/// spend them, or all its dungeon's where `key_rooms` has no count for it.
/// A chest keeping its vanilla small key there asks for none, or it would
/// wait on itself: the checks past its doors ask for every key, so for
/// every key chest's route.
pub fn dungeon_need(check: &ItemCheck, ctx: &Ctx) -> Option<Need> {
    if keeps_own_key(check, ctx) && !key_rooms::by_room(check) {
        return None;
    }
    let (n, count) = key_rooms::count(check)?;
    smalls(n, count, ctx)
}

/// Whether `check` is a chest keeping its vanilla small key, which asks
/// for no small keys, or it would wait on itself.
pub fn keeps_own_key(check: &ItemCheck, ctx: &Ctx) -> bool {
    ctx.keys.setting() == DungeonKeys::Vanilla && check.item == SMALL
}

/// The dungeon whose boss room `room` is, by its number in [`DUNGEONS`].
pub fn boss_room_of(room: &str) -> Option<usize> {
    let at = DUNGEONS
        .iter()
        .position(|d| d.boss_room.is_some_and(|r| *r == *room));
    at.map(|i| i + 1)
}

/// The way into dungeon `n`'s boss room: its boss key, and `small`, the
/// small keys its rule asks.
pub fn boss_door(key: Need, small: Option<Need>) -> Need {
    Need::All([Some(key), small].into_iter().flatten().collect())
}

/// With keys dealt as copies or left in their chests, what logic adds to
/// the way into `room`, a boss room, where its dungeon has no derived key
/// rules: its boss key and every small key.
pub fn boss_door_need(room: &str, ctx: &Ctx) -> Option<Need> {
    let n = boss_room_of(room)?;
    Some(boss_door(boss_key(n), smalls(n, copies_of(n), ctx)))
}

/// Dungeon `n`'s boss key copy, held.
pub fn boss_key(n: usize) -> Need {
    holds(key_tints::boss(n))
}

/// A ring's, small key's or boss key copy's name, after its dungeon's:
/// `area` names one by its id. The ring copy is a single small key where
/// its dungeon's keys come one at a time.
pub fn copy_name(actor: &str, area: impl Fn(&str) -> String, modes: &KeyModes) -> Option<String> {
    if let Some(name) = map_copies::copy_name(actor, &area) {
        return Some(name);
    }
    if let Some(name) = crate::silver::items::english_name(actor) {
        return Some(name);
    }
    let (dungeon, english) = key_tints::english_name(actor, modes)?;
    Some(english.replace("{}", &area(dungeon.name)))
}

/// `actor`'s name: a key's or another dungeon item's copy by its dungeon
/// ([`copy_name`]), any other item as the game's text has it.
pub fn name_of(names: &Names, actor: &str, modes: &KeyModes) -> String {
    copy_name(actor, |id| names.area(id), modes).unwrap_or_else(|| names.item(actor))
}

fn holds(actor: String) -> Need {
    Need::Items {
        actors: vec![actor],
        count: 1,
    }
}

/// The Gerudo Fortress's keys, one for each thief, each its own actor.
pub const FORTRESS_KEY: &str = "Obj_Dungeon_SmallKey_GerudoFortress_";

/// Whether `item` is a dungeon's small or boss key.
pub fn is_dungeon_key(item: &str) -> bool {
    item == SMALL || item == BOSS
}

/// Whether `item` is a boss key, a dungeon's copy of one included.
pub fn is_boss(item: &str) -> bool {
    item == BOSS || (1..=DUNGEONS.len()).any(|n| key_tints::boss(n) == item)
}

/// Whether `item` is a small key of any kind: a dungeon's, the Gerudo
/// Fortress's, or a key ring or key copy.
pub fn is_small(item: &str) -> bool {
    item == SMALL
        || item.starts_with(FORTRESS_KEY)
        || item == key_tints::fortress()
        || (1..=DUNGEONS.len()).any(|n| key_tints::ring(n) == item)
}

/// Whether `item` is any key a new game can start with.
pub fn is_key(item: &str) -> bool {
    is_dungeon_key(item) || item.starts_with(FORTRESS_KEY)
}

/// What `check` brings to the pool: its item, `INSTEAD` for a key or a
/// silver rupee, or for a map or compass its dungeon's copy.
pub fn pooled(check: &ItemCheck) -> &str {
    match is_key(&check.item) || crate::silver::is_copy(&check.item) {
        true => INSTEAD,
        false => map_copies::pooled(check).unwrap_or(&check.item),
    }
}

/// The Gerudo Fortress counts keys like a dungeon, one for each thief.
pub const FORTRESS: Dungeon = Dungeon::new(flag::GERUDO_FORTRESS, 4, None);
/// The Fortress's number after [`DUNGEONS`], as [`KeyModes::mode`] and the
/// key models count it.
pub const FORTRESS_N: usize = DUNGEONS.len() + 1;

/// The dungeon table's fields for a held boss key, map and compass. The
/// dump keeps them only as hashes, so they're spelled out here.
pub(crate) const IS_GET_BOSS_KEY: &str = "IsGetBossKey";
pub const IS_GET_MAP: &str = "IsGetMap";
/// On once Link has found one of a dungeon's small keys: the HUD draws
/// its count only then (live, 2026-12-14).
pub(crate) const IS_GET_SMALL_KEY_ONCE: &str = "IsGetSmallKeyOnce";
pub(crate) const IS_GET_COMPASS: &str = "IsGetCompass";

/// The save's `field` of `dungeon`, its member of the dungeon table.
pub fn dungeon_flag(dungeon: &str, field: &str) -> String {
    format!("{}.{dungeon}.{field}", flag::DUNGEON_INFO)
}

/// The Bool `dungeon`'s boss key sets.
pub fn boss_flag(dungeon: &Name) -> String {
    dungeon_flag(dungeon, IS_GET_BOSS_KEY)
}

/// The Int counting `dungeon`'s small keys.
pub fn small_flag(dungeon: &Name) -> String {
    dungeon_flag(dungeon, flag::SMALL_KEY_NUM)
}

/// The value that says Link holds key copy `item`: its dungeon's small
/// key counter for a ring, its boss key flag for a boss key's copy.
pub fn copy_flag(item: &str) -> Option<String> {
    (DUNGEONS.iter().enumerate()).find_map(|(i, d)| {
        let n = i + 1;
        let small = key_tints::ring(n) == item;
        (small || key_tints::boss(n) == item).then(|| {
            if small {
                small_flag(d.name)
            } else {
                boss_flag(d.name)
            }
        })
    })
}

/// The new-game defaults that fill every dungeon's counter with `keys`
/// from the start, set each boss key flag held from the start (not Ganon's
/// Castle's with `ganon_goal`), and fill the Fortress's counter with
/// `fortress` keys, one for each cell left jailed.
pub fn defaults(
    keys: DungeonKeys,
    bosses: BossKeys,
    fortress: usize,
    ganon_goal: bool,
) -> Vec<String> {
    let mut edits = Vec::new();
    for (i, d) in DUNGEONS.iter().enumerate() {
        if keys == DungeonKeys::Start {
            edits.push(format!("{}={}", small_flag(d.name), d.keys));
        }
        if has_boss(i + 1) && boss_of(i + 1, keys, bosses, ganon_goal) == Some(BossKeys::Start) {
            edits.push(format!("{}=true", boss_flag(d.name)));
        }
    }
    if fortress > 0 {
        edits.push(format!("{}={fortress}", small_flag(FORTRESS.name)));
    }
    edits
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamedata::GameData;
    use crate::known::{actor, flag, flow, item, map};
    use crate::presets;
    use crate::settings::Words;

    #[test]
    fn ringed_finds_the_dungeons_a_report_names() {
        let area = |id: &str| format!("The {id}");
        let listed = [area(flag::FIRE_TEMPLE.get()), "Somewhere Fake".into()];
        assert_eq!(ringed(&listed, area), [flag::FIRE_TEMPLE]);
    }

    #[test]
    fn the_defaults_name_each_dungeon_with_its_count() {
        let edits = defaults(DungeonKeys::Start, BossKeys::Start, 0, false);
        assert_eq!(edits.len(), 8 + 6);
        for line in [
            &format!("{}=5", small_flag(flag::FOREST_TEMPLE)),
            &format!("{}=true", boss_flag(flag::FOREST_TEMPLE)),
            &format!("{}=1", small_flag(flag::INSIDE_GANON_CASTLE)),
            &format!("{}=true", boss_flag(flag::INSIDE_GANON_CASTLE)),
            &format!("{}=9", small_flag(flag::GERUDO_TRAINING_GROUND)),
        ] {
            assert!(edits.contains(&line.to_owned()), "{line}");
        }
        assert!(
            !edits
                .iter()
                .any(|e| e.contains(&format!("{}.IsGet", flow::BOTTOM_OF_THE_WELL)))
        );
        assert!(!edits.iter().any(|e| e.contains("Fortress")));
        assert_eq!(
            defaults(DungeonKeys::Vanilla, BossKeys::Vanilla, 4, false),
            [format!("{}=4", small_flag(flag::GERUDO_FORTRESS))]
        );
        assert!(defaults(DungeonKeys::Vanilla, BossKeys::Vanilla, 0, false).is_empty());
    }

    #[test]
    fn each_boss_key_starts_held_by_its_own_setting() {
        let is_boss = |e: &String| e.contains(IS_GET_BOSS_KEY);
        let castle = format!("{}=true", boss_flag(flag::INSIDE_GANON_CASTLE));
        // Small keys from the start bring Ganon's Castle's boss key alone.
        let smalls = defaults(DungeonKeys::Start, BossKeys::Vanilla, 0, false);
        assert_eq!(
            smalls.iter().filter(|e| is_boss(e)).collect::<Vec<_>>(),
            [&castle]
        );
        assert_eq!(smalls.len(), 8 + 1);
        // The temples' boss keys from the start fill no counter.
        let bosses = defaults(DungeonKeys::Vanilla, BossKeys::Start, 0, false);
        assert_eq!(bosses.len(), 5);
        assert!(bosses.iter().all(is_boss) && !bosses.contains(&castle));
    }

    #[test]
    fn each_ring_and_boss_key_takes_a_red_rupee_s_place() {
        needs_names!();
        let red = INSTEAD.get();
        let dealt = KeyModes::fixed(DungeonKeys::Rings).dealt();
        let mut items = vec![red; dealt.len() + 1];
        items.push(item::HOOKSHOT.get());
        deal_copies(&mut items, &KeyModes::fixed(DungeonKeys::Rings), &[]).unwrap();
        assert_eq!(items.iter().filter(|i| **i == red).count(), 1);
        assert!(dealt.iter().all(|k| items.contains(k)));
        assert_eq!(dealt.len(), DUNGEONS.len() + 6);
        assert!(deal_copies(&mut [red; 3], &KeyModes::fixed(DungeonKeys::Rings), &[]).is_err());
    }

    #[test]
    fn keysanity_deals_a_copy_for_every_key_chest() {
        needs_names!();
        let red = INSTEAD.get();
        // The 37 small key chests, the 2 loose keys and the 6 boss key chests.
        assert_eq!(SINGLES.len(), 39 + 6);
        let mut items = vec![red; SINGLES.len()];
        deal_copies(&mut items, &KeyModes::fixed(DungeonKeys::Singles), &[]).unwrap();
        assert!(!items.contains(&red));
        let forest = DUNGEONS
            .iter()
            .position(|d| d.name == flag::FOREST_TEMPLE)
            .unwrap();
        let ring = key_tints::ring(forest + 1);
        let held = items.iter().filter(|i| **i == ring).count() as u32;
        assert_eq!(held, copies_of(forest + 1));
        let mut start = vec![red; 2];
        deal_copies(&mut start, &KeyModes::fixed(DungeonKeys::Start), &[]).unwrap();
        assert_eq!(start, [red; 2]);
    }

    #[test]
    fn loose_keys_are_the_two_lying_and_tick_by_what_their_module_sets() {
        needs_names!();
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let found = crate::pickups::LOOSE_KEYS.checks(&romfs).unwrap();
        let found: std::collections::BTreeSet<u64> = found.iter().map(|c| c.hash).collect();
        let listed = LOOSE.iter().map(|l| l.0.hash()).collect();
        assert_eq!(found, listed);
        let creators = crate::gates::creators(&romfs).unwrap();
        for (hash, taken) in LOOSE {
            let module = creators.iter().find(|c| c.hash == hash).unwrap();
            let rel = format!("Logic/{}.ainb", module.graph);
            let patch = ounce_formats::ainb::Patch::new(romfs.read(&rel).unwrap()).unwrap();
            let sets = patch.graph().nodes.iter().any(|n| {
                n.name == crate::known::field::TRIGGER_GAME_DATA_SET_BOOL_TRUE.get()
                    && n.str(crate::known::field::GAME_DATA_NAME_BOOL) == Some(taken.get())
            });
            assert!(sets, "{} never sets {}", module.graph, taken.get());
            assert_eq!(loose_taken(hash.hash()), Some(taken.get()));
        }
    }

    /// The dungeons' modes with the Fortress keys dealt as `keys`, for
    /// `jailed` cells.
    fn fortress(keys: FortressKeys, jailed: usize) -> KeyModes {
        KeyModes::fixed(DungeonKeys::Vanilla).with_fortress(keys, jailed, 0)
    }

    #[test]
    fn copies_placed_in_other_worlds_leave_nothing_to_deal() {
        needs_names!();
        // An AP seed fixes every check: the copies it put elsewhere aren't
        // among this world's placements, and no item is left to swap.
        let copy = key_tints::fortress();
        let placed = [copy.as_str()];
        deal_copies(&mut [], &fortress(FortressKeys::Singles, 4), &placed).unwrap();
        let modes =
            KeyModes::fixed(DungeonKeys::Singles).with_fortress(FortressKeys::Singles, 4, 0);
        deal_copies(&mut [], &modes, &[]).unwrap();
    }

    #[test]
    fn the_fortress_deals_a_copy_for_every_jailed_cell_or_one_ring() {
        needs_names!();
        let red = INSTEAD.get();
        let copy = key_tints::fortress();
        let dealt = |modes: KeyModes, placed: &[&str]| {
            let mut items = vec![red; 5];
            deal_copies(&mut items, &modes, placed).unwrap();
            items.iter().filter(|i| **i == copy).count()
        };
        assert_eq!(dealt(fortress(FortressKeys::Singles, 4), &[]), 4);
        assert_eq!(dealt(fortress(FortressKeys::Singles, 1), &[]), 1);
        assert_eq!(dealt(fortress(FortressKeys::Singles, 0), &[]), 0);
        assert_eq!(dealt(fortress(FortressKeys::Rings, 4), &[]), 1);
        assert_eq!(dealt(fortress(FortressKeys::Rings, 1), &[]), 1);
        assert_eq!(dealt(fortress(FortressKeys::Start, 4), &[]), 0);
        assert_eq!(dealt(fortress(FortressKeys::Vanilla, 4), &[]), 0);
        // A copy placed by hand is one of them.
        assert_eq!(
            dealt(fortress(FortressKeys::Singles, 4), &[copy.as_str()]),
            3
        );
        assert!(is_shuffled(&copy));
        let area = |id: &str| format!("<{id}>");
        let name = copy_name(&copy, area, &fortress(FortressKeys::Singles, 4));
        assert_eq!(name, Some(format!("<{}> Small Key", FORTRESS.name)));
    }

    #[test]
    fn each_dungeon_s_key_checks_match_its_copies() {
        needs_names!();
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut checks = crate::roster::all(&romfs).unwrap();
        checks.extend(crate::pickups::LOOSE_KEYS.checks(&romfs).unwrap());
        let mut seen = std::collections::HashSet::new();
        let mut counts = [0u32; 8];
        for c in checks.iter().filter(|c| c.item == SMALL.get()) {
            if let Some(n) = dungeon_of(&c.file).filter(|_| seen.insert(c.hash)) {
                counts[n - 1] += 1;
            }
        }
        assert_eq!(counts, std::array::from_fn(|i| copies_of(i + 1)));
    }

    #[test]
    fn logic_asks_a_dungeon_s_checks_for_its_ring_and_its_boss_door_for_both() {
        needs_names!();
        let at = |file: String| ItemCheck {
            area: crate::checks::area_of(&file).into(),
            file,
            ..crate::narrowing::tests::chest(1, "Fake_Item")
        };
        let forest = at(format!("Banc/{}/Fake.bcett.byml.zs", flag::FOREST_TEMPLE));
        let n = dungeon_of(&forest.file).unwrap();
        let ctx = |keys, open: &[DungeonKeys]| Ctx {
            keys: KeyModes::fixed(keys),
            open: Words::of(open.iter().copied()),
            ..Ctx::for_checks()
        };
        let rings = ctx(DungeonKeys::Rings, &[]);
        let need = dungeon_need(&forest, &rings).unwrap().to_string();
        assert_eq!(need, key_tints::ring(n));
        assert!(dungeon_need(&at("Banc/FakeField/Fake.bcett.byml.zs".into()), &rings).is_none());
        // Keys from the start ask what Singles does: Link starts with them.
        let need = |keys| dungeon_need(&forest, &ctx(keys, &[])).map(|n| n.to_string());
        assert_eq!(need(DungeonKeys::Start), need(DungeonKeys::Singles));
        let door = |keys, open| boss_door_need(map::PHANTOM_GANON_STAGE, &ctx(keys, open));
        let ring_door = door(DungeonKeys::Rings, &[]).unwrap().to_string();
        assert!(ring_door.contains(&key_tints::boss(n)) && ring_door.contains(&key_tints::ring(n)));
        assert!(boss_door_need(map::GOHMA_STAGE, &ctx(DungeonKeys::Rings, &[])).is_none());
        // Key rings left open: the same door and the same check whichever
        // the seed deals, one ring behind its word or every key.
        let each = [
            DungeonKeys::Vanilla,
            DungeonKeys::Rings,
            DungeonKeys::Singles,
        ];
        let left = [DungeonKeys::Rings, DungeonKeys::Singles];
        let open = each.map(|keys| door(keys, &left));
        assert!(open.iter().all(|d| *d == open[0]));
        assert!(
            open[0]
                .as_ref()
                .unwrap()
                .to_string()
                .contains(&*DungeonKeys::Rings.at().word())
        );
        let check = each.map(|keys| dungeon_need(&forest, &ctx(keys, &left)));
        assert!(check.iter().all(|c| *c == check[0]));
        let ring = Need::All(vec![
            Need::Setting(DungeonKeys::Rings.at().to_string()),
            rings_of(n, 1),
        ]);
        let Some(Need::Any(forms)) = &check[0] else {
            panic!("{:?}", check[0])
        };
        assert_eq!(forms[0], ring);
        // Keysanity asks for every copy the dungeon's chests hold.
        let all = dungeon_need(&forest, &ctx(DungeonKeys::Singles, &[])).unwrap();
        let Need::Items { actors, count } = all else {
            panic!("{all}")
        };
        assert_eq!((actors, count), (vec![key_tints::ring(n)], copies_of(n)));
    }

    #[test]
    fn a_mixed_seed_deals_one_copy_for_a_ring_and_one_for_every_other_key() {
        needs_names!();
        let red = INSTEAD.get();
        let modes = KeyModes::roll(DungeonKeys::Mixed, 7);
        let dealt = modes.dealt();
        let bosses = DUNGEONS.iter().filter(|d| d.boss_room.is_some()).count();
        let want: usize = (1..=DUNGEONS.len())
            .map(|n| modes.mode(n).count(copies_of(n)) as usize)
            .sum::<usize>()
            + bosses;
        assert_eq!(dealt.len(), want);
        let mut items = vec![red; dealt.len()];
        deal_copies(&mut items, &modes, &[]).unwrap();
        assert!(!items.contains(&red));
        for n in 1..=DUNGEONS.len() {
            let held = items.iter().filter(|i| **i == key_tints::ring(n)).count() as u32;
            assert_eq!(held, modes.mode(n).count(copies_of(n)), "dungeon {n}");
        }
    }

    #[test]
    fn a_mixed_seed_asks_its_ring_dungeons_for_one_copy_and_the_rest_for_their_own_count() {
        needs_names!();
        let modes = KeyModes::roll(DungeonKeys::Mixed, 7);
        let at = |dungeon: &Name| ItemCheck {
            area: dungeon.get().into(),
            file: format!("Banc/{}/Fake.bcett.byml.zs", dungeon.get()),
            ..crate::narrowing::tests::chest(1, "Fake_Item")
        };
        for (i, d) in DUNGEONS.iter().enumerate() {
            let n = i + 1;
            let ctx = Ctx {
                keys: modes,
                ..Ctx::for_checks()
            };
            let Need::Items { actors, count } = dungeon_need(&at(d.name), &ctx).unwrap() else {
                panic!("{modes:?}")
            };
            assert_eq!(actors, vec![key_tints::ring(n)], "{}", d.name);
            assert_eq!(count, modes.mode(n).count(copies_of(n)), "{}", d.name);
        }
    }

    /// With keys in their chests and chests shuffled, the Fire Temple asks
    /// one key fewer, the one its loop door saves, and every other dungeon
    /// its own count. With chests kept the door stays shut.
    #[test]
    fn vanilla_keys_ask_the_fire_temple_for_one_key_fewer() {
        needs_names!();
        let cases = [
            (DungeonKeys::Vanilla, true),
            (DungeonKeys::Vanilla, false),
            (DungeonKeys::Singles, true),
        ];
        for (keys, chests) in cases {
            let mut ctx = Ctx {
                keys: KeyModes::roll(keys, 7),
                ..Ctx::for_checks()
            };
            if chests {
                ctx.on.insert(Setting::Chests);
            }
            for (i, d) in DUNGEONS.iter().enumerate() {
                let all = copies_of(i + 1);
                let Some(Need::Items { count, .. }) = smalls(i + 1, all, &ctx) else {
                    panic!("{}", d.name)
                };
                let saved = keys == DungeonKeys::Vanilla && chests && d.name == flag::FIRE_TEMPLE;
                assert_eq!(count, all - u32::from(saved), "{keys:?}, {}", d.name);
            }
        }
    }

    #[test]
    fn a_copy_is_held_as_its_dungeon_s_counter_or_boss_key() {
        needs_names!();
        let (i, forest) = (DUNGEONS.iter().enumerate())
            .find(|(_, d)| d.name == flag::FOREST_TEMPLE)
            .unwrap();
        let held = |item: String| copy_flag(&item);
        assert_eq!(held(key_tints::ring(i + 1)), Some(small_flag(forest.name)));
        assert_eq!(held(key_tints::boss(i + 1)), Some(boss_flag(forest.name)));
        assert_eq!(copy_flag(SMALL.get()), None);
    }

    #[test]
    fn a_copy_is_named_after_its_dungeon() {
        let area = |id: &str| format!("<{id}>");
        let forest = DUNGEONS.iter().position(|d| d.name == flag::FOREST_TEMPLE);
        let n = forest.unwrap() + 1;
        let named = |a: String| copy_name(&a, area, &KeyModes::fixed(DungeonKeys::Rings));
        assert_eq!(
            named(key_tints::ring(n)).unwrap(),
            format!("<{}> Key Ring", flag::FOREST_TEMPLE)
        );
        assert_eq!(
            named(key_tints::boss(n)).unwrap(),
            format!("<{}> Boss Key", flag::FOREST_TEMPLE)
        );
        assert!(named(item::HOOKSHOT.to_string()).is_none());
        assert_eq!(
            copy_name(
                &key_tints::ring(n),
                area,
                &KeyModes::fixed(DungeonKeys::Singles)
            )
            .unwrap(),
            format!("<{}> Small Key", flag::FOREST_TEMPLE)
        );
    }

    #[test]
    fn a_key_chest_brings_a_red_rupee() {
        needs_names!();
        let chest = |item: &str| ItemCheck {
            item: item.into(),
            ..crate::gifts::check(
                String::new(),
                "A",
                1,
                actor::OBJ_T_BOX_A_02.to_string(),
                item,
            )
        };
        assert_eq!(pooled(&chest(SMALL)), INSTEAD);
        assert_eq!(pooled(&chest(BOSS)), INSTEAD);
        assert_eq!(pooled(&chest(item::HOOKSHOT)), item::HOOKSHOT);
    }

    #[test]
    fn the_defaults_apply_and_match_the_games_keys() {
        use crate::checks::{GYAML, actors, banc_files, hash_of, load_banc, str_field};
        use std::collections::BTreeSet;
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let mut doc =
            ounce_formats::BymlDoc::parse(&romfs.read(crate::gamedata::PATH).unwrap()).unwrap();
        presets::apply(
            &gd,
            &mut doc.root,
            &defaults(DungeonKeys::Start, BossKeys::Start, 4, false),
        )
        .unwrap();
        let mut held = BTreeSet::new();
        let mut lying = BTreeSet::new();
        for rel in banc_files(&romfs).unwrap() {
            let area = crate::checks::area_of(&rel).to_owned();
            let doc = load_banc(&romfs, &rel).unwrap();
            for actor in actors(&doc.root).unwrap() {
                let hash = hash_of(actor).unwrap();
                if str_field(actor, GYAML) == Some(actor::OBJ_DUNGEON_SMALL_KEY) {
                    lying.insert((area.clone(), hash));
                }
                let item = actor.as_map().unwrap().get(crate::checks::DYNAMIC);
                let item = item.and_then(|d| str_field(d, crate::checks::DROP_ACTOR));
                if let Some(item) = item.filter(|i| is_dungeon_key(i)) {
                    held.insert((area.clone(), item.to_owned(), hash));
                }
            }
        }
        for Dungeon {
            name,
            keys,
            boss_room,
        } in DUNGEONS
        {
            let chests = |key: &str| held.iter().filter(|h| h.0 == name && h.1 == key).count();
            let lying = lying.iter().filter(|l| l.0 == name).count();
            assert_eq!(chests(SMALL) + lying, keys as usize, "{name}");
            assert_eq!(chests(BOSS), usize::from(boss_room.is_some()), "{name}");
        }
        assert_eq!(held.len(), 43);
    }
}
