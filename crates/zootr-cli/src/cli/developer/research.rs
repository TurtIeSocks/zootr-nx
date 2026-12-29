//! The commands that read the game's data and print what they find, for
//! research: placements, flows, flags, items, cutscenes and what logic reaches.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use anyhow::{Context, Result};
use ounce_formats::Flowchart;
use ounce_romfs::Romfs;

use super::args::NewGame;
use super::logic_args::{LogicCommand, RoomEntry};
use zootr_derive::derive::rooms as derive_rooms;
use zootr_devtools::audits;
use zootr_edits::{arrivals, cut, cutscenes};
use zootr_game::checks::xyz;
use zootr_game::world::Era;
use zootr_game::{checks, events, flags, flows};
use zootr_ids::dungeon::Dungeon;
use zootr_ids::vocab::Item;
use zootr_logic::entrances::Spawns;
use zootr_logic::rules::rooms::write;
use zootr_logic::{keys, logic, rules};

pub(super) fn cutscenes(romfs: &Romfs) -> Result<()> {
    let catalogue = cutscenes::Catalogue::load(romfs)?;
    let all = events::Flows::load(romfs)?;
    for c in &catalogue.0 {
        let (tier, why) = match &c.tier {
            cutscenes::Tier::Clean => ("clean", String::new()),
            cutscenes::Tier::Timeline => ("timeline", String::new()),
            cutscenes::Tier::Effects(why) => {
                let cut = match cut::judge(&all, c) {
                    cut::Verdict::Cut(plan) => format!("cut, copying {}", plan.copies.len()),
                    cut::Verdict::Kept(why) => format!("kept: {why}"),
                    cut::Verdict::Trimmed(why) => format!("trimmed: {why}"),
                };
                ("effects", format!("{why} [{cut}]"))
            }
        };
        let mut from: Vec<&str> = c.flows.iter().map(String::as_str).collect();
        if c.map {
            from.push("map");
        }
        println!(
            "{:<40} {:<16} {:<8} {:<5} {:<60} {}",
            c.name,
            c.area.map_or("-", |a| a.name()),
            tier,
            if c.flag { "flag" } else { "-" },
            from.join(","),
            why
        );
    }
    let skippable = catalogue.0.iter().filter(|c| c.tier.skippable()).count();
    eprintln!("{} cutscenes, {skippable} skippable", catalogue.0.len());
    for a in arrivals::all(romfs, &all)? {
        let how = match &a.skip {
            arrivals::Skip::Flag(flag) => format!("set {flag}"),
            arrivals::Skip::Swap { flow, .. } => format!("swap in {flow}"),
            arrivals::Skip::Plays(why) => format!("plays: {why}"),
        };
        println!("arrival {:<44} {:<40} {how}", a.event, a.flag);
    }
    Ok(())
}

/// `name` as `mod_dir` rewrote it, else the game's own.
pub(super) fn flow(romfs: &Romfs, name: &str, mod_dir: Option<&Path>) -> Result<Option<Flowchart>> {
    let rel = flows::rel(name);
    let Some(file) = mod_dir
        .map(|d| d.join("romfs").join(&rel))
        .filter(|f| f.exists())
    else {
        return flows::load(romfs, name);
    };
    let data = romfs.dicts().decompress(&rel, &std::fs::read(&file)?)?;
    Flowchart::parse(&data).with_context(|| format!("parsing {}", file.display()))
}

pub(super) fn chest_events(romfs: &Romfs) -> Result<()> {
    let flows = events::Flows::load(romfs)?;
    let mut seen = HashSet::new();
    for c in checks::scan(romfs)? {
        let Some(event) = c.get_event.as_deref() else {
            continue;
        };
        if !seen.insert(c.hash) {
            continue;
        }
        let area = zootr_game::checks::area_of(&c.file);
        println!("{area} {} {} {event}", c.hash, c.item);
        match flows.effects(event) {
            Some(effects) => effects.iter().for_each(|e| println!("    {e}")),
            None => println!("    (no flow defines this event)"),
        }
        if flows.shows_off(event) {
            println!("    (only shows off the item: dropped once randomized)");
        }
    }
    Ok(())
}

pub(super) fn flags(romfs: &Romfs) -> Result<flags::Survey> {
    flags::Survey::load(romfs, &events::Flows::load(romfs)?)
}

pub(super) fn logic(romfs: &Romfs, new_game: &NewGame) -> Result<()> {
    let new_game = new_game.resolve()?;
    let checks = zootr_logic::holders::roster::dealt(romfs, &new_game)?;
    let world = logic::World::build(
        romfs,
        &rules::Book::load()?,
        &rules::Ctx::unrolled(&new_game),
        &checks,
    )?;
    let start = logic::held::start(&new_game);
    let vanilla: HashMap<u64, &str> = checks.iter().map(|c| (c.hash, keys::held(c))).collect();
    let play = world.play(&start, &vanilla);
    let pool = checks.iter().map(keys::held);
    let all = world.play(&logic::held::everything(&start, pool), &vanilla);
    let (reach, reach_all) = (world.reach(&play.have), world.reach(&all.have));
    let total: HashSet<u64> = world.locations.iter().map(|l| l.hash).collect();
    let (node, age) = logic::start_of(&Spawns::default(), new_game.age);
    println!("start {node} {age}");
    println!(
        "{:<8} {:>7} {:>10} {:>6}",
        "", "vanilla", "every item", "total"
    );
    let row = |what, a: usize, b: usize, n: usize| println!("{what:<8} {a:>7} {b:>10} {n:>6}");
    row("places", reach.len(), reach_all.len(), world.places.len());
    row("checks", play.reached.len(), all.reached.len(), total.len());
    let got: Vec<_> = play
        .rounds
        .iter()
        .flatten()
        .filter_map(|g| match g {
            logic::Got::Source(i) => Some(world.sources[*i].name.as_str()),
            logic::Got::Check(_) => None,
        })
        .collect();
    let missed: Vec<_> = world
        .sources
        .iter()
        .map(|s| s.name.as_str())
        .filter(|n| !got.contains(n))
        .collect();
    println!(
        "vanilla rounds {}, sources out of reach: {}",
        play.rounds.len(),
        missed.join(", ")
    );
    println!();
    for (i, place @ (node, era)) in world.places.iter().enumerate() {
        let mark = match (reach.contains(place), reach_all.contains(place)) {
            (true, _) => "vanilla",
            (_, true) => "all",
            _ => "-",
        };
        let here: HashSet<u64> = world
            .locations
            .iter()
            .filter(|l| l.place == i)
            .map(|l| l.hash)
            .collect();
        let proved = here.iter().filter(|h| all.reached.contains(h)).count();
        let obstacles = world.obstacles().get(node).map_or(String::new(), |o| {
            o.iter()
                .map(|(tool, n)| format!("{tool} {n}"))
                .collect::<Vec<_>>()
                .join(", ")
        });
        println!(
            "{node:<36} {era:<5} {mark:<7} {proved:>3}/{:<3} {obstacles}",
            here.len()
        );
    }
    Ok(())
}

/// `zootr logic sample`: for each item set, the checks each age reaches
/// as a JSON line. A dungeon's from its entrance, rooms live and every key
/// held; an overworld area's (`kokiri-forest`) from every way into its
/// maps, its map files live if it has them, the adult holding the beans
/// the child planted. Neither leaves its own places. The first line
/// names each check: its rule file's name, its Archipelago name and the
/// eras whose maps hold it.
pub(super) fn logic_sample(
    romfs: &Romfs,
    new_game: &NewGame,
    id: &str,
    sets: &Path,
    places: bool,
) -> Result<()> {
    let new_game = new_game.resolve()?;
    let folder = match Dungeon::from_word(id) {
        Some(d) => rules::rooms::folder(d.name().get()),
        None => id.to_owned(),
    };
    let book = rules::Book::load()?.with_live(&folder);
    let mut every = zootr_logic::holders::roster::all(romfs)?;
    every.extend(zootr_edits::pickups::every(romfs)?);
    let ctx = rules::Ctx::unrolled(&new_game);
    let world = logic::World::build(romfs, &book, &ctx, &every)?;
    let scope = logic::scope::Scope::of(&world, &book, &ctx, id)?;
    let mut ap = HashMap::new();
    for c in every.iter().filter(|c| scope.checks.contains_key(&c.hash)) {
        // Named one at a time: one Archipelago can't name fails only itself.
        let name = zootr_ap::names::locations(romfs, std::slice::from_ref(c));
        ap.extend(name.ok().and_then(|mut n| n.pop_first()));
    }
    let names: serde_json::Map<String, serde_json::Value> = (scope.checks.iter())
        .map(|(h, n)| {
            (
                h.to_string(),
                serde_json::json!({"name": n, "ap": ap.get(h), "eras": scope.eras(*h)}),
            )
        })
        .collect();
    println!("{}", serde_json::Value::Object(names));
    let sets: Vec<Vec<String>> = serde_json::from_str(&std::fs::read_to_string(sets)?)?;
    for set in sets {
        let mut have = logic::held::start(&new_game);
        logic::held::every_small_key(&mut have);
        for word in &set {
            let actor = Item::from_word(word)
                .and_then(Item::held)
                .with_context(|| format!("no item word `{word}`"))?;
            have.add(actor.get());
        }
        let mut line = serde_json::Map::new();
        let let_in: serde_json::Map<String, serde_json::Value> = (Era::BOTH.iter())
            .map(|&era| (era.to_string(), scope.lets_in(&have, era).into()))
            .collect();
        line.insert("inside".into(), let_in.into());
        for (era, reached) in Era::BOTH.into_iter().zip(scope.sample(&have)) {
            let Some(reached) = reached else {
                line.insert(era.to_string(), serde_json::json!([]));
                continue;
            };
            line.insert(era.to_string(), serde_json::json!(reached.checks));
            if places {
                let seen = scope.places(&reached);
                line.insert(format!("{era}_places"), serde_json::json!(seen));
                let at: serde_json::Map<String, serde_json::Value> = (reached.checks.iter())
                    .map(|&h| {
                        let at: Vec<String> = (scope.holding(h).iter())
                            .map(|(name, era)| format!("{name} {era}"))
                            .collect();
                        (h.to_string(), serde_json::json!(at))
                    })
                    .collect();
                line.insert(format!("{era}_at"), serde_json::Value::Object(at));
            }
        }
        println!("{}", serde_json::Value::Object(line));
    }
    Ok(())
}

pub(super) fn logic_command(romfs: &Romfs, cmd: LogicCommand) -> Result<()> {
    match cmd {
        LogicCommand::Explain {
            dungeon,
            at,
            to,
            within,
            picture,
            rooms,
            y,
        } => {
            anyhow::ensure!(
                at.is_some() || (picture.is_some() && !rooms.is_empty()),
                "name a spot (`--at X,Y,Z`), or rooms to draw (`--picture PNG --rooms 5,6`)"
            );
            let ask = zootr_derive::derive::rooms::explain::Ask {
                at,
                to,
                within,
                picture,
                rooms,
                y,
            };
            print!(
                "{}",
                zootr_derive::derive::rooms::explain::explain(
                    romfs,
                    &zootr_derive::derive::rooms::Scope::of(romfs, &dungeon)?,
                    &ask
                )?
            );
        }
        LogicCommand::Audit { dungeon } => {
            let only = dungeon.map(|d| zootr_logic::rules::rooms::folder(d.name().get()));
            let book = zootr_logic::rules::Book::load()?;
            let audits = audits::evidence::audit(&book, only.as_deref());
            anyhow::ensure!(!audits.is_empty(), "no room files for that dungeon yet");
            audits.iter().for_each(|a| print!("{a}"));
        }
        LogicCommand::Bypass { area } => {
            let book = zootr_logic::rules::Book::load()?;
            let found = audits::bypass::audit(romfs, &book, area.as_deref())?;
            let list = audits::bypass::List::read(std::path::Path::new(rules::LOGIC_DIR))?;
            print!("{}", audits::bypass::report(&found, &list));
        }
        LogicCommand::Benchmark {
            place,
            held_out,
            maintainer_verified,
            keys,
        } => {
            let book = zootr_logic::rules::Book::load()?;
            if keys {
                let mut rows = audits::benchmark::keys::rows(romfs, &book)?;
                rows.retain(|d, _| place.as_deref().is_none_or(|p| p == d));
                print!("{}", audits::benchmark::keys::report(&rows));
                return Ok(());
            }
            let ctx = audits::benchmark::ctx(romfs)?;
            let mut rows = audits::benchmark::rows(&book, &ctx, place.as_deref())?;
            audits::benchmark::whole::judge(romfs, &mut rows)?;
            if maintainer_verified {
                rows.retain(|r| r.label == audits::benchmark::Label::Verified);
            }
            print!("{}", audits::benchmark::report(&rows));
            if let Some(dir) = held_out {
                let held =
                    audits::benchmark::held_out::rows(romfs, &dir, &book, &ctx, place.as_deref())?;
                println!("\nHeld out ({}), apart from the baseline:", dir.display());
                print!("{}", audits::benchmark::report(&held));
            }
        }
        LogicCommand::Keys { sim: Some(id), .. } => {
            let history = zootr_services::history::History::load()?;
            let entry = history.get(id)?;
            let report = history.report(id)?;
            let stuck =
                zootr_seed::generate::spend_sim(romfs, &entry.settings, &entry.extras, &report)?;
            match stuck {
                Some(why) => println!("#{id} fails the spend sim: {why}"),
                None => println!(
                    "#{id} passes the spend sim: Link beats Ganondorf whatever keys he wastes"
                ),
            }
        }
        LogicCommand::Keys {
            spots: true,
            spare,
            shut,
            ..
        } => {
            let book = zootr_logic::rules::Book::load()?;
            println!("dungeon\tkeys\tspots\task no key\troom\ta key may lie at");
            for s in zootr_seed::layouts::spots(romfs, &book, spare)? {
                let none = s.asking.first().copied().unwrap_or(0);
                let name = s.dungeon.label();
                let (all, room, open) = (s.all(), s.room(), s.open());
                println!("{name}\t{}\t{all}\t{none}\t{room}\t{open}", s.copies);
                for hash in s.shut.iter().filter(|_| shut) {
                    let check = zootr_logic::check_names::of(*hash);
                    println!("  {}", check.unwrap_or("a check with no name"));
                }
            }
        }
        LogicCommand::Keys {
            vanilla: true,
            settings,
            ..
        } => {
            let book = zootr_logic::rules::Book::load()?;
            let more = zootr_ids::settings::Settings::spelled(settings);
            let named =
                |hash: &u64| zootr_logic::check_names::of(*hash).unwrap_or("a check with no name");
            println!("dungeon\tkeys\tchecks\tlost\tgated");
            for v in zootr_seed::layouts::vanilla(romfs, &book, more)? {
                let (keys, lost, gated) = (v.lying.len(), v.lost.len(), v.gated.len());
                println!(
                    "{}\t{keys}\t{}\t{lost}\t{gated}",
                    v.dungeon.label(),
                    v.checks
                );
                v.lost
                    .iter()
                    .for_each(|c| println!("  lost   {}", named(c)));
                v.gated
                    .iter()
                    .for_each(|c| println!("  gated  {}", named(c)));
            }
        }
        LogicCommand::Keys {
            dungeon: Some(dungeon),
            lying,
            why,
            ..
        } if !lying.is_empty() => {
            let book = zootr_logic::rules::Book::load()?;
            let bare = zootr_seed::bare::Bare::build(romfs, &book)?;
            let named = |name: &String| {
                let hash = zootr_logic::check_names::named(name.trim());
                hash.with_context(|| format!("no check is named {name}"))
            };
            let lying: Vec<u64> = lying.iter().map(named).collect::<Result<_>>()?;
            let (world, rooms, ctx) = (&bare.world, &bare.rooms, &bare.ctx);
            let scope = logic::scope::Scope::of(world, &book, ctx, dungeon.word())?;
            let rules =
                zootr_seed::key_counts::layout(world, rooms, &book, ctx, &scope, dungeon, &lying)?;
            let Some(check) = why else {
                print!("{rules}");
                return Ok(());
            };
            let mut laid = book.clone();
            laid.lay(dungeon.name().get(), &rules, lying)?;
            let hash = audits::why::find(&laid, &check)?;
            print!("{}", audits::why::why(romfs, &laid, hash)?);
        }
        LogicCommand::Keys { dungeon, write, .. } => {
            let book = zootr_logic::rules::Book::load()?;
            let files = write
                .then(|| zootr_seed::key_counts::files(romfs, &book))
                .transpose()?;
            for (path, text) in files.into_iter().flatten() {
                let path = std::path::Path::new(zootr_logic::rules::LOGIC_DIR).join(path);
                zootr_game::durable::replace(&path, text)?;
                println!("{}", path.display());
            }
            let shown = (!write).then(|| zootr_seed::key_counts::every(romfs, &book, dungeon));
            for (_, rules) in shown.transpose()?.into_iter().flatten() {
                for r in rules {
                    let Some(needs) = r.needs else { continue };
                    let needs = rules::tricks::unscoped(&needs.to_string());
                    let why = r.why.map(|w| format!("\n    {w}")).unwrap_or_default();
                    let best = r
                        .best
                        .map(|b| format!("\n    spent well: {b}"))
                        .unwrap_or_default();
                    let at = format!("{:?}", r.place.1);
                    let at = zootr_logic::logic::worst::leveled(at, &r.place.0);
                    println!("{} {at}: {needs}{why}{best}", r.part);
                }
            }
        }
        LogicCommand::Sample { .. } => {
            unreachable!("`zootr logic` runs `sample` with its settings")
        }
        LogicCommand::Schema { dir } => {
            let mut schemas = zootr_logic::rules::schema::schemas()?;
            schemas.extend(zootr_derive::nav::limits::schemas());
            zootr_logic::rules::schema::write(&dir, &schemas)?;
            for (name, _) in &schemas {
                println!("{}", dir.join(format!("{name}.json")).display());
            }
        }
        LogicCommand::Show { place, room, dir } => {
            super::logic_show::run(romfs, &place, room, &dir)?
        }
        LogicCommand::Why { check } => super::logic_why::run(romfs, &check)?,
        LogicCommand::Missing { write, dir } => super::logic_missing::run(romfs, write, &dir)?,
        LogicCommand::Reviewed { place, room, dir } => {
            super::logic_reviewed::run(&place, room, &dir)?
        }
        LogicCommand::Clear { maps, dir } => super::logic_zones::clear(romfs, &maps, &dir)?,
        LogicCommand::Zone {
            leaf,
            name,
            outline,
            both,
            dir,
        } => super::logic_zones::zone(&leaf, &name, &outline, both, &dir)?,
        LogicCommand::Sets { place, dir } => super::logic_sets::run(romfs, &place, &dir)?,
        LogicCommand::QuestGates => {
            let (graph, book) = (
                zootr_logic::flagmap::Graph::build(romfs)?,
                zootr_logic::rules::Book::load()?,
            );
            print!("{}", audits::quest_gates::audit(romfs, &graph, &book)?);
        }
        LogicCommand::Derive {
            kinds,
            map_pins,
            dog_spots,
            areas,
            dungeons,
            all,
            at_once,
            dir,
        } => {
            let scopes = derive_rooms::Scope::asked(romfs, &areas, dungeons, all)?;
            anyhow::ensure!(
                kinds || map_pins || dog_spots.is_some() || !scopes.is_empty(),
                "name a dungeon or an area, `--dungeons`, `--all`, `--kinds`, `--map-pins` or `--dog-spots`"
            );
            derive_flat(romfs, kinds, map_pins, dog_spots.as_deref(), &dir)?;
            derive(romfs, &scopes, at_once, &dir)?;
        }
        LogicCommand::SetExit {
            from,
            to,
            needs,
            dir,
        } => set_way(&dir, &rules::Way::Exit { from, to }, &needs)?,
        LogicCommand::SetInside { place, needs, dir } => {
            set_way(&dir, &rules::Way::Inside { place }, &needs)?;
        }
        LogicCommand::RoomSet {
            dungeon,
            room,
            hash,
            needs,
            why,
            evidence,
            dir,
        } => {
            let path =
                write::set_check(&dir, dungeon, room, hash, &needs, &why, evidence.as_deref())?;
            println!("{}", path.display());
        }
        LogicCommand::RoomAdd {
            dungeon,
            room,
            entry,
            evidence,
            dir,
        } => {
            let entry = match entry {
                RoomEntry::Link {
                    from,
                    to,
                    via,
                    needs,
                    why,
                } => write::Add::Link {
                    from,
                    to,
                    via,
                    needs,
                    why,
                },
                RoomEntry::Flag {
                    hash,
                    name,
                    at,
                    needs,
                    why,
                } => write::Add::Flag {
                    hash,
                    name,
                    at,
                    needs,
                    why,
                },
                RoomEntry::Floor { at, why } => write::Add::Floor { at, why },
            };
            let path = write::add(&dir, dungeon, room, &entry, evidence.as_deref())?;
            println!("{}", path.display());
        }
        LogicCommand::Gated { files } => {
            let texts = (files.iter())
                .map(|p| Ok((p.display().to_string(), std::fs::read_to_string(p)?)))
                .collect::<Result<Vec<_>>>()?;
            zootr_logic::rules::rooms::gated::print(&texts)?;
        }
        LogicCommand::Rooms { dungeon, json, dir } => {
            let rooms = write::rooms(&dir, dungeon)?;
            if json {
                let rows: Vec<_> = (rooms.iter())
                    .map(|(room, name)| serde_json::json!({ "room": room, "name": name }))
                    .collect();
                println!("{}", serde_json::to_string(&rows)?);
            } else {
                rooms.iter().for_each(|(r, n)| println!("{r:>2}  {n}"));
            }
        }
        LogicCommand::Set {
            hash,
            name,
            needs,
            place,
            era,
            dir,
        } => {
            let edit = rules::Edit {
                name,
                needs,
                place: place.zip(era),
            };
            let new = || {
                let ledger = zootr_live::sweep::ledger::build(romfs)?;
                let row = (ledger.rows.into_iter())
                    .find(|r| r.hash == hash)
                    .with_context(|| format!("no check {hash} in the ledger"))?;
                Ok((row.area, row.name))
            };
            for path in rules::set(&dir, hash, &edit, new)? {
                println!("{}", path.display());
            }
        }
    }
    Ok(())
}

/// `zootr logic derive`'s files that belong to no place: the object
/// kinds, the map's walked pins and the dogs' spots.
fn derive_flat(
    romfs: &Romfs,
    kinds: bool,
    map_pins: bool,
    dog_spots: Option<&str>,
    dir: &Path,
) -> Result<()> {
    if kinds {
        let (count, guesses) = zootr_derive::derive::kinds(romfs, dir)?;
        println!(
            "{count} kinds, {guesses} guesses: {}",
            dir.join(zootr_logic::rules::kinds::DIR).display()
        );
    }
    if map_pins {
        let past = zootr_derive::map::walked::walked(romfs)?;
        for p in &past {
            let (from, at) = (xyz(p.from), xyz(p.at));
            println!("{} in {}: {from} walked to {at}", p.name, p.map);
        }
        let n = past.len();
        zootr_game::durable::replace(
            zootr_seed::map::past::FILE.as_ref(),
            zootr_derive::map::walked::file(past)?,
        )?;
        println!("{n} pins walked: {}", zootr_seed::map::past::FILE);
    }
    if let Some(place) = dog_spots {
        let only = Some(place).filter(|p| !p.is_empty());
        let spots = zootr_derive::map::dog_spots::found(romfs, only)?;
        let text = zootr_logic::dog_spots::file(&spots);
        if only.is_some() {
            println!("{text}\n{} spots", spots.len());
        } else {
            zootr_game::durable::replace(zootr_logic::dog_spots::FILE.as_ref(), text)?;
            println!("{} spots: {}", spots.len(), zootr_logic::dog_spots::FILE);
        }
    }
    Ok(())
}

/// `zootr logic derive`: the room files of `scopes`. They derive in one
/// run, `at_once` of its overworld areas at a time, and each prints its own
/// lines whole, in `scopes`' order.
fn derive(romfs: &Romfs, scopes: &[derive_rooms::Scope], at_once: usize, dir: &Path) -> Result<()> {
    if scopes.is_empty() {
        return Ok(());
    }
    let mut failed = vec![];
    let each = derive_rooms::each(romfs, scopes, dir, at_once)?;
    for (scope, derived) in scopes.iter().zip(each) {
        match derived {
            Ok(derived) => print_derived(romfs, scope, &derived)?,
            // A lone scope's failure is the command's own.
            Err(e) if scopes.len() == 1 => return Err(e),
            Err(e) => {
                eprintln!("{}: {e:#}", scope.label);
                failed.push(scope.label.as_str());
            }
        }
    }
    anyhow::ensure!(failed.is_empty(), "no derive of {}", failed.join(", "));
    Ok(())
}

/// What `scope`'s derive `d` made, in lines: its room files when they
/// weren't written, then what it placed and what it couldn't.
fn print_derived(
    romfs: &Romfs,
    scope: &derive_rooms::Scope,
    d: &derive_rooms::Derived,
) -> Result<()> {
    let area = scope.is_area();
    let report = !d.written;
    if report {
        for (path, text) in &d.files {
            println!("# {path}\n{text}");
        }
    }
    let verb = if report {
        "derived, not written,"
    } else {
        "written"
    };
    println!("{} room files {verb} for {}", d.files.len(), scope.label);
    println!("{} of {} faces in no room", d.unplaced, d.faces);
    if !d.exitless.is_empty() {
        println!("exits in no room: {:?}", d.exitless);
    }
    if !d.roomless.is_empty() {
        println!("checks in no room: {:?}", d.roomless);
    }
    if !d.floorless.is_empty() {
        println!("rooms with no floor: {:?}", d.floorless);
    }
    if area {
        let gated = derive_rooms::quests::gated(romfs, scope)?;
        println!(
            "{} placements a quest step adds or removes, {} of them paid in rules",
            gated.len(),
            d.quest_gates
        );
        println!("{} bean ride links", d.bean_links);
        for g in &gated {
            let held = if g.check { " (a check)" } else { "" };
            let word = g.deed.map_or("no word".into(), |d| d.to_string());
            println!(
                "  {} {} {}{held}: {}, {word}",
                g.map, g.actor, g.hash, g.presence
            );
        }
    }
    for w in &d.warnings {
        println!("warning: {w}");
    }
    for j in &d.jumps {
        let (from, to) = (checks::xyz(j.at.0), checks::xyz(j.at.1));
        println!(
            "{} {} to {}: {:.1} m, {from} to {to}",
            j.via.word(),
            j.from,
            j.to,
            j.width
        );
    }
    Ok(())
}

/// `zootr logic set-exit` and `set-inside`: what `way` needs, written.
fn set_way(dir: &Path, way: &rules::Way, needs: &str) -> Result<()> {
    println!("{}", rules::set_way(dir, way, needs)?.display());
    Ok(())
}
