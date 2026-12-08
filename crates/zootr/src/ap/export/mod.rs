//! The world graph, pool and options as the `znx` world loads them, with
//! abilities inlined, eras resolved per place and start flags folded in.

mod namer;
mod options;
mod pool;
mod shrink;

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
use std::time::Instant;

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{Romfs, par_map};
use serde_json::{Value, json};

use super::rule::{self, Rules, Spot, all, any};
use super::seed::{Dealt, Dump, Everything, Seed, base, domains, open, paired, values, variants};
use super::when::{Counts, Domain, Variant, steps, word};
use super::{JOINT, ids::Ids, names};
use crate::checks::ItemCheck;
use crate::fill;
use crate::logic::{Edge, World};
use crate::narrowing::{allowed, is_dungeon};
use crate::rules::Need;
use crate::settings::{NewGame, PROGRESSIVE, Settings};
use crate::world::Era;
pub(super) use namer::Namer;

/// Items that aren't progression but are worth more than filler.
const USEFUL: &[&str] = &[
    "Ice Arrows",
    "Hylian Shield",
    "Piece of Heart",
    "Progressive Deku Stick Bag",
    "Progressive Deku Nut Bag",
];

/// The event that beats the seed.
pub const VICTORY: &str = "victory";

/// Every file of the export, by name, as JSON text. `ids` is the last
/// export's `ids.json`.
pub fn export(romfs: &Romfs, ids: &str) -> Result<BTreeMap<&'static str, String>> {
    let base = base();
    let mut laps = Laps::start();
    // Every seed below reads the same game data, so it's read once.
    let dump = Dump::new(romfs)?;
    laps.lap("the game's data");
    let variants = variants()?;
    let domains = domains()?;
    let (base_seed, built) = built(&dump, &base, &variants)?;
    let slots = crate::shops::slots(romfs)?;
    laps.lap("each option's seed");
    // The base first, then each variant's seed.
    let seeds: Vec<&Seed> = std::iter::once(&base_seed).chain(&built).collect();
    // The same, each with its settings set rather than left as words.
    let settings: Vec<Settings> = std::iter::once(base.clone())
        .chain(variants.iter().map(Variant::settings))
        .collect();
    // Only what each reaches is kept: a seed is large, so each drops as
    // soon as it's read. The golden builds them again below.
    let reach = Everything::union(
        par_map(&settings, |s| {
            Ok(Seed::build_in(&dump, s, &Default::default())?.everything())
        })
        .into_iter()
        .collect::<Result<Vec<_>>>()?,
    );
    laps.lap("what each seed reaches");
    let mut ids: Ids = serde_json::from_str(ids)?;
    let names = Namer::new(romfs, &seeds)?;
    let w = &base_seed.world;
    let (flag_settings, item_settings) = option_starts(&base, &base_seed)?;
    let (givers, pooled) = givers(&seeds);
    let levels = lined(&givers)?;
    laps.lap("names and starts");
    let mut rules = Rules {
        start: &base_seed.start,
        pooled: &pooled,
        names: &names,
        flag_settings: &flag_settings,
        item_settings: &item_settings,
        givers: &givers,
        used: BTreeSet::new(),
        form: None,
        levels: &levels,
        spots: HashMap::new(),
    };
    let cx = Ctx {
        w,
        reach: &reach,
        names: &names,
        domains: &domains,
        variants: &variants,
    };
    let places = cx.places()?;
    let exits = cx.exits(&mut rules);
    let (checks, events) = cx.rows(&mut rules, &seeds, &pooled, &mut ids)?;
    let goal = cx.at(
        &mut rules,
        w.goal().iter().map(|(p, need)| (*p, need)).collect(),
    );
    let goal = cx.spots(goal.iter().map(|(place, spot)| (*place, spot.rule.clone())));
    let checks = cx.json_rows(checks.into_values().collect())?;
    let mut events = cx.json_rows(events.into_values().collect())?;
    events.push(json!({ "name": VICTORY, "at": goal }));
    laps.lap("rows");
    let counted = pool::Counted::new(&seeds, &settings)?;
    counted.check_sources(&seeds)?;
    let (items, pool) = counted.items_and_pool(&cx, &rules.used, &mut ids)?;
    let kept = pool::kept(&cx, &seeds)?;
    laps.lap("pool");
    // Where a variant starts Link elsewhere (Starting Age), that start
    // under the settings that pick it; the world takes the first that
    // holds, else `start`.
    let mut starts: Vec<Value> = Vec::new();
    for (seed, v) in built.iter().zip(&variants) {
        let place = names.place(seed.world.start());
        if place != names.place(w.start()) {
            let picks = v
                .key
                .iter()
                .map(|(id, value)| json!({ "setting": word(id, value) }));
            let start = json!({ "place": place, "when": all(picks.collect()) });
            if !starts.contains(&start) {
                starts.push(start);
            }
        }
    }
    let mut world = json!({
        "start": names.place(w.start()),
        "starts": starts,
        "places": places,
        "exits": exits,
        "checks": checks,
        "events": events,
        "goal": VICTORY,
        "copies": copies(&names)?,
        // Each priced check's sale, which each player's world rolls.
        "priced": super::priced::table(&slots, &seeds),
        // The AP contract the world's seeds and rooms carry.
        "compat": super::AP_COMPAT,
    });
    // Every name `rules.lined` reads as a line's level, which stays a rule
    // of its own.
    let lined: BTreeSet<&str> = (levels.iter())
        .flat_map(|(_, steps)| steps.iter().flatten())
        .map(String::as_str)
        .collect();
    shrink::merge(&mut world, &lined);
    shrink::share(&mut world);
    laps.lap("world");
    // The golden takes each option alone and each joint group's pairs
    // (`paired`), not every combination the world was read from.
    let paired = paired()?;
    let joint =
        |v: &Variant| (JOINT.iter()).any(|g| v.overlay.keys().all(|k| g.contains(&k.as_str())));
    let checked: Vec<Settings> = std::iter::once(base.clone())
        .chain(
            (variants.iter())
                .filter(|v| !joint(v) || paired.contains(&v.overlay))
                .map(Variant::settings),
        )
        .collect();
    // It pairs Progressive Items on with each other case's options too:
    // the base holds it off, and so would every case but the joint
    // group's.
    let on = |s: &Settings| {
        let mut on = s.clone();
        on.insert(PROGRESSIVE.into(), true.into());
        on
    };
    let twins: Vec<Settings> = checked
        .iter()
        .map(&on)
        .filter(|t| !checked.contains(t))
        .collect();
    // Each case's rows as its seed is built, so no more than a core's worth
    // of seeds is ever held.
    let cases: Vec<(usize, &Settings)> = checked.iter().chain(&twins).enumerate().collect();
    let item_ids = (items.iter())
        .filter_map(|i| Some((i["name"].as_str()?, i["id"].as_u64()?)))
        .collect();
    let golden = par_map(&cases, |&(n, s)| {
        let seed = Seed::build_in(&dump, s, &Default::default())?;
        super::golden::case(n, s, &seed, &ids, &item_ids, &slots)
    })
    .into_iter()
    .collect::<Result<Vec<_>>>()?;
    laps.lap("golden cases");
    let mut out = BTreeMap::new();
    out.insert("world.json", pretty(&world)?);
    out.insert("items.json", pretty(&Value::Array(items))?);
    out.insert(
        "pool.json",
        pretty(&pool::pool_json(pool, &levels, &kept, &names)?)?,
    );
    out.insert("options.json", pretty(&options::options())?);
    out.insert("golden.json", super::golden::write(&golden)?);
    out.insert("ids.json", pretty(&serde_json::to_value(&ids)?)?);
    laps.lap("text");
    // Dropping the variants' seeds is most of a second of frees. A thread
    // of its own does it, so the caller has its files without the wait.
    std::thread::spawn(move || drop(built));
    Ok(out)
}

/// Set to have the export write each phase's seconds to stderr.
const TIMINGS: &str = "ZOOTR_AP_TIMINGS";

/// The export's phases timed, to find where a slow one spends its time.
/// Silent unless [`TIMINGS`] is set.
struct Laps {
    on: bool,
    last: Instant,
}

impl Laps {
    fn start() -> Self {
        Self {
            on: std::env::var_os(TIMINGS).is_some(),
            last: Instant::now(),
        }
    }

    /// The phase that just ended, and how long it took.
    fn lap(&mut self, phase: &str) {
        if self.on {
            eprintln!("{:7.2} s  {phase}", self.last.elapsed().as_secs_f64());
        }
        self.last = Instant::now();
    }
}

/// Each start flag an option sets, and the settings that set it.
type FlagSettings = BTreeMap<String, Vec<Value>>;
/// Each item an option starts Link with, the settings and how many.
type ItemSettings = BTreeMap<String, Vec<(Value, u32)>>;

/// What each option adds to `base_seed`'s start, as the settings that set
/// it.
fn option_starts(base: &Settings, base_seed: &Seed) -> Result<(FlagSettings, ItemSettings)> {
    let mut flag_settings = FlagSettings::new();
    let mut item_settings = ItemSettings::new();
    for overlay in values()? {
        let mut s = base.clone();
        s.extend(overlay.clone());
        let start = fill::start(&NewGame::from_settings(&s, &[])?);
        let words = overlay
            .iter()
            .map(|(id, v)| json!({ "setting": word(id, v) }));
        let rule = all(words.collect());
        for f in (start.flags()).difference(base_seed.start.flags()) {
            flag_settings
                .entry(f.clone())
                .or_default()
                .push(rule.clone());
        }
        for (actor, n) in &base_seed.start.items {
            let now = start.items.get(actor).copied().unwrap_or(0);
            ensure!(now >= *n, "{overlay:?} takes {actor} from the start");
        }
        for (actor, n) in &start.items {
            let had = base_seed.start.items.get(actor).copied().unwrap_or(0);
            if *n > had {
                let given = item_settings.entry(actor.clone()).or_default();
                given.push((rule.clone(), n - had));
            }
        }
    }
    Ok((flag_settings, item_settings))
}

/// What gives each item outside a pool: a source, or a check a deal
/// leaves holding its vanilla item, each an event, in any variant. And
/// every item any of `seeds` pools.
fn givers<'s>(seeds: &[&'s Seed]) -> (BTreeMap<&'s str, Vec<String>>, BTreeSet<String>) {
    let mut givers: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let mut pooled = BTreeSet::new();
    for seed in seeds {
        for s in &seed.world.sources {
            givers.entry(&s.item).or_default().push(s.name.clone());
        }
        for (hash, item) in &seed.dealt.kept {
            givers.entry(item).or_default().push(vanilla(*hash));
        }
        pooled.extend(seed.dealt.pool.iter().cloned());
    }
    for g in givers.values_mut() {
        g.sort();
        g.dedup();
    }
    (givers, pooled)
}

/// Each line's levels with the events that give them (`rule::lined`).
fn lined(givers: &BTreeMap<&str, Vec<String>>) -> Result<Vec<rule::Line>> {
    let levels = (names::levels()?.into_iter()).map(|(line, steps)| {
        let given = |(actor, name): (&str, &str)| {
            let events = givers.get(actor).into_iter().flatten().cloned();
            [name.to_owned()].into_iter().chain(events).collect()
        };
        (line.to_owned(), steps.into_iter().map(given).collect())
    });
    Ok(levels.collect())
}

/// What the world's rows read: the base's world, what any seed reaches,
/// the names, and the variants the rows' settings pick out.
struct Ctx<'a> {
    w: &'a World,
    reach: &'a Everything,
    names: &'a Namer,
    domains: &'a [Domain],
    variants: &'a [Variant],
}

impl Ctx<'_> {
    fn era(&self, i: usize) -> Era {
        self.w.places[i].1
    }

    /// Where something is: each place it's at, any of its needs there.
    fn at<'n>(
        &self,
        rules: &mut Rules<'n>,
        spots: Vec<(usize, &'n Need)>,
    ) -> Vec<(usize, Arc<Spot>)> {
        let mut by_place: BTreeMap<usize, Vec<&Need>> = BTreeMap::new();
        let reached = spots
            .into_iter()
            .filter(|(p, _)| self.reach.places.contains(p));
        for (place, need) in reached {
            by_place.entry(place).or_default().push(need);
        }
        let spots = by_place
            .into_iter()
            .map(|(place, needs)| (place, rules.spot(needs, self.era(place))));
        spots.collect()
    }

    /// One spot per place, false ones left out.
    fn spots(&self, at: impl IntoIterator<Item = (usize, Value)>) -> Vec<Value> {
        let mut by_place: BTreeMap<usize, Vec<Value>> = BTreeMap::new();
        for (place, rule) in at {
            by_place.entry(place).or_default().push(rule);
        }
        let spots = by_place
            .into_iter()
            .map(|(place, rules)| (place, any(rules)));
        let spots = spots.filter(|(_, rule)| *rule != Value::Bool(false));
        let names = self.names;
        let spots = spots.map(|(place, rule)| json!({ "place": names.place(place), "rule": rule }));
        spots.collect()
    }

    /// Every place any seed reaches by name, and a hub per age.
    fn places(&self) -> Result<Vec<String>> {
        let mut places: Vec<String> = (self.reach.places.iter())
            .map(|i| self.names.place(*i))
            .collect();
        places.extend([Namer::hub(Era::Child), Namer::hub(Era::Adult)]);
        let mut seen = BTreeSet::new();
        if let Some(twice) = places.iter().find(|p| !seen.insert(*p)) {
            bail!("two places share the name {twice}");
        }
        Ok(places)
    }

    /// One exit per pair of places, any of the edges between them.
    fn exits(&self, rules: &mut Rules) -> Vec<Value> {
        let (names, places) = (self.names, &self.reach.places);
        let mut pairs: BTreeMap<(String, String), Vec<Value>> = BTreeMap::new();
        let edges = (self.w.edges.iter())
            .filter(|e| places.contains(&e.to) && e.from.is_none_or(|f| places.contains(&f)));
        for e in edges {
            let (from, era) = match e.from {
                Some(f) => (names.place(f), self.era(f)),
                None => (Namer::hub(self.era(e.to)), self.era(e.to)),
            };
            let rule = rules.rule(&e.need, era);
            pairs
                .entry((from, names.place(e.to)))
                .or_default()
                .push(rule);
        }
        for &i in places {
            let pair = (names.place(i), Namer::hub(self.era(i)));
            pairs.entry(pair).or_default().push(true.into());
        }
        let exits = pairs
            .into_iter()
            .map(|((from, to), rules)| (from, to, any(rules)));
        (exits.filter(|(.., rule)| *rule != Value::Bool(false)))
            .map(|(from, to, rule)| json!({ "from": from, "to": to, "rule": rule }))
            .collect()
    }

    /// The check rows and event rows, each as some seeds hold it, keyed so
    /// the seeds' copies meet.
    fn rows<'n>(
        &self,
        rules: &mut Rules<'n>,
        seeds: &[&'n Seed],
        pooled: &BTreeSet<String>,
        ids: &mut Ids,
    ) -> Result<(BTreeMap<u64, Row>, BTreeMap<String, Row>)> {
        let (reach, names) = (self.reach, self.names);
        let mut checks: BTreeMap<u64, Row> = BTreeMap::new();
        let mut events: BTreeMap<String, Row> = BTreeMap::new();
        for (n, seed) in seeds.iter().enumerate() {
            let held = (n, seeds.len());
            let mut by_hash: BTreeMap<u64, Vec<(usize, &Need)>> = BTreeMap::new();
            for l in &seed.world.locations {
                by_hash.entry(l.hash).or_default().push((l.place, &l.need));
            }
            for (hash, found) in by_hash {
                if seed.dealt.kept.contains_key(&hash) {
                    if reach.checks.contains(&hash) {
                        let (name, at) = (vanilla(hash), self.at(rules, found));
                        let row = || Ok(json!({ "name": vanilla(hash) }));
                        Row::add(&mut events, name, held, row, at)?;
                    }
                    continue;
                }
                if !seed.dealt.free.contains(&hash) {
                    continue;
                }
                let check = (seed.dealt.checks.iter().find(|c| c.hash == hash))
                    .with_context(|| format!("no check {hash}"))?;
                let row = || -> Result<Value> {
                    // What a check's holder may not give, in either form,
                    // since a row holds for both. Where the maps-compasses
                    // pick lets a copy land is the world's, from `dungeon`.
                    let mut forbid = BTreeSet::new();
                    for form in [true, false] {
                        for actor in pooled.iter().filter(|a| !allowed(check, a, form)) {
                            forbid.insert(names.item_in(actor, Some(form))?);
                            forbid.extend(names::ring_name(actor));
                        }
                    }
                    let mut row = json!({
                        "id": ids.location(hash),
                        "hash": hash.to_string(),
                        "name": names.location(hash)?,
                        "unprovable": !reach.checks.contains(&hash),
                        "forbid": forbid,
                    });
                    if is_dungeon(&check.area) {
                        row["dungeon"] = names::area(&check.area)?.into();
                    }
                    Ok(row)
                };
                let at = self.at(rules, found);
                Row::add(&mut checks, hash, held, row, at)?;
            }
            // A flag each age's map sets is one event, set at either's spots.
            let mut by_name: BTreeMap<&str, Vec<(usize, &Need)>> = BTreeMap::new();
            let sources = seed.world.sources.iter();
            for s in sources.filter(|s| reach.sources.contains(&s.name)) {
                let spots = s.places.iter().map(|&p| (p, &s.need));
                by_name.entry(&s.name).or_default().extend(spots);
            }
            for (name, spots) in by_name {
                let at = self.at(rules, spots);
                let row = || Ok(json!({ "name": name }));
                Row::add(&mut events, name.to_owned(), held, row, at)?;
            }
        }
        Ok((checks, events))
    }

    /// The settings a row or spot holds in, or none when it always does.
    fn when(&self, seeds: &[u32], what: &Value) -> Result<Option<Value>> {
        let counts = Counts {
            base: seeds[0],
            by_variant: &seeds[1..],
        };
        match steps(self.domains, self.variants, &counts).as_slice() {
            [(1, Value::Bool(true))] => Ok(None),
            [(1, rule)] => Ok(Some(rule.clone())),
            other => bail!("{what} isn't held once: {other:?}"),
        }
    }

    /// `rows` as the world writes them, each with the settings it and its
    /// spots hold in. Each row reads alone, so they're read at once.
    fn json_rows(&self, rows: Vec<Row>) -> Result<Vec<Value>> {
        let json = |row: &Row| -> Result<Value> {
            let mut value = row.value.clone();
            if let Some(w) = self.when(&row.seeds, &value)? {
                value["when"] = w;
            }
            // A spot only some seeds hold, as a check Met Zelda puts at the
            // start, holds in their settings.
            let mut at = Vec::new();
            for ((place, _), (rule, seeds)) in &row.at {
                let when = match *seeds == row.seeds {
                    true => None,
                    false => self.when(seeds, rule)?,
                };
                let rule = match when {
                    Some(w) => all(vec![w, rule.clone()]),
                    None => rule.clone(),
                };
                at.push((*place, rule));
            }
            value["at"] = self.spots(at).into();
            Ok(value)
        };
        par_map(&rows, json).into_iter().collect()
    }
}

/// A row of the export as the seeds hold it: how many of the seeds, in
/// order (the base first), hold it, the first one's copy less where it
/// is, and each spot (place and rule, by the rule's text) with the seeds
/// holding it.
struct Row {
    seeds: Vec<u32>,
    value: Value,
    at: BTreeMap<(usize, Arc<str>), (Value, Vec<u32>)>,
}

impl Row {
    /// Notes that seed `n` of `seeds` holds the row under `key`, at `at`.
    /// The first seed to hold it writes it, with `value`: a row is read
    /// from its key and what every seed shares, so each would write the
    /// same.
    fn add<K: Ord>(
        rows: &mut BTreeMap<K, Row>,
        key: K,
        (n, seeds): (usize, usize),
        value: impl FnOnce() -> Result<Value>,
        at: Vec<(usize, Arc<Spot>)>,
    ) -> Result<()> {
        let row = match rows.entry(key) {
            Entry::Occupied(row) => row.into_mut(),
            Entry::Vacant(new) => new.insert(Row {
                seeds: vec![0; seeds],
                value: value()?,
                at: BTreeMap::new(),
            }),
        };
        row.seeds[n] += 1;
        for (place, spot) in at {
            let held = (row.at.entry((place, spot.text.clone())))
                .or_insert_with(|| (spot.rule.clone(), vec![0; seeds]));
            held.1[n] += 1;
        }
        Ok(())
    }
}

/// Whether two worlds' edges have the same ends and read the same.
fn same_edges(a: &World, b: &World) -> bool {
    let same = |(a, b): (&Edge, &Edge)| {
        // Equal needs read the same, which saves writing most of them out.
        (a.from, a.to) == (b.from, b.to)
            && (a.need == b.need || a.need.to_string() == b.need.to_string())
    };
    a.edges.len() == b.edges.len() && a.edges.iter().zip(&b.edges).all(same)
}

/// The event a check the deal leaves vanilla stands for.
fn vanilla(hash: u64) -> String {
    format!("vanilla-{hash}")
}

/// The base seed and each variant's. Each builds on its own, so they
/// build at once. A variant may not change the base's places or edges,
/// so only the base keeps its edges: the export holds every seed, and
/// the edges are most of one.
fn built(dump: &Dump, base: &Settings, variants: &[Variant]) -> Result<(Seed, Vec<Seed>)> {
    let base_seed = Seed::build_in(dump, base, &open())?;
    let w = &base_seed.world;
    let built = par_map(variants, |v| {
        let mut seed = Seed::build_in(dump, &v.settings(), &open())?;
        let same = seed.world.places == w.places && same_edges(&seed.world, w);
        ensure!(same, "{:?} changes the world's places or edges", v.overlay);
        seed.world.edges = Vec::new();
        Ok(seed)
    });
    Ok((base_seed, built.into_iter().collect::<Result<_>>()?))
}

/// Every check the world has a location for: each one any of its seeds
/// shuffles. Only their deals, which need no logic.
pub fn checks(romfs: &Romfs) -> Result<Vec<ItemCheck>> {
    let dump = Dump::new(romfs)?;
    let settings: Vec<Settings> = std::iter::once(base())
        .chain(variants()?.iter().map(Variant::settings))
        .collect();
    let dealt = par_map(&settings, |s| dump.deal(s)).into_iter();
    Ok(unique_free(
        &dealt
            .collect::<Result<Vec<_>>>()?
            .iter()
            .collect::<Vec<_>>(),
    ))
}

/// Each check any of the deals `dealt` shuffles, once.
fn unique_free(dealt: &[&Dealt]) -> Vec<ItemCheck> {
    let mut seen = BTreeSet::new();
    let free = (dealt.iter()).flat_map(|d| d.checks.iter().filter(|c| d.free.contains(&c.hash)));
    free.filter(|c| seen.insert(c.hash)).cloned().collect()
}

fn pretty(value: &Value) -> Result<String> {
    Ok(serde_json::to_string_pretty(value)? + "\n")
}

/// Each map and compass copy's name, with its dungeon's: where the
/// maps-compasses pick lets it land.
fn copies(names: &Namer) -> Result<BTreeMap<&'static str, &'static str>> {
    (crate::map_copies::copies())
        .map(|copy| {
            let dungeon = crate::map_copies::dungeon(&copy).context("a copy has a dungeon")?;
            Ok((names.item(&copy)?, names::area(dungeon)?))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::sync::OnceLock;

    use super::*;
    use crate::ap::when::{count, holds};
    use crate::settings::{ICE_TRAPS, PROGRESSIVE};

    /// The export of the committed ids, made once for every test.
    fn exported(romfs: &Romfs) -> &'static BTreeMap<&'static str, String> {
        static EXPORT: OnceLock<BTreeMap<&'static str, String>> = OnceLock::new();
        EXPORT.get_or_init(|| {
            let ids = std::fs::read_to_string(super::super::data_dir().join("ids.json")).unwrap();
            export(romfs, &ids).unwrap()
        })
    }

    /// The export's world, expanded, and its pool, read once for every case.
    fn read(romfs: &Romfs) -> &'static (Value, Value) {
        static READ: OnceLock<(Value, Value)> = OnceLock::new();
        READ.get_or_init(|| {
            let files = exported(romfs);
            let world = shrink::expand(&serde_json::from_str(&files["world.json"]).unwrap());
            (world, serde_json::from_str(&files["pool.json"]).unwrap())
        })
    }

    /// The export's rows kept for `settings` against a seed built with
    /// them: the same checks, events and pool, and one item a check.
    fn rows_match(dump: &Dump, settings: &Settings) -> std::result::Result<(), String> {
        let romfs = dump.romfs();
        let (world, pool) = read(romfs);
        // Every offered option's value, as the world reads them.
        let mut options = Settings::new();
        for d in domains().unwrap() {
            let value = settings.get(&d.id).unwrap_or(&d.values[0]).clone();
            options.insert(d.id, value);
        }
        let kept = |r: &&Value| r.get("when").is_none_or(|w| holds(w, &options));
        let rows = |key: &str| -> Vec<&Value> {
            world[key].as_array().unwrap().iter().filter(kept).collect()
        };
        let seed = Seed::build_in(dump, settings, &Default::default()).unwrap();
        let mut want = BTreeSet::new();
        let mut events = BTreeSet::new();
        for l in &seed.world.locations {
            match () {
                _ if seed.dealt.free.contains(&l.hash) => want.insert(l.hash.to_string()),
                _ if seed.dealt.kept.contains_key(&l.hash) => events.insert(vanilla(l.hash)),
                _ => false,
            };
        }
        let got: BTreeSet<String> = rows("checks")
            .iter()
            .map(|c| c["hash"].as_str().unwrap().to_owned())
            .collect();
        let mut wrong = Vec::new();
        if got != want {
            let extra: Vec<_> = got.difference(&want).collect();
            let missing: Vec<_> = want.difference(&got).collect();
            wrong.push(format!("checks: extra {extra:?}, missing {missing:?}"));
        }
        // Every event the seed has is a row; the export leaves out what no
        // seed reaches.
        let names: BTreeSet<String> = rows("events")
            .iter()
            .map(|e| e["name"].as_str().unwrap().to_owned())
            .collect();
        events.extend(seed.world.sources.iter().map(|s| s.name.clone()));
        let stray: Vec<_> = names
            .iter()
            .filter(|n| *n != VICTORY && !events.contains(*n))
            .collect();
        if !stray.is_empty() {
            wrong.push(format!("events the seed hasn't: {stray:?}"));
        }
        let mut want_pool: BTreeMap<String, u64> = BTreeMap::new();
        for a in &seed.dealt.pool {
            let new_game = &seed.dealt.new_game;
            let name = names::dealt(a, new_game.progressive, &new_game.key_modes()).unwrap();
            *want_pool.entry(name.to_owned()).or_default() += 1;
        }
        // Each row with its count read as the sum it is.
        let held: Vec<Value> = (pool["rows"].as_array().unwrap().iter())
            .map(|r| {
                let mut r = r.clone();
                r["count"] = count(&r, &options).into();
                r
            })
            .filter(|r| r["count"] != 0)
            .collect();
        let held: Vec<&Value> = held.iter().collect();
        let junk: Vec<&str> = (pool["junk"].as_array().unwrap().iter())
            .map(|j| j.as_str().unwrap())
            .collect();
        let (mut got_pool, trappable) = traded(&held, &junk);
        if seed.dealt.new_game.progressive {
            got_pool = lined(got_pool, &pool["levels"]);
        }
        // The world's traps, from the share the export writes for the
        // seed's Ice Traps.
        let value = options
            .get(ICE_TRAPS)
            .and_then(Value::as_str)
            .unwrap_or("off");
        let share = &pool["shares"][value];
        let (n, d) = (share[0].as_u64().unwrap(), share[1].as_u64().unwrap());
        let traps = (trappable * n).div_ceil(d);
        let want = seed.traps(romfs) as u64;
        if traps != want {
            wrong.push(format!("{traps} traps, the app's seed {want}"));
        }
        if got_pool != want_pool {
            let keys: BTreeSet<&String> = got_pool.keys().chain(want_pool.keys()).collect();
            let off: Vec<_> = (keys.into_iter())
                .filter(|k| got_pool.get(*k) != want_pool.get(*k))
                .map(|k| format!("{k}: {:?} != {:?}", got_pool.get(k), want_pool.get(k)))
                .collect();
            wrong.push(format!("pool (rows != seed): {}", off.join(", ")));
        }
        if got_pool.values().sum::<u64>() != got.len() as u64 {
            wrong.push(format!(
                "{} items for {} checks",
                got_pool.values().sum::<u64>(),
                got.len()
            ));
        }
        match wrong.is_empty() {
            true => Ok(()),
            false => Err(wrong.join("; ")),
        }
    }

    /// The pool `rows` hold, each added item traded in for the cheapest
    /// of `junk` left among the rows the trade may take, as the world does
    /// it.
    /// And how many items a trap may take are left after the trade.
    fn traded(rows: &[&Value], junk: &[&str]) -> (BTreeMap<String, u64>, u64) {
        let mut pool: BTreeMap<String, u64> = BTreeMap::new();
        let mut takeable: BTreeMap<&str, u64> = BTreeMap::new();
        let mut trappable = 0;
        let mut trappable_junk = BTreeSet::new();
        let mut added = Vec::new();
        for r in rows {
            let (item, count) = (r["item"].as_str().unwrap(), r["count"].as_u64().unwrap());
            match r.get("added").is_some() {
                true => added.extend((0..count).map(|_| item)),
                false => *pool.entry(item.to_owned()).or_default() += count,
            }
            if r.get("junk").is_some() {
                *takeable.entry(item).or_default() += count;
            }
            if r.get("trappable").is_some() {
                trappable += count;
                if r.get("junk").is_some() {
                    trappable_junk.insert(item);
                }
            }
        }
        for item in added {
            let rupee = junk
                .iter()
                .find(|j| takeable.get(**j).is_some_and(|n| *n > 0));
            if let Some(rupee) = rupee {
                *takeable.get_mut(*rupee).unwrap() -= 1;
                *pool.get_mut(*rupee).unwrap() -= 1;
                trappable -= u64::from(trappable_junk.contains(rupee));
                *pool.entry(item.to_owned()).or_default() += 1;
            }
        }
        pool.retain(|_, n| *n > 0);
        (pool, trappable)
    }

    /// `pool` with each line's levels named by the line, as the world
    /// names them with progressive items on.
    fn lined(pool: BTreeMap<String, u64>, levels: &Value) -> BTreeMap<String, u64> {
        let line = |item: &str| {
            let mut lines = levels.as_object().unwrap().iter();
            let found = lines.find(|(_, levels)| {
                levels
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|l| l["names"][0] == item)
            });
            found.map(|(line, _)| line.clone())
        };
        let mut out = BTreeMap::new();
        for (item, n) in pool {
            *out.entry(line(&item).unwrap_or(item)).or_default() += n;
        }
        out
    }

    /// Each case's seed fills on its own, so the cases run in parallel.
    fn assert_rows_match(romfs: &Romfs, cases: impl IntoIterator<Item = Settings>) {
        let cases: Vec<Settings> = cases.into_iter().collect();
        // One read of the game for every case: each case's seed is large
        // enough, and a core's worth build at once.
        let dump = Dump::new(romfs).unwrap();
        let wrong: Vec<String> = par_map(&cases, |settings| {
            rows_match(&dump, settings).err().map(|e| {
                let mine: Vec<_> = (settings.iter())
                    .filter(|(k, v)| base().get(*k) != Some(v))
                    .collect();
                format!("{mine:?}: {e}")
            })
        })
        .into_iter()
        .flatten()
        .collect();
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn each_variant_keeps_its_own_seeds_rows() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let variants = variants().unwrap();
        let cases = std::iter::once(base()).chain(variants.iter().map(Variant::settings));
        assert_rows_match(&romfs, cases);
    }

    /// Every option at its last value at once: the rows add up across
    /// options no variant combines.
    #[test]
    fn every_option_at_once_keeps_its_seeds_rows() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut settings = base();
        for d in domains().unwrap() {
            settings.insert(d.id, d.values.last().unwrap().clone());
        }
        // And with progressive items the other way, whose names each
        // option's rows hold in one form.
        let mut flipped = settings.clone();
        let on = settings.get(PROGRESSIVE).and_then(Value::as_bool) == Some(true);
        flipped.insert(PROGRESSIVE.into(), Value::Bool(!on));
        assert_rows_match(&romfs, [settings, flipped]);
    }

    /// Each pair of options at each pair of other values. About 2,900 CPU
    /// seconds and growing with the square of the options, so it runs once
    /// a day, in the dump runner's slow tier (`dump-suite.sh daily`). Run
    /// it locally with `ZOOTR_NIGHTLY=1`.
    #[test]
    fn each_pair_of_options_keeps_its_seeds_rows() {
        if std::env::var_os("ZOOTR_NIGHTLY").is_none() {
            return;
        }
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let domains = domains().unwrap();
        let mut cases = Vec::new();
        for (i, a) in domains.iter().enumerate() {
            for b in &domains[i + 1..] {
                for va in &a.values[1..] {
                    for vb in &b.values[1..] {
                        let mut s = base();
                        s.insert(a.id.clone(), va.clone());
                        s.insert(b.id.clone(), vb.clone());
                        cases.push(s);
                    }
                }
            }
        }
        assert_rows_match(&romfs, cases);
    }

    /// Every `items` rule in `rule`.
    fn items(rule: &Value, out: &mut Vec<Value>) {
        match rule {
            Value::Object(o) if o.contains_key("items") => out.push(rule.clone()),
            Value::Object(o) => o.values().for_each(|v| items(v, out)),
            Value::Array(a) => a.iter().for_each(|v| items(v, out)),
            _ => {}
        }
    }

    #[test]
    fn every_progressive_fork_collapses_to_its_off_form() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        // A rule the world can't rebuild from its off form keeps both forms
        // (`Rules::collapse`): correct, but a sign `rule::lined` and
        // `rules::item` have drifted apart, and the world grows with it.
        let world = &exported(&romfs)["world.json"];
        let off = crate::settings::value_word(PROGRESSIVE, "off");
        assert!(
            !world.contains(&format!("\"{off}\"")),
            "a rule kept both progressive forms"
        );
        let world: Value = serde_json::from_str(world).unwrap();
        let mut rules = Vec::new();
        items(&world, &mut rules);
        let longshot = json!({ "items": ["Longshot"], "count": 1 });
        assert!(
            rules.contains(&longshot)
                && !rules
                    .iter()
                    .any(|r| r["items"][0] == "Progressive Hookshot")
        );
    }

    /// The first internal id in `text`: two capitalised parts joined by `_`.
    fn internal_id(text: &str) -> Option<&str> {
        text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .find(|w| {
                w.split_once('_').is_some_and(|(a, b)| {
                    a.starts_with(|c: char| c.is_ascii_uppercase())
                        && b.starts_with(|c: char| c.is_ascii_uppercase())
                })
            })
    }

    /// A fresh export, which takes minutes, so a PR checks only the
    /// committed one below: the whole suite runs this after a merge.
    #[test]
    fn the_export_spells_no_internal_id() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for (name, text) in exported(&romfs) {
            assert_eq!(internal_id(text), None, "{name}");
        }
    }

    /// The committed export, what the repo publishes. No dump needed.
    #[test]
    fn the_committed_export_spells_no_internal_id() {
        let dir = super::super::data_dir();
        let mut read = 0;
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "json") {
                let text = std::fs::read_to_string(&path).unwrap();
                assert_eq!(internal_id(&text), None, "{}", path.display());
                read += 1;
            }
        }
        assert!(read > 0, "no export in {}", dir.display());
    }

    /// A place the export has no name for goes by a hash, `place-1a2b3c4d`.
    #[test]
    fn the_committed_world_names_every_place() {
        let text = std::fs::read_to_string(super::super::data_dir().join("world.json")).unwrap();
        assert!(
            !text.contains("\"place-"),
            "a place has only a hash for a name"
        );
    }

    #[test]
    fn an_internal_id_is_found_and_a_name_is_not() {
        let id = format!("{}_{}", "Item", "Fake");
        assert_eq!(
            internal_id(&format!("{{\"a\": \"{id}\"}}")),
            Some(id.as_str())
        );
        for fine in [
            "Item_lower",
            "lower_Upper",
            "Deku Tree",
            "dungeon_map",
            "Item_",
        ] {
            assert_eq!(internal_id(fine), None, "{fine}");
        }
    }
}
