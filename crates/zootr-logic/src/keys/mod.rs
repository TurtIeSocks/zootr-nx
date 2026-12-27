//! Keys Link starts with, so the chests that held them become checks. A
//! small-key door spends its dungeon's counter and a boss door reads its
//! boss key flag, so a new game that fills both opens every door.

use anyhow::{Context, Result};
use zootr_game::worded::Worded;

use crate::checks::ItemCheck;
use crate::dungeon::Dungeon;
use crate::key_rooms;
use crate::known::ItemName;
use crate::rules::{Ctx, Need};
use crate::settings::{BossKeys, DungeonKeys, Id, KeyMode, KeyRings, Setting};

pub mod copies;
pub mod doors;
pub mod maps;
pub use zootr_ids::keys::*;

/// Whether `item` is a ring, small key or boss key copy, the Fortress key
/// copy, a map or compass copy, or a silver rupee or pouch copy, which the
/// hook credits as Link gets it.
pub fn is_shuffled(item: &ItemName) -> bool {
    is_copy(item) || crate::holders::silver::is_copy(item) || maps::is_copy(item)
}

/// Each key copy `modes` deals, the dungeons' and the Fortress's.
pub fn dealt(modes: &KeyModes) -> impl Iterator<Item = ItemName> {
    modes.dealt().into_iter().chain(modes.fortress_dealt())
}

/// Each copy `modes` deals, the dungeons' and the Fortress's, takes the
/// place of a key chest's or a thief's Red Rupee, but for those `placed`
/// already holds. With nothing left to deal (an AP seed fixes every
/// check), the copies not placed here went to other worlds.
pub fn deal_copies(items: &mut [ItemName], modes: &KeyModes, placed: &[ItemName]) -> Result<()> {
    if items.is_empty() {
        return Ok(());
    }
    swap_in(
        items,
        dealt(modes),
        placed,
        "key chests for the dungeons' keys",
    )
}

/// What makes room when the pool has no junk left for an item to replace.
pub const NEEDS_ROOM: &str = "turn on Chests, whose rupees make room for what settings add";

/// Each of `copies` takes the place of one of `items`' Red Rupees
/// (`INSTEAD`), but for those `placed` already holds. `what` names the
/// checks that brought the rupees, for the error when too few did.
pub fn swap_in(
    items: &mut [ItemName],
    copies: impl IntoIterator<Item = ItemName>,
    placed: &[ItemName],
    what: &str,
) -> Result<()> {
    for copy in unplaced(copies, placed) {
        let rupee = items.iter().position(|i| i == INSTEAD);
        let rupee = rupee.with_context(|| format!("too few {what}: {NEEDS_ROOM}"))?;
        items[rupee] = copy;
    }
    Ok(())
}

/// `copies` less those `placed` already holds.
pub fn unplaced(
    copies: impl IntoIterator<Item = ItemName>,
    placed: &[ItemName],
) -> impl Iterator<Item = ItemName> {
    let mut placed = placed.to_vec();
    copies.into_iter().filter(move |copy| {
        let at = placed.iter().position(|p| p == copy);
        at.map(|at| placed.swap_remove(at)).is_none()
    })
}

/// A `keys:<dungeon>:<n>` word's dungeon and its count, from what follows
/// `keys:`: the dungeon's area folder
/// (`gerudo-training-ground`) and how many of its small keys.
pub fn word(rest: &str) -> Result<(Dungeon, u32)> {
    let (folder, count) = (rest.rsplit_once(':'))
        .with_context(|| format!("`keys:{rest}` isn't `keys:<dungeon>:<n>`"))?;
    let node = crate::vocab::node(folder)?;
    let dungeon =
        dungeon_in(&node).with_context(|| format!("no dungeon with keys is `{folder}`"))?;
    let count: u32 = (count.parse()).with_context(|| format!("`{count}` isn't a key count"))?;
    let all = dungeon.keys();
    anyhow::ensure!(count <= all, "`keys:{rest}`: {count} of {all} keys");
    Ok((dungeon, count))
}

/// `count` of `dungeon`'s small keys as its mode deals them: its ring,
/// or that many copies. Nothing for none. With keys from the start, Link
/// starts with every copy ([`crate::logic::held::start`]), so the need is met.
/// With Key Rings and Keys left open, each value's ask behind its word
/// ([`Ctx::each_open`]), and with random rings each of the dungeon's modes
/// behind its part's word. In their chests, less any a door the new game
/// opens saves ([`doors::spent`]).
pub(crate) fn smalls(dungeon: Dungeon, count: u32, ctx: &Ctx) -> Option<Need> {
    if count == 0 {
        return None;
    }
    let by_keys = |keys| match keys {
        DungeonKeys::Vanilla => in_chests(dungeon, count, ctx),
        _ => rings_of(dungeon, count),
    };
    let singles = || {
        let own = || by_keys(ctx.keys.setting());
        ctx.each_open(Setting::Keys, by_keys).unwrap_or_else(own)
    };
    Some(by_mode(dungeon, ctx, |mode| match mode {
        KeyMode::Singles => singles(),
        KeyMode::Rings => rings_of(dungeon, 1),
    }))
}

/// What `ask` says by how `dungeon`'s small keys come: as `ctx` deals
/// them, or with Key Rings left open, each value's behind its word, and
/// with random rings each mode's behind its part's.
fn by_mode(dungeon: Dungeon, ctx: &Ctx, ask: impl Fn(KeyMode) -> Need) -> Need {
    let own = || ask(ctx.keys.mode(dungeon));
    let by_rings = |rings| match rings {
        KeyRings::Off => ask(KeyMode::Singles),
        KeyRings::On => ask(KeyMode::Rings),
        KeyRings::Random => ctx.each_open(part(dungeon), &ask).unwrap_or_else(own),
    };
    (ctx.each_open(Setting::KeyRings, by_rings)).unwrap_or_else(own)
}

/// The setting of `dungeon`'s own mode with random rings.
pub fn part(dungeon: Dungeon) -> Id {
    Id::Part(Setting::KeyRings, KeyPlace::from(dungeon).number())
}

/// `count` of `dungeon`'s keys left in their chests, less any a door
/// the new game opens saves: it does with chests shuffled
/// ([`doors::opened`]), and a player's choice where the toggle is open.
fn in_chests(dungeon: Dungeon, count: u32, ctx: &Ctx) -> Need {
    let spent = doors::spent(dungeon);
    let saved = rings_of(dungeon, count - spent);
    match (spent, ctx.setting(Setting::Chests)) {
        (0, _) | (_, Need::Never) => rings_of(dungeon, count),
        (_, Need::Always) => saved,
        (_, open) => Need::Any(vec![Need::All(vec![open, saved]), rings_of(dungeon, count)]),
    }
}

/// `count` of `dungeon`'s ring copy.
fn rings_of(dungeon: Dungeon, count: u32) -> Need {
    match count {
        0 => Need::Always,
        _ => Need::Items {
            actors: vec![ring(dungeon).to_string()],
            count,
        },
    }
}

/// With keys dealt as copies or left in their chests, what logic adds to
/// a `check` no keys rule covers ([`by_hand`], or one no world places):
/// the small keys its room needs by its dungeon's hand table, or all its
/// dungeon's where `key_rooms` has no count for it. A chest keeping its
/// vanilla small key there asks for none, or it would wait on itself: the
/// checks past its doors ask for every key, so for every key chest's
/// route.
pub fn dungeon_need(check: &ItemCheck, ctx: &Ctx) -> Option<Need> {
    if keeps_own_key(check, ctx) && !key_rooms::by_room(check) {
        return None;
    }
    let (dungeon, count) = key_rooms::count(check)?;
    smalls(dungeon, count, ctx)
}

/// Whether `check` is a chest keeping its vanilla small key, which asks
/// for no small keys, or it would wait on itself.
pub fn keeps_own_key(check: &ItemCheck, ctx: &Ctx) -> bool {
    ctx.keys.setting() == DungeonKeys::Vanilla && check.item == SMALL
}

/// Whether `dungeon` keeps its hand counts where Keys is `keys`, and the
/// spend sim leaves it be: the Water Temple with its keys in their own chests.
/// Its water is state the calculator's level copies don't hold. A key Link
/// finds at the low water can't go on a door only the high water reaches
/// until the central pillar's door is open, and the copies let it. So the
/// rules ask the Longshot Chest for the key that waits on the Longshot,
/// and the sim fails every fill. With keys dealt from outside, Link can
/// hold them at any water, and the rules stand.
pub fn by_hand(dungeon: Dungeon, keys: DungeonKeys) -> bool {
    keys == DungeonKeys::Vanilla && dungeon == Dungeon::WaterTemple
}

/// What a place of `dungeon`'s asks with Keys left open: its `hand` counts
/// under the values that keep them ([`by_hand`]), what its `rule` asks
/// under the rest. `None` with none open, or where no value keeps them.
pub fn open_by_hand(
    dungeon: Dungeon,
    ctx: &Ctx,
    hand: &Option<Need>,
    rule: &Option<Need>,
) -> Option<Need> {
    if !DungeonKeys::ALL.iter().any(|&keys| by_hand(dungeon, keys)) {
        return None;
    }
    ctx.each_open(Setting::Keys, |keys| {
        let ask = if by_hand(dungeon, keys) { hand } else { rule };
        ask.clone().unwrap_or(Need::Always)
    })
}

/// The dungeon with a boss key whose boss room `room` is.
pub fn boss_room_of(room: &str) -> Option<Dungeon> {
    (DUNGEONS.into_iter()).find(|d| d.boss().is_some_and(|r| *r == *room))
}

/// The way into a dungeon's boss room: its boss key, and `small`, the
/// small keys its rule asks.
pub fn boss_door(key: Need, small: Option<Need>) -> Need {
    Need::All([Some(key), small].into_iter().flatten().collect())
}

/// `dungeon`'s boss key, held: its copy, or the key ring it's on. With
/// Boss Keys and Key Rings left open, whichever each pair of values puts it
/// on, behind their words ([`by_mode`]).
/// Ganon's Castle's key is never on a ring.
pub fn boss_key(dungeon: Dungeon, ctx: &Ctx) -> Need {
    let on_ring = |on: bool| match on {
        true => rings_of(dungeon, 1),
        false => Need::Items {
            actors: vec![boss_copy(dungeon).to_string()],
            count: 1,
        },
    };
    let own = || on_ring(ctx.keys.boss_on_ring(dungeon));
    if dungeon == Dungeon::GanonsCastle {
        return own();
    }
    let by_boss = |bosses| match bosses {
        BossKeys::Rings => by_mode(dungeon, ctx, |mode| on_ring(mode == KeyMode::Rings)),
        _ => on_ring(false),
    };
    (ctx.each_open(Setting::BossKeys, by_boss)).unwrap_or_else(own)
}

/// What `check` brings to the pool: its item, `INSTEAD` for a key or a
/// silver rupee, or for a map or compass its dungeon's copy.
pub fn pooled(check: &ItemCheck) -> &ItemName {
    match is_key(&check.item) || crate::holders::silver::is_copy(&check.item) {
        true => INSTEAD,
        false => maps::pooled(check).unwrap_or(&check.item),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::known::{AreaName, actor, item, map};
    use crate::rules::Have;
    use crate::settings::{FortressKeys, Words, value_word};
    use crate::world::Era;

    #[test]
    fn each_ring_and_boss_key_takes_a_red_rupee_s_place() {
        needs_names!();
        let red = *INSTEAD;
        let dealt = KeyModes::ringed().dealt();
        let mut items = vec![red; dealt.len() + 1];
        items.push(*item::HOOKSHOT);
        deal_copies(&mut items, &KeyModes::ringed(), &[]).unwrap();
        assert_eq!(items.iter().filter(|i| **i == red).count(), 1);
        assert!(dealt.iter().all(|k| items.contains(k)));
        assert_eq!(dealt.len(), DUNGEONS.len() + 6);
        assert!(deal_copies(&mut [red; 3], &KeyModes::ringed(), &[]).is_err());
    }

    #[test]
    fn keysanity_deals_a_copy_for_every_key_chest() {
        needs_names!();
        let red = *INSTEAD;
        // The 37 small key chests, the 2 loose keys and the 6 boss key chests.
        assert_eq!(SINGLES.len(), 39 + 6);
        let mut items = vec![red; SINGLES.len()];
        deal_copies(&mut items, &KeyModes::fixed(DungeonKeys::Anywhere), &[]).unwrap();
        assert!(!items.contains(&red));
        let ring = ring(Dungeon::ForestTemple);
        let held = items.iter().filter(|i| **i == ring).count() as u32;
        assert_eq!(held, Dungeon::ForestTemple.keys());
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
        let found = crate::holders::pickups::LOOSE_KEYS.checks(&romfs).unwrap();
        let found: std::collections::BTreeSet<u64> = found.iter().map(|c| c.hash).collect();
        let listed = LOOSE.iter().map(|l| l.0.hash()).collect();
        assert_eq!(found, listed);
        let creators = crate::gates::creators(&romfs).unwrap();
        for (hash, taken) in LOOSE {
            let module = creators.iter().find(|c| c.hash == hash).unwrap();
            let rel = crate::gates::path(&module.graph);
            let graph = ounce_formats::ainb::Graph::parse(&romfs.read(&rel).unwrap()).unwrap();
            let sets = graph.nodes.iter().any(|n| {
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
    fn a_pool_with_no_junk_left_says_what_makes_room() {
        let (kept, copy) = (ItemName::of("Item_Fake"), ItemName::of("Item_FakeKey"));
        let e = swap_in(&mut [kept], [copy], &[], "fake spots").unwrap_err();
        assert_eq!(e.to_string(), format!("too few fake spots: {NEEDS_ROOM}"));
    }

    #[test]
    fn copies_placed_in_other_worlds_leave_nothing_to_deal() {
        needs_names!();
        // An AP seed fixes every check: the copies it put elsewhere aren't
        // among this world's placements, and no item is left to swap.
        let copy = super::fortress();
        let placed = [copy];
        deal_copies(&mut [], &fortress(FortressKeys::Singles, 4), &placed).unwrap();
        let modes =
            KeyModes::fixed(DungeonKeys::Anywhere).with_fortress(FortressKeys::Singles, 4, 0);
        deal_copies(&mut [], &modes, &[]).unwrap();
    }

    #[test]
    fn the_fortress_deals_a_copy_for_every_jailed_cell_or_one_ring() {
        needs_names!();
        let red = *INSTEAD;
        let copy = super::fortress();
        let dealt = |modes: KeyModes, placed: &[ItemName]| {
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
        assert_eq!(dealt(fortress(FortressKeys::Singles, 4), &[copy]), 3);
        assert!(is_shuffled(&copy));
        let area = |a: &AreaName| format!("<{a}>");
        let name = copies::copy_name(&copy, area, &fortress(FortressKeys::Singles, 4));
        assert_eq!(
            name,
            Some(format!("<{}> Small Key", KeyPlace::Fortress.name()))
        );
    }

    #[test]
    fn each_dungeon_s_key_checks_match_its_copies() {
        needs_names!();
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut checks = crate::holders::roster::all(&romfs).unwrap();
        checks.extend(crate::holders::pickups::LOOSE_KEYS.checks(&romfs).unwrap());
        let mut seen = std::collections::HashSet::new();
        let mut counts = HashMap::new();
        for c in checks.iter().filter(|c| c.item == *SMALL) {
            if let Some(d) = dungeon_of(&c.file).filter(|_| seen.insert(c.hash)) {
                *counts.entry(d).or_insert(0) += 1;
            }
        }
        assert_eq!(counts, DUNGEONS.map(|d| (d, d.keys())).into());
    }

    #[test]
    fn logic_asks_a_dungeon_s_checks_for_its_ring_and_its_boss_door_for_both() {
        needs_names!();
        let at = |file: String| ItemCheck {
            area: AreaName::of(crate::checks::area_of(&file)),
            file,
            ..crate::checks::chest(1, &ItemName::of("Fake_Item"))
        };
        let temple = Dungeon::ForestTemple;
        let forest = at(format!("Banc/{}/Fake.bcett.byml.zs", temple.name()));
        let ctx = |keys, open: &[KeyRings]| Ctx {
            keys,
            open: Words::of(open.iter().copied()),
            ..Ctx::for_checks()
        };
        let [start, singles] = [DungeonKeys::Start, DungeonKeys::Anywhere].map(KeyModes::fixed);
        let rings = ctx(KeyModes::ringed(), &[]);
        let need = dungeon_need(&forest, &rings).unwrap().to_string();
        assert_eq!(need, ring(temple).get());
        assert!(dungeon_need(&at("Banc/FakeField/Fake.bcett.byml.zs".into()), &rings).is_none());
        // Keys from the start ask what single keys do: Link starts with them.
        let need = |keys| dungeon_need(&forest, &ctx(keys, &[])).map(|n| n.to_string());
        assert_eq!(need(start), need(singles));
        let door = |keys, open| {
            let ctx = ctx(keys, open);
            let small = smalls(temple, temple.keys(), &ctx);
            boss_door(boss_key(temple, &ctx), small)
        };
        let ring_door = door(KeyModes::ringed(), &[]).to_string();
        assert!(ring_door.contains(boss_copy(temple).get()));
        assert!(ring_door.contains(ring(temple).get()));
        assert_eq!(boss_room_of(map::PHANTOM_GANON_STAGE), Some(temple));
        assert!(boss_room_of(map::GOHMA_STAGE).is_none());
        // Key rings left open: the same door and the same check whichever
        // the seed deals, one ring behind its word or every key.
        let each = [KeyModes::ringed(), KeyModes::mixed(7), singles];
        let left = [KeyRings::On, KeyRings::Off];
        let open = each.map(|keys| door(keys, &left));
        assert!(open.iter().all(|d| *d == open[0]));
        assert!(open[0].to_string().contains(&*KeyRings::On.at().word()));
        let check = each.map(|keys| dungeon_need(&forest, &ctx(keys, &left)));
        assert!(check.iter().all(|c| *c == check[0]));
        let ring = Need::All(vec![
            Need::Setting(KeyRings::On.at().to_string()),
            rings_of(temple, 1),
        ]);
        let Some(Need::Any(forms)) = &check[0] else {
            panic!("{:?}", check[0])
        };
        assert!(forms.contains(&ring), "{forms:?}");
        // Single keys ask for every copy the dungeon's chests hold.
        let all = dungeon_need(&forest, &ctx(singles, &[])).unwrap();
        let Need::Items { actors, count } = all else {
            panic!("{all}")
        };
        let copies = (vec![super::ring(temple).to_string()], temple.keys());
        assert_eq!((actors, count), copies);
    }

    #[test]
    fn a_boss_door_asks_the_ring_its_key_is_on() {
        needs_names!();
        let modes = KeyModes::mixed(7).with_bosses(BossKeys::Rings);
        for d in DUNGEONS.into_iter().filter(|d| d.boss_key()) {
            let key = match modes.boss_on_ring(d) {
                true => ring(d),
                false => boss_copy(d),
            };
            let ctx = Ctx {
                keys: modes,
                ..Ctx::for_checks()
            };
            assert_eq!(boss_key(d, &ctx).to_string(), key.get(), "{d}");
        }
    }

    /// With Key Rings, Boss Keys and each dungeon's own mode left open, as
    /// the Archipelago export has them, a temple's boss door asks its ring
    /// only where the seed puts the key on it. Ganon's Castle's never is.
    #[test]
    fn an_open_boss_door_asks_the_ring_only_where_its_key_is_on_it() {
        needs_names!();
        let temple = Dungeon::ForestTemple;
        let mut open = Words::of(KeyRings::ALL.iter().copied());
        BossKeys::ALL.iter().for_each(|&b| open.insert(b));
        open.extend(
            KeyMode::ALL
                .iter()
                .map(|m| value_word(part(temple), m.word())),
        );
        let ctx = Ctx {
            open,
            ..Ctx::for_checks()
        };
        let need = boss_key(temple, &ctx);
        let castle = boss_key(Dungeon::GanonsCastle, &ctx).to_string();
        assert_eq!(castle, boss_copy(Dungeon::GanonsCastle).get());
        for &rings in KeyRings::ALL {
            for &bosses in BossKeys::ALL {
                for &mode in KeyMode::ALL {
                    let words = [
                        rings.at().to_string(),
                        bosses.at().to_string(),
                        value_word(part(temple), mode.word()),
                    ];
                    let dealt = match rings {
                        KeyRings::Random => mode,
                        KeyRings::On => KeyMode::Rings,
                        KeyRings::Off => KeyMode::Singles,
                    };
                    let on_ring = bosses == BossKeys::Rings && dealt == KeyMode::Rings;
                    let asked = |item: ItemName| {
                        let mut have = Have::default();
                        have.items.insert(item.to_string(), 1);
                        picked(&need, &words).met(&have, Era::Adult)
                    };
                    assert_eq!(asked(ring(temple)), on_ring, "{words:?}");
                    assert_eq!(asked(boss_copy(temple)), !on_ring, "{words:?}");
                }
            }
        }
    }

    /// `need` in a seed that picks `words`.
    fn picked(need: &Need, words: &[String]) -> Need {
        let each = |needs: &[Need]| needs.iter().map(|n| picked(n, words)).collect();
        match need {
            Need::Setting(word) if words.contains(word) => Need::Always,
            Need::Setting(_) => Need::Never,
            Need::All(needs) => Need::All(each(needs)),
            Need::Any(needs) => Need::Any(each(needs)),
            need => need.clone(),
        }
    }

    #[test]
    fn a_mixed_seed_deals_one_copy_for_a_ring_and_one_for_every_other_key() {
        needs_names!();
        let red = *INSTEAD;
        let modes = KeyModes::mixed(7);
        let dealt = modes.dealt();
        let bosses = DUNGEONS.iter().filter(|d| d.boss_key()).count();
        let smalls = DUNGEONS.map(|d| modes.mode(d).count(d.keys()));
        let want = smalls.iter().sum::<u32>() as usize + bosses;
        assert_eq!(dealt.len(), want);
        let mut items = vec![red; dealt.len()];
        deal_copies(&mut items, &modes, &[]).unwrap();
        assert!(!items.contains(&red));
        for d in DUNGEONS {
            let ring = ring(d);
            let held = items.iter().filter(|i| **i == ring).count() as u32;
            assert_eq!(held, modes.mode(d).count(d.keys()), "{d}");
        }
    }

    #[test]
    fn a_mixed_seed_asks_its_ring_dungeons_for_one_copy_and_the_rest_for_their_own_count() {
        needs_names!();
        let modes = KeyModes::mixed(7);
        let at = |dungeon: Dungeon| ItemCheck {
            area: dungeon.area(),
            file: format!("Banc/{}/Fake.bcett.byml.zs", dungeon.area()),
            ..crate::checks::chest(1, &ItemName::of("Fake_Item"))
        };
        for d in DUNGEONS {
            let ctx = Ctx {
                keys: modes,
                ..Ctx::for_checks()
            };
            let Need::Items { actors, count } = dungeon_need(&at(d), &ctx).unwrap() else {
                panic!("{modes:?}")
            };
            assert_eq!(actors, vec![ring(d)], "{d}");
            assert_eq!(count, modes.mode(d).count(d.keys()), "{d}");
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
            (DungeonKeys::Anywhere, true),
        ];
        for (keys, chests) in cases {
            let mut ctx = Ctx {
                keys: KeyModes::fixed(keys),
                ..Ctx::for_checks()
            };
            if chests {
                ctx.on.insert(Setting::Chests);
            }
            for d in DUNGEONS {
                let Some(Need::Items { count, .. }) = smalls(d, d.keys(), &ctx) else {
                    panic!("{d}")
                };
                let saved = keys == DungeonKeys::Vanilla && chests && d == Dungeon::FireTemple;
                assert_eq!(count, d.keys() - u32::from(saved), "{keys:?}, {d}");
            }
        }
    }

    /// The door a new game opens saves the one key asked for: none left to
    /// hold.
    #[test]
    fn a_need_for_no_key_is_met() {
        needs_names!();
        let mut ctx = Ctx {
            keys: KeyModes::fixed(DungeonKeys::Vanilla),
            ..Ctx::for_checks()
        };
        ctx.on.insert(Setting::Chests);
        let need = smalls(Dungeon::FireTemple, 1, &ctx);
        assert!(matches!(need, Some(Need::Always)), "{need:?}");
    }

    #[test]
    fn a_key_chest_brings_a_red_rupee() {
        needs_names!();
        let chest = |item| {
            let holder = actor::OBJ_T_BOX_A_02.to_string();
            crate::checks::event_check(String::new(), &AreaName::of("FakeArea"), 1, holder, item)
        };
        assert_eq!(pooled(&chest(SMALL)), INSTEAD);
        assert_eq!(pooled(&chest(BOSS)), INSTEAD);
        assert_eq!(pooled(&chest(item::HOOKSHOT)), item::HOOKSHOT);
    }
}
