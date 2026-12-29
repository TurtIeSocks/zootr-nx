//! Deals a seed's chests and builds its report.

use std::collections::HashMap;
use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::par_join;
use ounce_romfs::Romfs;
use zootr_ids::dogs::Spots;

use super::deal::{Dealt, deal};
use super::{Door, DoorKind, Extras, Held, Report, Rolled, RoundEvent, Spot, Start, write_mod};
use crate::dog_spots;
use crate::entrances::{
    Entrances, Exit, Kind, Role, Shuffle, Spawns, Table, boss, grottos, interiors, reveal,
};
use crate::gamedata::got_flag;
use crate::holders::links::Links;
use crate::keys::KeyModes;
use crate::known::ItemName;
use crate::logic::{Data, Got, World, held};
use crate::progress::{Run, Step};
use crate::rules::{self, Book, Have};
use crate::seed_names::SeedNames;
use crate::settings::{self, NewGame, Settings, SilverMode, SilverModes, Words};
use crate::shuffle::{self, Fixed};
use crate::silver;
use crate::world::Era;
use crate::{fill, gamedata, gifts, hints, ice_traps, icons, places, presets, steps, unshuffled};

/// Shuffle the chests around `fixed`, unless `new_game` keeps them vanilla,
/// and write the mod. With `frozen`, a seed's report, every check holds
/// what it says ([`super::frozen`]) with no fill run.
fn shuffle(
    romfs: &Romfs,
    mod_dir: &Path,
    seed: u64,
    fixed: &Fixed,
    new_game: &Rolled,
    frozen: Option<&Report>,
    run: &Run,
) -> Result<Report> {
    let book = Book::built_in()?;
    run.step(Step::Checks)?;
    // The checks dealt read no door, so they're dealt before the roll.
    let checks = crate::holders::roster::dealt(romfs, new_game)?;
    let mut dealt = deal(romfs, &checks, seed, fixed, new_game, frozen, book, run)?;
    let Spotted {
        new_game,
        names,
        mut spots,
        have,
    } = spotted(romfs, &mut dealt)?;
    let new_game = &new_game;
    let mut drops = shuffle::drops(
        &checks,
        &dealt.placements,
        crate::progressive::Lines::of(new_game),
    );
    if !new_game.randomized {
        shuffle::moved(&mut drops, &dealt.placements);
    }
    let filled = &dealt.filled;
    // The Way of the Hero first: a barren hint reads it.
    let events = match filled {
        Some((world, filled)) => walked(world, &have, filled, &mut spots),
        None => Vec::new(),
    };
    let given = new_game.given_dedicated.as_deref();
    let dedicated = hints::dedicated(
        &spots,
        &new_game.on,
        given,
        &new_game.foreign,
        crate::progressive::Lines::of(new_game),
        &KeyModes::of(new_game),
    );
    let doors = || {
        let area_name = |a: &str| names.area(a);
        hints::door::drawn(
            romfs,
            &dealt.table,
            new_game,
            &new_game.entrances,
            seed,
            area_name,
        )
    };
    let hints = match (new_game.stone_hints.on(), &new_game.given_hints, filled) {
        (false, ..) => vec![],
        // A seed built again says what it said.
        (true, Some(given), _) if frozen.is_some() => given.clone(),
        (true, Some(given), _) => hints::given(
            romfs,
            hints::Given {
                spots: &spots,
                hints: given,
                doors: doors()?,
                clarity: new_game.hint_clarity,
                seed,
            },
        )?,
        (true, None, Some((world, filled))) => hints::Pick {
            spots: &spots,
            wanted: &world.items(),
            named: &hints::named(&dedicated),
            barren: new_game.barren_hints,
            skips: &|checks| fill::skips(world, &have, filled, checks),
            doors: doors()?,
            dogs: hints::dog::hunted(new_game)?,
            from: new_game.hint_distribution,
            clarity: new_game.hint_clarity,
            seed,
        }
        .stones(romfs, |a| names.area(a))?,
        (true, None, None) => vec![],
    };
    let mut unprovable = Vec::new();
    let mut excluded = super::exclude::names(&dealt.excluded);
    if let Some((world, filled)) = filled {
        // A seed that lays keys words its needs by its own copy of the book.
        let book = dealt.laid.as_ref().unwrap_or(book);
        super::need::worded(romfs, world, new_game, &mut spots, book)?;
        let spot = |h: &u64| spots.iter().find(|s| s.hash == *h);
        let names = filled.unprovable.iter().filter_map(|c| spot(&c.hash));
        unprovable = names
            .map(|s| format!("{}: {}", s.area_name, s.name()))
            .collect();
    }
    if let Some(report) = frozen {
        unprovable = report.unprovable.clone();
        excluded = report.excluded.clone();
    }
    run.step(Step::Writing)?;
    let written = write_mod(
        romfs, mod_dir, &drops, new_game, &hints, &dedicated, &spots, run,
    )?;
    let (stones, special) = hints::told(romfs, &hints, &dedicated, &spots, &names)?;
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
            None => start(&have, new_game, &names, &dealt.started),
        },
        entrances: entrances(&dealt.table, new_game, &names)?,
        key_rings: key_rings(new_game, &names),
        silver_pouches: silver_pouches(new_game)?,
        stones,
        special,
        return_to: crate::return_start::spoiler(&new_game.entrances.spawns),
        spawns: new_game.entrances.spawns.clone(),
        warps: new_game.entrances.warps.clone(),
        dogs: dog_spots::drawn(new_game),
        goals: crate::goals::SeedGoal::of(new_game),
    })
}

/// A dealt seed's spots, named and placed, and what came with them.
pub(super) struct Spotted {
    /// The dealt new game with its foreign and major items.
    pub(super) new_game: Rolled,
    pub(super) names: SeedNames,
    /// Sorted by area, then name.
    pub(super) spots: Vec<Spot>,
    /// What logic starts Link with.
    pub(super) have: Have,
}

/// `dealt`'s ice traps disguised and its spots named, each marked as the
/// deal left it.
pub(super) fn spotted(romfs: &Romfs, dealt: &mut Dealt) -> Result<Spotted> {
    let filled = &dealt.filled;
    let needed = filled.as_ref().map(|(world, _)| world.items());
    let new_game = &dealt.new_game;
    let how = new_game.ice_trap_names;
    let seed = new_game.seed;
    let mut items: Vec<_> = dealt.placements.iter_mut().map(|p| &mut p.item).collect();
    let traps = ice_traps::disguise(romfs, &mut items, needed.as_ref(), how, seed)?;
    let foreign = [new_game.foreign.clone(), traps].concat();
    let placed = dealt.placements.iter().map(|p| &p.item);
    let major = ice_traps::wanted(romfs, placed, needed.as_ref())?;
    let mut new_game = Rolled {
        foreign,
        ..new_game.clone()
    };
    new_game.major = major.into_iter().copied().collect();
    let have = held::start(&new_game);
    let held: Vec<ItemName> = have.items.keys().map(|i| ItemName::of(i)).collect();
    let items = (dealt.placements.iter())
        .flat_map(|p| [&p.check.item, &p.item])
        .chain(&held);
    let names = (SeedNames::load(romfs, items)?)
        .packs(&new_game.packs)?
        .progressive(crate::progressive::Lines::of(&new_game))
        .keys(KeyModes::of(&new_game))
        .foreign(&new_game.foreign);
    let mut spots: Vec<Spot> = (dealt.placements.iter())
        .map(|p| Spot::new(p, &names))
        .collect();
    let given = gifts::pocket(&new_game.on);
    let links = Links::of(&new_game);
    spots.iter_mut().zip(&dealt.placements).for_each(|(s, p)| {
        let shows = ice_traps::shows(&new_game.foreign, &p.item);
        s.passes_for = shows.map_or_else(String::new, |i| names.dealt(i));
        s.excluded = dealt.excluded.contains(&s.hash);
        s.given = given.contains(&s.hash);
        s.kept = dealt.kept.contains(&s.hash);
        s.impossible = dealt.impossible.contains(&s.hash);
        s.shared = links.merges(s.hash);
    });
    places::fill(romfs, &mut spots)?;
    spots.sort_by(|a, b| (&a.area_name, a.name(), a.hash).cmp(&(&b.area_name, b.name(), b.hash)));
    Ok(Spotted {
        new_game,
        names,
        spots,
        have,
    })
}

/// Mark the spots on the Way of the Hero, then number the playthrough's
/// rounds ([`rounds`]), starting with `have`.
pub(super) fn walked(
    world: &World,
    have: &Have,
    filled: &fill::Filled,
    spots: &mut [Spot],
) -> Vec<RoundEvent> {
    let way = fill::way(world, have, filled);
    spots
        .iter_mut()
        .for_each(|s| s.hero = way.contains(&s.hash));
    rounds(world, filled, spots)
}

/// Each dungeon whose small keys come as a ring, by name. Only a mixed
/// seed mixes, so every other setting names none.
fn key_rings(new_game: &NewGame, names: &SeedNames) -> Vec<String> {
    KeyModes::of(new_game)
        .rings()
        .into_iter()
        .map(|dungeon| names.area(dungeon.name()))
        .collect()
}

/// Each puzzle whose silver rupees come as a pouch, by the pouch's name.
fn silver_pouches(new_game: &NewGame) -> Result<Vec<String>> {
    silver::moved(&SilverModes::of(new_game))
        .filter(|(.., mode)| *mode == SilverMode::Pouches)
        .map(|(_, puzzle, _)| silver::full_name(puzzle, true))
        .collect()
}

/// Each exit the seed lists ([`Shuffle::listed`]), with where it leads: a
/// dungeon door leading into a dungeon by the dungeons, any other by its
/// exit and the arrival it takes. Each row carries the Bool its target sets.
fn entrances(table: &Table, new_game: &Rolled, names: &SeedNames) -> Result<Vec<Door>> {
    // Where an exit lands: the map of its pair, which stands beside its
    // arrival, and that arrival when the two maps have other ways too.
    let leads_as = |e: &Exit, era: Era| match e.pair.map(|p| table.exit(p).door(era)) {
        Some((from, name)) if e.id.contains('@') => format!(
            "{} ({})",
            names.area(&from),
            crate::logic::regions::spelled(name)
        ),
        Some((from, _)) => names.area(&from),
        None => names.area(e.leads_to().map_or("", |to| to.get())),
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
    // leads. A boss door goes by its dungeon and its boss.
    let row = |i: usize| -> Result<Door> {
        let exit = table.exit(i);
        let t = (table.index(new_game.entrances.target(&exit.id)))
            .context("a target not in the table")?;
        let target = table.exit(t);
        let (id, area, vanilla) = match exit.kind {
            Kind::Dungeon(Role::Into(d)) => (d.to_string(), d.door().into(), d.label().into()),
            Kind::Boss(way) => {
                let (area, vanilla) = boss::sides(way);
                (exit.id.clone(), area.into(), vanilla)
            }
            Kind::Interior(way) | Kind::Grotto(way) => {
                let [area, vanilla] = room_sides(exit.kind, way, names.area(&exit.from));
                (exit.id.clone(), area, vanilla)
            }
            _ => (exit.id.clone(), names.area(&exit.from), leads(exit)),
        };
        let (dungeon, dungeon_name) = match target.kind {
            Kind::Dungeon(Role::Into(d)) => (d.to_string(), d.label().into()),
            Kind::Boss(way) => (target.id.clone(), boss::sides(way).1),
            Kind::Interior(way) | Kind::Grotto(way) => {
                let [_, lands] = room_sides(target.kind, way, names.area(&target.from));
                (target.id.clone(), lands)
            }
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
                Kind::Boss(_) => DoorKind::Boss,
                _ => DoorKind::Dungeon,
            },
            flag: reveal::flag_of(table, t),
        })
    };
    (Shuffle::of(new_game).listed(table)?.into_iter())
        .map(row)
        .collect()
}

/// Where a room's door or a grotto's hole (`kind`, `way`) stands, then
/// where it leads in vanilla, its map's `area`.
fn room_sides(kind: Kind, way: Role<usize>, area: String) -> [String; 2] {
    let room = match kind {
        Kind::Grotto(_) => grottos::GROTTOS[way.room()].label,
        _ => interiors::INTERIORS[way.room()].label,
    }
    .to_owned();
    match way {
        Role::Into(_) => [area, room],
        Role::OutOf(_) => [room, area],
    }
}

/// What logic starts Link with, named: `have`'s items, each with where
/// it came from (`started`, the checks whose pool slots starting items
/// left), and the settings its rules read that are on.
fn start(have: &Have, new_game: &NewGame, names: &SeedNames, started: &[(ItemName, u64)]) -> Start {
    let mut items: Vec<Held> = (have.items.iter())
        .map(|(item, &count)| {
            let item = ItemName::of(item);
            let from: Vec<u64> = (started.iter())
                .filter(|(i, _)| *i == item)
                .map(|&(_, hash)| hash)
                .collect();
            Held {
                item: item.to_string(),
                name: names.dealt(&item),
                count,
                via: (from.len() < count as usize).then(|| via(&item, new_game).to_owned()),
                from,
            }
        })
        .collect();
    items.sort_by(|a, b| a.name.cmp(&b.name));
    Start {
        items,
        settings: (age(new_game).into_iter())
            .chain(listed(&new_game.on))
            .collect(),
    }
}

/// The settings logic's rules read that `on` changes, as the start lists
/// them. A toggle goes unsaid where its parent, which turns it on, is
/// listed.
fn listed(on: &Words) -> impl Iterator<Item = String> {
    let read = rules::settings_read();
    let said = move |d: &settings::SettingDef| {
        let read = read.contains(d.id.word());
        read.then(|| changed(d, on)).flatten()
    };
    (settings::schema().iter())
        .filter(move |d| d.parent.and_then(|p| said(settings::def(p))).is_none())
        .filter_map(said)
}

/// How the start lists setting `def` with `on` set: a toggle that's on by
/// its label, a choice away from the game's own pick with that pick.
fn changed(def: &settings::SettingDef, on: &Words) -> Option<String> {
    let settings::Kind::Choice { options, off, .. } = &def.kind else {
        return on.has(def.id).then(|| def.label.to_owned());
    };
    let base = off.as_ref()?;
    let picked = |o: &&settings::Choice| on.contains(&settings::value_word(def.id, &o.id));
    let pick = options.iter().find(picked).filter(|o| o.id != *base)?;
    Some(format!("{}: {}", def.label, pick.label))
}

/// Where a starting item that left no pool slot came from: the preset
/// that marks it held, else the starting inventory, else an edit.
fn via(item: &ItemName, new_game: &NewGame) -> &'static str {
    let inventory = new_game.start.owned().contains(item)
        || new_game
            .start
            .defaults()
            .contains(&format!("{}=true", got_flag(item)));
    match presets::holding(&new_game.on, item) {
        Some(preset) => settings::def(preset).label,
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

/// A seed's new game from its settings and extras, its starting
/// inventory settled to the pouch and its quest progress read: what
/// [`build`] starts from, and the spend sim's replay of a seed
/// ([`super::frozen::spend_sim`]).
pub(super) fn settled(
    romfs: &Romfs,
    settings: &Settings,
    extras: &Extras,
    seed: u64,
) -> Result<Rolled> {
    let mut new_game = new_game(settings, extras, seed)?;
    let pouch = crate::inventory::seeded(crate::pouch::Pouch::load(romfs)?, &new_game);
    for note in new_game.settle_start(&pouch) {
        log::warn!("starting inventory, no room for it in this seed: {note}");
    }
    if !extras.progress.is_empty() {
        let gd = gamedata::GameData::load(romfs)?;
        new_game
            .progress
            .extend(steps::parse_all(&gd, &extras.progress)?);
    }
    Ok(new_game)
}

/// The exclusion list of `extras`, resolved for `new_game`. An
/// Archipelago seed has none: its list is its YAML's, which its world
/// read.
fn excluded(extras: &Extras, new_game: &NewGame) -> super::exclude::Excluded {
    match &extras.ap {
        Some(_) => super::exclude::Excluded::default(),
        None => super::exclude::resolve(&extras.exclude, Links::of(new_game)),
    }
}

/// The new game `settings` start, with what `extras` adds on top: its
/// exclusion list too, which every build of the seed's world reads (the
/// dungeons a seed lays keys in turn on it). The extras' fields and gifts
/// join the presets' own, never replace them. A random age is rolled
/// from `seed` first, so it forces what its pick does.
fn new_game(settings: &Settings, extras: &Extras, seed: u64) -> Result<Rolled> {
    // Read before the roll: a random age is a randomizer's, child or adult.
    let randomized = settings::randomized(settings);
    let (settings, random_age) = settings::roll_age(settings, seed);
    let mut new_game = NewGame {
        seed,
        // The world rolled them, and its rules read them.
        carried_prices: (extras.ap.as_ref())
            .map(|ap| ap.rolls.prices.clone().into())
            .unwrap_or_default(),
        spawn: extras.spawn.clone(),
        randomized,
        random_age,
        no_randomizer_tab: extras.no_randomizer_tab,
        vanilla: extras.vanilla,
        boss_moat: extras.boss_moat || !randomized,
        ..crate::start_edits::new_game(&settings)?
    };
    if randomized {
        new_game.defaults.extend(crate::presets::clock());
    }
    new_game.defaults.extend(extras.defaults.iter().cloned());
    new_game.fields.extend(extras.fields.iter().cloned());
    (new_game.give).extend(extras.give.iter().map(|g| ItemName::of(g)));
    new_game.excluded = excluded(extras, &new_game).hashes;
    Ok(Rolled {
        course: crate::course::Course::of(
            extras.course.as_deref(),
            extras.gaps.as_deref(),
            extras.rise.as_deref(),
        )?,
        // An AP seed's doors are its world's.
        door_pins: match &extras.ap {
            Some(ap) => ap.rolls.doors.clone(),
            None => extras.doors.clone(),
        },
        spawn_pins: extras.ap.as_ref().and_then(|ap| ap.rolls.spawns.clone()),
        warp_pins: extras.ap.as_ref().and_then(|ap| ap.rolls.warps.clone()),
        colors: extras.colors.clone(),
        season: extras.season,
        christmas_lights: extras.christmas_lights,
        audio: extras.audio.clone(),
        overlays: extras.overlays.clone(),
        music: extras.sources(),
        ..new_game.into()
    })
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
    // What the steps from here on parse of the dump more than once (every
    // map, every logic graph), they share until the seed is written.
    let _held = crate::per_seed::hold(romfs);
    let prepared = prepare(romfs, seed, settings, extras, frozen)?;
    let (new_game, place) = (&prepared.new_game, prepared.place(extras));
    let shuffle = || shuffle(romfs, mod_dir, seed, place, new_game, frozen, run);
    let ((), report) = par_join(|| super::write::read_ahead(romfs), shuffle);
    let mut report = report?;
    report.unknown_excluded = prepared.excluded.unknown.clone();
    run.step(Step::Spoiler)?;
    let icons = icons::icons(seed, settings, extras);
    let dump = crate::enemies::shuffle::Dump::of(romfs)?;
    let drawn = crate::enemies::shuffle::Draw::of(new_game).draw(&dump);
    let spoiler = format!(
        "{}{}{}{}{}{}",
        report.spoiler(&icons),
        crate::enemies::shuffle::spoiler(&dump, &drawn)?,
        crate::colors::spoiler(&extras.colors),
        crate::season::spoiler(extras.season),
        crate::lights::spoiler(extras.christmas_lights),
        crate::audio::spoiler(
            &extras.audio,
            &crate::audio::custom::played(&extras.audio, &extras.sources())
        )
    );
    std::fs::write(mod_dir.join(crate::generate::SPOILER), spoiler)?;
    Ok(report)
}

/// What a seed settles before its shuffle: its new game, its Archipelago
/// seed resolved, and its exclusion list.
pub(super) struct Prepared {
    pub(super) new_game: Rolled,
    ap: Option<crate::ap_seed::Resolved>,
    excluded: super::exclude::Excluded,
}

impl Prepared {
    /// What the shuffle deals around: Archipelago's placements, else the
    /// plando's in `extras`.
    pub(super) fn place<'a>(&'a self, extras: &'a Extras) -> &'a Fixed {
        self.ap.as_ref().map_or(&extras.place, |ap| &ap.fixed)
    }
}

/// Seed `seed`'s new game settled from `settings` and `extras`, pinned to
/// `frozen` when given.
pub(super) fn prepare(
    romfs: &Romfs,
    seed: u64,
    settings: &Settings,
    extras: &Extras,
    frozen: Option<&Report>,
) -> Result<Prepared> {
    let ap = extras.ap.as_ref().map(|ap| ap.resolve(romfs)).transpose()?;
    ensure!(
        ap.is_none() || extras.place.is_empty(),
        "an Archipelago seed places every item itself"
    );
    let mut new_game = settled(romfs, settings, extras, seed)?;
    if let Some(ap) = &ap {
        carries_its_rolls(&Table::read(romfs)?, settings, &new_game)?;
        new_game.foreign = ap.foreign.clone();
        // An AP seed's stones name only what AP picked.
        new_game.given_hints = Some(ap.hints.clone());
        new_game.given_dedicated = Some(ap.dedicated.clone());
        new_game.players = extras
            .ap
            .as_ref()
            .map(|s| s.players.clone())
            .unwrap_or_default();
        new_game.ints.push(crate::ap_seed::RECEIVED.into());
        new_game.give.extend(&ap.give);
    }
    if let Some(report) = frozen {
        super::frozen::pin(romfs, &mut new_game, report)?;
    }
    let excluded = excluded(extras, &new_game);
    for name in &excluded.unknown {
        log::warn!("the exclusion list names {name}, which no check is called: dropped");
    }
    let prepared = Prepared {
        new_game,
        ap,
        excluded,
    };
    super::exclude::refuse_pins(
        &prepared.excluded,
        prepared.place(extras),
        Links::of(&prepared.new_game),
    )?;
    Ok(prepared)
}

/// Refuses an Archipelago seed whose `new_game` lacks a roll `settings` ask
/// for: its world makes every one, and its rules read them.
fn carries_its_rolls(table: &Table, settings: &Settings, new_game: &Rolled) -> Result<()> {
    if let Some(unrolled) = crate::ap_seed::options::unrolled(settings) {
        bail!("an Archipelago seed carries what its world rolled, never {unrolled}");
    }
    let rolled = (crate::prices::Seller::ALL.iter()).any(|s| new_game.prices.of(*s).mode.rolls());
    ensure!(
        !rolled || !new_game.carried_prices.is_empty(),
        "an Archipelago seed carries the prices its world rolled, and this one has none"
    );
    let shuffle = Shuffle::of(new_game);
    ensure!(
        shuffle.spawns == new_game.spawn_pins.is_some(),
        "an Archipelago seed carries the starts its world rolled, and only then"
    );
    ensure!(
        shuffle.warps() == new_game.warp_pins.is_some(),
        "an Archipelago seed carries the warps its world rolled, and only then"
    );
    Entrances::all_pinned(table, shuffle, &new_game.door_pins)
        .context("an Archipelago seed carries the doors its world rolled")?;
    Ok(())
}

/// The new game seed `seed` was made with, its doors as `known` says
/// (door and dungeon ids), each other shuffled door leading nowhere, and
/// its starts `spawns` and its moved dogs `dogs` (the report's): Warp (N64)
/// names the first in game, and a dog stays where the seed put it.
pub fn known_game(
    romfs: &Romfs,
    seed: u64,
    settings: &Settings,
    extras: &Extras,
    known: &[(&str, &str)],
    spawns: &Spawns,
    dogs: &Spots,
) -> Result<Rolled> {
    let mut new_game = new_game(settings, extras, seed)?;
    new_game.entrances = Entrances::known(&Table::read(romfs)?, &Shuffle::of(&new_game), known)?;
    new_game.entrances.spawns = spawns.clone();
    new_game.kept_dogs = dogs.clone();
    Ok(new_game)
}

/// The logic world of `new_game` and the words its rules read as, for a
/// seed whose checks hold `held`: a seed that lays keys plays by its own
/// copy of the book ([`crate::layouts::book`]). With [`known_game`]'s
/// it's the Checks tab's logic: each door the player doesn't know leads
/// nowhere. It places what the seed leaves [`unshuffled`] too, which
/// gives nothing.
pub(crate) fn world_of(
    romfs: &Romfs,
    new_game: &Rolled,
    held: &HashMap<u64, &str>,
) -> Result<(World, crate::rules::Words)> {
    let checks = crate::holders::roster::dealt(romfs, new_game)?;
    let left = unshuffled::checks(romfs, checks.iter().map(|c| c.hash))?;
    let (book, ctx) = (Book::built_in()?, new_game.ctx());
    let mut data = Data::read(romfs, &checks)?;
    let laid = crate::layouts::book(&mut data, book, &ctx, &checks, new_game, held)?;
    let book = laid.unwrap_or_else(|| book.clone());
    let (mut world, left) = World::and_undealt(&mut data, &book, &ctx, &checks, &left)?;
    world.graph.locations.extend(left);
    Ok((world, crate::rules::Words::new(romfs, book, ctx)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ap_seed::{ApSeed, SAMPLE};
    use crate::known::item;
    use crate::prices::{Mode, Part, Seller};
    use crate::settings::{
        At, BossEntrances, DungeonEntrances, FortressKeys, OpenForest, Setting, StartingAge,
        tricks::ITEMS,
    };
    use crate::vocab::Item;

    #[test]
    fn extra_fields_join_the_presets_fields() {
        needs_names!();
        let settings = Settings::from([(Setting::JabuOpen, true.into())]);
        let extras = Extras {
            fields: vec!["1.FakeField=1".into()],
            ..Extras::default()
        };
        let game = new_game(&settings, &extras, 0).unwrap();
        let presets = crate::presets::fields(&[Setting::JabuOpen]);
        assert_eq!(game.fields, [presets, extras.fields].concat());
    }

    /// The bosses bring the moat scene where the game plays as its own, and
    /// in a seed kept from before the stones did.
    #[test]
    fn only_a_randomizer_of_today_counts_the_stones() {
        let randomizer = Settings::from([(Setting::Chests, true.into())]);
        let old = Extras {
            boss_moat: true,
            ..Extras::default()
        };
        let none = Extras::default();
        let bosses = |s: &Settings, e: &Extras| new_game(s, e, 0).unwrap().boss_moat;
        assert!(bosses(&Settings::new(), &none) && bosses(&randomizer, &old));
        assert!(!bosses(&randomizer, &none));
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
        let ap: ApSeed = serde_json::from_value(serde_json::json!({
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
        let rolled = crate::prices::Asking::new(game.prices.shops, 4242).of(8, 10);
        assert_eq!((asking.of(7, 10), asking.of(8, 10)), (205, rolled));
    }

    #[test]
    fn an_archipelago_seed_short_of_a_roll_is_refused() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let sample = ApSeed::from_zip(SAMPLE).unwrap();
        let refusal = |ap: &ApSeed, settings: &Settings| {
            let game = new_game(settings, &Extras::ap(ap.clone()), 7).unwrap();
            let refused = carries_its_rolls(&table, settings, &game);
            refused.err().map(|e| e.to_string()).unwrap_or_default()
        };
        assert_eq!(refusal(&sample, &sample.full_settings()), "");
        let (doors, starts) = ("doors its world rolled", "starts its world rolled");
        for (at, why) in [
            (DungeonEntrances::On.at(), doors),
            (At::On(Setting::ShuffleOverworldEntrances), doors),
            (BossEntrances::On.at(), doors),
            (At::On(Setting::ShuffleSpawns), starts),
            (FortressKeys::Mixed.at(), "never fortress-keys=mixed"),
        ] {
            let mut settings = sample.full_settings();
            settings.choose(at);
            let refused = refusal(&sample, &settings);
            assert!(refused.contains(why), "{at:?}: {refused}");
        }
        let mut free = sample.clone();
        free.rolls.prices.clear();
        let refused = refusal(&free, &free.full_settings());
        assert!(refused.contains("prices its world rolled"), "{refused}");
    }

    #[test]
    fn an_adult_start_takes_a_spawn() {
        let settings = Settings::from([(Setting::StartingAge, StartingAge::Adult.into())]);
        let extras = Extras {
            spawn: Some("FakeMap_Child/FakeSpot".into()),
            ..Extras::default()
        };
        let game = new_game(&settings, &extras, 0).unwrap();
        assert_eq!(game.spawn.as_deref(), Some("FakeMap_Child/FakeSpot"));
    }

    /// The tracker's and the summary's build of a seed's world reads its
    /// exclusion list as the generator's did: the dungeons a seed lays
    /// keys in are picked from the checks it leaves open.
    #[test]
    fn every_build_of_a_seed_reads_its_exclusion_list() {
        let (&hash, name) = crate::check_names::all().first_key_value().unwrap();
        let extras = Extras {
            exclude: vec![name.clone()],
            ..Default::default()
        };
        let game = new_game(&Settings::new(), &extras, 0).unwrap();
        let listed = Links::of(&game).main(hash);
        assert_eq!(game.excluded, std::collections::BTreeSet::from([listed]));
    }

    /// The clock waits for the field and for Impa, as in the game, until a
    /// setting makes the seed a randomizer.
    #[test]
    fn the_clock_runs_from_the_start_only_in_a_randomizer() {
        let runs = |settings: &Settings, seed: u64| {
            let game = new_game(settings, &Extras::default(), seed).unwrap();
            let held: Vec<bool> = (crate::presets::clock().iter())
                .map(|edit| game.defaults.contains(edit))
                .collect();
            assert_eq!(held[0], held[1], "both gates or neither");
            held[0]
        };
        let of = |id: Setting, value: serde_json::Value| Settings::from([(id, value)]);
        assert!(!runs(&Settings::new(), 0));
        assert!(!runs(&settings::favorites::vanilla_plus(), 0));
        assert!(runs(&settings::favorites::randomizer(), 0));
        assert!(runs(&of(Setting::OpenForest, OpenForest::Open.into()), 0));
        assert!(runs(&of(Setting::Chests, true.into()), 0));
        assert!(!runs(&of(Setting::Chests, false.into()), 0));
        assert!(!runs(&of(Setting::BothAgesBow, true.into()), 0));
        // Greyed out, a setting changes nothing, and neither does one that
        // needs it.
        let mut shops = of(Seller::Shop.id(Part::Mode), Mode::Fixed.into());
        shops.set(Seller::Shop.id(Part::Fixed), 5);
        assert!(!runs(&shops, 0));
        shops.set(Setting::Shopsanity, true);
        assert!(runs(&shops, 0));
        let mut plant = of(Setting::PlantBeans, true.into());
        assert!(!runs(&plant, 0));
        plant.set(
            Setting::StartInventory,
            serde_json::json!({ "magic-beans": 1 }),
        );
        assert!(runs(&plant, 0));
        // Whichever age it rolls.
        let random = of(Setting::StartingAge, StartingAge::Random.into());
        assert!((0..8).all(|seed| runs(&random, seed)));
    }

    /// What the start lists with each of `on` turned on, past what it lists
    /// of the defaults.
    fn lists(on: &[Setting]) -> Vec<String> {
        let words = |on: &[Setting]| {
            let on = on.iter().map(|&s| (s, true.into()));
            settings::words_on(&Settings::from_iter(on))
        };
        let plain: Vec<String> = listed(&words(&[])).collect();
        let on = words(on);
        listed(&on).filter(|s| !plain.contains(s)).collect()
    }

    #[test]
    fn a_start_lists_an_items_trick_alone_or_the_places_picked() {
        let label = |s: Setting| settings::def(s).label.to_owned();
        for item in ITEMS {
            let every = item.everywhere;
            assert_eq!(lists(&[every]), [label(every)]);
            for at in item.places() {
                assert_eq!(lists(&[at.setting()]), [label(at.setting())]);
                assert_eq!(lists(&[every, at.setting()]), [label(every)]);
            }
        }
        let off: Vec<String> = listed(&settings::words_on(&Settings::new())).collect();
        for item in ITEMS {
            let own = [item.everywhere].into_iter();
            for s in own.chain(item.places().map(|at| at.setting())) {
                assert!(!off.contains(&label(s)));
            }
        }
    }

    /// No rule reads Ruto in Jabu-Jabu itself, so what it opens is listed.
    #[test]
    fn a_start_lists_what_an_unlisted_parent_turns_on() {
        let opened = [Setting::JabuOpen, Setting::KingZoraMoved];
        let mut labels = opened.map(|s| settings::def(s).label.to_owned());
        let mut now = lists(&[Setting::RutoInJabu]);
        labels.sort();
        now.sort();
        assert_eq!(now, labels);
    }

    /// A starting item names the check whose pool slot it left, and one that
    /// left none what gave it.
    #[test]
    fn a_start_lists_what_link_holds_and_where_it_came_from() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let new_game = NewGame {
            start: crate::starting::Start::of(&[Item::KokiriSword]),
            on: Words::of([OpenForest::Open.at(), At::On(Setting::NoPickupTexts)]),
            ..NewGame::default()
        };
        let mut have = Have::default();
        let (sword, heart) = (item::SWORD_KOKIRI, item::OBJ_HEART);
        have.add(sword);
        have.add(heart);
        let names = SeedNames::load(&romfs, [sword, heart]).unwrap();
        let start = start(&have, &new_game, &names, &[(*sword, 5)]);
        let held = |item: &ItemName| start.items.iter().find(|h| *item == *h.item).unwrap();
        let (sword, heart) = (held(sword), held(heart));
        assert_eq!((sword.name.as_str(), sword.count), ("Kokiri Sword", 1));
        assert_eq!((&sword.from[..], &sword.via), (&[5][..], &None));
        assert!(heart.from.is_empty());
        assert_eq!(heart.via.as_deref(), Some("No Pickup Texts"));
        assert!(start.settings.contains(&"Open Forest: Open".to_owned()));
    }
}
