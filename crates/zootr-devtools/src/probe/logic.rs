//! Randomizer subcommands: shops, groups, exits, gates, the pouch, tools,
//! checks and settings.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use anyhow::Result;
use ounce_formats::murmur3;
use ounce_romfs::{Romfs, files_with_suffix};

use super::filter::{Filter, hits};
use super::show;
use crate::checks::{banc_files, load_banc, str_field};
use crate::gamedata::GameData;
use crate::known::field;
use crate::settings::{DungeonEntrances, Setting, Settings};
use crate::tools::Tools;

pub(super) fn shops(romfs: &Romfs, seed: u64) -> Result<()> {
    let shops = crate::prices::Pricing::default().shops;
    for slot in crate::shops::slots(romfs)? {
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
    for rel in banc_files(romfs)?.into_iter().filter(|r| r.contains(file)) {
        let doc = load_banc(romfs, &rel)?;
        let Some(groups) = doc.root.as_map()?.get(&**field::AI_GROUPS) else {
            continue;
        };
        for g in groups.as_array()? {
            if str_field(g, "Logic").is_some_and(|l| l.contains(logic)) {
                println!("{rel} {}", show(g));
            }
        }
    }
    Ok(())
}

/// Map exits touching `node`, each once, with its gate flag and rule.
pub(super) fn exits(romfs: &Romfs, node: &str) -> Result<()> {
    let node = node.to_lowercase();
    // A node answers to its name in the dump and its word in the rule files.
    let touches = |name: &str| {
        let word = crate::rules::vocab::Place::from_name(name);
        name.to_lowercase().contains(&node) || word.is_some_and(|p| p.word().contains(&node))
    };
    let book = crate::rules::Book::load()?;
    let rule = |from: &str, to: &str| {
        let r = book.exits.iter().find(|r| r.from == from && r.to == to);
        r.map_or("always", |r| r.needs.as_str()).to_owned()
    };
    let row = |era: &str, from: &str, to: &str, gate: &str, need: &str| {
        format!("{era:<5} {from:<28} -> {to:<28} {gate:<24} {need}")
    };
    let mut rows = BTreeSet::new();
    for e in crate::world::exits(romfs)? {
        if touches(&e.from) || touches(&e.to) {
            let need = rule(&e.from, &e.to);
            let gate = crate::world::shown(e.presence.as_ref());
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
                crate::pickups::watched(romfs)?
                    .iter()
                    .map(|c| c.hash)
                    .collect(),
            ),
            false => None,
        };
        let creators = crate::gates::creators(romfs)?.into_iter();
        for c in creators.filter(|c| only.as_ref().is_none_or(|o| o.contains(&c.hash))) {
            let (hash, area, gyaml) = (c.hash, &c.area, &c.gyaml);
            let quiet = if c.quiet { "quiet" } else { "loud" };
            // What the gate needs that a GameData program can read: what a
            // step copy of this holder can stand by instead of a node.
            let gate = match c.gate.needs() {
                Some(needs) if needs.is_empty() => "-".to_owned(),
                Some(needs) => needs
                    .iter()
                    .map(|n| match n {
                        crate::gates::Readable::Bool(f) => format!("flag:{f}"),
                        crate::gates::Readable::Exp(e) => format!("exp:{e}"),
                        crate::gates::Readable::Not(f) => format!("!flag:{f}"),
                    })
                    .collect::<Vec<_>>()
                    .join(" "),
                None => "branch".to_owned(),
            };
            println!(
                "{hash} {area} {gyaml} {}#{} x{} {quiet} {gate}",
                c.graph, c.node, c.placed
            );
        }
        return Ok(());
    }
    if let Some(node) = node {
        let gates = match inputs.is_empty() {
            true => crate::gates::trace_node(romfs, &node)?,
            false => {
                let inputs: Vec<&str> = inputs.iter().map(String::as_str).collect();
                crate::gates::trace_inputs(romfs, &node, &inputs)?
            }
        };
        for g in gates {
            println!("{} {}\n    {}", g.hash, g.area, g.expr);
        }
        return Ok(());
    }
    let (mut wired, mut gated) = (0, 0);
    for g in crate::gates::trace(romfs)? {
        let rule = crate::gates::rule(&g.expr);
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
    let save = crate::savefile::load(&crate::config::Config::save_file(slot)?)?;
    let names = actor_names(romfs)?;
    let value = |hash: u32| {
        save.get(hash)
            .and_then(|e| save.scalar(e))
            .unwrap_or_default()
    };
    for (actor, stock) in crate::inventory::stock_keys(&gd)? {
        let name = names
            .get(&actor)
            .cloned()
            .unwrap_or_else(|| format!("#{actor:08x}"));
        let (num, got) = (
            value(stock) as i32,
            value(murmur3(format!("IsGet.{name}").as_bytes())),
        );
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
    use crate::entrances::{Entrances, Shuffle, Table};
    use crate::settings::NewGame;
    let table = Table::read(romfs)?;
    if ids {
        let data = crate::logic::Data::read(romfs, &[])?;
        for (i, e) in table.exits().iter().enumerate() {
            let leads = e.leads_to().unwrap_or("-");
            let [next, init] = e.events();
            let kind = format!("{:?}", e.kind);
            let ages = match data.arrives(i)[..] {
                [_, _] => "both",
                [crate::world::Era::Child] => "child",
                [crate::world::Era::Adult] => "adult",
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
    let new_game = NewGame::from_settings(&settings, &[])?;
    let shuffle = Shuffle::of(&new_game);
    // Nothing shuffled rolls the vanilla layout: what `--why` reads as a
    // baseline.
    anyhow::ensure!(why || shuffle.any(), "no entrances shuffle");
    let checks = crate::roster::dealt(romfs, &new_game)?;
    let book = crate::rules::Book::load()?;
    let start = crate::fill::start(&new_game);
    let mut data = crate::logic::Data::read(romfs, &checks)?;
    let fixed = crate::shuffle::Fixed::new();
    // A seed rerolls only while vanilla doors are beatable. `--why` is
    // how to find out why they aren't, so it goes on.
    let vanilla = {
        let ctx = crate::rules::Ctx::new(&new_game);
        let world = crate::logic::World::from_data(&mut data, &book, &ctx, &checks)?;
        let deal = crate::shuffle::deal(&checks, &fixed, &new_game)?;
        crate::fill::beatable(&world, &checks, &deal, &start)
    };
    anyhow::ensure!(
        why || vanilla,
        "these settings aren't beatable with vanilla entrances: --why says what's missing"
    );
    let mut rng = crate::rng::Rng::new(1);
    let mut beaten = 0;
    let mut explained = false;
    let mut times = Vec::new();
    for _ in 0..rolls {
        let at = std::time::Instant::now();
        let entrances = match placed {
            false => Entrances::roll(&table, shuffle, &new_game.door_pins, &mut rng)?,
            true => {
                let beatable = |entrances: &Entrances| {
                    let new_game = NewGame {
                        entrances: entrances.clone(),
                        ..new_game.clone()
                    };
                    let ctx = crate::rules::Ctx::new(&new_game);
                    let world = crate::logic::World::from_data(&mut data, &book, &ctx, &checks)?;
                    let deal = crate::shuffle::deal(&checks, &fixed, &new_game)?;
                    Ok(crate::fill::beatable(&world, &checks, &deal, &start))
                };
                let pins = &new_game.door_pins;
                match Entrances::place(&table, shuffle, pins, &mut rng, beatable)? {
                    Some(placed) => placed,
                    // No placement kept: count it as a layout logic can't beat.
                    None => {
                        times.push(at.elapsed());
                        continue;
                    }
                }
            }
        };
        let new_game = NewGame {
            entrances,
            ..new_game.clone()
        };
        let ctx = crate::rules::Ctx::new(&new_game);
        let world = crate::logic::World::from_data(&mut data, &book, &ctx, &checks)?;
        let deal = crate::shuffle::deal(&checks, &fixed, &new_game)?;
        let won = crate::fill::beatable(&world, &checks, &deal, &start);
        beaten += u32::from(won);
        if why && !won && !explained {
            explained = true;
            println!("{:?}", new_game.entrances);
            unreached(&world, &checks, &deal, &start);
        }
        times.push(at.elapsed());
    }
    times.sort();
    let odds = f64::from(beaten) / f64::from(rolls);
    let tries = crate::generate::DOOR_TRIES;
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
pub(super) fn spheres(
    romfs: &Romfs,
    seeds: u64,
    mut base: Settings,
    settings: &[(String, serde_json::Value)],
) -> Result<()> {
    use std::collections::BTreeMap;
    base.lay(Settings::spelled(settings.iter().cloned()));
    let new_game = crate::settings::NewGame::from_settings(&base, &[])?;
    let checks = crate::roster::dealt(romfs, &new_game)?;
    let book = crate::rules::Book::load()?;
    let ctx = crate::rules::Ctx::new(&new_game);
    let world = crate::logic::World::build(romfs, &book, &ctx, &checks)?;
    let fixed = crate::shuffle::Fixed::new();
    let deal = crate::shuffle::deal(&checks, &fixed, &new_game)?;
    let start = crate::fill::start(&new_game);
    for seed in 0..=seeds {
        let mut items = deal.items.clone();
        let mut held = start.clone();
        if seed > 0 {
            // A growing share of the pool held from the start, the rest
            // shuffled over the free checks.
            crate::rng::Rng::new(seed).shuffle(&mut items);
            let n = items.len() * seed as usize / (seeds as usize + 1);
            items.drain(..n).for_each(|i| held.add(i));
        }
        let mut at = crate::fill::fixed(&checks, &deal);
        match seed {
            0 => at.extend(deal.free.iter().map(|c| (c.hash, crate::keys::held(c)))),
            _ => at.extend(deal.free.iter().map(|c| c.hash).zip(items)),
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
            let round = round.map_or("-".into(), |r| r.to_string());
            println!("{seed} {hash} {era} {round}");
        }
    }
    Ok(())
}

/// Fills seeds 1 to `seeds` and prints how many logic beats within its
/// tries, and the last failure's reason. `settings` lie over `base`.
pub(super) fn plando(
    romfs: &Romfs,
    mut base: Settings,
    settings: &[(String, serde_json::Value)],
) -> Result<()> {
    base.lay(Settings::spelled(settings.iter().cloned()));
    let got = crate::generate::plando::options(romfs, &base, &Default::default())?;
    let art = |i: &crate::generate::plando::PlandoItem| match &i.got {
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

pub(super) fn seeds(
    romfs: &Romfs,
    seeds: u64,
    mut base: Settings,
    settings: &[(String, serde_json::Value)],
) -> Result<()> {
    use crate::settings::NewGame;
    base.lay(Settings::spelled(settings.iter().cloned()));
    let new_game = NewGame::from_settings(&base, &[])?;
    if !new_game.fills() {
        println!("no fill runs: logic is off, so a seed places items without one");
        return Ok(());
    }
    let checks = crate::roster::dealt(romfs, &new_game)?;
    let book = crate::rules::Book::load()?;
    let ctx = crate::rules::Ctx::new(&new_game);
    let world = crate::logic::World::build(romfs, &book, &ctx, &checks)?;
    let sim = crate::logic::spend::Sim::new(&world, &book, &ctx)?;
    let fixed = crate::shuffle::Fixed::new();
    pool(&world, &checks, &fixed, &new_game)?;
    let run = crate::progress::Run::silent();
    let (mut beaten, mut last) = (0, None);
    for seed in 1..=seeds {
        let deal = crate::shuffle::deal(&checks, &fixed, &new_game)?;
        match crate::fill::fill(&world, Some(&sim), &checks, deal, seed, &new_game, &run) {
            Ok(_) => beaten += 1,
            Err(e) => last = Some(format!("seed {seed}: {e:#}")),
        }
    }
    println!("{beaten}/{seeds} seeds beatable");
    if let Some(last) = last {
        println!("last failure: {last}");
    }
    Ok(())
}

/// The pool as a seed deals it, impossible checks left out: its items
/// logic mentions, its filler, and the provable checks to spare.
fn pool(
    world: &crate::logic::World,
    checks: &[crate::checks::ItemCheck],
    fixed: &crate::shuffle::Fixed,
    new_game: &crate::settings::NewGame,
) -> Result<()> {
    let start = crate::fill::start(new_game);
    let deal = crate::shuffle::deal(checks, fixed, new_game)?;
    let gone = crate::fill::impossible(world, checks, &deal, &start);
    let deal = crate::shuffle::deal_keeping(checks, fixed, new_game, &gone)?;
    let provable = crate::fill::provable(world, checks, &deal, &start).len();
    let mentioned = world.items();
    let important = deal.items.iter().filter(|i| mentioned.contains(*i)).count();
    let filler = deal.items.len() - important;
    let spare = provable.saturating_sub(important);
    println!(
        "{} free checks, {provable} provable; the pool holds {important} items logic mentions and {filler} filler, so {spare} provable checks to spare",
        deal.free.len()
    );
    Ok(())
}

/// Each dealt check with what logic says it needs, one line per era, or
/// with `never` only those no age can get.
pub(super) fn checks(
    romfs: &Romfs,
    area: Option<&str>,
    settings: &[(String, serde_json::Value)],
    never: bool,
) -> Result<()> {
    use crate::generate::Spot;
    use crate::settings::NewGame;
    let new_game = NewGame::from_settings(&Settings::spelled(settings.iter().cloned()), &[])?;
    let all = crate::roster::dealt(romfs, &new_game)?;
    let fixed = crate::shuffle::Fixed::new();
    let deal = crate::shuffle::deal(&all, &fixed, &new_game)?;
    let book = crate::rules::Book::load()?;
    let ctx = crate::rules::Ctx::new(&new_game);
    let world = crate::logic::World::build(romfs, &book, &ctx, &all)?;
    let free = deal
        .free
        .iter()
        .filter(|c| area.is_none_or(|a| c.area.contains(a)))
        .filter(|c| !never || world.never(c.hash));
    let names =
        crate::seed_names::SeedNames::load(romfs, deal.free.iter().map(|c| c.item.as_str()))?;
    let mut spots: Vec<Spot> = free
        .map(|&check| {
            Spot::new(
                &crate::shuffle::Placement {
                    check,
                    item: &check.item,
                },
                &names,
            )
        })
        .collect();
    crate::places::fill(romfs, &mut spots)?;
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
    use crate::settings::{GROUPS, Kind, Requires, schema};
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
    world: &crate::logic::World,
    checks: &[crate::checks::ItemCheck],
    deal: &crate::shuffle::Deal,
    start: &crate::rules::Have,
) {
    let all = crate::fill::everything(start, deal.items.iter().copied());
    let at = crate::fill::fixed(checks, deal);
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
            .map_or("", |c| c.area.as_str());
        println!("  {item} at {h} ({area})");
    }
}

/// Every actor pack's name by its murmur3, which is how the pouch keys
/// its items.
fn actor_names(romfs: &Romfs) -> Result<HashMap<u32, String>> {
    let (dir, suffix) = ("Pack/Actor", ".pack.zs");
    Ok(files_with_suffix(&romfs.root().join(dir), suffix)?
        .iter()
        .filter_map(|p| {
            p.file_name()?
                .to_str()?
                .strip_suffix(suffix)
                .map(str::to_owned)
        })
        .map(|name| (murmur3(name.as_bytes()), name))
        .collect())
}
