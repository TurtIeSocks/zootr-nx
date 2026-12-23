//! The commands that read the game's data and print what they find, for
//! research: placements, flows, flags, items, cutscenes and what logic reaches.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use anyhow::{Context, Result};
use ounce_formats::Flowchart;
use ounce_romfs::Romfs;

use super::args::NewGame;
use super::logic_args::{LogicCommand, RoomEntry};
use crate::derive::rooms as derive_rooms;
use crate::entrances::Spawns;
use crate::known::{field, flag};
use crate::rules::rooms::write;
use crate::vocab::Item;
use crate::{
    arrivals, checks, cut, cutscenes, events, fill, flags, flows, items, keys, logic, rules,
};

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

pub(super) fn census(romfs: &Romfs) -> Result<()> {
    let checks = zootr::roster::all(romfs)?;
    let mut kinds = HashSet::<&str>::new();
    for c in &checks {
        kinds.insert(&c.item);
        println!(
            "{:<60} {:<32} {:>20} {:<32} {:<48} {}",
            c.file,
            c.holder,
            c.hash,
            c.item,
            c.get_event.as_deref().unwrap_or("-"),
            crate::world::shown(c.presence.as_ref())
        );
    }
    let unique: HashSet<u64> = checks.iter().map(|c| c.hash).collect();
    eprintln!(
        "{} placements, {} unique actors, {} item kinds",
        checks.len(),
        unique.len(),
        kinds.len()
    );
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
        let area = crate::checks::area_of(&c.file);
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

pub(super) fn items(romfs: &Romfs) -> Result<()> {
    let mut drops = HashMap::<String, usize>::new();
    for c in checks::scan(romfs)? {
        *drops.entry(c.item).or_default() += 1;
    }
    let mut items = items::scan(romfs)?;
    items.sort_by_cached_key(|i| (i.category(), i.actor.clone()));
    for i in &items {
        println!(
            "{:<8} {:<11} {:<11} {:<4} {:>3}  {}",
            i.category(),
            i.field(flag::GET_TYPE),
            i.field(field::TAB_CATEGORY),
            if i.assignable.is_some() { "btn" } else { "-" },
            drops.get(&i.actor).copied().unwrap_or(0),
            i.actor,
        );
    }
    // A line isn't an actor: its id stands for the level Link needs next.
    for id in crate::progressive::ids() {
        println!(
            "{:<8} {:<11} {:<11} {:<4} {:>3}  {id}",
            "line", "-", "-", "-", 0
        );
    }
    Ok(())
}

pub(super) fn flags(romfs: &Romfs) -> Result<flags::Survey> {
    flags::Survey::load(romfs, &events::Flows::load(romfs)?)
}

pub(super) fn logic(romfs: &Romfs, new_game: &NewGame) -> Result<()> {
    let new_game = new_game.resolve()?;
    let checks = zootr::roster::dealt(romfs, &new_game)?;
    let world = logic::World::build(
        romfs,
        &rules::Book::load()?,
        &rules::Ctx::unrolled(&new_game),
        &checks,
    )?;
    let start = fill::start(&new_game);
    let vanilla: HashMap<u64, &str> = checks.iter().map(|c| (c.hash, keys::held(c))).collect();
    let play = world.play(&start, &vanilla);
    let pool = checks.iter().map(keys::held);
    let all = world.play(&fill::everything(&start, pool), &vanilla);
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
        let obstacles = world.obstacles.get(node).map_or(String::new(), |o| {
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
    let dungeon = logic::scope::dungeon(id);
    let folder = match dungeon {
        Some(d) => rules::rooms::folder(d.node.get()),
        None => id.to_owned(),
    };
    let book = rules::Book::load()?.with_live(&folder);
    let mut every = zootr::roster::all(romfs)?;
    every.extend(crate::pickups::every(romfs)?);
    let ctx = rules::Ctx::unrolled(&new_game);
    let world = logic::World::build(romfs, &book, &ctx, &every)?;
    let scope = logic::scope::Scope::new(&world, &book, &ctx, dungeon, id)?;
    let mut ap = HashMap::new();
    for c in every.iter().filter(|c| scope.checks.contains_key(&c.hash)) {
        // Named one at a time: one Archipelago can't name fails only itself.
        let name = crate::ap::names::locations(romfs, std::slice::from_ref(c));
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
        let mut have = fill::start(&new_game);
        keys::SINGLES
            .iter()
            .for_each(|k| (0..9).for_each(|_| have.add(k)));
        for word in &set {
            let actor = Item::from_word(word)
                .and_then(Item::held)
                .with_context(|| format!("no item word `{word}`"))?;
            have.add(actor.get());
        }
        let mut line = serde_json::Map::new();
        let eras = [crate::world::Era::Child, crate::world::Era::Adult];
        let let_in: serde_json::Map<String, serde_json::Value> = (eras.iter())
            .map(|&era| (era.to_string(), scope.lets_in(&have, era).into()))
            .collect();
        line.insert("inside".into(), let_in.into());
        // The child plays first: a bean he plants grows the adult's ride.
        let mut planted = have.clone();
        for era in eras {
            let (from, inside) = (&scope.from[era as usize], |i| scope.inside(i, era));
            if from.is_empty() {
                line.insert(era.to_string(), serde_json::json!([]));
                continue;
            }
            let start = match era {
                crate::world::Era::Child => &have,
                crate::world::Era::Adult => &planted,
            };
            let play = world.play_in(from, &inside, &|_| true, start, &HashMap::new());
            if era == crate::world::Era::Child {
                let beans =
                    (play.have.flags().iter()).filter(|f| f.starts_with(rules::rooms::BEAN));
                beans.for_each(|bean| planted.set(bean));
            }
            let mut got: Vec<u64> = (play.reached.into_iter())
                .filter(|h| scope.checks.contains_key(h))
                .collect();
            got.sort_unstable();
            line.insert(era.to_string(), serde_json::json!(got));
            if places {
                let seen = world.seen_in(from, &inside, &play.have);
                let named: Vec<String> = (world.places.iter().zip(seen))
                    .filter(|(_, s)| *s)
                    .map(|(p, _)| p.0.clone())
                    .collect();
                line.insert(format!("{era}_places"), serde_json::json!(named));
                let at: serde_json::Map<String, serde_json::Value> = (got.iter())
                    .map(|h| {
                        let places: Vec<String> = (world.locations.iter())
                            .filter(|l| l.hash == *h)
                            .map(|l| {
                                format!("{} {}", world.places[l.place].0, world.places[l.place].1)
                            })
                            .collect();
                        (h.to_string(), serde_json::json!(places))
                    })
                    .collect();
                line.insert(format!("{era}_at"), serde_json::Value::Object(at));
            }
        }
        println!("{}", serde_json::Value::Object(line));
    }
    Ok(())
}

pub(super) fn logic_set(romfs: &Romfs, game: &std::path::Path, cmd: LogicCommand) -> Result<()> {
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
            let spot = |p: Option<Vec<f32>>, flag: &str| match p.as_deref() {
                None => Ok(None),
                Some(&[x, y, z]) => Ok(Some([x, y, z])),
                Some(_) => Err(anyhow::anyhow!("`--{flag}` takes three numbers, `X,Y,Z`")),
            };
            let (at, to) = (spot(at, "at")?, spot(to, "to")?);
            let ask = crate::derive::rooms::explain::Ask {
                at,
                to,
                within,
                picture,
                rooms,
                y,
            };
            print!(
                "{}",
                crate::derive::rooms::explain::explain(
                    romfs,
                    game,
                    &crate::derive::rooms::Scope::of(romfs, &dungeon)?,
                    &ask
                )?
            );
        }
        LogicCommand::Audit { dungeon } => {
            let only = match dungeon {
                Some(id) => Some(crate::rules::rooms::folder(dungeon_of(&id)?.node.get())),
                None => None,
            };
            let book = crate::rules::Book::load()?;
            let audits = crate::rules::audit::audit(&book, only.as_deref());
            anyhow::ensure!(!audits.is_empty(), "no room files for that dungeon yet");
            audits.iter().for_each(|a| print!("{a}"));
        }
        LogicCommand::Bypass { area } => {
            let book = crate::rules::Book::load()?;
            let found = logic::bypass::audit(romfs, &book, area.as_deref())?;
            let list = logic::bypass::List::read(std::path::Path::new(rules::LOGIC_DIR))?;
            let mut count = std::collections::BTreeMap::<&str, usize>::new();
            for f in &found {
                let kind = match (&f.verdict, list.status(f)) {
                    (logic::bypass::Verdict::Holds, _) => "holds",
                    (logic::bypass::Verdict::Unreached, _) => "unreached",
                    (logic::bypass::Verdict::Unread(_), _) => "unread",
                    (_, Some(logic::bypass::Status::Ok)) => "ok",
                    (_, Some(logic::bypass::Status::Open)) => "open",
                    (_, None) => "new",
                };
                *count.entry(kind).or_default() += 1;
                if !matches!(kind, "holds" | "unreached") {
                    print!("[{kind}] {f}");
                }
            }
            let counts: Vec<String> = count.iter().map(|(k, n)| format!("{n} {k}")).collect();
            println!("{} gate-ages: {}", found.len(), counts.join(", "));
        }
        LogicCommand::Benchmark {
            place,
            held_out,
            maintainer_verified,
            keys,
        } => {
            let book = crate::rules::Book::load()?;
            if keys {
                let mut rows = logic::benchmark::keys::rows(romfs, &book)?;
                rows.retain(|d, _| place.as_deref().is_none_or(|p| p == d));
                print!("{}", logic::benchmark::keys::report(&rows));
                return Ok(());
            }
            let ctx = logic::benchmark::ctx(romfs)?;
            let mut rows = logic::benchmark::rows(&book, &ctx, place.as_deref())?;
            logic::benchmark::whole::judge(romfs, &mut rows)?;
            if maintainer_verified {
                rows.retain(|r| r.label == logic::benchmark::Label::Verified);
            }
            print!("{}", logic::benchmark::report(&rows));
            if let Some(dir) = held_out {
                let held =
                    logic::benchmark::held_out::rows(romfs, &dir, &book, &ctx, place.as_deref())?;
                println!("\nHeld out ({}), apart from the baseline:", dir.display());
                print!("{}", logic::benchmark::report(&held));
            }
        }
        LogicCommand::Keys { sim: Some(id), .. } => {
            let history = crate::history::History::load()?;
            let entry = history.get(id)?;
            let report = history.report(id)?;
            let stuck = crate::generate::spend_sim(romfs, &entry.settings, &entry.extras, &report)?;
            match stuck {
                Some(why) => println!("#{id} fails the spend sim: {why}"),
                None => println!(
                    "#{id} passes the spend sim: Link beats Ganondorf whatever keys he wastes"
                ),
            }
        }
        LogicCommand::Keys { dungeon, write, .. } => {
            let book = crate::rules::Book::load()?;
            let files = write
                .then(|| logic::worst::files(romfs, &book))
                .transpose()?;
            for (path, text) in files.into_iter().flatten() {
                let path = std::path::Path::new(crate::rules::LOGIC_DIR).join(path);
                std::fs::write(&path, text)?;
                println!("{}", path.display());
            }
            let shown = (!write).then(|| logic::worst::every(romfs, &book, dungeon.as_deref()));
            for (_, rules) in shown.transpose()?.into_iter().flatten() {
                for r in rules {
                    let Some(needs) = r.needs else { continue };
                    let why = r.why.map(|w| format!("\n    {w}")).unwrap_or_default();
                    let best = r
                        .best
                        .map(|b| format!("\n    spent well: {b}"))
                        .unwrap_or_default();
                    println!("{} {:?}: {needs}{why}{best}", r.part, r.place.1);
                }
            }
        }
        LogicCommand::Sample { .. } => {
            unreachable!("`zootr logic` runs `sample` with its settings")
        }
        LogicCommand::Schema { dir } => {
            let mut schemas = crate::rules::schema::schemas()?;
            schemas.extend(crate::nav::limits::schemas());
            crate::rules::schema::write(&dir, &schemas)?;
            for (name, _) in &schemas {
                println!("{}", dir.join(format!("{name}.json")).display());
            }
        }
        LogicCommand::Show { place, room, dir } => {
            super::logic_show::run(romfs, &place, room, &dir)?
        }
        LogicCommand::Why { check } => super::logic_why::run(romfs, &check)?,
        LogicCommand::Reviewed { place, room, dir } => {
            super::logic_reviewed::run(&place, room, &dir)?
        }
        LogicCommand::Sets { place, dir } => super::logic_sets::run(romfs, &place, &dir)?,
        LogicCommand::Move {
            place,
            all,
            dry_run,
            dir,
        } => super::logic_move::run(romfs, place.as_deref(), all, dry_run, &dir)?,
        LogicCommand::QuestGates => {
            let (graph, book) = (
                crate::flagmap::Graph::build(romfs)?,
                crate::rules::Book::load()?,
            );
            print!(
                "{}",
                crate::rules::quest_gates::audit(romfs, &graph, &book)?
            );
        }
        LogicCommand::Derive {
            kinds,
            map_pins,
            areas,
            dungeons,
            all,
            at_once,
            dir,
        } => {
            let scopes = derive_rooms::Scope::asked(romfs, &areas, dungeons, all)?;
            derive(romfs, game, kinds, map_pins, &scopes, at_once, &dir)?;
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
            let dungeon = dungeon_of(&dungeon)?;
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
            let path = write::add(
                &dir,
                dungeon_of(&dungeon)?,
                room,
                &entry,
                evidence.as_deref(),
            )?;
            println!("{}", path.display());
        }
        LogicCommand::Gated { files } => {
            let texts = (files.iter())
                .map(|p| Ok((p.display().to_string(), std::fs::read_to_string(p)?)))
                .collect::<Result<Vec<_>>>()?;
            crate::rules::rooms::gated::print(&texts)?;
        }
        LogicCommand::Rooms { dungeon, json, dir } => {
            let rooms = write::rooms(&dir, dungeon_of(&dungeon)?)?;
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
                let ledger = crate::sweep::ledger::build(romfs)?;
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

/// `zootr logic derive`: the object kinds, the map's walked pins, the room
/// files of `scopes`, or any of them. The scopes derive in one run,
/// `at_once` of its overworld areas at a time, and each prints its own
/// lines whole, in `scopes`' order.
fn derive(
    romfs: &Romfs,
    game: &Path,
    kinds: bool,
    map_pins: bool,
    scopes: &[derive_rooms::Scope],
    at_once: usize,
    dir: &Path,
) -> Result<()> {
    anyhow::ensure!(
        kinds || map_pins || !scopes.is_empty(),
        "name a dungeon or an area, `--dungeons`, `--all`, `--kinds` or `--map-pins`"
    );
    if kinds {
        let (count, guesses) = crate::derive::kinds(romfs, dir)?;
        println!(
            "{count} kinds, {guesses} guesses: {}",
            dir.join(crate::rules::kinds::DIR).display()
        );
    }
    if map_pins {
        let past = crate::map::walked::walked(romfs, game)?;
        for p in &past {
            println!(
                "{} in {}: {:.1},{:.1},{:.1} walked to {:.1},{:.1},{:.1}",
                p.name, p.map, p.from[0], p.from[1], p.from[2], p.at[0], p.at[1], p.at[2]
            );
        }
        let n = past.len();
        std::fs::write(crate::map::past::FILE, crate::map::walked::file(past)?)?;
        println!("{n} pins walked: {}", crate::map::past::FILE);
    }
    if scopes.is_empty() {
        return Ok(());
    }
    let mut failed = vec![];
    let each = derive_rooms::each(romfs, game, scopes, dir, at_once)?;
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

fn dungeon_of(id: &str) -> Result<&'static crate::entrances::Dungeon> {
    (crate::entrances::DUNGEONS.iter())
        .find(|d| d.id == id)
        .with_context(|| format!("no dungeon `{id}`"))
}
