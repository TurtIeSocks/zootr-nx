//! The pool and the random deal. `fill.rs` deals with logic instead.

use std::collections::{BTreeMap, HashSet};

use anyhow::{Result, bail};

use crate::checks::ItemCheck;
use crate::filler::{self, Filled};
use crate::gifts;
use crate::keys;
use crate::known::ItemName;
use crate::narrowing::{Let, shuffleable};
use crate::pool;
use crate::progressive::Lines;
use crate::settings::NewGame;

mod dealer;
mod drops;
mod plando;
mod scatter;
use dealer::Dealer;
pub use drops::{drops, moved};
pub use scatter::{keep_off, scatter};

pub use crate::spots::Placement;

/// One entry per chest. The child and adult copies of a map share a hash,
/// so a chest can show up in several files.
fn unique_chests(checks: &[ItemCheck], open: Let) -> Result<Vec<&ItemCheck>> {
    let mut by_hash = BTreeMap::<u64, &ItemCheck>::new();
    for c in checks.iter().filter(|c| shuffleable(c, open)) {
        let first = *by_hash.entry(c.hash).or_insert(c);
        if first.item != c.item {
            bail!(
                "chest {} holds {} in {} but {} in {}",
                c.hash,
                first.item,
                first.file,
                c.item,
                c.file
            );
        }
    }
    Ok(by_hash.into_values().collect())
}

/// Plando: chest hash to the item it must hold.
pub type Fixed = BTreeMap<u64, String>;

/// The pool's items, each with the check (by hash) its slot came from.
struct Pool {
    items: Vec<ItemName>,
    from: Vec<u64>,
}

impl Pool {
    /// One slot per check of `checks`, holding what `item` gives for it.
    fn of(checks: &[&ItemCheck], item: impl Fn(&ItemCheck) -> ItemName) -> Self {
        Self {
            items: checks.iter().map(|&c| item(c)).collect(),
            from: checks.iter().map(|c| c.hash).collect(),
        }
    }

    /// Remove one `item`, else one `fallback`, else any item, with its
    /// slot. Keeps the pool one item per free chest whatever was placed.
    /// A key copy needs a Red Rupee stand-in ([`keys::deal_copies`]), so
    /// a fallback that is one goes last: a pinned key chest whose item the
    /// pool has no more of leaves its stand-in to the keys.
    fn take(&mut self, item: &ItemName, fallback: &ItemName) {
        let stand_in = |i: &ItemName| i == keys::INSTEAD;
        let first = |want: &ItemName| self.items.iter().position(|i| i == want);
        let at = (first(item))
            .or_else(|| first(fallback).filter(|_| !stand_in(fallback)))
            .or_else(|| self.items.iter().rposition(|i| !stand_in(i)));
        if let Some(at) = at.or(self.items.len().checked_sub(1)) {
            self.items.swap_remove(at);
            self.from.swap_remove(at);
        }
    }
}

/// Each starting item that left the pool, with the check (by hash) whose
/// slot it left.
pub type Started = Vec<(ItemName, u64)>;

/// What a seed deals out.
pub struct Deal<'a> {
    /// Plando placements.
    pub placed: Vec<Placement<'a>>,
    /// Shuffleable checks plando left free, one per hash.
    pub free: Vec<&'a ItemCheck>,
    /// One item per free check: each free check's own in vanilla mode, else
    /// the pool. Each starting item leaves it for a filler, and progressive
    /// lines hold their first level.
    pub items: Vec<ItemName>,
    /// What filled each of `items`' slots, if a filler source did: for one
    /// an added item took, what filled the rupee it took.
    pub filled: Filled,
    /// Each starting item that left the pool, with the check (by hash)
    /// whose slot it left, for the spoiler's Start column.
    pub started: Started,
    /// What settings add to the pool (`pool::added`), at the
    /// level the pool holds each.
    pub added: Vec<ItemName>,
    /// The rupees `added` could take. One a later step deals isn't here,
    /// like a bottle's past the pouch's five.
    pub junk: Vec<ItemName>,
    /// Each of `added` with the rupee it took. One that finds none
    /// refuses the deal.
    pub traded: Vec<(ItemName, ItemName)>,
    /// The checks that hold their own item without a shuffle, by hash: the
    /// ones a setting keeps (`pool`), and in vanilla mode every free one.
    pub kept: Vec<u64>,
}

/// `fixed` placements, and the free checks with the items to deal them.
pub fn deal<'a>(checks: &'a [ItemCheck], fixed: &'a Fixed, new_game: &NewGame) -> Result<Deal<'a>> {
    deal_keeping(checks, fixed, new_game, &HashSet::new())
}

/// [`deal`], with the checks `left` (by hash) out of the shuffle the way a
/// check kind turned off is: each keeps its own item, and that item leaves
/// the pool with it. Generation leaves the checks impossible on its seed
/// (`fill::impossible`).
pub fn deal_keeping<'a>(
    checks: &'a [ItemCheck],
    fixed: &'a Fixed,
    new_game: &NewGame,
    left: &HashSet<u64>,
) -> Result<Deal<'a>> {
    let d = Dealer {
        checks,
        fixed,
        new_game,
        left,
        lines: Lines::of(new_game),
        open: Let::of(new_game),
    };
    let mut placed = d.plando()?;
    d.pin_story(&mut placed)?;
    let (kept, free, mut pool) = d.pool(&placed)?;
    let (added, owned) = d.added(&placed);
    let junk = (pool.items.iter().copied())
        .filter(|i| pool::JUNK.contains(&i))
        .collect();
    let before = pool.items.clone();
    let traded = pool::swap_in(&mut pool.items, &added, d.copies(&placed))?;
    let sources = filler::sources(checks, &pool.from, &before, &before).by;
    let took: Vec<_> = (pool.items.iter().zip(&before).zip(sources).enumerate())
        .filter(|(_, ((now, was), _))| now != was)
        .map(|(at, (_, filler))| (at, filler))
        .collect();
    let unshuffled = new_game.vanilla.then_some(&free).into_iter().flatten();
    let kept_at = kept.iter().chain(unshuffled).map(|c| c.hash).collect();
    let (started, items, mut filled) = d.finish(kept, pool, owned, &mut placed)?;
    for (at, filler) in took {
        filled.by[at] = filler;
    }
    Ok(Deal {
        placed,
        free,
        items,
        filled,
        started,
        added,
        junk,
        traded,
        kept: kept_at,
    })
}

/// Each check a seed shuffles, one per hash, holding its own item as a
/// kept check does.
pub fn unshuffled<'a>(checks: &'a [ItemCheck], new_game: &NewGame) -> Result<Vec<Placement<'a>>> {
    static NONE: Fixed = Fixed::new();
    let left = HashSet::new();
    let d = Dealer {
        checks,
        fixed: &NONE,
        new_game,
        left: &left,
        lines: Lines::of(new_game),
        open: Let::of(new_game),
    };
    let own = |check| Placement {
        check,
        item: d.own(check),
    };
    Ok(unique_chests(checks, d.open)?
        .into_iter()
        .map(own)
        .collect())
}

/// `check`'s own item as the pool holds it: Weird Egg ✅ holds the cucco
/// (`gifts::egg`).
fn pooled(check: &ItemCheck) -> &ItemName {
    gifts::in_play(check).unwrap_or_else(|| keys::pooled(check))
}

/// `fixed` placements first, then the deal's items at random, or left
/// where they are in vanilla mode.
#[cfg(test)]
pub fn shuffle<'a>(
    checks: &'a [ItemCheck],
    seed: u64,
    fixed: &'a Fixed,
    new_game: &NewGame,
) -> Result<Vec<Placement<'a>>> {
    scatter(deal(checks, fixed, new_game)?, seed, new_game)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use crate::checks::Filler;
    use crate::known::{ItemName, item};
    use crate::packs::given;
    use crate::settings::{
        At, Brings, Frogs, MapsCompasses, Scrubs, Setting, Settings, Sizes, Words,
    };
    use crate::vocab::Item;
    use crate::{bottles, progressive, settings, starting};

    use super::*;
    use crate::ammo;
    use crate::checks::chest;
    use crate::narrowing::MAPS_COMPASSES;

    /// The game's own magic, so the pool holds only the checks' items.
    pub(super) fn game(vanilla: bool, start: &[Item]) -> NewGame {
        NewGame {
            vanilla,
            start: starting::Start::of(start),
            ..Default::default()
        }
    }

    pub(super) fn holding(placements: &[Placement], hash: u64) -> &'static str {
        placements
            .iter()
            .find(|p| p.check.hash == hash)
            .unwrap()
            .item
            .get()
    }

    #[test]
    fn maps_and_compasses_move_as_their_dungeon_s_copies_to_any_chest() {
        needs_names!();
        let mut checks: Vec<_> = (1..=40)
            .map(|h| chest(h, &ItemName::of("Item_A")))
            .collect();
        checks[0].item = ItemName::of(MAPS_COMPASSES[0]);
        checks[1].item = ItemName::of(MAPS_COMPASSES[1]);
        checks[..2]
            .iter_mut()
            .for_each(|c| c.area = *crate::known::area::FOREST_TEMPLE);
        let new_game = NewGame {
            maps: MapsCompasses::Anywhere,
            ..game(false, &[])
        };
        let copies = [keys::pooled(&checks[0]), keys::pooled(&checks[1])];
        assert!(
            copies.iter().all(|c| crate::map_copies::is_copy(c)),
            "{copies:?}"
        );
        let none = Fixed::new();
        let mut moved = false;
        for seed in 0..20 {
            let p = shuffle(&checks, seed, &none, &new_game).unwrap();
            assert_eq!(p.len(), 40);
            for copy in copies {
                let at: Vec<_> = p.iter().filter(|p| p.item == copy).collect();
                assert_eq!(at.len(), 1);
                moved |= at[0].check.hash > 2;
            }
            assert!(
                p.iter()
                    .all(|p| !MAPS_COMPASSES.iter().any(|m| m.get() == p.item.get()))
            );
        }
        assert!(moved);
        let p = shuffle(&checks, 7, &none, &game(false, &[])).unwrap();
        assert_eq!(p.len(), 38);
    }

    /// Two plain chests and a key chest of each kind.
    pub(super) fn with_keys() -> Vec<ItemCheck> {
        vec![
            chest(1, &ItemName::of("Item_A")),
            chest(2, &ItemName::of("Item_B")),
            chest(3, keys::SMALL),
            chest(4, keys::BOSS),
        ]
    }

    #[test]
    fn starting_with_keys_lets_their_chests_in_and_keeps_the_keys_out() {
        needs_names!();
        let (checks, none) = (with_keys(), Fixed::new());
        let on = NewGame {
            keys: settings::DungeonKeys::Start,
            boss_keys: settings::BossKeys::Start,
            ..game(false, &[])
        };
        for vanilla in [false, true] {
            let new_game = NewGame {
                vanilla,
                ..on.clone()
            };
            for seed in 0..20 {
                let p = shuffle(&checks, seed, &none, &new_game).unwrap();
                assert_eq!(p.len(), 4);
                let mut dealt: Vec<_> = p.iter().map(|p| p.item).collect();
                dealt.sort();
                let red = keys::INSTEAD.get();
                assert_eq!(dealt, ["Item_A", "Item_B", red, red]);
                if vanilla {
                    assert_eq!((holding(&p, 3), holding(&p, 4)), (red, red));
                }
            }
        }
        let p = shuffle(&checks, 7, &none, &game(false, &[])).unwrap();
        assert_eq!(p.len(), 2);
        assert!(p.iter().all(|p| p.check.hash < 3));
    }

    #[test]
    fn a_pin_the_pool_lacks_leaves_the_key_stand_ins() {
        needs_names!();
        let red = keys::INSTEAD;
        let [a, fake] = ["Item_A", "Item_Fake"].map(ItemName::of);
        let mut pool = Pool {
            items: vec![a, *red, ItemName::of("Item_B"), *red],
            from: vec![1, 2, 3, 4],
        };
        pool.take(&fake, red);
        assert_eq!(pool.items, [&a, red, red]);
        pool.take(&a, red);
        assert_eq!(pool.items, [red, red]);
        // With only stand-ins left, one goes.
        pool.take(&fake, red);
        assert_eq!(pool.items, [red]);
    }

    #[test]
    fn vanilla_leaves_unplaced_chests_alone() {
        needs_names!();
        let checks = [
            chest(1, &ItemName::of("Item_A")),
            chest(2, &ItemName::of("Item_B")),
        ];
        let fixed = Fixed::from([(1, item::HOOKSHOT.to_string())]);
        let p = shuffle(&checks, 7, &fixed, &game(true, &[])).unwrap();
        assert_eq!(
            (holding(&p, 1), holding(&p, 2)),
            (item::HOOKSHOT.get(), "Item_B")
        );
        assert!(
            shuffle(
                &checks,
                7,
                &Fixed::from([(9, "X".into())]),
                &game(true, &[])
            )
            .is_err()
        );
    }

    #[test]
    fn a_starting_item_leaves_the_pool_for_a_filler() {
        needs_names!();
        let sword = item::SWORD_KOKIRI;
        let checks = [chest(1, sword), chest(2, &ItemName::of("Item_B"))];
        let none = Fixed::new();
        for vanilla in [false, true] {
            let p = shuffle(&checks, 7, &none, &game(vanilla, &[Item::KokiriSword])).unwrap();
            let mut all = [holding(&p, 1), holding(&p, 2)];
            all.sort();
            assert_eq!(all, ["Item_B", starting::FILLER]);
        }
        let p = shuffle(&checks, 7, &none, &game(true, &[Item::KokiriSword])).unwrap();
        assert_eq!(holding(&p, 1), starting::FILLER);
    }

    #[test]
    fn a_starting_item_names_the_check_whose_slot_it_left() {
        needs_names!();
        let sword = item::SWORD_KOKIRI;
        let checks = [
            chest(1, &ItemName::of("Item_A")),
            chest(2, sword),
            chest(3, &ItemName::of("Item_C")),
        ];
        // Plando takes chest 1's slot, which moves the slots after it.
        let fixed = Fixed::from([(1, "Item_B".to_string())]);
        for vanilla in [false, true] {
            let deal = deal(&checks, &fixed, &game(vanilla, &[Item::KokiriSword])).unwrap();
            assert_eq!(deal.started, [(*sword, 2)], "vanilla {vanilla}");
        }
    }

    #[test]
    fn a_starting_item_outside_the_pool_changes_nothing() {
        needs_names!();
        let checks = [
            chest(1, &ItemName::of("Item_A")),
            chest(2, &ItemName::of("Item_B")),
        ];
        let none = Fixed::new();
        let p = shuffle(&checks, 7, &none, &game(true, &[Item::DekuShield])).unwrap();
        assert_eq!((holding(&p, 1), holding(&p, 2)), ("Item_A", "Item_B"));
        let deal = deal(&checks, &none, &game(true, &[Item::DekuShield])).unwrap();
        assert!(deal.started.is_empty());
    }

    #[test]
    fn progressive_lines_hold_their_first_level() {
        needs_names!();
        let ([(hook, _), (long, _)], none) = (line(0), Fixed::new());
        // A rupee for the Magic Meter progressive items add.
        let green = pool::JUNK[0];
        let checks = [
            chest(1, hook),
            chest(2, long),
            chest(3, &ItemName::of("Item_B")),
            chest(4, green),
        ];
        // The scale line's Bronze Scale is held from the start, swimming
        // unshuffled, so a gold one hands out the Silver Scale first.
        let [silver, gold] = [1, 2].map(|l| progressive::LINES[3][l].0.get());
        let fixed = Fixed::from([(3, gold.into())]);
        for vanilla in [false, true] {
            let new_game = NewGame {
                on: Words::of([Setting::ProgressiveItems]),
                ..game(vanilla, &[])
            };
            let p = shuffle(&checks, 7, &none, &new_game).unwrap();
            let mut all = [1, 2, 3, 4].map(|h| holding(&p, h));
            all.sort();
            let mut want = ["Item_B", hook.get(), hook.get(), crate::magic::meter::METER];
            want.sort();
            assert_eq!(all, want);
            let p = shuffle(&checks, 7, &fixed, &new_game).unwrap();
            assert_eq!(holding(&p, 3), silver);
        }
        let p = shuffle(&checks, 7, &none, &game(true, &[])).unwrap();
        assert_eq!((holding(&p, 1), holding(&p, 2)), (hook.get(), long.get()));
    }

    /// A two level line from `progressive::LINES`.
    pub(super) fn line(i: usize) -> [(&'static ItemName, &'static ItemName); 2] {
        progressive::LINES[i].try_into().unwrap()
    }

    /// Two plain chests, a line, bombs, both gifts, and a rupee for the
    /// Magic Meter progressive items add.
    fn with_gifts() -> Vec<ItemCheck> {
        let [(hook, _), (long, _)] = line(0);
        let mut checks = vec![
            chest(1, &ItemName::of("Item_A")),
            chest(2, &ItemName::of("Item_B")),
            chest(3, hook),
            chest(4, long),
            chest(5, ammo::NEEDS[0].0),
        ];
        checks.extend((6..10).map(|n| chest(n, &ItemName::of("Item_A"))));
        // Room for the gifts that give a bag or a quiver's first level.
        checks.extend((1000..1010).map(|n| chest(n, &ItemName::of("Item_A"))));
        checks.push(chest(1010, pool::JUNK[0]));
        checks.extend(gifts::checks());
        checks
    }

    /// `with_gifts`, the scrubs, and chests enough to take what they can't
    /// hold.
    fn with_scrubs() -> Vec<ItemCheck> {
        let mut checks = with_gifts();
        checks.extend((10..40).map(|h| chest(h, &ItemName::of(&format!("Item_{h}")))));
        checks.extend(crate::scrubs::checks());
        checks
    }

    fn progressive(vanilla: bool, start: &[Item]) -> NewGame {
        NewGame {
            on: Words::of([Setting::ProgressiveItems]),
            ..game(vanilla, start)
        }
    }

    #[test]
    fn a_placed_added_item_is_dealt_once() {
        needs_names!();
        let bracelet = crate::power_bracelet::BRACELET;
        let mut checks: Vec<_> = (1..5).map(|n| chest(n, &ItemName::of("Item_A"))).collect();
        checks.extend((5..10).map(|n| chest(n, pool::JUNK[0])));
        let game = NewGame {
            on: Words::of([Setting::ShuffleLift]),
            ..game(false, &[])
        };
        let fixed = Fixed::from([(1, bracelet.to_string())]);
        for seed in 0..20 {
            let dealt = shuffle(&checks, seed, &fixed, &game).unwrap();
            let held = dealt.iter().filter(|p| p.item == bracelet).count();
            assert_eq!(held, 1, "seed {seed}");
        }
    }

    #[test]
    fn every_seed_deals_the_whole_pool() {
        needs_names!();
        let (checks, none) = (with_scrubs(), Fixed::new());
        let game = progressive(false, &[]);
        // A slot bottle's contents are rolled, so any bottle reads as one.
        let plain = |i: &ItemName| match bottles::is_bottle(i) && i != item::BOTTLE_LETTER {
            true => *item::BOTTLE,
            false => *i,
        };
        // The pool as this seed holds it: each check's item at the seed's
        // line level, and each added item traded in for a rupee. With
        // progressive items the meter stays in the magic line, so the
        // Wisdom fountain's copy reads as one too.
        let lines = progressive::Lines::of(&game);
        let mut pool: Vec<_> = checks
            .iter()
            .map(|c| plain(lines.first(pooled(c))))
            .collect();
        for item in pool::added(&game) {
            if let Some(at) = pool::JUNK
                .iter()
                .find_map(|j| pool.iter().position(|i| i == *j))
            {
                pool[at] = item;
            }
        }
        pool.sort();
        for seed in 0..200 {
            let p = shuffle(&checks, seed, &none, &game).unwrap();
            let mut dealt: Vec<_> = p.iter().map(|p| plain(&p.item)).collect();
            dealt.sort();
            assert_eq!(dealt, pool);
        }
    }

    #[test]
    fn plando_puts_an_item_that_asks_on_any_npc_gift_a_sale_included() {
        needs_names!();
        let checks = with_gifts();
        let bombs = |g: &gifts::Gift| Fixed::from([(g.hash(), ammo::NEEDS[0].0.to_string())]);
        let hook = |g: &gifts::Gift| Fixed::from([(g.hash(), line(0)[0].0.to_string())]);
        // Saria and the sales give the bombs or a Red Rupee, and the
        // Hookshot or the Longshot, by what Link owns.
        let sales = gifts::GIFTS.iter().filter(|g| g.is_sale());
        for g in std::iter::once(&gifts::GIFTS[0]).chain(sales) {
            assert!(shuffle(&checks, 7, &bombs(g), &game(false, &[])).is_ok());
            assert!(shuffle(&checks, 7, &hook(g), &game(false, &[])).is_ok());
            assert!(shuffle(&checks, 7, &hook(g), &progressive(true, &[])).is_ok());
        }
    }

    #[test]
    fn a_scrub_can_hold_a_song_a_medallion_or_a_stone() {
        needs_names!();
        let mut checks = with_scrubs();
        let plain = [item::MELODY_SUN_SONG, item::MEDAL_WATER, item::STONE_FIRE];
        checks.extend(
            plain
                .iter()
                .enumerate()
                .map(|(n, i)| chest(100 + n as u64, i)),
        );
        let scrub = crate::scrubs::SCRUBS[2].hash();
        for item in plain {
            let fixed = Fixed::from([(scrub, item.to_string())]);
            let dealt = shuffle(&checks, 7, &fixed, &game(false, &[])).unwrap();
            assert_eq!(
                dealt.iter().find(|p| p.check.hash == scrub).unwrap().item,
                item
            );
        }
    }

    #[test]
    fn vanilla_gifts_keep_their_own_item() {
        needs_names!();
        let (checks, none) = (with_gifts(), Fixed::new());
        let p = shuffle(&checks, 7, &none, &progressive(true, &[])).unwrap();
        // Weird Egg ✅ holds the cucco, so Malon's flow changes. A sale is
        // dealt holding its own item too: it sells once, at Merchant Price.
        let egg = |g: &gifts::Gift| g.item == item::WEIRD_EGG;
        for gift in &gifts::GIFTS {
            let own = if egg(gift) {
                item::ALARM_CUCCO
            } else {
                gift.item
            };
            assert_eq!(holding(&p, gift.hash()), own);
        }
        let d = drops(&checks, &p, Lines::default());
        assert!(
            gifts::GIFTS
                .iter()
                .all(|g| d.contains_key(&g.hash()) == (egg(g) || g.is_sale()))
        );
    }

    #[test]
    fn kept_chests_hold_their_own_item_and_the_rest_still_deal() {
        needs_names!();
        let sword = item::SWORD_KOKIRI;
        let mut checks = with_gifts();
        checks.push(chest(20, sword));
        let new_game = NewGame {
            keep_chests: true,
            ..game(false, &[Item::KokiriSword])
        };
        let none = Fixed::new();
        let d = deal(&checks, &none, &new_game).unwrap();
        assert!(!d.free.is_empty() && d.free.iter().all(|c| gifts::is_gift(c)));
        assert_eq!(d.items.len(), d.free.len());
        let held = |h| d.placed.iter().find(|p| p.check.hash == h).unwrap().item;
        assert_eq!(
            (held(2), held(20)),
            (ItemName::of("Item_B"), *starting::FILLER)
        );
    }

    /// The deal names the checks it kept, so the report can tell a kept
    /// check from a shuffled one that drew its own item. Vanilla mode keeps
    /// every free check too.
    #[test]
    fn the_deal_names_the_checks_it_kept() {
        needs_names!();
        let sword = item::SWORD_KOKIRI;
        let mut checks = with_gifts();
        checks.push(chest(20, sword));
        let none = Fixed::new();
        let mut new_game = NewGame {
            keep_chests: true,
            ..game(false, &[])
        };
        let d = deal(&checks, &none, &new_game).unwrap();
        assert!(d.kept.contains(&20));
        assert!(d.free.iter().all(|c| !d.kept.contains(&c.hash)));
        new_game.keep_chests = false;
        let song = gifts::GIFTS
            .iter()
            .find(|g| *g.item == *item::MELODY_SCARECROW_SONG)
            .unwrap()
            .hash();
        assert_eq!(
            deal(&checks, &none, &new_game).unwrap().kept,
            [song],
            "no pick keeps a check but Bonooru's song"
        );
        new_game.vanilla = true;
        let d = deal(&checks, &none, &new_game).unwrap();
        assert!(d.free.iter().all(|c| d.kept.contains(&c.hash)));
    }

    /// Bonooru's song is kept whatever the check-kind picks say, and its item
    /// never reaches the pool: every check behind Pierre reads the song, and
    /// the game grants it at his one node (issue #1402).
    #[test]
    fn the_song_stays_with_bonooru_whatever_the_picks_say() {
        needs_names!();
        let song = item::MELODY_SCARECROW_SONG;
        let hash = gifts::GIFTS
            .iter()
            .find(|g| *g.item == *item::MELODY_SCARECROW_SONG)
            .unwrap()
            .hash();
        let (checks, none) = (with_gifts(), Fixed::new());
        for keep_chests in [false, true] {
            for keep_gifts in [false, true] {
                let new_game = NewGame {
                    keep_chests,
                    keep_gifts,
                    ..game(false, &[])
                };
                let d = deal(&checks, &none, &new_game).unwrap();
                assert!(d.kept.contains(&hash), "{keep_chests} {keep_gifts}");
                assert!(!d.items.contains(song), "{keep_chests} {keep_gifts}");
            }
        }
    }

    #[test]
    fn a_starting_fairy_ocarina_leaves_the_other_to_upgrade() {
        needs_names!();
        let (checks, none) = (with_gifts(), Fixed::new());
        let fairy = item::OCARINA_FAIRY.get();
        let [saria, zelda] = [0, 1].map(|i| gifts::GIFTS[i].hash());
        let p = shuffle(&checks, 7, &none, &progressive(true, &[Item::FairyOcarina])).unwrap();
        assert_eq!(holding(&p, saria), starting::FILLER);
        assert_eq!(holding(&p, zelda), item::OCARINA_TIME);
        let p = shuffle(
            &checks,
            7,
            &none,
            &progressive(false, &[Item::FairyOcarina]),
        )
        .unwrap();
        let held: Vec<_> = p.iter().filter(|p| p.item == fairy).collect();
        assert_eq!(held.len(), 1, "one Fairy Ocarina left");
        assert!(p.iter().any(|p| p.item == starting::FILLER));
    }

    #[test]
    fn a_deal_with_no_junk_for_the_magic_meter_is_refused() {
        needs_names!();
        let magic = NewGame {
            on: Words::of([Setting::ShuffleMagicMeter]),
            ..Default::default()
        };
        let none = Fixed::new();
        let bare = [
            chest(1, &ItemName::of("Item_A")),
            chest(2, &ItemName::of("Item_B")),
        ];
        let err = deal(&bare, &none, &magic).err().unwrap();
        assert!(err.to_string().contains("for Magic Meter:"), "{err}");
        let roomy = [chest(1, &ItemName::of("Item_A")), chest(2, pool::JUNK[0])];
        let dealt = deal(&roomy, &none, &magic).unwrap();
        assert_eq!(dealt.traded.len(), 1);
    }

    #[test]
    fn met_zelda_pins_the_letter_and_deals_no_cucco() {
        needs_names!();
        let checks = with_gifts();
        let none = Fixed::new();
        let hash = |i: &ItemName| gifts::GIFTS.iter().find(|g| g.item == i).unwrap().hash();
        let count = |p: &[Placement], i: &ItemName| p.iter().filter(|p| p.item == i.get()).count();
        let met = NewGame {
            on: Words::of([Setting::MetZelda]),
            ..game(false, &[])
        };
        for seed in 0..20 {
            let p = shuffle(&checks, seed, &none, &met).unwrap();
            assert_eq!(
                holding(&p, hash(item::ZELDA_LETTER)),
                item::ZELDA_LETTER.get()
            );
            assert_eq!(count(&p, item::ZELDA_LETTER), 1, "seed {seed}");
            assert_eq!(count(&p, item::ALARM_CUCCO), 0, "seed {seed}");
            assert_eq!(count(&p, item::WEIRD_EGG), 0, "seed {seed}");
        }
        let p = shuffle(&checks, 0, &none, &game(false, &[])).unwrap();
        // Weird Egg ✅ holds the cucco, and nothing deals the egg.
        assert_eq!(count(&p, item::ALARM_CUCCO), 1);
        assert_eq!(count(&p, item::WEIRD_EGG), 0);
        // A plando can't put anything else at the letter's check.
        let hook = Fixed::from([(hash(item::ZELDA_LETTER), line(0)[0].0.to_string())]);
        assert!(deal(&checks, &hook, &met).is_err());
    }

    #[test]
    fn gerudo_fortress_freed_deals_the_card_with_no_check_of_its_own() {
        needs_names!();
        let on = [
            crate::settings::GerudoFortress::Freed.at(),
            At::On(Setting::NpcGifts),
        ];
        let freed = NewGame {
            on: Words::of(on),
            ..game(false, &[])
        };
        let mut checks = with_gifts();
        checks.retain(|c| gifts::of(c).is_none_or(|g| g.dealt(&freed.on)));
        let none = Fixed::new();
        for seed in 0..20 {
            let p = shuffle(&checks, seed, &none, &freed).unwrap();
            assert!(p.iter().all(|p| p.check.item != item::TOKEN_GERUDO.get()));
            let cards = p.iter().filter(|p| p.item == item::TOKEN_GERUDO.get());
            assert_eq!(cards.count(), 1, "seed {seed}");
        }
    }

    /// Everything the pool's filler comes from, shuffled, and `more`.
    fn everything(more: &[(Setting, serde_json::Value)]) -> NewGame {
        let on = [
            Setting::Chests,
            Setting::Freestanding,
            Setting::LooseItems,
            Setting::Fairies,
            Setting::Trees,
            Setting::Signs,
            Setting::Rocks,
            Setting::Hives,
            Setting::Fishsanity,
            Setting::ButterflyFairies,
            Setting::Shopsanity,
            Setting::Merchants,
            Setting::Cows,
            Setting::NpcGifts,
            Setting::Songs,
            Setting::Bushes,
            Setting::BossHearts,
            Setting::Crates,
            Setting::Beggar,
            Setting::Grass,
            Setting::Pots,
            Setting::GoldSkulltulas,
            Setting::RunningRace,
            Setting::FishermansHat,
        ];
        let mut settings: Settings = on.map(|id| (id, true.into())).into();
        settings.set(Setting::Frogs, Frogs::All);
        settings.set(Setting::Scrubs, Scrubs::All);
        settings.extend(more.iter().cloned());
        NewGame::from_settings(&settings).unwrap()
    }

    fn count(items: &[ItemName], of: &[&ItemName]) -> usize {
        items.iter().filter(|i| of.contains(i)).count()
    }

    /// How many checks each source fills with everything shuffled.
    #[test]
    fn every_source_fills_its_checks() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut fillers = HashMap::new();
        let mut counts: BTreeMap<_, usize> = BTreeMap::new();
        for c in crate::holders::roster::dealt(&romfs, &everything(&[])).unwrap() {
            // A check in two maps is one source's in both.
            match fillers.insert(c.hash, c.filler) {
                Some(other) => assert_eq!(other, c.filler, "{}", c.hash),
                None => {
                    if let Some(f) = c.filler {
                        *counts.entry((f, c.item)).or_default() += 1;
                    }
                }
            }
        }
        let want = [
            (Filler::Fish, item::T_BOX_RUPEE_BLUE, 38),
            (Filler::Signs, item::OBJ_RUPEE_GREEN, 113),
            (Filler::Plants, item::OBJ_RUPEE_GREEN, 210),
            (Filler::Rocks, item::OBJ_RUPEE_GREEN, 104),
            (Filler::Drops, item::OBJ_HEART, 575),
            (Filler::Thanks, item::OBJ_RUPEE_PURPLE, 7),
            (Filler::Refills, item::T_BOX_RUPEE_RED, 20),
        ];
        let want = want.map(|(f, item, n)| ((f, *item), n));
        assert_eq!(counts, want.into());
    }

    /// A real pool: each row's checks turn gold and nothing else moves, and
    /// a full trade leaves no rupee it may take.
    #[test]
    fn a_pool_deals_what_the_rows_pick() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gold = [item::T_BOX_RUPEE_GOLD, item::OBJ_RUPEE_GOLD];
        let rich = [
            gold[0],
            gold[1],
            item::T_BOX_RUPEE_PURPLE,
            item::OBJ_RUPEE_PURPLE,
        ];
        let usual = everything(&[]);
        let checks = crate::holders::roster::dealt(&romfs, &usual).unwrap();
        let none = Fixed::new();
        let pool = |g: &NewGame| deal(&checks, &none, g).unwrap().items;
        let before = pool(&usual);
        for (row, n) in [
            (Setting::FillerSigns, 113),
            (Setting::FillerPlants, 210),
            (Setting::FillerBoulders, 104),
            (Setting::FillerBreakables, 575),
        ] {
            let after = pool(&everything(&[(row, Brings::Gold.into())]));
            assert_eq!(after.len(), before.len());
            let moved = before.iter().zip(&after).filter(|(a, b)| a != b).count();
            assert_eq!(moved, n, "{row}");
            assert_eq!(count(&after, &gold), count(&before, &gold) + n, "{row}");
        }
        let traded = pool(&everything(&[(Setting::RupeesForAmmo, 100.into())]));
        let left = |p: &[ItemName]| p.iter().filter(|i| i.contains("Rupee")).count();
        assert_eq!(left(&traded), count(&traded, &rich));
        assert_eq!(count(&traded, &rich), count(&before, &rich));
    }

    /// A seed deals packs alone, a pinned loose bomb as one too, and a check
    /// left out of the shuffle keeps what the game has there.
    #[test]
    fn a_pool_holds_packs_and_a_kept_check_its_own() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let new_game = |sizes: Sizes| {
            let mut settings = crate::settings::every_shuffle();
            settings.set(Setting::PackSizes, sizes);
            NewGame::from_settings(&settings).unwrap()
        };
        let normal = new_game(Sizes::Normal);
        let dealt = crate::holders::roster::dealt(&romfs, &normal).unwrap();
        let loose = |item: &ItemName| given(Sizes::Normal, item).is_some();
        let own = dealt.iter().find(|c| loose(&c.item)).unwrap().hash;
        let pin = Fixed::from([(own, item::OBJ_BOMB.to_string())]);
        let packed = deal(&dealt, &pin, &normal).unwrap();
        assert_eq!(packed.placed[0].item, item::BOMB_BUNDLE_SMALL.get());
        assert!(!packed.items.iter().any(&loose));
        let none = Fixed::new();
        let vanilla = deal(&dealt, &none, &new_game(Sizes::Vanilla)).unwrap();
        assert!(vanilla.items.iter().any(loose));
        let left = [own].into();
        let kept = crate::shuffle::deal_keeping(&dealt, &none, &normal, &left).unwrap();
        let held = kept.placed.iter().find(|p| p.check.hash == own).unwrap();
        assert_eq!(held.item, held.check.item);
    }
}
