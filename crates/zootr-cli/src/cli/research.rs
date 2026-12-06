//! The commands that read the game's data and print what they find, for
//! research: placements, flows, flags, items, cutscenes and what logic reaches.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use anyhow::{Context, Result};
use ounce_formats::{Flowchart, Romfs};

use super::args::NewGame;
use super::logic_args::{LogicCommand, RoomEntry};
use crate::derive::rooms as derive_rooms;
use crate::known::{field, flag};
use crate::rules::rooms::write;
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
            c.area.unwrap_or("-"),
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
    let checks = checks::all(romfs)?;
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
    let checks = checks::dealt(romfs, &new_game)?;
    let world = logic::World::build(
        romfs,
        &rules::Book::load()?,
        &rules::Ctx::new(&new_game),
        &checks,
    )?;
    let start = fill::start(&new_game);
    let vanilla: HashMap<u64, &str> = checks.iter().map(|c| (c.hash, keys::held(c))).collect();
    let play = world.play(&start, &vanilla);
    let pool = checks.iter().map(keys::held);
    let all = world.play(&fill::everything(&start, pool), &vanilla);
    let (reach, reach_all) = (world.reach(&play.have), world.reach(&all.have));
    let total: HashSet<u64> = world.locations.iter().map(|l| l.hash).collect();
    let (node, age) = logic::start_of(&new_game.entrances.spawns, new_game.age);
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
    let dungeon = (crate::entrances::DUNGEONS.iter()).find(|d| d.id == id);
    let folder = match dungeon {
        Some(d) => rules::rooms::folder(d.node.get()),
        None => id.to_owned(),
    };
    let book = rules::Book::load()?.with_live(&folder);
    let mut every = checks::all(romfs)?;
    every.extend(crate::pickups::every(romfs)?);
    let ctx = rules::Ctx::new(&new_game);
    let world = logic::World::build(romfs, &book, &ctx, &every)?;
    let scope = Scope::new(&world, &book, &ctx, dungeon, id)?;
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
            let (_, actor) = (rules::vocab::ITEMS.iter())
                .find(|(w, _)| w == word)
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

/// What `logic sample` samples: a dungeon or an overworld area, its checks
/// by hash with their rule files' names, and the places it keeps.
struct Scope<'w> {
    world: &'w logic::World,
    /// The dungeon's inside rule, or `None` for an area.
    enter: Option<rules::Need>,
    checks: HashMap<u64, String>,
    /// Whether each place is the dungeon's or the area's, in either era.
    kept: Vec<bool>,
    /// Where play starts in each era: the dungeon's entrance, or every way
    /// into the area's maps.
    from: [Vec<usize>; 2],
}

impl<'w> Scope<'w> {
    fn new(
        world: &'w logic::World,
        book: &rules::Book,
        ctx: &rules::Ctx,
        dungeon: Option<&'static crate::entrances::Dungeon>,
        id: &str,
    ) -> Result<Self> {
        use crate::world::Era;
        let places = &world.places;
        let (enter, checks, kept, from) = match dungeon {
            Some(d) => {
                let (node, boss) = (d.node.get(), d.boss.map(|b| b.get()));
                let kept = (places.iter())
                    .map(|(n, _)| {
                        n == node
                            || n.strip_prefix(node).is_some_and(|r| r.starts_with('#'))
                            || Some(n.as_str()) == boss
                    })
                    .collect();
                let checks = (book.rooms.iter())
                    .filter(|r| r.node == node)
                    .flat_map(|r| r.file.check.iter().map(|c| (c.hash, c.name.clone())))
                    .collect();
                let at = |era| {
                    let at = places.iter().position(|p| p.0 == node && p.1 == era);
                    at.into_iter().collect()
                };
                // Play starts inside, past the door that carries this rule.
                let enter = Some(book.inside(node, ctx)?);
                (enter, checks, kept, [at(Era::Child), at(Era::Adult)])
            }
            None => {
                // A dungeon room's place is its map's, `{node}#{room}`.
                let dungeon = |n: &str| {
                    let node = n.split_once('#').map_or(n, |(node, _)| node);
                    (crate::entrances::DUNGEONS.iter()).any(|d| d.node == node)
                };
                let kept: Vec<bool> = (places.iter())
                    .map(|(n, _)| !dungeon(n) && logic::regions::area(n) == id)
                    .collect();
                let name = |h| book.check(h).map_or(String::new(), |c| c.name.clone());
                let checks: HashMap<u64, String> = (world.locations.iter())
                    .filter(|l| kept[l.place])
                    .map(|l| (l.hash, name(l.hash)))
                    .collect();
                anyhow::ensure!(!checks.is_empty(), "no dungeon or area `{id}`");
                // An area's other era is past the Temple of Time, outside it.
                let ways_in = |era| world.arrivals(era, &|i| kept[i] && places[i].1 == era);
                let from = [ways_in(Era::Child), ways_in(Era::Adult)];
                (None, checks, kept, from)
            }
        };
        Ok(Scope {
            world,
            enter,
            checks,
            kept,
            from,
        })
    }

    /// The eras whose maps hold the check: a grass tuft in an adult map is
    /// the adult's alone, and no item set makes it the child's.
    fn eras(&self, hash: u64) -> Vec<String> {
        [crate::world::Era::Child, crate::world::Era::Adult]
            .into_iter()
            .filter(|&era| {
                (self.world.locations.iter()).any(|l| {
                    l.hash == hash && self.kept[l.place] && self.world.places[l.place].1 == era
                })
            })
            .map(|era| era.to_string())
            .collect()
    }

    /// Whether play at `era` may go to the place at `i`.
    fn inside(&self, i: usize, era: crate::world::Era) -> bool {
        self.kept[i] && (self.enter.is_some() || self.world.places[i].1 == era)
    }

    /// Whether `have` lets `era` in: the dungeon's inside rule, or for an
    /// area, whether it has a way in at that era.
    fn lets_in(&self, have: &rules::Have, era: crate::world::Era) -> bool {
        match &self.enter {
            Some(enter) => enter.met(have, era),
            None => !self.from[era as usize].is_empty(),
        }
    }
}

pub(super) fn logic_set(romfs: &Romfs, game: &std::path::Path, cmd: LogicCommand) -> Result<()> {
    match cmd {
        LogicCommand::Explain {
            dungeon,
            at,
            within,
            picture,
            rooms,
            y,
        } => {
            anyhow::ensure!(
                at.is_some() || (picture.is_some() && !rooms.is_empty()),
                "name a spot (`--at X,Y,Z`), or rooms to draw (`--picture PNG --rooms 5,6`)"
            );
            let at = match at.as_deref() {
                None => None,
                Some(&[x, y, z]) => Some([x, y, z]),
                Some(_) => anyhow::bail!("`--at` takes three numbers, `X,Y,Z`"),
            };
            let ask = crate::derive::rooms::explain::Ask {
                at,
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
            areas,
            dungeons,
            all,
            at_once,
            dir,
        } => {
            let scopes = derive_rooms::Scope::asked(romfs, &areas, dungeons, all)?;
            derive(romfs, game, kinds, &scopes, at_once, &dir)?;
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

/// `zootr logic derive`: the object kinds, the room files of `scopes`, or
/// both. The scopes derive in one run, `at_once` of its overworld areas at
/// a time, and each prints its own lines whole, in `scopes`' order.
fn derive(
    romfs: &Romfs,
    game: &Path,
    kinds: bool,
    scopes: &[derive_rooms::Scope],
    at_once: usize,
    dir: &Path,
) -> Result<()> {
    anyhow::ensure!(
        kinds || !scopes.is_empty(),
        "name a dungeon or an area, `--dungeons`, `--all` or `--kinds`"
    );
    if kinds {
        let (count, guesses) = crate::derive::kinds(romfs, dir)?;
        println!(
            "{count} kinds, {guesses} guesses: {}",
            dir.join(crate::rules::kinds::DIR).display()
        );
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
            let word = g.word.unwrap_or("no word");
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Era;

    #[test]
    fn an_area_samples_its_maps_checks_from_every_way_in() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = rules::Book::load().unwrap();
        let new_game = crate::settings::NewGame::default();
        let ctx = rules::Ctx::new(&new_game);
        let mut every = checks::all(&romfs).unwrap();
        every.extend(crate::pickups::every(&romfs).unwrap());
        let world = logic::World::build(&romfs, &book, &ctx, &every).unwrap();
        let scope = |id| Scope::new(&world, &book, &ctx, None, id);
        let forest = scope("kokiri-forest").unwrap();
        // The Kokiri Sword chest, behind the child's crawlspace.
        let sword = 16757992849254467386;
        assert!(forest.checks.contains_key(&sword));
        assert!(
            forest.from.iter().all(|f| !f.is_empty()),
            "both ages walk in"
        );
        let reached = |era: Era| {
            let inside = |i| forest.inside(i, era);
            let from = &forest.from[era as usize];
            let have = fill::start(&new_game);
            (world.play_in(from, &inside, &|_| true, &have, &HashMap::new())).reached
        };
        assert!(reached(Era::Child).contains(&sword));
        assert!(
            !reached(Era::Adult).contains(&sword),
            "not through the child's map"
        );
        // The cow grotto's adult grass and child grass: each in one map.
        let trail = scope("death-mountain-trail").unwrap();
        assert_eq!(trail.eras(11830620217139163618), ["adult"]);
        assert_eq!(trail.eras(4790064441201624663), ["child"]);
        let fortress = scope("gerudo-fortress").unwrap();
        assert!(
            fortress.from[Era::Child as usize].is_empty(),
            "the adult's map alone"
        );
        assert!(!fortress.from[Era::Adult as usize].is_empty());
        assert!(
            scope("inside-the-deku-tree").is_err(),
            "a dungeon goes by its id"
        );
    }
}
