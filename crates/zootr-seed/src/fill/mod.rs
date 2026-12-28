//! Glitchless placement. Each important item goes where logic proves Link
//! can reach it without that item, then filler takes the rest. A check
//! logic can't prove a way into only ever gets filler, and so does one the
//! player's exclusion list names.

use std::collections::{HashMap, HashSet};

use anyhow::{Result, anyhow, bail};
use ounce_formats::par_map;

use crate::boss_rewards;
use crate::checks::ItemCheck;
use crate::gifts;
use crate::known::ItemName;
use crate::logic::held::{everything, start};
use crate::logic::scope::Inside;
use crate::logic::spend::Sim;
use crate::logic::{Play, World};
use crate::narrowing::{self, Let};
use crate::progress::Run;
use crate::rng::Rng;
use crate::rules::Have;
use crate::settings::NewGame;
use crate::shuffle::{self, Deal, Placement};

/// Deals tried before a seed gives up.
pub const TRIES: u64 = 40;

/// Items a try moves for others before it gives up.
const MOVES: usize = 50;

/// What each check holds before the deal: its vanilla item, or plando's.
pub fn fixed<'a>(checks: &'a [ItemCheck], deal: &Deal<'a>) -> HashMap<u64, &'a str> {
    let free: HashSet<u64> = deal.free.iter().map(|c| c.hash).collect();
    let mut at: HashMap<u64, &str> = checks
        .iter()
        .filter(|c| !free.contains(&c.hash))
        .map(|c| (c.hash, crate::keys::held(c)))
        .collect();
    at.extend(deal.placed.iter().map(|p| (p.check.hash, p.item.get())));
    at
}

/// The free checks logic can show a way into with every item.
pub fn provable(world: &World, checks: &[ItemCheck], deal: &Deal, start: &Have) -> HashSet<u64> {
    let pool = deal.items.iter().map(|i| i.get());
    let reached = world
        .play(&everything(start, pool), &fixed(checks, deal))
        .reached;
    let free = deal.free.iter().map(|c| c.hash);
    free.filter(|h| reached.contains(h)).collect()
}

/// The free checks impossible on this seed: logic reaches no copy of them
/// with every item, and review listed them (`impossible::listed`), so a
/// gap in logic never counts. Generation leaves them out of the shuffle
/// with their own item (`shuffle::deal_keeping`).
pub fn impossible(world: &World, checks: &[ItemCheck], deal: &Deal, start: &Have) -> HashSet<u64> {
    let provable = provable(world, checks, deal, start);
    let free = deal.free.iter().map(|c| c.hash);
    free.filter(|h| !provable.contains(h) && crate::impossible::listed(*h))
        .collect()
}

/// Whether logic reaches Ganondorf once Link holds every item in `deal`.
pub fn beatable(world: &World, checks: &[ItemCheck], deal: &Deal, start: &Have) -> bool {
    let all = everything(start, deal.items.iter().map(|i| i.get()));
    world.beaten(&world.play(&all, &fixed(checks, deal)).have)
}

pub struct Filled<'a> {
    pub placements: Vec<Placement<'a>>,
    /// Free checks logic can't prove a way into. They hold filler.
    pub unprovable: Vec<&'a ItemCheck>,
    /// Free checks the exclusion list names. They hold filler too.
    pub excluded: Vec<&'a ItemCheck>,
    /// The seed played from a new game.
    pub play: Play,
    /// What every check holds, dealt or not.
    pub at: HashMap<u64, &'a str>,
    /// What the spend sim found stuck ([`Sim::stuck`]) in each try it threw
    /// out before this one.
    pub stuck: Vec<String>,
}

/// Deal `deal` with logic, trying up to `TRIES` shuffles. A stop lands
/// between tries. With `sim`, a try the spend sim finds stuck is logged
/// and thrown out, in every key mode. The free checks
/// `new_game.excluded` names take filler only, and their own items stay in
/// the pool to land elsewhere.
pub fn fill<'a>(
    world: &World,
    sim: Option<&Sim>,
    checks: &'a [ItemCheck],
    deal: Deal<'a>,
    seed: u64,
    new_game: &NewGame,
    run: &Run,
) -> Result<Filled<'a>> {
    let start = start(new_game);
    let base = fixed(checks, &deal);
    let provable = provable(world, checks, &deal, &start);
    let excluded = |h: &u64| new_game.excluded.contains(h);
    let placeable: HashSet<u64> = provable.iter().copied().filter(|h| !excluded(h)).collect();
    let mentioned = world.items();
    let important = |i: &ItemName| mentioned.contains(i.get());
    let open = Let::of(new_game);
    let inside = match open.pins_any() {
        true => Inside::of(world, checks),
        false => Inside::default(),
    };
    shuffle::kept_inside(&deal.placed, open, &inside)?;
    let may = |c: &ItemCheck, i: &ItemName| narrowing::holds(c, i, open, &inside);
    // A copy a pick pins to a region has to be dealt ahead of everything
    // that may go anywhere: the filler spends the region's checks first,
    // and then nothing is left the copy may land in. A key goes ahead of a
    // map or compass, since only some of its dungeon's checks are in reach
    // without it ([`Let::pins`]).
    let pinned = |i: &ItemName| open.pins(i);
    let mut last = None;
    let mut stuck = Vec::new();
    for t in 0..TRIES {
        run.detail(format!("try {} of {TRIES}", t + 1));
        run.check()?;
        let mut rng = Rng::new(seed.wrapping_add(t));
        match once(
            world, &deal, &base, &provable, &placeable, new_game, &start, &important, &pinned,
            &mut rng, &may,
        ) {
            Ok((dealt, at, play)) => {
                if let Some(why) = sim.and_then(|s| s.stuck(world, &start, &at, &play)) {
                    log::warn!("seed {seed}, try {}: {why}", t + 1);
                    last = Some(anyhow!("{why}"));
                    stuck.push(why);
                    continue;
                }
                let mut placements = deal.placed.clone();
                placements.extend(dealt);
                let unprovable = deal.free.iter().filter(|c| !provable.contains(&c.hash));
                let listed = deal.free.iter().filter(|c| excluded(&c.hash));
                return Ok(Filled {
                    placements,
                    unprovable: unprovable.copied().collect(),
                    excluded: listed.copied().collect(),
                    play,
                    at,
                    stuck,
                });
            }
            Err(e) => last = Some(e),
        }
    }
    let why = last.map_or(String::new(), |e| format!("{e:#}"));
    let listed = deal.free.iter().filter(|c| excluded(&c.hash)).count();
    let list = match listed {
        0 => String::new(),
        n => format!(" with the exclusion list's {n} checks holding filler only"),
    };
    bail!("no beatable seed in {TRIES} tries{list}. The last: {why}")
}

/// One try: Link's Pocket its reward and each boss theirs first, where the
/// picks say so ([`boss_rewards`]), then the copies a pick pins to a region,
/// keys ahead of maps and compasses, then the important items, each where
/// Link reaches it without it at one of the `placeable` checks, then filler,
/// gifts first since they can't hold everything. Every `provable` check has
/// to be reached.
///
/// An important item with nowhere left takes a dealt one's check, and that
/// one is dealt again. Link reaches the check all the same: he holds what
/// isn't dealt yet, the moved item with it.
#[allow(clippy::too_many_arguments)]
fn once<'a>(
    world: &World,
    deal: &Deal<'a>,
    base: &HashMap<u64, &'a str>,
    provable: &HashSet<u64>,
    placeable: &HashSet<u64>,
    new_game: &NewGame,
    start: &Have,
    important: &dyn Fn(&ItemName) -> bool,
    pinned: &dyn Fn(&ItemName) -> u8,
    rng: &mut Rng,
    may: &dyn Fn(&ItemCheck, &ItemName) -> bool,
) -> Result<(Vec<Placement<'a>>, HashMap<u64, &'a str>, Play)> {
    let (mut empty, mut items) = (deal.free.clone(), deal.items.clone());
    let pocket = boss_rewards::pocket(&mut empty, &mut items, new_game, rng);
    // The checks that take a reward ahead of anything else.
    let seats: HashSet<u64> = (empty.iter())
        .filter(|c| boss_rewards::seats(c, new_game, pocket.is_some()))
        .map(|c| c.hash)
        .filter(|h| placeable.contains(h))
        .collect();
    let seated = |i: &ItemName| !seats.is_empty() && gifts::is_dungeon_reward(i);
    let (mut todo, mut filler): (Vec<ItemName>, Vec<ItemName>) =
        (items.into_iter()).partition(|i| important(i) || pinned(i) > 0 || seated(i));
    rng.shuffle(&mut todo);
    rng.shuffle(&mut filler);
    // The loop pops from the back, so the rewards sort to the end, behind
    // the pinned copies: a copy could take a seat. A person's soul comes
    // next, while the first checks are still free: the seed opens on few of
    // them, and one that gates its giver has to land there.
    todo.sort_by_key(|i| (seated(i), pinned(i), crate::living::is_soul(i)));
    rng.shuffle(&mut empty);
    let mut at = base.clone();
    at.extend(pocket.iter().map(|p| (p.check.hash, p.item.get())));
    let mut dealt = Vec::from_iter(pocket);
    let mut moves = MOVES;
    while let Some(item) = todo.pop() {
        let mut have = start.clone();
        todo.iter().for_each(|i| have.add(i));
        let reached = world.play(&have, &at).reached;
        // A reward past the last seat lands anywhere, as does any item at a
        // seat no reward is left for.
        let sits = seated(&item) && empty.iter().any(|c| seats.contains(&c.hash));
        let open = if sits { &seats } else { placeable };
        let takes =
            |c: &ItemCheck| open.contains(&c.hash) && reached.contains(&c.hash) && may(c, &item);
        let Some(spot) = empty.iter().position(|c| takes(c)) else {
            let movable = |i: &ItemName| pinned(i) == 0 && !gifts::is_dungeon_reward(i);
            let held: Vec<usize> = (0..dealt.len())
                .filter(|&d| takes(dealt[d].check) && movable(&dealt[d].item))
                .collect();
            if held.is_empty() || moves == 0 {
                bail!("nowhere Link reaches without {item} can hold it");
            }
            moves -= 1;
            let spot = &mut dealt[*rng.pick(&held)];
            at.insert(spot.check.hash, item.get());
            todo.push(std::mem::replace(&mut spot.item, item));
            continue;
        };
        let check = empty.swap_remove(spot);
        at.insert(check.hash, item.get());
        dealt.push(Placement { check, item });
    }
    // Stable, so gifts come first and the rest keep their shuffle.
    empty.sort_by_key(|c| !gifts::is_gift(c));
    for check in empty {
        let Some(i) = filler.iter().position(|f| may(check, f)) else {
            bail!("no filler left that {} can hold", check.holder);
        };
        let item = filler.swap_remove(i);
        at.insert(check.hash, item.get());
        dealt.push(Placement { check, item });
    }
    let play = world.play(start, &at);
    if let Some(missed) = provable.iter().find(|h| !play.reached.contains(h)) {
        let c = deal.free.iter().find(|c| c.hash == *missed);
        let name = c.map_or(String::new(), |c| format!("{} {} ", c.area, c.holder));
        bail!("{name}({missed}) is out of reach");
    }
    Ok((dealt, at, play))
}

/// Whether Link reaches Ganondorf with none of what `checks` hold, by
/// hash. True where logic shows no way to him with them either: leaving
/// them costs him nothing then.
pub fn skips(world: &World, start: &Have, filled: &Filled, checks: &HashSet<u64>) -> bool {
    let beaten = |at: &HashMap<u64, &str>| world.beaten(&world.play(start, at).have);
    let mut without = filled.at.clone();
    without.retain(|hash, _| !checks.contains(hash));
    beaten(&without) || !beaten(&filled.at)
}

/// Way of the Hero: each placed check whose item Link can't reach Ganondorf
/// without, by hash. Empty when logic shows no way to him at all.
pub fn way(world: &World, start: &Have, filled: &Filled) -> Vec<u64> {
    let beaten = |at: &HashMap<u64, &str>| world.beaten(&world.play(start, at).have);
    if !beaten(&filled.at) {
        return Vec::new();
    }
    let mentioned = world.items();
    let needed = |p: &&Placement| {
        let mut without = filled.at.clone();
        without.remove(&p.check.hash);
        !beaten(&without)
    };
    let placed = filled.placements.iter();
    let important: Vec<&Placement> = placed
        .filter(|p| mentioned.contains(p.item.get()))
        .collect();
    // Each is a playthrough of its own, so they run on every core.
    let needed = par_map(&important, needed);
    let needed = important.iter().zip(needed).filter(|(_, needed)| *needed);
    needed.map(|(p, _)| p.check.hash).collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::{Arc, Mutex};

    use oot_api::{Ability, Check};

    use super::*;
    use crate::checks::chest;
    use crate::game::dev_dump;
    use crate::grid::section;
    use crate::pouch::Pouch;
    use crate::progress::{self, StepEvent};
    use crate::rules::{Book, Ctx, Need};
    use crate::settings::{Bombchus, Setting, Settings};
    use crate::starting::{self, Start};
    use crate::vocab::Item;
    use crate::world::Era;
    use zootr_logic::engine::fixture::{A, B, C, at, hill, item};

    /// Starting items the rules know as another: the item logic asks for
    /// when Link holds the starting one.
    const RULE_ITEMS: &[(Item, Item)] = &[
        (Item::MagicBeans, Item::MagicBean),
        (Item::GoldSkulltulaTokens, Item::GoldSkulltulaToken),
        (Item::DekuShield, Item::DekuShieldChest),
        (Item::HylianShield, Item::HylianShieldChest),
        (Item::Bottle1, Item::Bottle),
        (Item::Bottle2, Item::Bottle),
        (Item::Bottle3, Item::Bottle),
        (Item::Bottle4, Item::Bottle),
        (Item::Bottle5, Item::Bottle),
        (Item::DekuSticks, Item::StickBag),
    ];

    /// The item logic asks for when Link starts with `item`, if it does.
    fn rule_item(item: Item) -> Option<Item> {
        let other = RULE_ITEMS.iter().find(|(start, _)| *start == item);
        let rule = other.map_or(item, |&(_, rule)| rule);
        rule.held().map(|_| rule)
    }

    /// A seed's new game starting with `items`, settled to its pouch as
    /// `generate` does, on the Randomizer favorite plus `settings`.
    fn starting_with(pouch: &Pouch, items: &[Item], settings: Settings) -> NewGame {
        let start = serde_json::to_value(Start::of(items)).unwrap();
        let mut settings = crate::settings::favorites::randomizer_and(settings);
        settings.set(Setting::StartInventory, start);
        let mut new_game = NewGame::from_settings(&settings).unwrap();
        let pouch = crate::inventory::seeded(pouch.clone(), &new_game);
        new_game.settle_start(&pouch);
        new_game
    }

    /// Whether logic's start for `new_game` meets rule `text`.
    fn starts_meeting(book: &Book, new_game: &NewGame, rule: impl AsRef<str>) -> bool {
        let need = book.resolve(rule, &Ctx::unrolled(new_game)).unwrap();
        need.met(&start(new_game), Era::Adult)
    }

    /// Every item Link can start with meets the rule word for it, with
    /// progressive items on or off.
    fn starting_items_meet_their_words(progressive: bool) {
        let Some(romfs) = dev_dump() else { return };
        let (book, pouch) = (Book::built_in().unwrap(), Pouch::load(&romfs).unwrap());
        let mut failed = Vec::new();
        // The souls start together: a new game for each took over a second.
        let (souls, others): (Vec<_>, Vec<_>) = (Item::all_slots())
            .filter(|(item, actor)| {
                let barred = section(actor).is_some_and(|s| starting::BARRED.contains(&s));
                // Kept only beside a cap: its own test below.
                !barred && *item != Item::Bombchus && rule_item(*item).is_some()
            })
            .map(|(item, _)| item)
            .partition(|item| zootr_ids::living::SOULS.iter().any(|s| s.item == *item));
        let starts: Vec<&[Item]> = others.chunks(1).chain([&souls[..]]).collect();
        for items in &starts {
            let mut settings = Settings::from([
                (Setting::ProgressiveItems, progressive.into()),
                // So a starting Bombchu Bag stays in the seed.
                (Setting::Bombchus, Bombchus::Bag.into()),
                // And a starting soul.
                (Setting::ShuffleBossSouls, true.into()),
                (Setting::ShuffleGanonsSoul, true.into()),
                // So does a building's key.
                (Setting::LockOverworldDoors, true.into()),
            ]);
            settings.extend(zootr_ids::living::settings().map(|id| (id, true.into())));
            let new_game = starting_with(&pouch, items, settings);
            for &item in *items {
                let rule = rule_item(item).unwrap();
                if !starts_meeting(book, &new_game, rule.held().unwrap().get()) {
                    failed.push(format!("{item} (item:{rule})"));
                }
            }
        }
        assert!(failed.is_empty(), "logic misses:\n{}", failed.join("\n"));
    }

    #[test]
    fn every_starting_item_meets_the_rule_word_for_it() {
        needs_names!();
        starting_items_meet_their_words(false);
    }

    #[test]
    fn every_progressive_starting_item_meets_the_rule_word_for_it() {
        needs_names!();
        starting_items_meet_their_words(true);
    }

    #[test]
    fn starting_bombchus_are_bombchus_once_something_caps_them() {
        needs_names!();
        let Some(romfs) = dev_dump() else { return };
        let (book, pouch) = (Book::built_in().unwrap(), Pouch::load(&romfs).unwrap());
        let chus = |items: &[Item]| {
            let settings = Settings::from([(Setting::Bombchus, Bombchus::BombBag.into())]);
            starts_meeting(
                book,
                &starting_with(&pouch, items, settings),
                Ability::Bombchus,
            )
        };
        assert!(chus(&[Item::BombBag, Item::Bombchus]));
        assert!(!chus(&[Item::BombBag]));
    }

    /// The checks on the hill Link starts on, then the one in the cave
    /// off it.
    const HILL: [u64; 3] = [1, 2, 3];
    const CAVE: u64 = 4;

    /// A hill with a cave past `A`, where the goal takes `B`.
    fn world() -> World {
        let checks = HILL.map(|h| at(h, 0, Need::Always));
        let cave = at(CAVE, 1, Need::Always);
        let mut graph = hill(item(A), [&checks[..], &[cave]].concat(), vec![]);
        graph.goal = vec![(1, item(B))];
        World::of(graph)
    }

    /// A chest at each check of [`world`].
    fn chests() -> Vec<ItemCheck> {
        let all = HILL.into_iter().chain([CAVE]);
        all.map(|h| chest(h, &ItemName::of(C))).collect()
    }

    /// `items` to deal among `checks`, one each.
    fn deal<'a>(checks: &'a [ItemCheck], items: [&str; 4]) -> Deal<'a> {
        Deal {
            placed: vec![],
            free: checks.iter().collect(),
            items: items.map(ItemName::of).to_vec(),
            filled: Default::default(),
            started: Default::default(),
            added: vec![],
            traded: vec![],
            junk: vec![],
            kept: vec![],
        }
    }

    /// Try `seed` of [`world`] with `items` dealt, `excluded` on the
    /// player's list.
    fn filled<'a>(
        checks: &'a [ItemCheck],
        items: [&str; 4],
        excluded: &[u64],
        seed: u64,
    ) -> Result<Filled<'a>> {
        let new_game = NewGame {
            excluded: excluded.iter().copied().collect(),
            ..NewGame::default()
        };
        let (deal, run) = (deal(checks, items), Run::silent());
        fill(&world(), None, checks, deal, seed, &new_game, &run)
    }

    /// The checks holding `item`.
    fn holding(filled: &Filled, item: &str) -> Vec<u64> {
        let held = filled.placements.iter().filter(|p| p.item.get() == item);
        held.map(|p| p.check.hash).collect()
    }

    #[test]
    fn an_item_logic_asks_for_lands_where_link_gets_without_it() {
        let checks = chests();
        let mut seen = BTreeSet::new();
        for seed in 0..40 {
            let filled = filled(&checks, [A, B, C, C], &[], seed * TRIES).unwrap();
            assert!(world().beaten(&filled.play.have), "seed {seed}");
            seen.extend(holding(&filled, A));
            seen.extend(holding(&filled, B).iter().map(|h| h * 10));
        }
        let anywhere = [1, 2, 3, 10, 20, 30, 40];
        assert_eq!(seen, BTreeSet::from(anywhere), "A never opens its own cave");
    }

    #[test]
    fn the_way_is_every_check_the_goal_is_lost_without() {
        let checks = chests();
        let on_way = |items| {
            let filled = filled(&checks, items, &[CAVE], 0).unwrap();
            let mut on = way(&world(), &Have::default(), &filled);
            on.sort();
            let mut held = holding(&filled, A);
            held.extend(holding(&filled, B));
            held.sort();
            (on, held, holding(&filled, B))
        };
        let (on, both, _) = on_way([A, B, C, C]);
        assert_eq!(on, both);
        let (on, _, b) = on_way([A, A, B, C]);
        assert_eq!(on, b, "either A on the hill opens the cave");
    }

    #[test]
    fn a_stop_between_tries_ends_the_fill_with_stopped() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let run = Run::silent();
        let (stopper, heard) = (run.stopper(), seen.clone());
        let run = run.with(move |e| {
            if let StepEvent::Detail { text } = e {
                heard.lock().unwrap().push(text.clone());
                stopper.stop();
            }
        });
        let checks = chests();
        let deal = deal(&checks, [A, B, C, C]);
        let filled = fill(&world(), None, &checks, deal, 0, &NewGame::default(), &run);
        let e = filled.err().expect("the fill went on");
        assert!(progress::stopped(&e).is_some(), "{e:#}");
        assert_eq!(*seen.lock().unwrap(), [format!("try 1 of {TRIES}")]);
    }

    /// With the list leaving one check on the hill, `A` has to go there, and
    /// `B` past it: a try that dealt `B` there first moves it.
    #[test]
    fn an_item_with_nowhere_left_takes_the_place_of_one_that_can_move() {
        let checks = chests();
        for seed in 0..40 {
            let tries = Arc::new(Mutex::new(0));
            let heard = tries.clone();
            let run = Run::silent().with(move |e| {
                if let StepEvent::Detail { .. } = e {
                    *heard.lock().unwrap() += 1;
                }
            });
            let new_game = NewGame {
                excluded: HashSet::from([2, 3]).into_iter().collect(),
                ..NewGame::default()
            };
            let deal = deal(&checks, [A, B, C, C]);
            let filled = fill(&world(), None, &checks, deal, seed, &new_game, &run).unwrap();
            assert_eq!(holding(&filled, A), [1], "seed {seed}");
            assert_eq!(holding(&filled, B), [CAVE], "seed {seed}");
            assert_eq!(*tries.lock().unwrap(), 1, "seed {seed}");
        }
    }

    /// Gerudo Valley's rock past the big bridge in the child's map is on the
    /// reviewed list.
    #[test]
    fn a_check_is_impossible_only_when_listed_and_out_of_reach() {
        let listed = Check::GVNearBridgeChildRock.hash();
        let checks = [listed, 1].map(|h| chest(h, &ItemName::of(C)));
        let out = |shut: Need| {
            let there = checks.iter().map(|c| at(c.hash, 1, Need::Always));
            let world = World::of(hill(shut, there.collect(), vec![]));
            let deal = Deal {
                items: vec![ItemName::of(A); 2],
                ..deal(&checks, [C; 4])
            };
            let start = Have::default();
            (
                provable(&world, &checks, &deal, &start),
                impossible(&world, &checks, &deal, &start),
            )
        };
        assert_eq!(out(Need::Never), (HashSet::new(), HashSet::from([listed])));
        let both = HashSet::from([listed, 1]);
        assert_eq!(out(item(A)), (both, HashSet::new()), "one A opens it");
    }

    #[test]
    fn an_excluded_check_holds_filler_and_the_pool_stays_whole() {
        let checks = chests();
        for seed in 0..40 {
            let filled = filled(&checks, [A, B, C, C], &[1, CAVE], seed * TRIES).unwrap();
            let mut junk = holding(&filled, C);
            junk.sort();
            assert_eq!(junk, [1, CAVE], "seed {seed}");
            let listed: Vec<u64> = filled.excluded.iter().map(|c| c.hash).collect();
            assert_eq!(listed, [1, CAVE]);
        }
    }

    #[test]
    fn an_excluded_check_the_seed_does_not_deal_changes_nothing() {
        let checks = chests();
        let placed = |excluded: &[u64]| -> Vec<(u64, ItemName)> {
            let filled = filled(&checks, [A, B, C, C], excluded, 3).unwrap();
            let placed = filled.placements.iter();
            placed.map(|p| (p.check.hash, p.item)).collect()
        };
        assert_eq!(placed(&[99]), placed(&[]));
    }

    #[test]
    fn an_exclusion_list_with_no_room_left_fails_naming_itself() {
        let checks = chests();
        let e = filled(&checks, [A, B, C, C], &HILL, 0).err();
        let e = format!("{:#}", e.expect("the fill found room"));
        let list = "the exclusion list's 3 checks holding filler only";
        assert!(e.contains(list), "{e}");
    }
}
