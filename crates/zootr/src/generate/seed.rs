//! Deals a seed's chests and builds its report.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

use anyhow::{Context, Result, ensure};
use ounce_formats::{Romfs, par_join, par_map};

use super::{Door, DoorKind, Extras, Held, Report, RoundEvent, Spot, Start, write_mod};
use crate::entrances::{
    DUNGEONS, Entrances, Exit, Kind, Role, Shuffle, SpawnPool, Spawns, Table, leaves, reveal,
};
use crate::logic::spend::Sim;
use crate::logic::{Data, Got, World};
use crate::names::Names;
use crate::progress::{Run, Step};
use crate::rng::Rng;
use crate::rules::{self, Book, Ctx, Have, Need};
use crate::settings::{self, NewGame, Settings};
use crate::shuffle::{self, Fixed};
use crate::world::Era;
use crate::{checks, fill, gamedata, gifts, hints, ice_traps, icons, places, presets, steps};

/// How many door layouts a seed tries before it gives up.
pub const DOOR_TRIES: u32 = 200;

/// How many of those are rolled blind. A mix blind rolls rarely beat, like
/// dungeon doors behind a closed Door of Time (`probe entrances` counts
/// them), places its exits one at a time after that.
pub(crate) const BLIND_TRIES: u32 = 20;

/// Shuffle the chests around `fixed`, unless `new_game` keeps them vanilla,
/// and write the mod.
pub fn shuffle(
    romfs: &Romfs,
    mod_dir: &Path,
    seed: u64,
    fixed: &Fixed,
    new_game: &NewGame,
    run: &Run,
) -> Result<Report> {
    shuffle_from(romfs, mod_dir, seed, fixed, new_game, None, run)
}

/// [`shuffle`], or with `frozen`, a seed's report, every check holding
/// what it says ([`super::frozen`]) with no fill run.
fn shuffle_from(
    romfs: &Romfs,
    mod_dir: &Path,
    seed: u64,
    fixed: &Fixed,
    new_game: &NewGame,
    frozen: Option<&Report>,
    run: &Run,
) -> Result<Report> {
    let mut doors = Rng::new(seed.rotate_left(29));
    let table = Table::read(romfs)?;
    let shuffles = Shuffle::of(new_game);
    let book = Book::load()?;
    let starts = match shuffles.spawns {
        true => Some(SpawnPool::read(romfs, &table, &book)?),
        false => None,
    };
    run.step(Step::Checks)?;
    // The checks dealt read no door, so they're dealt before the roll.
    let checks = checks::dealt(romfs, new_game)?;
    let logic = new_game.fills();
    // What logic reads, once: a seed whose fill reads logic measures each
    // start with it too.
    let mut data = match logic {
        true => Some(Data::read(romfs, &checks)?),
        false => None,
    };
    // Starts roll after the doors, from the same RNG, so a seed with them
    // off rolls the doors it always did. A seed whose fill reads logic
    // rolls only a start Link leaves on its doors ([`leaves`]).
    let spawned = |mut entrances: Entrances, rng: &mut Rng, data: Option<&mut Data>| {
        let Some(pool) = &starts else {
            return Ok(entrances);
        };
        entrances.spawns = match (&new_game.spawn_pins, data) {
            (Some(pins), _) => pool.pinned(pins)?,
            (None, None) => pool.roll(rng, &|_| true),
            (None, Some(data)) => {
                let doors = NewGame {
                    entrances: entrances.clone(),
                    ..new_game.clone()
                };
                let reaches = pool.reaches(data, &book, &checks, &doors)?;
                let keep = |i: usize| reaches[i].as_ref().is_some_and(leaves);
                pool.roll(rng, &keep)
            }
        };
        Ok::<_, anyhow::Error>(entrances)
    };
    let roll = |rng: &mut Rng, data: Option<&mut Data>| {
        let doors = Entrances::roll(&table, shuffles, &new_game.door_pins, rng)?;
        spawned(doors, rng, data)
    };
    let mut new_game = NewGame {
        seed,
        entrances: roll(&mut doors, data.as_mut())?,
        ..new_game.clone()
    };
    let (mut placements, filled, started, kept, impossible) = match (frozen, logic) {
        (Some(report), _) => {
            run.step(Step::Placing)?;
            let (placements, kept, impossible) =
                super::frozen::placements(&checks, report, &new_game)?;
            let filled = match logic {
                true => Some(super::frozen::played(
                    romfs,
                    &checks,
                    &placements,
                    &new_game,
                )?),
                false => None,
            };
            (placements, filled, Vec::new(), kept, impossible)
        }
        (None, true) => {
            let shuffles = shuffles.rolls();
            let start = fill::start(&new_game);
            let data = data.as_mut().context("logic reads its data")?;
            let build = |data: &mut Data, new_game: &NewGame| {
                let world = World::from_data(data, &book, &Ctx::new(new_game), &checks)?;
                let deal = shuffle::deal(&checks, fixed, new_game)?;
                // A check no item reaches leaves the shuffle with its own
                // item, before fill and the beatable check.
                let gone = fill::impossible(&world, &checks, &deal, &start);
                let deal = shuffle::deal_keeping(&checks, fixed, new_game, &gone)?;
                Ok::<_, anyhow::Error>((world, deal, gone))
            };
            // Whether vanilla doors leave the seed beatable, asked once.
            let mut vanilla = None;
            let mut tries = 1;
            loop {
                run.step(Step::Logic)?;
                let (world, mut deal, gone) = build(data, &new_game)?;
                let mut reroll = shuffles && !fill::beatable(&world, &checks, &deal, &start);
                if reroll && vanilla.is_none() {
                    let doors = NewGame {
                        entrances: Entrances::default(),
                        ..new_game.clone()
                    };
                    let (world, deal, _) = build(data, &doors)?;
                    vanilla = Some(fill::beatable(&world, &checks, &deal, &start));
                }
                reroll &= vanilla == Some(true);
                run.step(Step::Placing)?;
                let (started, kept) = (deal.started.clone(), deal.kept.clone());
                let filled = match reroll {
                    true => None,
                    false => {
                        let needed = world.items();
                        ice_traps::swap(romfs, &mut deal.items, &needed, new_game.ice_traps, seed)?;
                        let sim = Sim::new(&world, &book, &Ctx::new(&new_game))?;
                        match fill::fill(&world, Some(&sim), &checks, deal, seed, &new_game, run) {
                            Ok(filled) => Some(filled),
                            Err(e) if !shuffles || tries == DOOR_TRIES => return Err(e),
                            Err(_) => None,
                        }
                    }
                };
                if let Some(filled) = filled {
                    break (
                        filled.placements.clone(),
                        Some((world, filled)),
                        started,
                        kept,
                        gone,
                    );
                }
                // A layout logic can't beat, like the Water Temple behind
                // Jabu-Jabu's child-only door, rolls new doors.
                ensure!(
                    shuffles && tries < DOOR_TRIES,
                    "no door layout logic can beat in {DOOR_TRIES} tries"
                );
                run.check()?;
                tries += 1;
                new_game.entrances = match tries <= BLIND_TRIES {
                    true => roll(&mut doors, Some(data))?,
                    false => {
                        let beatable = |entrances: &Entrances| {
                            let new_game = NewGame {
                                entrances: entrances.clone(),
                                ..new_game.clone()
                            };
                            let (world, deal, _) = build(data, &new_game)?;
                            Ok(fill::beatable(&world, &checks, &deal, &start))
                        };
                        let placed = Entrances::place(
                            &table,
                            Shuffle::of(&new_game),
                            &new_game.door_pins,
                            &mut doors,
                            beatable,
                        )?;
                        match placed {
                            Some(placed) => spawned(placed, &mut doors, Some(data))?,
                            None => roll(&mut doors, Some(data))?,
                        }
                    }
                };
            }
        }
        (None, false) => {
            run.step(Step::Placing)?;
            let mut deal = shuffle::deal(&checks, fixed, &new_game)?;
            let none = BTreeSet::new();
            ice_traps::swap(romfs, &mut deal.items, &none, new_game.ice_traps, seed)?;
            let (started, kept) = (deal.started.clone(), deal.kept.clone());
            (
                shuffle::scatter(deal, seed, &new_game)?,
                None,
                started,
                kept,
                HashSet::new(),
            )
        }
    };
    let needed = filled.as_ref().map(|(world, _)| world.items());
    let how = new_game.ice_trap_names;
    let traps = ice_traps::disguise(romfs, &mut placements, needed.as_ref(), how, seed)?;
    let foreign = [new_game.foreign.clone(), traps].concat();
    let placed = placements.iter().map(|p| p.item);
    let major = ice_traps::wanted(romfs, placed, needed.as_ref())?;
    let new_game = &NewGame {
        foreign,
        major: major.into_iter().map(str::to_owned).collect(),
        ..new_game
    };
    let drops = shuffle::drops(
        &checks,
        &placements,
        crate::progressive::Lines::of(new_game),
    );
    let have = fill::start(new_game);
    let actors = placements
        .iter()
        .flat_map(|p| [p.check.item.as_str(), p.item])
        .chain(have.items.keys().map(String::as_str));
    let names = (Names::load(romfs, actors)?)
        .progressive(crate::progressive::Lines::of(new_game))
        .keys(new_game.key_modes())
        .foreign(&new_game.foreign);
    let mut spots: Vec<Spot> = placements.iter().map(|p| Spot::new(p, &names)).collect();
    let given = gifts::pocket(&new_game.on);
    let listed: std::collections::BTreeSet<u64> = match (&filled, frozen) {
        (Some((_, filled)), _) => filled.excluded.iter().map(|c| c.hash).collect(),
        (None, Some(report)) => (report.excluded.iter())
            .filter_map(|n| crate::check_names::named(n))
            .collect(),
        (None, None) => Default::default(),
    };
    spots.iter_mut().for_each(|s| {
        s.excluded = listed.contains(&s.hash);
        s.given = given.contains(&s.hash);
        s.kept = kept.contains(&s.hash);
        s.impossible = impossible.contains(&s.hash);
    });
    places::fill(romfs, &mut spots)?;
    spots.sort_by(|a, b| (&a.area_name, a.name(), a.hash).cmp(&(&b.area_name, b.name(), b.hash)));
    let given = new_game.given_dedicated.as_deref();
    let dedicated = hints::dedicated(&spots, &new_game.on, given, &new_game.foreign);
    let hints = match (new_game.stone_hints.on(), &new_game.given_hints, &filled) {
        (false, ..) => vec![],
        (true, Some(given), _) => given.clone(),
        (true, None, Some((world, _))) => {
            hints::choose(&spots, &world.items(), &hints::named(&dedicated), seed)
        }
        (true, None, None) => vec![],
    };
    let (mut events, mut unprovable, mut excluded) = (Vec::new(), Vec::new(), Vec::new());
    if let Some((world, filled)) = &filled {
        events = rounds(world, filled, &mut spots);
        let needed = fill::way(world, &have, filled);
        let words = crate::rules::Words::new(romfs, Book::load()?, Ctx::new(new_game))?;
        // Each spot's rule is found and worded alone, so on every core.
        let needs = par_map(&spots, |s| need(world, &words, s.hash));
        for (s, need) in spots.iter_mut().zip(needs) {
            s.hero = needed.contains(&s.hash);
            (s.need, s.need_items, s.need_words) = need;
            s.child = world.only_child(s.hash);
        }
        let spot = |h: &u64| spots.iter().find(|s| s.hash == *h);
        let names = filled.unprovable.iter().filter_map(|c| spot(&c.hash));
        unprovable = names
            .map(|s| format!("{}: {}", s.area_name, s.name()))
            .collect();
        excluded = super::exclude::names(&filled.excluded);
    }
    if let Some(report) = frozen {
        unprovable = report.unprovable.clone();
        excluded = report.excluded.clone();
    }
    run.step(Step::Writing)?;
    let written = write_mod(
        romfs, mod_dir, &drops, new_game, &hints, &dedicated, &spots, run,
    )?;
    let stones = match hints.is_empty() {
        true => vec![],
        false => hints::on_stones(
            &hints::names(romfs)?,
            &hints,
            |a| names.area(a),
            |i| names.dealt(i),
        ),
    };
    crate::pickups::taken::put(&mut spots, &written.stand_ins);
    Ok(Report {
        seed,
        spots,
        written,
        events,
        way: vec![],
        playthrough: vec![],
        unprovable,
        excluded,
        unknown_excluded: vec![],
        start: match frozen {
            Some(report) => report.start.clone(),
            None => start(&have, new_game, &names, &started),
        },
        entrances: entrances(&table, new_game, &names)?,
        key_rings: key_rings(new_game, &names),
        stones,
        return_to: crate::return_start::spoiler(&new_game.entrances.spawns),
        spawns: new_game.entrances.spawns.clone(),
    })
}

/// Each dungeon whose small keys come as a ring, by name. Only a mixed
/// seed mixes, so every other setting names none.
fn key_rings(new_game: &NewGame, names: &Names) -> Vec<String> {
    new_game
        .key_modes()
        .rings()
        .into_iter()
        .map(|dungeon| names.area(dungeon.get()))
        .collect()
}

/// Each exit the seed lists ([`Shuffle::listed`]), with where it leads: a
/// dungeon door leading into a dungeon by the dungeons, any other by its
/// exit and the arrival it takes. Each row carries the Bool its target sets.
fn entrances(table: &Table, new_game: &NewGame, names: &Names) -> Result<Vec<Door>> {
    // Where an exit lands: the map of its pair, which stands beside its
    // arrival, and that arrival when the two maps have other ways too.
    let leads_as = |e: &Exit, era: Era| match e.pair.map(|p| table.exit(p).door(era)) {
        Some((from, name)) if e.id.contains('@') => format!(
            "{} ({})",
            names.area(from),
            crate::logic::regions::spelled(name)
        ),
        Some((from, _)) => names.area(from),
        None => names.area(e.leads_to().unwrap_or_default()),
    };
    let leads = |e: &Exit| leads_as(e, Era::Child);
    // Where a target lands each era, through its own copy or the
    // counterpart it borrows from: the era that lands elsewhere goes in
    // brackets, `Gerudo Fortress (child: Gerudo Valley)`.
    let lands = |t: &Exit| -> Result<String> {
        let [child, adult] = Era::BOTH.map(|era| match t.lent(era) {
            Some(by) => table.index(by).map(|by| leads_as(table.exit(by), era)),
            None => Some(leads_as(t, era)),
        });
        let (child, adult) = (
            child.context("a lender not in the table")?,
            adult.context("a lender not in the table")?,
        );
        Ok(match (child == adult, t.lent(Era::Child).is_some()) {
            (true, _) => child,
            (false, true) => format!("{adult} (child: {child})"),
            (false, false) => format!("{child} (adult: {adult})"),
        })
    };
    // A dungeon's front door goes by its dungeon, as an exit and as a
    // target. Any other exit goes by its id, and as a target by where it
    // leads.
    let row = |i: usize| -> Result<Door> {
        let exit = table.exit(i);
        let t = (table.index(new_game.entrances.target(&exit.id)))
            .context("a target not in the table")?;
        let target = table.exit(t);
        let (id, area, vanilla) = match exit.kind {
            Kind::Dungeon(Role::Into(d)) => {
                let d = &DUNGEONS[d];
                (d.id.into(), d.door.into(), d.label.into())
            }
            _ => (exit.id.clone(), names.area(&exit.from), leads(exit)),
        };
        let (dungeon, dungeon_name) = match target.kind {
            Kind::Dungeon(Role::Into(d)) => (DUNGEONS[d].id.into(), DUNGEONS[d].label.into()),
            _ => (
                target.id.clone(),
                format!("{} from {}", lands(target)?, names.area(&target.from)),
            ),
        };
        Ok(Door {
            id,
            area,
            vanilla,
            dungeon,
            dungeon_name,
            kind: match exit.kind {
                Kind::Overworld => DoorKind::Overworld,
                _ => DoorKind::Dungeon,
            },
            flag: reveal::flag_of(table, t),
        })
    };
    (Shuffle::of(new_game).listed(table)?.into_iter())
        .map(row)
        .collect()
}

/// What logic starts Link with, named: `have`'s items, each with where
/// it came from (`started`, the checks whose pool slots starting items
/// left), and the settings its rules read that are on.
fn start(have: &Have, new_game: &NewGame, names: &Names, started: &[(&str, u64)]) -> Start {
    let mut items: Vec<Held> = (have.items.iter())
        .map(|(item, &count)| {
            let from: Vec<u64> = (started.iter())
                .filter(|(i, _)| i == item)
                .map(|&(_, hash)| hash)
                .collect();
            Held {
                item: item.clone(),
                name: names.dealt(item),
                count,
                via: (from.len() < count as usize).then(|| via(item, new_game).to_owned()),
                from,
            }
        })
        .collect();
    items.sort_by(|a, b| a.name.cmp(&b.name));
    let read = rules::settings_read();
    let on = (settings::schema().into_iter())
        .filter(|d| read.contains(&d.id) && new_game.on.contains(&d.id))
        .map(|d| d.label.to_owned());
    Start {
        items,
        settings: age(new_game).into_iter().chain(on).collect(),
    }
}

/// Where a starting item that left no pool slot came from: the preset
/// that marks it held, else the starting inventory, else an edit.
fn via(item: &str, new_game: &NewGame) -> &'static str {
    let inventory = new_game.start.owned().contains(&item)
        || new_game
            .start
            .defaults()
            .contains(&format!("IsGet.{item}=true"));
    match presets::holding(&new_game.on, item) {
        Some(label) => label,
        None if inventory => "Starting inventory",
        None => "Game data edit",
    }
}

/// The starting age in the spoiler's words, when it isn't a plain child.
fn age(new_game: &NewGame) -> Option<String> {
    let label = match new_game.age {
        Era::Child => "Child",
        Era::Adult => "Adult",
    };
    let random = if new_game.random_age { " (random)" } else { "" };
    (new_game.age == Era::Adult || new_game.random_age)
        .then(|| format!("Starting age: {label}{random}"))
}

/// Number the playthrough's rounds that collect a source or a check whose
/// item a rule names, mark those checks' spots with theirs, and return the
/// sources by round.
fn rounds(world: &World, filled: &fill::Filled, spots: &mut [Spot]) -> Vec<RoundEvent> {
    let mentioned = world.items();
    let at: HashMap<u64, usize> = (spots.iter().enumerate())
        .filter(|(_, s)| mentioned.contains(s.item.as_str()))
        .map(|(i, s)| (s.hash, i))
        .collect();
    let (mut events, mut n) = (Vec::new(), 0);
    for round in &filled.play.rounds {
        let checks = round.iter().filter_map(|g| match g {
            Got::Check(h) => at.get(h).copied(),
            Got::Source(_) => None,
        });
        let checks: Vec<usize> = checks.collect();
        let sources = round.iter().filter_map(|g| match g {
            Got::Source(i) => Some(world.sources[*i].name.clone()),
            Got::Check(_) => None,
        });
        let sources: Vec<String> = sources.collect();
        if checks.is_empty() && sources.is_empty() {
            continue;
        }
        n += 1;
        checks.into_iter().for_each(|i| spots[i].round = Some(n));
        events.extend(
            sources
                .into_iter()
                .map(|name| RoundEvent { round: n, name }),
        );
    }
    events
}

/// A check's rule in the rule files' words, the items it names, and the
/// rule as the check panel says it.
type Text = (String, Vec<String>, String);

/// The rule at a check's locations, each settled at its place's age and
/// joined with "or", and the items it names. A location whose need never
/// holds there (a copy at the wrong water level) is left out while
/// another's can. In a place with water levels, a rule that isn't the
/// same at every level says the levels it holds at.
fn need(world: &World, words: &crate::rules::Words, hash: u64) -> Text {
    let mut needs: Vec<(&Need, Era, Option<&str>)> = (world.locations.iter())
        .filter(|l| l.hash == hash)
        .map(|l| {
            let (node, era) = &world.places[l.place];
            (&l.need, *era, words.water(node).map(|(level, _)| level))
        })
        .collect();
    if needs.iter().any(|(n, era, _)| n.ever(*era)) {
        needs.retain(|(n, era, _)| n.ever(*era));
    }
    let text = |needs: &[(&Need, Era, Option<&str>)]| {
        let settled: Vec<Need> = needs.iter().map(|(n, era, _)| n.in_era(*era)).collect();
        let (text, items) = rules::texts(&settled.iter().collect::<Vec<_>>());
        let said: Vec<(&Need, Era)> = needs.iter().map(|&(n, era, _)| (n, era)).collect();
        (text, items, words.texts(&said).0)
    };
    let levels = (world.locations.iter().filter(|l| l.hash == hash))
        .find_map(|l| words.water(&world.places[l.place].0))
        .map_or(&[][..], |(_, levels)| levels);
    // Each level's text, levels with the same text together.
    let mut by_text: Vec<(Text, Vec<&str>)> = Vec::new();
    for level in levels.iter().map(String::as_str) {
        let at: Vec<_> = needs
            .iter()
            .copied()
            .filter(|n| n.2 == Some(level))
            .collect();
        if at.is_empty() {
            continue;
        }
        let said = text(&at);
        match by_text.iter_mut().find(|(t, _)| *t == said) {
            Some((_, levels)) => levels.push(level),
            None => by_text.push((said, vec![level])),
        }
    }
    if by_text.is_empty() || (by_text.len() == 1 && by_text[0].1.len() == levels.len()) {
        return text(&needs);
    }
    let wrap = |t: &str| match t.contains(" or ") {
        true => format!("({t})"),
        false => t.to_owned(),
    };
    let (mut raw, mut items, mut said) = (vec![], BTreeSet::new(), vec![]);
    for ((text, its, words), levels) in &by_text {
        let water = levels.iter().map(|l| format!("{}{l}", rules::rooms::WATER));
        let water = water.collect::<Vec<_>>().join(" or ");
        let water = match levels.len() > 1 {
            true => format!("({water})"),
            false => water,
        };
        raw.push(match text.as_str() {
            "always" => water,
            t => format!("{} and {water}", wrap(t)),
        });
        items.extend(its.iter().cloned());
        let at = levels.iter().map(|l| rules::water_word(l));
        let at = at.collect::<Vec<_>>().join(" or ");
        said.push(match words.as_str() {
            "nothing" => at,
            w => format!("{w}, with {at}"),
        });
    }
    let raw = match raw.len() > 1 {
        true => raw.iter().map(|r| format!("({r})")).collect::<Vec<_>>(),
        false => raw,
    };
    (
        raw.join(" or "),
        items.into_iter().collect(),
        said.join("; or "),
    )
}

/// The new game `settings` start, with what `extras` adds on top. The
/// extras' fields and gifts join the presets' own, never replace them. A
/// random age is rolled from `seed` first, so it forces what its pick does.
/// A seed's new game from its settings and extras, its starting
/// inventory settled to the pouch and its quest progress read: what
/// [`build`] starts from, and the spend sim's replay of a seed
/// ([`super::frozen::spend_sim`]).
pub(super) fn settled(
    romfs: &Romfs,
    settings: &Settings,
    extras: &Extras,
    seed: u64,
) -> Result<NewGame> {
    let mut new_game = new_game(settings, extras, seed)?;
    let pouch = crate::inventory::Pouch::load(romfs)?.seeded(&new_game);
    for note in new_game.settle_start(&pouch) {
        eprintln!("starting inventory, no room for it in this seed: {note}");
    }
    if !extras.progress.is_empty() {
        let gd = gamedata::GameData::load(romfs)?;
        new_game
            .progress
            .extend(steps::parse_all(&gd, &extras.progress)?);
    }
    Ok(new_game)
}

fn new_game(settings: &Settings, extras: &Extras, seed: u64) -> Result<NewGame> {
    let (settings, random_age) = settings::roll_age(settings, seed);
    let mut new_game = NewGame {
        seed,
        // The world rolled them, and its rules read them.
        carried_prices: (extras.ap.as_ref())
            .map(|ap| ap.rolls.prices.clone().into())
            .unwrap_or_default(),
        spawn: extras.spawn.clone(),
        // An AP seed's doors are its world's.
        door_pins: match &extras.ap {
            Some(ap) => ap.rolls.doors.clone(),
            None => extras.doors.clone(),
        },
        spawn_pins: extras.ap.as_ref().and_then(|ap| ap.rolls.spawns.clone()),
        random_age,
        colors: extras.colors.clone(),
        audio: extras.audio.clone(),
        overlays: extras.overlays.clone(),
        no_randomizer_tab: extras.no_randomizer_tab,
        vanilla: extras.vanilla,
        ..NewGame::from_settings(&settings, &extras.defaults)?
    };
    new_game.fields.extend(extras.fields.iter().cloned());
    new_game.give.extend(extras.give.iter().cloned());
    Ok(new_game)
}

pub fn generate(
    romfs: &Romfs,
    mod_dir: &Path,
    seed: u64,
    settings: &Settings,
    extras: &Extras,
    run: &Run,
) -> Result<Report> {
    build(romfs, mod_dir, seed, settings, extras, None, run)
}

/// Seed `seed` built again from `report`, its stored report: every
/// placement, door, start and stone hint pinned to it, and its start as
/// it says, with no fill run ([`super::frozen`]). What it can't pin
/// follows this version: the hook, the game's fixes, the tracker's logic.
/// An Archipelago seed pins all that from its file already.
pub fn frozen(
    romfs: &Romfs,
    mod_dir: &Path,
    seed: u64,
    settings: &Settings,
    extras: &Extras,
    report: &Report,
    run: &Run,
) -> Result<Report> {
    let report = extras.ap.is_none().then_some(report);
    build(romfs, mod_dir, seed, settings, extras, report, run)
}

/// [`generate`], or [`frozen`] from `frozen`.
fn build(
    romfs: &Romfs,
    mod_dir: &Path,
    seed: u64,
    settings: &Settings,
    extras: &Extras,
    frozen: Option<&Report>,
    run: &Run,
) -> Result<Report> {
    let ap = extras.ap.as_ref().map(|ap| ap.resolve(romfs)).transpose()?;
    ensure!(
        ap.is_none() || extras.place.is_empty(),
        "an Archipelago seed places every item itself"
    );
    let unrolled = ap.as_ref().and_then(|_| crate::ap::unrolled(settings));
    ensure!(
        unrolled.is_none(),
        "an Archipelago seed carries what its world rolled, never {}",
        unrolled.unwrap_or_default()
    );
    // What the steps from here on parse of the dump more than once (every
    // map, every logic graph), they share until the seed is written.
    let _held = crate::per_seed::hold(romfs);
    let mut new_game = settled(romfs, settings, extras, seed)?;
    let rolled = (crate::prices::Seller::ALL.iter()).any(|s| new_game.prices.of(*s).mode.rolls());
    ensure!(
        ap.is_none() || !rolled || !new_game.carried_prices.is_empty(),
        "an Archipelago seed carries the prices its world rolled, and this one has none"
    );
    if ap.is_some() {
        let shuffle = Shuffle::of(&new_game);
        ensure!(
            shuffle.spawns == new_game.spawn_pins.is_some(),
            "an Archipelago seed carries the starts its world rolled, and only then"
        );
        Entrances::all_pinned(&Table::read(romfs)?, shuffle, &new_game.door_pins)
            .context("an Archipelago seed carries the doors its world rolled")?;
    }
    if let Some(ap) = &ap {
        new_game.foreign = ap.foreign.clone();
        // An AP seed's stones name only what AP picked.
        new_game.given_hints = Some(ap.hints.clone());
        new_game.given_dedicated = Some(ap.dedicated.clone());
        new_game.players = extras
            .ap
            .as_ref()
            .map(|s| s.players.clone())
            .unwrap_or_default();
        new_game.ints.push(crate::ap::RECEIVED.into());
        new_game.give.extend(ap.give.iter().cloned());
    }
    if let Some(report) = frozen {
        super::frozen::pin(romfs, &mut new_game, report)?;
    }
    // An Archipelago seed's list is its YAML's, which its world read.
    let excluded = match &ap {
        Some(_) => super::exclude::Excluded::default(),
        None => super::exclude::resolve(&extras.exclude),
    };
    for name in &excluded.unknown {
        log::warn!("the exclusion list names {name}, which no check is called: dropped");
    }
    let place = ap.as_ref().map_or(&extras.place, |ap| &ap.fixed);
    super::exclude::refuse_pins(&excluded, place)?;
    new_game.excluded = excluded.hashes.clone();
    let shuffle = || shuffle_from(romfs, mod_dir, seed, place, &new_game, frozen, run);
    let ((), report) = par_join(|| super::write::read_ahead(romfs), shuffle);
    let mut report = report?;
    report.unknown_excluded = excluded.unknown;
    run.step(Step::Spoiler)?;
    let icons = icons::icons(seed, settings, extras);
    let dump = crate::enemies::shuffle::Dump::of(romfs)?;
    let drawn = crate::enemies::shuffle::Draw::of(&new_game).draw(&dump);
    let spoiler = format!(
        "{}{}{}{}",
        report.spoiler(&icons),
        crate::enemies::shuffle::spoiler(&dump, &drawn)?,
        crate::colors::spoiler(&extras.colors),
        crate::audio::spoiler(&extras.audio)
    );
    std::fs::write(mod_dir.join(crate::generate::SPOILER), spoiler)?;
    Ok(report)
}

/// The new game seed `seed` was made with, its doors as `known` says
/// (door and dungeon ids), each other shuffled door leading nowhere, and
/// its starts `spawns` (the report's): Warp (N64) names them in game.
pub fn known_game(
    romfs: &Romfs,
    seed: u64,
    settings: &Settings,
    extras: &Extras,
    known: &[(&str, &str)],
    spawns: &Spawns,
) -> Result<NewGame> {
    let mut new_game = NewGame {
        seed,
        ..new_game(settings, extras, seed)?
    };
    new_game.entrances = Entrances::known(&Table::read(romfs)?, &Shuffle::of(&new_game), known)?;
    new_game.entrances.spawns = spawns.clone();
    Ok(new_game)
}

/// The logic world seed `seed` was made with, its dungeon doors as the
/// player knows them (door and dungeon ids), and its starts `spawns`: the
/// Checks tab's logic. Each other door leads nowhere.
pub(crate) fn known_world(
    romfs: &Romfs,
    seed: u64,
    settings: &Settings,
    extras: &Extras,
    known: &[(&str, &str)],
    spawns: &Spawns,
) -> Result<(World, crate::rules::Words)> {
    let new_game = known_game(romfs, seed, settings, extras, known, spawns)?;
    let checks = checks::dealt(romfs, &new_game)?;
    let (book, ctx) = (Book::load()?, Ctx::new(&new_game));
    let world = World::build(romfs, &book, &ctx, &checks)?;
    Ok((world, crate::rules::Words::new(romfs, book, ctx)?))
}

/// A seed from the clock, for when none is given.
pub fn time_seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Water Temple's chests say the water levels their rules hold
    /// at, where those differ by level: the one behind the basement gate
    /// holds at the low and the middle water, never at the high.
    #[test]
    fn a_check_held_at_some_water_levels_says_them() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let settings = crate::settings::favorites::randomizer_and(Settings::new());
        let extras = Extras::default();
        let spawns = Spawns::default();
        let (world, words) = known_world(&romfs, 1, &settings, &extras, &[], &spawns).unwrap();
        let (text, items, said) = need(&world, &words, 11682974908842171598);
        assert!(text.ends_with(" and (water:low or water:middle)"), "{text}");
        assert!(items.iter().any(|i| i.contains("Hookshot")), "{items:?}");
        assert!(
            said.ends_with(", with the water at low or the water at middle"),
            "{said}"
        );
        // The Dragon Chest at the low water alone.
        let (text, _, said) = need(&world, &words, 2503861086004941173);
        assert!(text.ends_with(" and water:low"), "{text}");
        assert!(said.ends_with(", with the water at low"), "{said}");
        // The Compass Chest takes the Iron Boots but at the low water.
        let (text, _, said) = need(&world, &words, 16424266294822218796);
        assert!(text.contains(" and water:low) or ("), "{text}");
        assert!(
            text.ends_with(" and (water:middle or water:high))"),
            "{text}"
        );
        assert_eq!(said.matches(", with the water at").count(), 2, "{said}");
        // The Deku Tree's 2F Map Chest, outside the temple, names no water.
        let (text, _, said) = need(&world, &words, 8579518566955184384);
        assert!(
            !text.contains("water") && !said.contains("water"),
            "{text} / {said}"
        );
        // A room's copy names its level, the start level's too.
        let temple = crate::known::map::WATER_TEMPLE.get();
        let low = words.place(&format!("{temple}#17~low"));
        assert!(low.ends_with(" (the water at low)"), "{low}");
        let high = words.place(&format!("{temple}#17"));
        assert_eq!(high.replace("high", "low"), low);
    }

    #[test]
    fn extra_fields_join_the_presets_fields() {
        needs_names!();
        let settings = Settings::from([(crate::presets::JABU_OPEN.into(), true.into())]);
        let extras = Extras {
            fields: vec!["1.FakeField=1".into()],
            ..Extras::default()
        };
        let game = new_game(&settings, &extras, 0).unwrap();
        let presets = crate::presets::fields(&[crate::presets::JABU_OPEN.into()]).unwrap();
        assert_eq!(game.fields, [presets, extras.fields].concat());
    }

    /// The spoiler draws the enemies from this new game, the maps from
    /// shuffle's: both need the seed, or the spoiler names other kinds.
    #[test]
    fn the_new_game_carries_its_seed() {
        let game = new_game(&Settings::new(), &Extras::default(), 4242).unwrap();
        assert_eq!(game.seed, 4242);
    }

    /// The world rolled each price and its rules read them, so an
    /// Archipelago seed asks those.
    #[test]
    fn an_archipelago_seed_asks_the_prices_its_world_rolled() {
        let ap: crate::ap::ApSeed = serde_json::from_value(serde_json::json!({
            "world_version": "0.0.0",
            "settings": {},
            "seed": 4242,
            "slot": "FakeSlot",
            "player": 1,
            "placements": {},
            "rolls": { "prices": { "7": 205 } },
        }))
        .unwrap();
        let game = new_game(&Settings::new(), &Extras::ap(ap), 4242).unwrap();
        let asking = game.asking(game.prices.shops);
        let rolled = crate::prices::Pricing::on(game.prices.shops, 4242).of(8, 10);
        assert_eq!((asking.of(7, 10), asking.of(8, 10)), (205, rolled));
    }

    #[test]
    fn an_adult_start_takes_a_spawn() {
        let settings = Settings::from([(settings::STARTING_AGE.into(), "adult".into())]);
        let extras = Extras {
            spawn: Some("FakeMap_Child/FakeSpot".into()),
            ..Extras::default()
        };
        let game = new_game(&settings, &extras, 0).unwrap();
        assert_eq!(game.spawn.as_deref(), Some("FakeMap_Child/FakeSpot"));
    }

    /// Seeds whose first ten layouts logic couldn't beat.
    #[test]
    fn a_seed_rolls_doors_until_logic_can_beat_them() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("doors");
        let settings = crate::settings::Settings::from([
            ("shuffle-dungeon-entrances".into(), "on".into()),
            ("open-forest".into(), true.into()),
            ("kakariko-gate".into(), true.into()),
        ]);
        let new_game = NewGame::from_settings(&settings, &[]).unwrap();
        assert_eq!(new_game.dungeon_entrances, settings::DungeonEntrances::On);
        for seed in [2, 3] {
            let report = shuffle(
                &romfs,
                &dir,
                seed,
                &crate::shuffle::Fixed::new(),
                &new_game,
                &Run::silent(),
            );
            assert_eq!(report.unwrap().entrances.len(), 11, "seed {seed}");
        }
    }

    /// Spawns roll each age's start, which the report keeps for the tracker
    /// and the spoiler lists, and the warp names.
    #[test]
    fn spawns_roll_each_ages_start_into_the_report() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("spawns");
        let settings = crate::settings::Settings::from([
            (settings::SPAWNS.into(), true.into()),
            ("open-forest".into(), true.into()),
            ("kakariko-gate".into(), true.into()),
        ]);
        let new_game = NewGame::from_settings(&settings, &[]).unwrap();
        assert!(Shuffle::of(&new_game).rolls() && !Shuffle::of(&new_game).any());
        let fixed = crate::shuffle::Fixed::new();
        let report = shuffle(&romfs, &dir, 1, &fixed, &new_game, &Run::silent()).unwrap();
        let spawns = &report.spawns;
        assert!(!spawns.is_vanilla());
        assert!(report.entrances.is_empty(), "no exit moved");
        let spoiler = report.spoiler(&[]);
        for (age, era) in [("Child", Era::Child), ("Adult", Era::Adult)] {
            let name = &spawns.of(era).name;
            assert!(spoiler.contains(&format!("{age} spawn")), "{spoiler}");
            assert!(report.return_to.contains(&(age.into(), name.clone())));
        }
        // Pinned, as an Archipelago seed carries them, another seed starts
        // there instead of rolling.
        let pinned = NewGame {
            spawn_pins: Some(spawns.pins()),
            ..new_game.clone()
        };
        let again = shuffle(&romfs, &dir, 2, &fixed, &pinned, &Run::silent()).unwrap();
        assert_eq!(&again.spawns, spawns);
        // Off, the same seed starts where it always did.
        let off = NewGame::from_settings(&Settings::new(), &[]).unwrap();
        let report = shuffle(&romfs, &dir, 1, &fixed, &off, &Run::silent()).unwrap();
        assert!(report.spawns.is_vanilla());
    }

    /// Overworld entrances shuffle, and the spoiler lists every one: the
    /// overworld pool's exits, each taking a different arrival.
    #[test]
    fn the_spoiler_lists_each_shuffled_overworld_way() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("overworld");
        let settings = crate::settings::Settings::from([
            (settings::OVERWORLD_ENTRANCES.into(), true.into()),
            ("open-forest".into(), true.into()),
            ("kakariko-gate".into(), true.into()),
        ]);
        let new_game = NewGame::from_settings(&settings, &[]).unwrap();
        let fixed = crate::shuffle::Fixed::new();
        let report = shuffle(&romfs, &dir, 1, &fixed, &new_game, &Run::silent()).unwrap();
        let table = Table::read(&romfs).unwrap();
        let pool = table.of_kind(Kind::Overworld).count();
        let ways = &report.entrances;
        assert_eq!(ways.len(), pool);
        assert!(ways.iter().all(|d| d.kind == DoorKind::Overworld));
        let targets: std::collections::BTreeSet<_> = ways.iter().map(|d| &d.dungeon).collect();
        assert_eq!(targets.len(), pool, "each arrival taken once");
        assert!(ways.iter().any(|d| d.id != d.dungeon), "something moved");
    }
}
