//! Randomizer subcommands: shops, groups, exits, gates, the pouch, tools,
//! checks and settings.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use anyhow::{Result, ensure};
use ounce_formats::murmur3;
use ounce_romfs::Romfs;

use super::filter::{Filter, hits};
use super::or_dash;
use super::show;
use zootr_game::checks::{banc_files, load_banc, str_field};
use zootr_game::gamedata::{GameData, got_key};
use zootr_game::known::field;
use zootr_ids::settings::{DungeonEntrances, Enemies, NewGame, Setting, Settings};
use zootr_logic::rules::ALWAYS;
use zootr_logic::tools::Tools;

pub(super) fn shops(romfs: &Romfs, seed: u64) -> Result<()> {
    let shops = zootr_ids::prices::Pricing::default().shops;
    for slot in zootr_edits::shops::slots(romfs)? {
        let price = shops.of(seed, slot.hash(), slot.vanilla);
        let rest: Vec<String> = slot.placements[1..].iter().map(u64::to_string).collect();
        println!(
            "{} {} {} {} {} {price} (vanilla {}) {}",
            slot.shop,
            slot.number,
            slot.actor(),
            slot.hash(),
            slot.goods,
            slot.vanilla,
            rest.join(",")
        );
    }
    Ok(())
}

pub(super) fn groups(romfs: &Romfs, file: &str, logic: &str) -> Result<()> {
    let mut files = banc_files(romfs)?;
    files.retain(|r| r.contains(file));
    ensure!(!files.is_empty(), "no Banc file has {file} in its path");
    let mut found = false;
    for rel in files {
        let doc = load_banc(romfs, &rel)?;
        let Some(groups) = doc.root.as_map()?.get(&**field::AI_GROUPS) else {
            continue;
        };
        for g in groups.as_array()? {
            if str_field(g, "Logic").is_some_and(|l| l.contains(logic)) {
                println!("{rel} {}", show(g));
                found = true;
            }
        }
    }
    if !found {
        ensure!(
            logic.is_empty(),
            "no AI group's graph in those files contains {logic}"
        );
        eprintln!("no AI groups in those files");
    }
    Ok(())
}

/// Map exits touching `node`, each once, with its gate flag and rule.
pub(super) fn exits(romfs: &Romfs, node: &str) -> Result<()> {
    let node = node.to_lowercase();
    // A node answers to its name in the dump and its word in the rule files.
    let touches = |name: &str| {
        let word = zootr_ids::vocab::Place::from_name(name);
        name.to_lowercase().contains(&node) || word.is_some_and(|p| p.word().contains(&node))
    };
    let book = zootr_logic::rules::Book::load()?;
    let rule = |from: &str, to: &str| {
        let r = book.exits.iter().find(|r| r.from == from && r.to == to);
        r.map_or(ALWAYS, |r| r.needs.as_str()).to_owned()
    };
    let row = |era: &str, from: &str, to: &str, gate: &str, need: &str| {
        format!("{era:<5} {from:<28} -> {to:<28} {gate:<24} {need}")
    };
    let mut rows = BTreeSet::new();
    for e in zootr_game::world::exits(romfs)? {
        if touches(&e.from) || touches(&e.to) {
            let need = rule(&e.from, &e.to);
            let gate = zootr_game::world::shown(e.presence.as_ref());
            rows.insert(row(&e.era.to_string(), &e.from, &e.to, &gate, &need));
        }
    }
    for r in book.exits.iter().filter(|r| r.added) {
        if touches(&r.from) || touches(&r.to) {
            rows.insert(row("added", &r.from, &r.to, "-", &r.needs));
        }
    }
    rows.iter().for_each(|r| println!("{r}"));
    Ok(())
}

pub(super) fn gates(
    romfs: &Romfs,
    trace: bool,
    node: Option<String>,
    inputs: &[String],
    creators: bool,
    checks: bool,
) -> Result<()> {
    if creators {
        let only: Option<std::collections::HashSet<u64>> = match checks {
            true => Some(
                zootr_edits::pickups::watched(romfs)?
                    .iter()
                    .map(|c| c.hash)
                    .collect(),
            ),
            false => None,
        };
        let creators = zootr_logic::gates::creators(romfs)?.into_iter();
        for c in creators.filter(|c| only.as_ref().is_none_or(|o| o.contains(&c.hash))) {
            let (hash, area, gyaml) = (c.hash, &c.area, &c.gyaml);
            let quiet = if c.quiet { "quiet" } else { "loud" };
            let rest = if c.gate.at_rest() { "there" } else { "called" };
            // What the gate needs that a GameData program can read: what a
            // step copy of this holder can stand by instead of a node.
            let gate = match c.gate.needs() {
                Some(needs) if needs.is_empty() => "-".to_owned(),
                Some(needs) => needs
                    .iter()
                    .map(|n| match n {
                        zootr_logic::gates::Readable::Bool(f) => format!("flag:{f}"),
                        zootr_logic::gates::Readable::Exp(e) => format!("exp:{e}"),
                        zootr_logic::gates::Readable::Not(f) => format!("!flag:{f}"),
                    })
                    .collect::<Vec<_>>()
                    .join(" "),
                None => "branch".to_owned(),
            };
            println!(
                "{hash} {area} {gyaml} {}#{} x{} {quiet} {rest} {gate}",
                c.graph, c.node, c.placed
            );
        }
        return Ok(());
    }
    if let Some(node) = node {
        let gates = match inputs.is_empty() {
            true => zootr_logic::gates::trace_node(romfs, &node)?,
            false => {
                let inputs: Vec<&str> = inputs.iter().map(String::as_str).collect();
                zootr_logic::gates::trace_inputs(romfs, &node, &inputs)?
            }
        };
        for g in gates {
            println!("{} {}\n    {}", g.hash, g.area, g.expr);
        }
        return Ok(());
    }
    let (mut wired, mut gated) = (0, 0);
    for g in zootr_logic::gates::trace(romfs)? {
        let rule = zootr_logic::gates::rule(&g.expr);
        wired += !g.expr.atoms().is_empty() as usize;
        gated += rule.is_some() as usize;
        match (trace, rule) {
            (true, rule) => {
                let rule = rule.unwrap_or_default();
                println!("{} {} {rule}\n    {}", g.hash, g.area, g.expr);
            }
            (false, Some(rule)) => println!("{} {} {rule}", g.hash, g.area),
            (false, None) => {}
        }
    }
    eprintln!("{wired} chests wired to a graph, {gated} of them gated");
    Ok(())
}

pub(super) fn pouch(romfs: &Romfs, slot: &str, all: bool) -> Result<()> {
    let gd = GameData::load(romfs)?;
    let save = zootr_game::savefile::load(&zootr_services::config::Config::save_file(slot)?)?;
    let names = actor_names(romfs)?;
    let value = |hash: u32| {
        save.get(hash)
            .and_then(|e| save.scalar(e))
            .unwrap_or_default()
    };
    for (actor, stock) in zootr_game::gamedata::stock_keys(&gd)? {
        let name = names
            .get(&actor)
            .cloned()
            .unwrap_or_else(|| format!("#{actor:08x}"));
        let (num, got) = (value(stock) as i32, value(got_key(&name)));
        if all || num != 0 || got != 0 {
            println!("{num:>5} {} {name}", if got != 0 { "got" } else { "   " });
        }
    }
    for e in save.entries() {
        let held: Vec<_> = save
            .strings(*e)
            .unwrap_or_default()
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect();
        if !held.is_empty() {
            println!("{} {} {held:?}", e.kind, gd.name(e.hash));
        }
    }
    Ok(())
}

pub(super) fn tools(romfs: &Romfs, filter: &Filter) -> Result<()> {
    let mut tools = Tools::new(romfs);
    let mut counts = BTreeMap::<_, usize>::new();
    for hit in hits(romfs, filter)? {
        if let Some(rule) = tools.of(&hit.actor)? {
            let guess = tools.guessed(&hit.gyaml)?;
            *counts.entry((hit.gyaml, rule, guess)).or_default() += 1;
        }
    }
    for ((gyaml, rule, guess), n) in counts {
        let guess = if guess { "guess" } else { "" };
        println!("{n:>5} {gyaml:<56} {rule:<44} {guess}");
    }
    Ok(())
}

/// Rolls `rolls` entrance layouts and prints how many logic can beat, how
/// often a seed's tries would all fail, and a roll's median time. With
/// `ids`, lists the exits instead.
pub(super) fn entrances(
    romfs: &Romfs,
    rolls: u32,
    settings: &[(String, serde_json::Value)],
    why: bool,
    ids: bool,
    placed: bool,
) -> Result<()> {
    use zootr_logic::entrances::{Entrances, Shuffle, Table};
    let table = Table::read(romfs)?;
    if ids {
        let data = zootr_logic::logic::Data::read(romfs, &[])?;
        for (e, ages) in table.exits().iter().zip(data.arrives()) {
            let leads = e.leads_to().map_or("-", |to| to.get());
            let [next, init] = e.events();
            let kind = format!("{:?}", e.kind);
            let ages = match ages[..] {
                [_, _] => "both",
                [zootr_game::world::Era::Child] => "child",
                [zootr_game::world::Era::Adult] => "adult",
                _ => "none",
            };
            println!(
                "{:<64} {kind:<12} {ages:<5} {leads:<24} {next} {init}",
                e.id
            );
        }
        return Ok(());
    }
    let mut settings = Settings::spelled(settings.iter().cloned());
    let shuffles = [
        Setting::ShuffleDungeonEntrances,
        Setting::ShuffleOverworldEntrances,
        Setting::ShuffleBossEntrances,
    ];
    if !shuffles.iter().any(|id| settings.has(*id)) {
        settings.set(Setting::ShuffleDungeonEntrances, DungeonEntrances::On);
    }
    let new_game = zootr_edits::start_edits::new_game(&settings)?;
    let shuffle = Shuffle::of(&new_game);
    // Nothing shuffled rolls the vanilla layout: what `--why` reads as a
    // baseline.
    anyhow::ensure!(why || shuffle.any(), "no entrances shuffle");
    let checks = zootr_logic::holders::roster::dealt(romfs, &new_game)?;
    let book = zootr_logic::rules::Book::load()?;
    let start = zootr_logic::logic::held::start(&new_game);
    let mut data = zootr_logic::logic::Data::read(romfs, &checks)?;
    let fixed = zootr_seed::shuffle::Fixed::new();
    // A seed rerolls only while vanilla doors are beatable. `--why` is
    // how to find out why they aren't, so it goes on.
    let vanilla = {
        let ctx = zootr_logic::rules::Ctx::unrolled(&new_game);
        let world = zootr_logic::logic::World::from_data(&mut data, &book, &ctx, &checks)?;
        let deal = zootr_seed::shuffle::deal(&checks, &fixed, &new_game)?;
        zootr_seed::fill::beatable(&world, &checks, &deal, &start)
    };
    anyhow::ensure!(
        why || vanilla,
        "these settings aren't beatable with vanilla entrances: --why says what's missing"
    );
    let mut rng = zootr_game::rng::Rng::new(1);
    let mut beaten = 0;
    let mut explained = false;
    let mut times = Vec::new();
    // Each layout's world is read from the last one's, as a seed's are.
    let mut was = None;
    let mut read = |entrances: &Entrances, was: Option<zootr_logic::logic::World>| {
        let ctx = zootr_logic::rules::Ctx::new(&new_game, entrances);
        match was {
            Some(was) => was.led(&mut data, &book, &ctx, &checks),
            None => zootr_logic::logic::World::from_data(&mut data, &book, &ctx, &checks),
        }
    };
    for _ in 0..rolls {
        let at = std::time::Instant::now();
        let entrances = match placed {
            false => Entrances::roll(&table, shuffle, &[], &mut rng)?,
            true => {
                let beatable = |entrances: &Entrances| {
                    let world = read(entrances, was.take())?;
                    let deal = zootr_seed::shuffle::deal(&checks, &fixed, &new_game)?;
                    let won = zootr_seed::fill::beatable(&world, &checks, &deal, &start);
                    was = Some(world);
                    Ok(won)
                };
                match Entrances::place(&table, shuffle, &[], &mut rng, beatable)? {
                    Some(placed) => placed,
                    // No placement kept: count it as a layout logic can't beat.
                    None => {
                        times.push(at.elapsed());
                        continue;
                    }
                }
            }
        };
        let world = read(&entrances, was.take())?;
        let deal = zootr_seed::shuffle::deal(&checks, &fixed, &new_game)?;
        let won = zootr_seed::fill::beatable(&world, &checks, &deal, &start);
        beaten += u32::from(won);
        if why && !won && !explained {
            explained = true;
            println!("{entrances:?}");
            unreached(&world, &checks, &deal, &start);
        }
        times.push(at.elapsed());
        was = Some(world);
    }
    times.sort();
    let odds = f64::from(beaten) / f64::from(rolls);
    let tries = zootr_seed::generate::DOOR_TRIES;
    println!(
        "{beaten}/{rolls} layouts beatable ({:.1}%), so a seed's {tries} tries all fail for {:.1e} of seeds",
        odds * 100.0,
        (1.0 - odds).powi(tries as i32)
    );
    println!(
        "a roll takes {:.0?} median, so a seed spends about {:.1?} rolling",
        times[times.len() / 2],
        times[times.len() / 2].mul_f64(1.0 / odds.max(1.0 / f64::from(rolls)))
    );
    Ok(())
}

/// Prints each dealt check's sphere at each era for seeds 0 to `seeds`
/// ([`super::Probe::Spheres`]): `seed hash era round`, sorted. Seed 0
/// is vanilla. Seed `s` holds `s / (seeds + 1)` of the pool from the
/// start, picked at random, and shuffles the rest over the free checks.
pub(super) fn spheres(romfs: &Romfs, seeds: u64, base: Settings) -> Result<()> {
    use std::collections::BTreeMap;
    let new_game = zootr_edits::start_edits::new_game(&base)?;
    let checks = zootr_logic::holders::roster::dealt(romfs, &new_game)?;
    let book = zootr_logic::rules::Book::load()?;
    let ctx = zootr_logic::rules::Ctx::unrolled(&new_game);
    let world = zootr_logic::logic::World::build(romfs, &book, &ctx, &checks)?;
    let fixed = zootr_seed::shuffle::Fixed::new();
    let deal = zootr_seed::shuffle::deal(&checks, &fixed, &new_game)?;
    let start = zootr_logic::logic::held::start(&new_game);
    for seed in 0..=seeds {
        let mut items = deal.items.clone();
        let mut held = start.clone();
        if seed > 0 {
            // A growing share of the pool held from the start, the rest
            // shuffled over the free checks.
            zootr_game::rng::Rng::new(seed).shuffle(&mut items);
            let n = items.len() * seed as usize / (seeds as usize + 1);
            items.drain(..n).for_each(|i| held.add(&i));
        }
        let mut at = zootr_seed::fill::fixed(&checks, &deal);
        match seed {
            0 => at.extend(
                deal.free
                    .iter()
                    .map(|c| (c.hash, zootr_logic::keys::held(c))),
            ),
            _ => at.extend(
                deal.free
                    .iter()
                    .map(|c| c.hash)
                    .zip(items.iter().map(|i| i.get())),
            ),
        }
        let play = world.play(&held, &at);
        // A check's copies in one era (a dungeon's rooms) take the earliest.
        let mut by: BTreeMap<(u64, String), Option<usize>> = BTreeMap::new();
        for (l, round) in world.locations.iter().zip(&play.first) {
            let era = world.places[l.place].1;
            let slot = by.entry((l.hash, format!("{era:?}"))).or_insert(*round);
            *slot = match (*slot, *round) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
        }
        for ((hash, era), round) in by {
            let round = or_dash(round);
            println!("{seed} {hash} {era} {round}");
        }
    }
    Ok(())
}

/// Prints what the app's Plando page offers with `base`: its items, the
/// items outside its pool and its checks.
pub(super) fn plando(romfs: &Romfs, base: Settings) -> Result<()> {
    let got = zootr_seed::generate::plando::options(romfs, &base, &Default::default())?;
    let art = |i: &zootr_seed::generate::plando::PlandoItem| match &i.got {
        Some(g) => format!("{g:?}"),
        None => "no art".into(),
    };
    for i in &got.items {
        println!("item\t{:?}\t{}\t{}\t{}", i.section, i.actor, i.name, art(i));
    }
    for o in &got.outside {
        let i = &o.item;
        println!(
            "outside\t{:?}\t{}\t{}\t{:?}\t{}",
            i.section,
            i.actor,
            i.name,
            o.why,
            art(i)
        );
    }
    for c in &got.checks {
        let needs = c.needs.as_deref().unwrap_or("");
        println!(
            "check\t{}\t{}\t{}\t{}\t{needs}",
            c.hash, c.area, c.place, c.vanilla
        );
    }
    Ok(())
}

/// Fills `seeds` seeds and prints the dungeons whose small keys they
/// lay by layout, how many logic beats within its tries, how many tries
/// keys could strand, and the last failure's reason. `base` is the
/// settings they take.
pub(super) fn seeds(romfs: &Romfs, seeds: u64, base: Settings) -> Result<()> {
    let mut new_game = zootr_edits::start_edits::new_game(&base)?;
    if !new_game.fills() {
        println!("no fill runs: logic is off, so a seed places items without one");
        return Ok(());
    }
    let checks = zootr_logic::holders::roster::dealt(romfs, &new_game)?;
    let book = zootr_logic::rules::Book::load()?;
    let fixed = zootr_seed::shuffle::Fixed::new();
    roomy(romfs, &book, &checks, &mut new_game)?;
    let mut data = zootr_logic::logic::Data::read(romfs, &checks)?;
    let built = |data: &mut zootr_logic::logic::Data, new_game: &NewGame| {
        let ctx = zootr_logic::rules::Ctx::unrolled(new_game);
        let world = zootr_logic::logic::World::from_data(data, &book, &ctx, &checks)?;
        let sim = zootr_logic::logic::spend::Sim::new(&world, &book, &ctx)?;
        anyhow::Ok((ctx, world, sim))
    };
    let (mut ctx, mut world, mut sim) = built(&mut data, &new_game)?;
    let mut gone = pool(&world, &checks, &fixed, &new_game)?;
    let pick = zootr_seed::layouts::Pick {
        book: &book,
        ctx: &ctx,
        world: &world,
        checks: &checks,
        new_game: &new_game,
    };
    let laid = pick.laid(&data)?;
    if !laid.is_empty() {
        let laid: Vec<String> = laid.iter().map(|d| d.to_string()).collect();
        println!("small keys laid by layout in: {}", laid.join(", "));
    }
    let run = zootr_game::progress::Run::silent();
    let (mut beaten, mut stuck, mut last) = (0, 0, None);
    // A seed's tries are the next numbers', so seeds side by side would share
    // all but one of theirs.
    for seed in (1..=seeds).map(|n| n * zootr_seed::fill::TRIES) {
        // Each seed draws its own enemies, which its rules read.
        if new_game.enemies == Enemies::Shuffled {
            new_game.seed = seed;
            (ctx, world, sim) = built(&mut data, &new_game)?;
            gone = impossible(&world, &checks, &fixed, &new_game)?;
        }
        let deal = zootr_seed::shuffle::deal_keeping(&checks, &fixed, &new_game, &gone)?;
        // As a seed is made: its keys laid first where a dungeon takes a
        // layout.
        let fill = zootr_seed::layouts::Fill {
            data: &mut data,
            book: &book,
            ctx: &ctx,
            checks: &checks,
            world: &world,
            sim: Some(&sim),
            fixed: &fixed,
            gone: &gone,
            new_game: &new_game,
            run: &run,
        };
        match fill.fill(deal, seed, |_, _| Ok(())) {
            Ok(filled) => {
                beaten += 1;
                stuck += filled.filled.stuck.len();
            }
            Err(e) => last = Some(format!("seed {seed}: {e:#}")),
        }
    }
    println!("{beaten}/{seeds} seeds beatable, {stuck} tries keys could strand");
    if let Some(last) = last {
        println!("last failure: {last}");
    }
    Ok(())
}

/// Makes room in `new_game`'s pool as a seed does, saying what it took.
pub(super) fn roomy(
    romfs: &Romfs,
    book: &zootr_logic::rules::Book,
    checks: &[zootr_game::checks::ItemCheck],
    new_game: &mut NewGame,
) -> Result<()> {
    let fixed = zootr_seed::shuffle::Fixed::new();
    let started = zootr_seed::shuffle::make_room(romfs, book, checks, &fixed, new_game)?;
    if !started.is_empty() {
        let names: Vec<&str> = started.iter().map(|s| s.english).collect();
        println!(
            "the pool is short, so Link starts with {}",
            names.join(", ")
        );
    }
    Ok(())
}

/// The checks nothing `new_game` deals can reach.
fn impossible(
    world: &zootr_logic::logic::World,
    checks: &[zootr_game::checks::ItemCheck],
    fixed: &zootr_seed::shuffle::Fixed,
    new_game: &NewGame,
) -> Result<std::collections::HashSet<u64>> {
    let start = zootr_logic::logic::held::start(new_game);
    let deal = zootr_seed::shuffle::deal(checks, fixed, new_game)?;
    Ok(zootr_seed::fill::impossible(world, checks, &deal, &start))
}

/// The pool as a seed deals it, impossible checks left out: its items
/// logic mentions, its filler, and the provable checks to spare. Returns
/// the checks left out.
fn pool(
    world: &zootr_logic::logic::World,
    checks: &[zootr_game::checks::ItemCheck],
    fixed: &zootr_seed::shuffle::Fixed,
    new_game: &zootr_ids::settings::NewGame,
) -> Result<std::collections::HashSet<u64>> {
    let start = zootr_logic::logic::held::start(new_game);
    let gone = impossible(world, checks, fixed, new_game)?;
    let deal = zootr_seed::shuffle::deal_keeping(checks, fixed, new_game, &gone)?;
    let proved = zootr_seed::fill::provable(world, checks, &deal, &start);
    let provable = proved.len();
    let mentioned = world.items();
    let important = deal
        .items
        .iter()
        .filter(|i| mentioned.contains(i.get()))
        .count();
    let filler = deal.items.len() - important;
    let spare = provable.saturating_sub(important);
    println!(
        "{} free checks, {provable} provable; the pool holds {important} items logic mentions and {filler} filler, so {spare} provable checks to spare",
        deal.free.len()
    );
    let unproved = deal.free.iter().filter(|c| !proved.contains(&c.hash));
    let mut unproved: Vec<String> =
        (unproved.map(|c| zootr_logic::rules::Book::named(c.hash))).collect();
    unproved.sort();
    if !unproved.is_empty() {
        println!("no way proved into: {}", unproved.join(", "));
    }
    Ok(gone)
}

/// Each dealt check with what logic says it needs, one line per era, or
/// with `never` only those no age can get.
pub(super) fn checks(
    romfs: &Romfs,
    area: Option<&str>,
    settings: &[(String, serde_json::Value)],
    never: bool,
) -> Result<()> {
    use zootr_seed::generate::Spot;
    let new_game =
        zootr_edits::start_edits::new_game(&Settings::spelled(settings.iter().cloned()))?;
    let all = zootr_logic::holders::roster::dealt(romfs, &new_game)?;
    let fixed = zootr_seed::shuffle::Fixed::new();
    let deal = zootr_seed::shuffle::deal(&all, &fixed, &new_game)?;
    let book = zootr_logic::rules::Book::load()?;
    let ctx = zootr_logic::rules::Ctx::unrolled(&new_game);
    let world = zootr_logic::logic::World::build(romfs, &book, &ctx, &all)?;
    let free = deal
        .free
        .iter()
        .filter(|c| area.is_none_or(|a| c.area.contains(a)))
        .filter(|c| !never || world.never(c.hash));
    let names =
        zootr_content::seed_names::SeedNames::load(romfs, deal.free.iter().map(|c| &c.item))?;
    let mut spots: Vec<Spot> = free
        .map(|&check| {
            Spot::new(
                &zootr_seed::shuffle::Placement {
                    check,
                    item: check.item,
                },
                &names,
            )
        })
        .collect();
    zootr_seed::places::fill(romfs, &mut spots)?;
    spots.sort_by(|a, b| (&a.area, a.name()).cmp(&(&b.area, b.name())));
    for s in &spots {
        for l in world.locations.iter().filter(|l| l.hash == s.hash) {
            let (node, era) = &world.places[l.place];
            println!(
                "{:<20} {era:<5} {node:<28} {:<40} {:<24} {}",
                s.hash,
                s.name(),
                s.vanilla,
                l.need
            );
        }
    }
    Ok(())
}

/// Prints the settings schema a group at a time, for auditing its copy.
pub(super) fn settings() {
    use zootr_ids::settings::{GROUPS, Kind, Requires, schema};
    let defs = schema();
    let needs = |list: &[Requires]| {
        let needs: Vec<String> = (list.iter())
            .map(|r| match (r.not, r.holds) {
                (Some(pick), _) => format!("{} not {pick}", r.id.word()),
                (_, Some(word)) => format!("{} holding {word}", r.id.word()),
                _ => r.id.word().to_owned(),
            })
            .collect();
        (!list.is_empty()).then(|| format!("needs {}", needs.join(" or ")))
    };
    for group in GROUPS {
        println!("## {group}");
        for d in defs.iter().filter(|d| d.group == group) {
            let default = match &d.kind {
                Kind::Choice { default, .. } => default.clone(),
                kind => kind.default_value().to_string(),
            };
            let nest = [
                d.parent.map(|p| format!("under {p}")),
                Some(format!("in {}", d.section)),
                needs(&d.requires),
                needs(&d.also),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(", ");
            println!(
                "{} = {default} {nest}\n  {}: {}",
                d.id, d.label, d.description
            );
            if let Kind::Choice { options, .. } = &d.kind {
                options
                    .iter()
                    .for_each(|o| println!("    {}: {}", o.id, o.label));
            }
        }
    }
}

/// Each item logic asks for at a check logic never reaches holding every
/// item: what keeps a layout from being beaten.
fn unreached(
    world: &zootr_logic::logic::World,
    checks: &[zootr_game::checks::ItemCheck],
    deal: &zootr_seed::shuffle::Deal,
    start: &zootr_logic::rules::Have,
) {
    let all = zootr_logic::logic::held::everything(start, deal.items.iter().map(|i| i.get()));
    let at = zootr_seed::fill::fixed(checks, deal);
    let play = world.play(&all, &at);
    let asked = world.items();
    let mut out: Vec<_> = (at.iter())
        .filter(|(h, item)| !play.reached.contains(h) && asked.contains(*item))
        .collect();
    out.sort();
    println!(
        "first unbeaten layout: {} items logic asks for out of reach",
        out.len()
    );
    for (h, item) in out {
        let area = checks
            .iter()
            .find(|c| c.hash == *h)
            .map_or("", |c| c.area.get());
        println!("  {item} at {h} ({area})");
    }
}

/// Every actor pack's name by its murmur3, which is how the pouch keys
/// its items.
fn actor_names(romfs: &Romfs) -> Result<HashMap<u32, String>> {
    Ok((zootr_game::flags::pack_actors(romfs)?.into_iter())
        .map(|name| (murmur3(&name), name))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_group_pattern_that_matches_nothing_is_refused() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        assert!(groups(&romfs, "FakeNowhere", "").is_err());
        let map = zootr_game::known::map::INSIDE_THE_DEKU_TREE.get();
        assert!(groups(&romfs, map, "FakeGraph").is_err());
    }
}
