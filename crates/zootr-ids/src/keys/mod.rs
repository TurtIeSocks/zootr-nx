//! Keys: the places that count them, how a seed deals them, and the copies
//! it deals. A small-key door spends its dungeon's counter and a boss door
//! reads its boss key flag, so a new game that fills both opens every door.

use std::sync::LazyLock;

use oot_api::Check;

use crate::checks::ItemCheck;
use crate::copies::MADE;
use crate::dungeon::Dungeon;
use crate::known::{AreaName, FlagName, ItemName, field, flag, item};
use crate::rng::Rng;
use crate::settings::{BossKeys, DungeonKeys, FortressKeys, KeyRings};

mod modes;
mod place;
pub use modes::KeyModes;
pub use place::{DUNGEONS, KeyPlace, dungeon_in, dungeon_of};

/// The key ring's icon, which the icon builder paints: the dump has none.
pub const KEY_RING: &str = "Item_Rando_KeyRing";

/// The small key a dungeon's chest gives, whichever dungeon it's in.
pub const SMALL: &ItemName = item::DUNGEON_SMALL_KEY;
/// The boss key a dungeon's chest gives, whichever dungeon it's in.
pub const BOSS: &ItemName = item::DUNGEON_BOSS_KEY;
/// What a key chest brings to the pool: the key itself stays out of it.
pub const INSTEAD: &ItemName = item::T_BOX_RUPEE_RED;

/// The two keys lying in the open, by placement, and the Bool their
/// room's logic module sets once Link takes what lies there. The module
/// deletes the spot's actor once it's set, whatever the seed put there.
pub const LOOSE: [(Check, &FlagName); 2] = [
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

/// Whether `dungeon`'s boss key goes with its small keys (`keys`) rather
/// than `boss-keys`: Ganon's Castle's, until it has a setting of its own.
fn boss_with_smalls(dungeon: Dungeon) -> bool {
    dungeon == Dungeon::GanonsCastle
}

/// Where `dungeon`'s boss key is, with small keys as `keys` says and
/// the temples' boss keys as `bosses` does. `None`: a goal gives it
/// (Ganon's Castle's, `ganons-boss-key`), so it's out of the pool and its
/// chest is a check.
fn boss_of(
    dungeon: Dungeon,
    keys: DungeonKeys,
    bosses: BossKeys,
    ganon_goal: bool,
) -> Option<BossKeys> {
    match boss_with_smalls(dungeon) {
        true if ganon_goal => None,
        true => Some(BossKeys::following(keys)),
        false => Some(bosses),
    }
}

/// Whether the boss key chest in `area`, a dungeon's, goes with the small
/// keys' setting rather than `boss-keys`.
pub fn boss_chest_with_smalls(area: &AreaName) -> bool {
    dungeon_in(area).is_some_and(boss_with_smalls)
}

/// The dungeons `listed` by their names, as [`KeyModes::rings`] lists them
/// in a seed's report, `area` naming each.
pub fn ringed(listed: &[String], area: impl Fn(&AreaName) -> String) -> Vec<Dungeon> {
    (DUNGEONS.into_iter())
        .filter(|d| listed.contains(&area(&d.area())))
        .collect()
}

/// What a boss key copy's name starts with, before its dungeon's number.
pub const BOSS_COPY: &str = "Item_Rando_BossKey";

/// `place`'s key ring: its small key as a chest's content, but one the
/// game neither stores nor counts. The hook sets the counter.
pub fn ring(place: impl Into<KeyPlace>) -> ItemName {
    ItemName::of(&format!("{MADE}KeyRing{:02}", place.into().number()))
}

/// `dungeon`'s small key as a chest's content. On the floor it's the
/// model's own name.
pub fn chest_key(dungeon: Dungeon) -> ItemName {
    ItemName::of(&format!(
        "{MADE}SmallKey{:02}",
        KeyPlace::from(dungeon).number()
    ))
}

/// `dungeon`'s boss key copy.
pub fn boss_copy(dungeon: Dungeon) -> ItemName {
    ItemName::of(&format!(
        "{BOSS_COPY}{:02}",
        KeyPlace::from(dungeon).number()
    ))
}

/// The Gerudo Fortress's key copy: a small key as a chest's content the
/// game neither stores nor counts, showing the Fortress's ring or its key
/// as its mode deals it. The hook fills the Fortress counter or adds one.
pub fn fortress() -> ItemName {
    ring(KeyPlace::Fortress)
}

/// Whether `item` is a ring, small key or boss key copy, or the Fortress's.
pub fn is_copy(item: &ItemName) -> bool {
    RINGS.iter().chain(&*BOSSES).any(|c| c == item) || *item == *FORTRESS_COPY
}

/// Each dungeon's ring copy and boss key copy, in [`DUNGEONS`] order.
static RINGS: LazyLock<[ItemName; DUNGEONS.len()]> = LazyLock::new(|| DUNGEONS.map(ring));
static BOSSES: LazyLock<[ItemName; DUNGEONS.len()]> = LazyLock::new(|| DUNGEONS.map(boss_copy));

/// `dungeon`'s of `copies`, [`RINGS`] or [`BOSSES`].
fn copy_in(copies: &'static [ItemName], dungeon: Dungeon) -> &'static ItemName {
    &copies[KeyPlace::from(dungeon).number() - 1]
}

/// What `check` gives logic when it keeps its vanilla item: a dungeon key
/// counts as its dungeon's copy, the item the key needs ask for.
pub fn held(check: &ItemCheck) -> &str {
    let copies = match &check.item {
        i if i == SMALL => &*RINGS,
        i if i == BOSS => &*BOSSES,
        i => return i.get(),
    };
    dungeon_in(&check.area)
        .map_or(&check.item, |d| copy_in(copies, d))
        .get()
}

/// With keys anywhere and no rings, every small key copy, one for each key
/// chest, and Ganon's Castle's boss key with the temples'. `fill::start` hands these over with keys from the start.
pub static SINGLES: LazyLock<Vec<ItemName>> =
    LazyLock::new(|| KeyModes::roll(DungeonKeys::Anywhere, KeyRings::Off, 0).dealt());

/// The Fortress key copy, as a ring or a single key.
static FORTRESS_COPY: LazyLock<ItemName> = LazyLock::new(fortress);

/// The Gerudo Fortress's keys, one for each thief, each its own actor.
pub const FORTRESS_KEY: &str = "Obj_Dungeon_SmallKey_GerudoFortress_";

/// Whether `item` is a dungeon's small or boss key.
pub fn is_dungeon_key(item: &ItemName) -> bool {
    item == SMALL || item == BOSS
}

/// Whether `item` is a boss key, a dungeon's copy of one included.
pub fn is_boss(item: &ItemName) -> bool {
    item == BOSS || BOSSES.iter().any(|b| b == item)
}

/// Whether `item` is a small key of any kind: a dungeon's, the Gerudo
/// Fortress's, or a key ring or key copy.
pub fn is_small(item: &ItemName) -> bool {
    item == SMALL
        || item.starts_with(FORTRESS_KEY)
        || *item == *FORTRESS_COPY
        || RINGS.iter().any(|r| r == item)
}

/// Whether `item` is a dungeon's or the Fortress's key, as a check holds it.
pub fn is_key(item: &ItemName) -> bool {
    is_dungeon_key(item) || item.starts_with(FORTRESS_KEY)
}

/// The dungeon table's fields for a held boss key, map and compass, and
/// two about its small keys. The dump keeps them only as hashes, so they're
/// spelled out here.
pub const IS_GET_BOSS_KEY: &str = "IsGetBossKey";
pub const IS_GET_MAP: &str = "IsGetMap";
/// On once Link has found one of a dungeon's small keys: the HUD and the
/// map screen draw its count only then, a 0 included, and only the game's
/// own small key turns it on, never a copy.
const IS_GET_SMALL_KEY_ONCE: &str = "IsGetSmallKeyOnce";
/// Its count of the small keys Link has found.
const SMALL_KEY_TOTAL_NUM: &str = "SmallKeyTotalNum";
pub const IS_GET_COMPASS: &str = "IsGetCompass";

/// The save's `field` of `dungeon`, its member of the dungeon table.
pub fn dungeon_flag(dungeon: &str, field: &str) -> String {
    format!("{}.{dungeon}.{field}", flag::DUNGEON_INFO)
}

/// The Bool `dungeon`'s boss key sets.
pub fn boss_flag(dungeon: Dungeon) -> String {
    dungeon_flag(dungeon.name(), IS_GET_BOSS_KEY)
}

/// The Int counting the small keys of `place`'s that Link holds: a door he
/// opens takes one.
pub fn small_flag(place: impl Into<KeyPlace>) -> String {
    dungeon_flag(place.into().name(), field::SMALL_KEY_NUM)
}

/// The Int counting the small keys of `place`'s that Link has found, the
/// ones he used included.
pub fn found_flag(place: impl Into<KeyPlace>) -> String {
    dungeon_flag(place.into().name(), SMALL_KEY_TOTAL_NUM)
}

/// `place`'s two counters, each at `keys`: held and found.
fn filled(place: impl Into<KeyPlace>, keys: usize) -> [String; 2] {
    let place = place.into();
    [small_flag(place), found_flag(place)].map(|counter| format!("{counter}={keys}"))
}

/// The Bool that has the game show how many of `place`'s small keys Link
/// holds.
pub fn shown_flag(place: impl Into<KeyPlace>) -> String {
    dungeon_flag(place.into().name(), IS_GET_SMALL_KEY_ONCE)
}

/// The value that says Link holds key copy `item`: its dungeon's small
/// key counter for a ring, its boss key flag for a boss key's copy.
pub fn copy_flag(item: &ItemName) -> Option<String> {
    DUNGEONS.into_iter().find_map(|d| match item {
        i if i == copy_in(&*RINGS, d) => Some(small_flag(d)),
        i if i == copy_in(&*BOSSES, d) => Some(boss_flag(d)),
        _ => None,
    })
}

/// The new-game defaults that fill every dungeon's counters with `keys`
/// from the start, set each boss key flag held from the start (not Ganon's
/// Castle's with `ganon_goal`), and fill the Fortress's counters with
/// `fortress` from the start, one key for each of the `jailed` cells.
/// Wherever small keys are moved, their count shows from the start: Link
/// may hold some before he goes in.
pub fn defaults(
    keys: DungeonKeys,
    bosses: BossKeys,
    fortress: FortressKeys,
    jailed: usize,
    ganon_goal: bool,
) -> Vec<String> {
    let mut edits = Vec::new();
    for d in DUNGEONS {
        if keys.moved() {
            edits.push(format!("{}=true", shown_flag(d)));
        }
        if keys == DungeonKeys::Start {
            edits.extend(filled(d, d.keys() as usize));
        }
        if d.boss_key() && boss_of(d, keys, bosses, ganon_goal) == Some(BossKeys::Start) {
            edits.push(format!("{}=true", boss_flag(d)));
        }
    }
    if fortress.moved() && jailed > 0 {
        edits.push(format!("{}=true", shown_flag(KeyPlace::Fortress)));
        if fortress == FortressKeys::Start {
            edits.extend(filled(KeyPlace::Fortress, jailed));
        }
    }
    edits
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The defaults for the dungeons' `keys` and `bosses` alone.
    fn small_and_boss(keys: DungeonKeys, bosses: BossKeys) -> Vec<String> {
        defaults(keys, bosses, FortressKeys::Vanilla, 4, false)
    }

    /// The defaults for the Fortress's `keys` alone.
    fn thieves(keys: FortressKeys, jailed: usize) -> Vec<String> {
        defaults(DungeonKeys::Vanilla, BossKeys::Vanilla, keys, jailed, false)
    }

    #[test]
    fn ringed_finds_the_dungeons_a_report_names() {
        let area = |id: &AreaName| format!("The {id}");
        let fire = Dungeon::FireTemple;
        let listed = [area(&fire.area()), "Somewhere Fake".into()];
        assert_eq!(ringed(&listed, area), [fire]);
    }

    #[test]
    fn the_defaults_name_each_dungeon_with_its_count() {
        let edits = small_and_boss(DungeonKeys::Start, BossKeys::Start);
        assert_eq!(edits.len(), 8 + 2 * 8 + 6);
        for line in [
            &format!("{}=5", small_flag(Dungeon::ForestTemple)),
            &format!("{}=5", found_flag(Dungeon::ForestTemple)),
            &format!("{}=true", boss_flag(Dungeon::ForestTemple)),
            &format!("{}=1", small_flag(Dungeon::GanonsCastle)),
            &format!("{}=true", boss_flag(Dungeon::GanonsCastle)),
            &format!("{}=9", small_flag(Dungeon::TrainingGround)),
        ] {
            assert!(edits.contains(&line.to_owned()), "{line}");
        }
        let well = boss_flag(Dungeon::BottomOfTheWell);
        assert!(!edits.iter().any(|e| e.contains(&well)));
        assert!(!edits.iter().any(|e| e.contains("Fortress")));
        assert_eq!(
            thieves(FortressKeys::Start, 4),
            [
                format!("{}=true", shown_flag(KeyPlace::Fortress)),
                format!("{}=4", small_flag(KeyPlace::Fortress)),
                format!("{}=4", found_flag(KeyPlace::Fortress)),
            ]
        );
    }

    #[test]
    fn a_count_shows_from_the_start_only_where_keys_are_moved() {
        let all = DUNGEONS.map(|d| format!("{}=true", shown_flag(d)));
        for keys in [DungeonKeys::OwnDungeon, DungeonKeys::Anywhere] {
            assert_eq!(small_and_boss(keys, BossKeys::Vanilla), all, "{keys:?}");
        }
        let start = small_and_boss(DungeonKeys::Start, BossKeys::Vanilla);
        assert!(all.iter().all(|e| start.contains(e)));
        assert!(small_and_boss(DungeonKeys::Vanilla, BossKeys::Vanilla).is_empty());

        let fortress = format!("{}=true", shown_flag(KeyPlace::Fortress));
        for keys in [FortressKeys::Rings, FortressKeys::Singles] {
            assert_eq!(thieves(keys, 4), [fortress.as_str()], "{keys:?}");
            assert!(thieves(keys, 0).is_empty(), "{keys:?}: no cell is jailed");
        }
        assert!(thieves(FortressKeys::Vanilla, 4).is_empty());
    }

    #[test]
    fn each_boss_key_starts_held_by_its_own_setting() {
        let is_boss = |e: &String| e.contains(IS_GET_BOSS_KEY);
        let castle = format!("{}=true", boss_flag(Dungeon::GanonsCastle));
        // Small keys from the start bring Ganon's Castle's boss key alone.
        let smalls = small_and_boss(DungeonKeys::Start, BossKeys::Vanilla);
        assert_eq!(
            smalls.iter().filter(|e| is_boss(e)).collect::<Vec<_>>(),
            [&castle]
        );
        assert_eq!(smalls.len(), 8 + 2 * 8 + 1);
        // The temples' boss keys from the start fill no counter.
        let bosses = small_and_boss(DungeonKeys::Vanilla, BossKeys::Start);
        assert_eq!(bosses.len(), 5);
        assert!(bosses.iter().all(is_boss) && !bosses.contains(&castle));
    }

    #[test]
    fn a_copy_is_held_as_its_dungeon_s_counter_or_boss_key() {
        needs_names!();
        let forest = Dungeon::ForestTemple;
        let held = |item: ItemName| copy_flag(&item);
        assert_eq!(held(ring(forest)), Some(small_flag(forest)));
        assert_eq!(held(boss_copy(forest)), Some(boss_flag(forest)));
        assert_eq!(copy_flag(SMALL), None);
    }
}
