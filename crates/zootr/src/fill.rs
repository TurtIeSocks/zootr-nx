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
use crate::logic::spend::{self, Sim};
use crate::logic::{Play, World};
use crate::narrowing::{self, Let};
use crate::progress::Run;
use crate::rng::Rng;
use crate::rules::Have;
use crate::settings::NewGame;
use crate::shuffle::{Deal, Placement};

/// Deals tried before a seed gives up.
pub const TRIES: u64 = 20;

/// What a new game starts with: its starting items, every dungeon key
/// copy its keys settings hold from the start, every map and compass copy
/// its maps setting holds, what presets hand over, and what their edits
/// own or set.
pub fn start(new_game: &NewGame) -> Have {
    let mut have = Have::default();
    new_game.start.owned().into_iter().for_each(|i| have.add(i));
    new_game
        .key_modes()
        .started()
        .iter()
        .for_each(|k| have.add(k));
    new_game.give.iter().for_each(|i| have.add(i));
    if new_game.maps.held() {
        crate::map_copies::copies().for_each(|c| have.add(&c));
    }
    for edit in &new_game.defaults {
        let Some((name, "true")) = edit.split_once('=') else {
            continue;
        };
        match name.strip_prefix("IsGet.") {
            Some(actor) => have.add(actor),
            None => have.set(name),
        }
    }
    have
}

/// `have` plus every item in `pool`. Sources outside the pool still have
/// to be reached.
pub fn everything<'a>(have: &Have, pool: impl IntoIterator<Item = &'a str>) -> Have {
    let mut all = have.clone();
    pool.into_iter().for_each(|i| all.add(i));
    all
}

/// What each check holds before the deal: its vanilla item, or plando's.
pub fn fixed<'a>(checks: &'a [ItemCheck], deal: &Deal<'a>) -> HashMap<u64, &'a str> {
    let free: HashSet<u64> = deal.free.iter().map(|c| c.hash).collect();
    let mut at: HashMap<u64, &str> = checks
        .iter()
        .filter(|c| !free.contains(&c.hash))
        .map(|c| (c.hash, crate::keys::held(c)))
        .collect();
    at.extend(deal.placed.iter().map(|p| (p.check.hash, p.item)));
    at
}

/// The free checks logic can show a way into with every item.
pub fn provable(world: &World, checks: &[ItemCheck], deal: &Deal, start: &Have) -> HashSet<u64> {
    let pool = deal.items.iter().copied();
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
    let all = everything(start, deal.items.iter().copied());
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
    /// What the spend sim found stuck ([`Sim::stuck`]): each try it threw
    /// out before this one, then this one's own where the key mode keeps
    /// it ([`spend::refuses`]).
    pub stuck: Vec<String>,
}

/// Deal `deal` with logic, trying up to `TRIES` shuffles. A stop lands
/// between tries. With `sim`, a try the spend sim finds stuck is logged
/// and thrown out, but in Vanilla key mode. The free checks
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
    let important = |i: &str| mentioned.contains(i);
    let open = Let::of(new_game);
    let may = |c: &ItemCheck, i: &str| narrowing::holds(c, i, new_game.progressive, open);
    // A map or compass copy a region pick pins has to be dealt ahead of
    // everything that may go anywhere: the filler spends the region's checks
    // first, and then nothing is left the copy may land in.
    let pinned = |i: &str| open.maps.pinned() && crate::map_copies::is_copy(i);
    // The checks that take a reward ahead of anything else.
    let seats: HashSet<u64> = (deal.free.iter())
        .filter(|c| boss_rewards::stay(new_game) && boss_rewards::gives(c))
        .map(|c| c.hash)
        .filter(|h| placeable.contains(h))
        .collect();
    let mut last = None;
    let mut stuck = Vec::new();
    for t in 0..TRIES {
        run.detail(format!("try {} of {TRIES}", t + 1));
        run.check()?;
        let mut rng = Rng::new(seed.wrapping_add(t));
        match once(
            world, &deal, &base, &provable, &placeable, &seats, &start, &important, &pinned,
            &mut rng, &may,
        ) {
            Ok((dealt, at, play)) => {
                if let Some(why) = sim.and_then(|s| s.stuck(world, &start, &at, &play)) {
                    log::warn!("seed {seed}, try {}: {why}", t + 1);
                    stuck.push(why);
                    if spend::refuses(new_game.keys) {
                        last = stuck.last().map(|why| anyhow!("{why}"));
                        continue;
                    }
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

/// Why a test fails `filled`: a try the spend sim found stuck, where its
/// key mode refuses one. Vanilla mode's are printed as warnings.
#[cfg(test)]
pub(crate) fn sim_failure(new_game: &NewGame, filled: &Filled) -> Option<String> {
    let why = filled.stuck.first()?;
    if spend::refuses(new_game.keys) {
        return Some(format!("the spend sim: {why}"));
    }
    eprintln!("warning, the spend sim in Vanilla key mode: {why}");
    None
}

/// One try: a stone or medallion to each of the `seats` first, then the
/// copies a region pick pins, then the important items, each where Link
/// reaches it without it at one of the `placeable` checks, then filler,
/// gifts first since they can't hold everything. Every `provable` check has
/// to be reached.
#[allow(clippy::too_many_arguments)]
fn once<'a>(
    world: &World,
    deal: &Deal<'a>,
    base: &HashMap<u64, &'a str>,
    provable: &HashSet<u64>,
    placeable: &HashSet<u64>,
    seats: &HashSet<u64>,
    start: &Have,
    important: &dyn Fn(&str) -> bool,
    pinned: &dyn Fn(&str) -> bool,
    rng: &mut Rng,
    may: &dyn Fn(&ItemCheck, &str) -> bool,
) -> Result<(Vec<Placement<'a>>, HashMap<u64, &'a str>, Play)> {
    let seated = |i: &str| !seats.is_empty() && boss_rewards::is_reward(i);
    let (mut todo, mut filler): (Vec<&str>, Vec<&str>) =
        (deal.items.iter()).partition(|i| important(i) || pinned(i) || seated(i));
    rng.shuffle(&mut todo);
    rng.shuffle(&mut filler);
    // The loop pops from the back, so the rewards sort to the end, behind
    // the pinned copies: a copy could take a seat.
    todo.sort_by_key(|i| (seated(i), pinned(i)));
    let mut empty = deal.free.clone();
    rng.shuffle(&mut empty);
    let mut at = base.clone();
    let mut dealt = Vec::new();
    while let Some(item) = todo.pop() {
        let mut have = start.clone();
        todo.iter().for_each(|i| have.add(i));
        let reached = world.play(&have, &at).reached;
        // A reward past the last seat lands anywhere, as does any item at a
        // seat no reward is left for.
        let sits = seated(item) && empty.iter().any(|c| seats.contains(&c.hash));
        let open = if sits { seats } else { placeable };
        let Some(spot) = empty
            .iter()
            .position(|c| open.contains(&c.hash) && reached.contains(&c.hash) && may(c, item))
        else {
            bail!("nowhere Link reaches without {item} can hold it");
        };
        let check = empty.swap_remove(spot);
        at.insert(check.hash, item);
        dealt.push(Placement { check, item });
    }
    // Stable, so gifts come first and the rest keep their shuffle.
    empty.sort_by_key(|c| !gifts::is_gift(c));
    for check in empty {
        let Some(i) = filler.iter().position(|f| may(check, f)) else {
            bail!("no filler left that {} can hold", check.holder);
        };
        let item = filler.swap_remove(i);
        at.insert(check.hash, item);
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
    let important: Vec<&Placement> = placed.filter(|p| mentioned.contains(p.item)).collect();
    // Each is a playthrough of its own, so they run on every core.
    let needed = par_map(&important, needed);
    let needed = important.iter().zip(needed).filter(|(_, needed)| *needed);
    needed.map(|(p, _)| p.check.hash).collect()
}

#[cfg(test)]
mod tests {
    use oot_api::Check;

    use super::*;
    use crate::game::dev_dump;
    use crate::inventory::{Pouch, section};
    use crate::known::item;
    use crate::progress::{self, StepEvent};
    use crate::rules::Need;
    use crate::rules::vocab::Item;
    use crate::rules::{Book, Ctx};
    use crate::settings::{
        BOMBCHUS, CHESTS, CRATES, DOOR_OF_TIME, DUNGEON_REWARDS, FORTRESS_KEYS, ICE_TRAPS, KEYS,
        LOCK_DOORS, NPC_GIFTS, PROGRESSIVE, ROCKS, SHUFFLE_BOSS_SOULS, SHUFFLE_GANONS_SOUL, SONGS,
        Settings,
    };
    use crate::shuffle::{Deal, Fixed, deal, deal_keeping};
    use crate::starting::{self, Start};
    use crate::world::Era;
    use crate::{ice_traps, key_tints, keys};
    use ounce_formats::Romfs;

    /// Seeds each settings case must fill.
    const SEEDS: u64 = 200;

    fn seeds_fill(settings: &Settings) {
        seeds_fill_and(settings, |_| {});
    }

    /// [`seeds_fill`], handing each filled seed to `each`. The seeds fill
    /// in parallel, since these tests set the suite's wall time.
    fn seeds_fill_and(settings: &Settings, each: impl Fn(&Filled) + Sync) {
        let Some(romfs) = dev_dump() else { return };
        let settings = crate::settings::favorites::randomizer_and(settings.clone());
        let new_game = NewGame::from_settings(&settings, &[]).unwrap();
        let checks = crate::checks::dealt(&romfs, &new_game).unwrap();
        let (book, ctx) = (Book::load().unwrap(), Ctx::new(&new_game));
        let world = World::build(&romfs, &book, &ctx, &checks).unwrap();
        let sim = Sim::new(&world, &book, &ctx).unwrap();
        let fixed = Fixed::new();
        let needed = world.items();
        let one = |&seed: &u64| {
            let mut deal = deal(&checks, &fixed, &new_game).unwrap();
            let how = new_game.ice_traps;
            crate::ice_traps::swap(&romfs, &mut deal.items, &needed, how, seed).unwrap();
            match fill(
                &world,
                Some(&sim),
                &checks,
                deal,
                seed * TRIES,
                &new_game,
                &Run::silent(),
            ) {
                Ok(filled) => {
                    each(&filled);
                    sim_failure(&new_game, &filled).map(|why| format!("seed {seed}: {why}"))
                }
                Err(e) => Some(format!("seed {seed}: {e:#}")),
            }
        };
        let seeds: Vec<u64> = (0..SEEDS).collect();
        let failed: Vec<String> = ounce_formats::par_map(&seeds, one)
            .into_iter()
            .flatten()
            .collect();
        assert!(
            failed.is_empty(),
            "{} of {SEEDS} failed:\n{}",
            failed.len(),
            failed.join("\n")
        );
    }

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
    fn starting_with(romfs: &Romfs, items: &[Item], settings: Settings) -> NewGame {
        let start = serde_json::to_value(Start::of(items)).unwrap();
        let mut settings = crate::settings::favorites::randomizer_and(settings);
        settings.insert(starting::SETTING.into(), start);
        let mut new_game = NewGame::from_settings(&settings, &[]).unwrap();
        let pouch = Pouch::load(romfs).unwrap().seeded(&new_game);
        new_game.settle_start(&pouch);
        new_game
    }

    /// Whether logic's start for `new_game` meets rule `text`.
    fn starts_meeting(book: &Book, new_game: &NewGame, text: &str) -> bool {
        let need = book.resolve(text, &Ctx::new(new_game)).unwrap();
        need.met(&start(new_game), Era::Adult)
    }

    #[test]
    fn every_starting_item_meets_the_rule_word_for_it() {
        needs_names!();
        let Some(romfs) = dev_dump() else { return };
        let book = Book::load().unwrap();
        let mut failed = Vec::new();
        for progressive in [true, false] {
            for (item, actor) in Item::all_slots() {
                let barred = section(actor).is_some_and(|s| starting::BARRED.contains(&s));
                // Kept only beside a cap: its own test below.
                let capped = item == Item::Bombchus;
                let Some(rule) = rule_item(item).filter(|_| !barred && !capped) else {
                    continue;
                };
                let settings = Settings::from([
                    (PROGRESSIVE.into(), progressive.into()),
                    // So a starting Bombchu Bag stays in the seed.
                    (BOMBCHUS.into(), "bag".into()),
                    // And a starting soul.
                    (SHUFFLE_BOSS_SOULS.into(), true.into()),
                    (SHUFFLE_GANONS_SOUL.into(), true.into()),
                    // So does a building's key.
                    (LOCK_DOORS.into(), true.into()),
                ]);
                let new_game = starting_with(&romfs, &[item], settings);
                let id = rule.held().unwrap().get();
                if !starts_meeting(&book, &new_game, id) {
                    failed.push(format!("{item} (item:{rule}, progressive {progressive})"));
                }
            }
        }
        assert!(failed.is_empty(), "logic misses:\n{}", failed.join("\n"));
    }

    #[test]
    fn starting_bombchus_are_bombchus_once_something_caps_them() {
        needs_names!();
        let Some(romfs) = dev_dump() else { return };
        let book = Book::load().unwrap();
        let chus = |items: &[Item]| {
            let settings = Settings::from([(BOMBCHUS.into(), "bomb-bag".into())]);
            starts_meeting(&book, &starting_with(&romfs, items, settings), "bombchus")
        };
        assert!(chus(&[Item::BombBag, Item::Bombchus]));
        assert!(!chus(&[Item::BombBag]));
    }

    #[test]
    fn the_way_is_every_check_ganondorf_needs_and_holds_the_bow() {
        let Some(romfs) = dev_dump() else { return };
        let settings = crate::settings::favorites::randomizer();
        let new_game = NewGame::from_settings(&settings, &[]).unwrap();
        let checks = crate::checks::dealt(&romfs, &new_game).unwrap();
        let book = Book::load().unwrap();
        let world = World::build(&romfs, &book, &Ctx::new(&new_game), &checks).unwrap();
        let start = start(&new_game);
        assert!(!world.beaten(&start), "a new game can't reach Ganondorf");
        let fixed = Fixed::new();
        let deal = deal(&checks, &fixed, &new_game).unwrap();
        let filled = fill(&world, None, &checks, deal, 0, &new_game, &Run::silent()).unwrap();
        assert!(
            world.beaten(&filled.play.have),
            "the seed reaches Ganondorf"
        );
        let way = way(&world, &start, &filled);
        let mentioned = world.items();
        for p in &filled.placements {
            let mut without = filled.at.clone();
            without.remove(&p.check.hash);
            let needed = !world.beaten(&world.play(&start, &without).have);
            let on = way.contains(&p.check.hash);
            assert_eq!(on, needed && mentioned.contains(p.item), "{}", p.item);
        }
        // Gifts that give a quiver add bows to the pool, so no one bow's
        // check is on the way, but Ganondorf can't be reached without all.
        let bows: Vec<_> = (filled.placements.iter())
            .filter(|p| p.item == item::RANGE_BOW)
            .collect();
        assert!(!bows.is_empty(), "the bow is dealt");
        let mut without = filled.at.clone();
        for p in &bows {
            without.remove(&p.check.hash);
        }
        assert!(
            !world.beaten(&world.play(&start, &without).have),
            "Ganondorf needs a bow"
        );
    }

    #[test]
    fn a_stop_between_tries_ends_the_fill_with_stopped() {
        let Some(romfs) = dev_dump() else { return };
        // Nothing joins the pool, and the defaults hold no junk.
        let new_game = NewGame::from_settings(&Settings::new(), &[]).unwrap();
        let checks = crate::checks::dealt(&romfs, &new_game).unwrap();
        let book = Book::load().unwrap();
        let world = World::build(&romfs, &book, &Ctx::new(&new_game), &checks).unwrap();
        let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let run = Run::silent();
        let (stopper, heard) = (run.stopper(), seen.clone());
        let run = run.with(move |e| {
            if let StepEvent::Detail { text } = e {
                heard.lock().unwrap().push(text.clone());
                stopper.stop();
            }
        });
        let fixed = Fixed::new();
        let deal = deal(&checks, &fixed, &new_game).unwrap();
        let Err(e) = fill(&world, None, &checks, deal, 0, &new_game, &run) else {
            panic!("the fill went on")
        };
        assert!(progress::stopped(&e).is_some(), "{e:#}");
        assert_eq!(*seen.lock().unwrap(), [format!("try 1 of {TRIES}")]);
    }

    /// A rock on the ledge in the child's Desert Colossus, under the bean
    /// platform only an adult rides. Unreachable, but a gap, not listed.
    const CHILD_LEDGE_ROCK: u64 = Check::ColossusLedgeChildRock1.hash();
    /// Gerudo Valley's rock past the big bridge in the child's map, listed
    /// impossible: the bridge's gate is shut in the child's map.
    const CHILD_ROCK: u64 = Check::GVNearBridgeChildRock.hash();
    /// A silver rock in Goron City's child map, listed impossible while
    /// `silver-gauntlets` says adult.
    const CHILD_SILVER_ROCK: u64 = Check::GCMazeChildSilverRock2.hash();

    /// A new game with crates and rocks dealt, its checks and its world.
    fn crates_and_rocks(romfs: &Romfs) -> (NewGame, Vec<crate::checks::ItemCheck>, World) {
        let settings = crate::settings::favorites::randomizer_and(Settings::from([
            (CRATES.into(), true.into()),
            (ROCKS.into(), true.into()),
        ]));
        let new_game = NewGame::from_settings(&settings, &[]).unwrap();
        let checks = crate::checks::dealt(romfs, &new_game).unwrap();
        let book = Book::load().unwrap();
        let world = World::build(romfs, &book, &Ctx::new(&new_game), &checks).unwrap();
        (new_game, checks, world)
    }

    /// `need` with its ages settled open, as the ability words would read
    /// once a setting let both ages do everything.
    fn ageless(need: &Need) -> Need {
        match need {
            Need::Era(_) => Need::Always,
            Need::All(v) => Need::All(v.iter().map(ageless).collect()),
            Need::Any(v) => Need::Any(v.iter().map(ageless).collect()),
            other => other.clone(),
        }
    }

    #[test]
    fn a_listed_check_no_item_reaches_keeps_its_own_item_out_of_the_pool() {
        let Some(romfs) = dev_dump() else { return };
        let (new_game, checks, world) = crates_and_rocks(&romfs);
        let start = start(&new_game);
        let fixed = Fixed::new();
        let full = deal(&checks, &fixed, &new_game).unwrap();
        let gone = impossible(&world, &checks, &full, &start);
        assert!(gone.contains(&CHILD_ROCK), "a place no age reaches");
        assert!(
            !gone.contains(&CHILD_LEDGE_ROCK)
                && !provable(&world, &checks, &full, &start).contains(&CHILD_LEDGE_ROCK),
            "unreachable but unlisted: a gap never pins an item"
        );
        let kept = deal_keeping(&checks, &fixed, &new_game, &gone).unwrap();
        assert!(kept.free.iter().all(|c| c.hash != CHILD_ROCK), "it left");
        assert!(kept.free.iter().any(|c| c.hash == CHILD_LEDGE_ROCK));
        assert!(kept.kept.contains(&CHILD_ROCK));
        let own = (kept.placed.iter())
            .find(|p| p.check.hash == CHILD_ROCK)
            .expect("placed with its own item");
        let vanilla = (full.free.iter().find(|c| c.hash == CHILD_ROCK)).unwrap();
        assert_eq!(own.item, crate::keys::held(vanilla));
        let count = |d: &Deal| d.items.iter().filter(|i| **i == own.item).count();
        let left = (kept.placed.iter())
            .filter(|p| gone.contains(&p.check.hash) && p.item == own.item)
            .count();
        assert_eq!(
            count(&full) - count(&kept),
            left,
            "{} left the pool",
            own.item
        );
        assert_eq!(kept.items.len(), kept.free.len());
        assert!(beatable(&world, &checks, &kept, &start));
    }

    #[test]
    fn a_listed_check_a_setting_opens_stays_shuffled() {
        let Some(romfs) = dev_dump() else { return };
        let (new_game, checks, mut world) = crates_and_rocks(&romfs);
        world
            .edges
            .iter_mut()
            .for_each(|e| e.need = ageless(&e.need));
        (world.locations.iter_mut()).for_each(|l| l.need = ageless(&l.need));
        let start = start(&new_game);
        let fixed = Fixed::new();
        let full = deal(&checks, &fixed, &new_game).unwrap();
        let gone = impossible(&world, &checks, &full, &start);
        assert!(!gone.contains(&CHILD_SILVER_ROCK), "the child lifts it");
        let kept = deal_keeping(&checks, &fixed, &new_game, &gone).unwrap();
        assert!(kept.free.iter().any(|c| c.hash == CHILD_SILVER_ROCK));
    }

    /// The Randomizer favorite's new game, its checks and its world.
    fn randomizer(romfs: &Romfs) -> (NewGame, Vec<crate::checks::ItemCheck>, World) {
        let settings = crate::settings::favorites::randomizer();
        let new_game = NewGame::from_settings(&settings, &[]).unwrap();
        let checks = crate::checks::dealt(romfs, &new_game).unwrap();
        let book = Book::load().unwrap();
        let world = World::build(romfs, &book, &Ctx::new(&new_game), &checks).unwrap();
        (new_game, checks, world)
    }

    /// `new_game`'s seed `seed`, filled.
    fn fill_seed<'a>(
        world: &World,
        checks: &'a [crate::checks::ItemCheck],
        fixed: &'a Fixed,
        new_game: &NewGame,
        seed: u64,
    ) -> Result<Filled<'a>> {
        let dealt = deal(checks, fixed, new_game).unwrap();
        fill(world, None, checks, dealt, seed, new_game, &Run::silent())
    }

    #[test]
    fn excluded_checks_hold_filler_and_the_pool_stays_whole() {
        let Some(romfs) = dev_dump() else { return };
        let (mut new_game, checks, world) = randomizer(&romfs);
        let fixed = Fixed::new();
        let mentioned = world.items();
        let full = deal(&checks, &fixed, &new_game).unwrap();
        let provable = provable(&world, &checks, &full, &start(&new_game));
        // Every provable check whose own item logic mentions, so each of
        // those items has to land somewhere else.
        new_game.excluded = (full.free.iter())
            .filter(|c| provable.contains(&c.hash) && mentioned.contains(keys::held(c)))
            .map(|c| c.hash)
            .collect();
        assert!(new_game.excluded.len() > 5, "{:?}", new_game.excluded);
        let mut pool = full.items.clone();
        pool.sort();
        for seed in 0..10 {
            let filled = fill_seed(&world, &checks, &fixed, &new_game, seed * TRIES).unwrap();
            let mut dealt: Vec<&str> = filled.placements[full.placed.len()..]
                .iter()
                .map(|p| p.item)
                .collect();
            dealt.sort();
            assert_eq!(dealt, pool, "seed {seed}: the pool is unchanged");
            let listed = filled.excluded.iter().map(|c| c.hash);
            assert_eq!(
                listed.collect::<std::collections::BTreeSet<_>>(),
                new_game.excluded
            );
            for p in &filled.placements {
                let listed = new_game.excluded.contains(&p.check.hash);
                assert!(
                    !listed || !mentioned.contains(p.item),
                    "seed {seed}: {} at excluded {}",
                    p.item,
                    p.check.hash
                );
            }
        }
    }

    #[test]
    fn an_excluded_check_the_seed_does_not_deal_changes_nothing() {
        let Some(romfs) = dev_dump() else { return };
        let (mut new_game, checks, world) = randomizer(&romfs);
        let fixed = Fixed::new();
        let full = deal(&checks, &fixed, &new_game).unwrap();
        let dealt: HashSet<u64> = full.free.iter().map(|c| c.hash).collect();
        // A check whose kind the Randomizer favorite leaves off, like a pot.
        let every = crate::checks::all(&romfs).unwrap();
        let off = every.iter().find(|c| !dealt.contains(&c.hash)).unwrap();
        let placed = |new_game: &NewGame| -> Vec<(u64, String)> {
            let filled = fill_seed(&world, &checks, &fixed, new_game, 3).unwrap();
            let placed = filled.placements.iter();
            placed.map(|p| (p.check.hash, p.item.to_owned())).collect()
        };
        let before = placed(&new_game);
        new_game.excluded.insert(off.hash);
        assert_eq!(placed(&new_game), before);
    }

    #[test]
    fn an_exclusion_list_with_no_room_left_fails_naming_itself() {
        let Some(romfs) = dev_dump() else { return };
        let (mut new_game, checks, world) = randomizer(&romfs);
        let fixed = Fixed::new();
        let full = deal(&checks, &fixed, &new_game).unwrap();
        new_game.excluded = provable(&world, &checks, &full, &start(&new_game))
            .into_iter()
            .collect();
        let n = new_game.excluded.len();
        let Err(e) = fill_seed(&world, &checks, &fixed, &new_game, 0) else {
            panic!("the fill found room")
        };
        let e = format!("{e:#}");
        assert!(
            e.contains(&format!(
                "the exclusion list's {n} checks holding filler only"
            )),
            "{e}"
        );
    }

    #[test]
    fn default_seeds_reach_every_provable_check() {
        seeds_fill(&Settings::new());
    }

    #[test]
    fn seeds_with_chests_kept_reach_every_provable_check() {
        seeds_fill(&Settings::from([(CHESTS.into(), false.into())]));
        seeds_fill(&Settings::from([
            (CHESTS.into(), false.into()),
            (PROGRESSIVE.into(), false.into()),
            (NPC_GIFTS.into(), true.into()),
            (DUNGEON_REWARDS.into(), "anywhere".into()),
            (SONGS.into(), true.into()),
        ]));
    }

    #[test]
    fn closed_door_seeds_reach_every_provable_check() {
        seeds_fill(&Settings::from([(DOOR_OF_TIME.into(), "closed".into())]));
    }

    #[test]
    fn seeds_with_every_gift_dealt_reach_every_provable_check() {
        seeds_fill(&Settings::from([
            (NPC_GIFTS.into(), true.into()),
            (DUNGEON_REWARDS.into(), "anywhere".into()),
            (SONGS.into(), true.into()),
        ]));
    }

    /// Each check of `placements` that holds a stone or medallion, or is a
    /// boss's or Rauru's, as (is one of theirs, holds a reward).
    fn rewards_at<'a>(placements: impl Iterator<Item = &'a Placement<'a>>) -> Vec<(bool, bool)> {
        placements
            .map(|p| {
                (
                    boss_rewards::gives(p.check),
                    boss_rewards::is_reward(p.item),
                )
            })
            .filter(|(gives, reward)| *gives || *reward)
            .collect()
    }

    fn bosses() -> (String, serde_json::Value) {
        (DUNGEON_REWARDS.into(), "bosses".into())
    }

    #[test]
    fn bosses_seeds_keep_the_nine_rewards_on_the_bosses_and_rauru() {
        let nine = |filled: &Filled| {
            assert_eq!(rewards_at(filled.placements.iter()), [(true, true); 9]);
        };
        seeds_fill_and(&Settings::from([bosses()]), nine);
        seeds_fill_and(
            &Settings::from([
                bosses(),
                (DOOR_OF_TIME.into(), "closed".into()),
                (NPC_GIFTS.into(), true.into()),
                (SONGS.into(), true.into()),
                (crate::settings::MAPS_COMPASSES.into(), "own-dungeon".into()),
            ]),
            nine,
        );
    }

    /// The pick shuffles: over a few seeds a boss gives more than one reward.
    #[test]
    fn bosses_seeds_shuffle_which_boss_gives_which() {
        let seen = std::sync::Mutex::new(std::collections::BTreeSet::new());
        seeds_fill_and(&Settings::from([bosses()]), |filled| {
            let gohma = filled
                .placements
                .iter()
                .find(|p| p.check.item == *item::STONE_FOREST.get());
            seen.lock().unwrap().insert(gohma.unwrap().item.to_owned());
        });
        if dev_dump().is_some() {
            assert!(seen.into_inner().unwrap().len() > 4);
        }
    }

    /// An exclusion or a player's own placement wins over the pick, and the
    /// reward it pushes out still lands.
    #[test]
    fn a_boss_check_taken_or_excluded_sends_its_reward_anywhere() {
        let Some(romfs) = dev_dump() else { return };
        let settings = crate::settings::favorites::randomizer_and(Settings::from([bosses()]));
        let mut new_game = NewGame::from_settings(&settings, &[]).unwrap();
        let checks = crate::checks::dealt(&romfs, &new_game).unwrap();
        let theirs: Vec<u64> = (checks.iter())
            .filter(|c| boss_rewards::gives(c))
            .map(|c| c.hash)
            .collect();
        let (taken, excluded) = (theirs[0], theirs[1]);
        new_game.excluded.insert(excluded);
        let fixed = Fixed::from([(taken, item::HOOKSHOT.to_string())]);
        let (book, ctx) = (Book::load().unwrap(), Ctx::new(&new_game));
        let world = World::build(&romfs, &book, &ctx, &checks).unwrap();
        for seed in 0..20 {
            let deal = deal(&checks, &fixed, &new_game).unwrap();
            let run = Run::silent();
            let filled = fill(&world, None, &checks, deal, seed * TRIES, &new_game, &run).unwrap();
            let at = |h| {
                filled
                    .placements
                    .iter()
                    .find(|p| p.check.hash == h)
                    .unwrap()
                    .item
            };
            assert_eq!(at(taken), item::HOOKSHOT.get());
            assert!(!boss_rewards::is_reward(at(excluded)));
            let mut spots = rewards_at(filled.placements.iter());
            spots.sort();
            let (away, kept) = ((false, true), (true, true));
            let empty = (true, false);
            assert_eq!(
                spots,
                [[away; 2].as_slice(), &[empty; 2], &[kept; 7]].concat(),
                "{seed}"
            );
        }
    }

    #[test]
    fn bosses_seeds_without_logic_keep_the_rewards_there_too() {
        let Some(romfs) = dev_dump() else { return };
        let settings = crate::settings::favorites::randomizer_and(Settings::from([
            bosses(),
            (crate::settings::MAPS_COMPASSES.into(), "own-dungeon".into()),
        ]));
        let new_game = NewGame::from_settings(&settings, &[]).unwrap();
        let checks = crate::checks::dealt(&romfs, &new_game).unwrap();
        let fixed = Fixed::new();
        for seed in 0..SEEDS {
            let deal = deal(&checks, &fixed, &new_game).unwrap();
            let dealt = crate::shuffle::scatter(deal, seed, &new_game).unwrap();
            assert_eq!(rewards_at(dealt.iter()), [(true, true); 9], "{seed}");
        }
    }

    #[test]
    fn seeds_with_every_junk_a_trap_reach_every_provable_check() {
        let mayhem = || (ICE_TRAPS.into(), "mayhem".into());
        let traps = |filled: &Filled| {
            let traps = filled
                .placements
                .iter()
                .filter(|p| ice_traps::is_trap(p.item));
            assert!(traps.count() > 0, "traps dealt");
        };
        seeds_fill_and(&Settings::from([mayhem()]), traps);
        seeds_fill(&Settings::from([
            mayhem(),
            (NPC_GIFTS.into(), true.into()),
            (DUNGEON_REWARDS.into(), "anywhere".into()),
            (SONGS.into(), true.into()),
        ]));
    }

    #[test]
    fn fortress_keysanity_seeds_fill_with_no_copy_at_the_card_s_check() {
        let fortress = || (FORTRESS_KEYS.into(), "singles".into());
        let dealt = |filled: &Filled| {
            let copy = key_tints::fortress();
            let copies: Vec<_> = (filled.placements.iter())
                .filter(|p| p.item == copy)
                .collect();
            assert_eq!(copies.len(), 4);
            for p in copies {
                assert_ne!(
                    p.check.item,
                    crate::carpenters::guards::CARD.get(),
                    "{}",
                    p.check.hash
                );
            }
        };
        seeds_fill_and(&Settings::from([fortress()]), dealt);
        seeds_fill_and(
            &Settings::from([fortress(), (NPC_GIFTS.into(), true.into())]),
            dealt,
        );
    }

    /// Vanilla keys are the default seeds', and rings the ring test's.
    #[test]
    fn single_and_mixed_key_seeds_pass_the_spend_sim() {
        for mode in ["singles", "mixed"] {
            seeds_fill(&Settings::from([(KEYS.into(), mode.into())]));
        }
    }

    #[test]
    fn key_ring_seeds_fill_and_keep_each_ring_out_of_the_rooms_that_need_it() {
        let Some(romfs) = dev_dump() else { return };
        let fewest =
            crate::logic::benchmark::keys::by_check(&romfs, &Book::load().unwrap()).unwrap();
        let rings = || (KEYS.into(), "rings".into());
        let at_home = std::sync::atomic::AtomicU32::new(0);
        let outside = |filled: &Filled| {
            for p in filled.placements.iter() {
                if !keys::is_shuffled(p.item) {
                    continue;
                }
                let chest = crate::checks::is_chest(&p.check.holder);
                assert!(chest || gifts::is_gift(p.check), "{}", p.item);
                let ring = (1..=keys::DUNGEONS.len()).find(|&n| key_tints::ring(n) == p.item);
                let Some(n) = keys::dungeon_in(&p.check.area) else {
                    continue;
                };
                // Some way to it asks none of its keys, which a ring is.
                if ring == Some(n) {
                    let best = fewest.get(&p.check.hash).map_or(Some(0), |f| f.best);
                    assert_eq!(best, Some(0), "{} at {}", p.item, p.check.hash);
                    at_home.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
            }
        };
        seeds_fill_and(&Settings::from([rings()]), outside);
        // The well's keys can land in the well, in a room no lock closes.
        assert!(at_home.into_inner() > 0);
        seeds_fill(&Settings::from([
            rings(),
            (NPC_GIFTS.into(), true.into()),
            (DUNGEON_REWARDS.into(), "anywhere".into()),
            (SONGS.into(), true.into()),
        ]));
    }
}
