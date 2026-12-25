//! The world graph, pool and options as the `znx` world loads them, with
//! abilities inlined, eras resolved per place and start flags folded in.

mod namer;
mod options;
mod pool;
mod rows;
mod shrink;

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
use std::time::Instant;

use anyhow::{Context, Result, bail, ensure};
use oot_api::Check;
use ounce_formats::par_map;
use ounce_romfs::Romfs;
use serde_json::{Value, json};

use super::deal::{Dealt, base};
use super::golden::{self, Sheet};
use super::rule::{self, Rules, Spot, all, any};
use super::seed::{
    Dump, Everything, Seed, domains, door_cases, every_door, mixes, open, paired, values, variants,
};
use super::when::{Counts, Domain, Variant, steps, word};
use super::{JOINT, ids::Ids, names};
pub(super) use namer::Namer;
#[cfg(test)]
pub(crate) use pool::Class;
use zootr_edits::narrowing::{allowed, is_dungeon};
use zootr_game::checks::ItemCheck;
use zootr_game::known::ItemName;
use zootr_game::world::Era;
use zootr_ids::settings::{Id, Setting, Settings};
use zootr_logic::entrances::{Shuffle, Table};
use zootr_logic::logic::{Edge, World, held};
use zootr_logic::rules::{Have, Need};
use zootr_seed::boss_rewards;

mod doors;
mod spawns;
use rows::Ctx;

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
    let table = Table::read(romfs)?;
    let (base_seed, built) = built(&dump, &base, &variants, &doors::moved(&table)?)?;
    let slots = zootr_edits::shops::slots(romfs)?;
    laps.lap("each option's seed");
    // The base first, then each variant's seed.
    let seeds: Vec<&Seed> = std::iter::once(&base_seed).chain(&built).collect();
    // The same, each with its settings set rather than left as words.
    let settings: Vec<Settings> = std::iter::once(base.clone())
        .chain(variants.iter().map(Variant::settings))
        .collect();
    let mixes = mixes()?;
    // Only what each reaches is kept: a seed is large, so each drops as
    // soon as it's read. The golden builds them again below. The seed
    // that moves every door reaches what a door the world rolls might,
    // and the mixes what only options together open: the child's silver
    // rocks take Rocks and his gauntlets both.
    let reached: Vec<Settings> = (settings.iter().chain(&mixes).cloned())
        .chain([every_door()])
        .collect();
    let reach = Everything::union(
        par_map(&reached, |s| {
            Ok(Seed::build_in(&dump, s, &Default::default())?.everything())
        })
        .into_iter()
        .collect::<Result<Vec<_>>>()?,
    );
    laps.lap("what each seed reaches");
    let mut ids: Ids = serde_json::from_str(ids)?;
    let names = Namer::new(romfs, &seeds)?;
    let w = &base_seed.world;
    let (flag_settings, item_settings, start) = option_starts(&base, &base_seed)?;
    let (givers, pooled) = givers(&seeds);
    let levels = lined(&givers)?;
    laps.lap("names and starts");
    let mut rules = Rules {
        start: &start,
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
    // A moved door's edges are the door table's, which the world places,
    // and so are Return to Start's to each age's spawn.
    let moved = doors::moved(&table)?;
    let own: BTreeSet<usize> = (w.vias.iter())
        .filter(|v| moved.contains(&v.door))
        .map(|v| v.edge)
        .chain(w.starts.returns.iter().map(|&(_, e)| e))
        .collect();
    // What a seed that moves doors adds, under the settings that pick it.
    let mut added = Vec::new();
    for (seed, v) in built.iter().zip(&variants) {
        if Shuffle::of(&seed.dealt.new_game).any() {
            let when = picked(&v.key);
            let edges = added_edges(w, &seed.world, &moved).context("checked as built")?;
            added.extend(edges.into_iter().map(|e| (e, when.clone())));
        }
    }
    let exits = cx.exits(&mut rules, &own, &added);
    // The world rolls the doors, and no option seed moves them all.
    let shuffled = Seed::build_in(&dump, &every_door(), &open())?;
    let edges = added_edges(w, &shuffled.world, &moved).context("every door moved")?;
    ensure!(
        edges.is_empty(),
        "moving every door adds {} edges past the doors' own",
        edges.len()
    );
    let doors = doors::doors(&cx, &mut rules, &table, w, &shuffled.world)?;
    let (checks, events) = cx.rows(&mut rules, &seeds, &pooled, &mut ids)?;
    let goal = cx.at(
        &mut rules,
        w.goal.iter().map(|(p, need)| (*p, need)).collect(),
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
    // Where a variant starts Link at another age (Starting Age), that age
    // under the settings that pick it; the world takes the first that
    // holds, else `age`.
    let age = base_seed.dealt.new_game.age;
    let mut ages: Vec<Value> = Vec::new();
    for (seed, v) in built.iter().zip(&variants) {
        if seed.dealt.new_game.age != age {
            let age = seed.dealt.new_game.age.to_string();
            let start = json!({ "age": age, "when": picked(&v.key) });
            if !ages.contains(&start) {
                ages.push(start);
            }
        }
    }
    let mut world = json!({
        "age": age.to_string(),
        "ages": ages,
        "opening": namer::OPENING,
        "spawns": spawns::table(&cx, &dump.spawns, w)?,
        "places": places,
        "exits": exits,
        "doors": doors,
        "checks": checks,
        "events": events,
        "goal": VICTORY,
        "copies": copies(&names)?,
        "rewards": rewards(&names)?,
        // Each priced check's sale, which each player's world rolls.
        "priced": super::priced::table(&slots, &seeds),
        // What each dedicated hint asks the multiworld where it waits.
        "dedicated": names::asked()?,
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
    let in_group = |g: &[Setting], id| matches!(id, Id::Setting(id) if g.contains(&id));
    let joint =
        |v: &Variant| (JOINT.iter()).any(|g| v.overlay.known().all(|(id, _)| in_group(g, id)));
    let checked: Vec<Settings> = std::iter::once(base.clone())
        .chain(
            (variants.iter())
                .filter(|v| !joint(v) || paired.contains(&v.overlay))
                .map(Variant::settings),
        )
        .chain(door_cases())
        .map(|s| played(&s))
        .collect();
    // It pairs Progressive Items on with each other case's options too:
    // the base holds it off, and so would every case but the joint
    // group's.
    let on = |s: &Settings| s.clone().with(Setting::ProgressiveItems, true);
    let twins: Vec<Settings> = checked
        .iter()
        .map(&on)
        .filter(|t| !checked.contains(t))
        .collect();
    // Then mixes of them all, marked: the world's tests build a class for
    // each joint group's combination the other cases hold.
    let mixes: Vec<Settings> = mixes.iter().map(played).collect();
    let mixed = checked.len() + twins.len();
    // Each case's rows as its seed is built, so no more than a core's worth
    // of seeds is ever held.
    let cases: Vec<(usize, &Settings)> = (checked.iter().chain(&twins).chain(&mixes))
        .enumerate()
        .collect();
    let sheet = Sheet {
        dump: &dump,
        ids: &ids,
        item_ids: (items.iter())
            .filter_map(|i| Some((i["name"].as_str()?, i["id"].as_u64()?)))
            .collect(),
        slots: &slots,
    };
    // The app's fill and the world roll the starts again until they beat
    // the seed with room to begin, and a case's seed does too: past its
    // first try, each takes a seed no other case's first try does.
    let golden_cases = par_map(&cases, |&(n, s)| {
        for k in 0..golden::TRIES {
            let seed = (n + k * cases.len()) as u64;
            let (seed, rolled) =
                Seed::rolled_in(&dump, s, seed).with_context(|| format!("case {n}"))?;
            let mut case = sheet.case(n, s, &seed, &rolled)?;
            if n >= mixed {
                case["mixed"] = true.into();
            }
            if rolled.spawns.is_none() || golden::playable(&case) {
                return Ok(case);
            }
        }
        bail!(
            "case {n}: no starts beat its seed in {} tries",
            golden::TRIES
        )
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
    out.insert("golden.json", golden::write(&golden_cases)?);
    out.insert("ids.json", pretty(&serde_json::to_value(&ids)?)?);
    laps.lap("text");
    // Dropping the variants' seeds is most of a second of frees. A thread
    // of its own does it, so the caller has its files without the wait.
    std::thread::spawn(move || drop(built));
    Ok(out)
}

/// `settings` as a slot's seed plays them: with the presets that follow an
/// option, then what the world's picks force over them.
fn played(settings: &Settings) -> Settings {
    let mut out = settings.clone();
    super::follow(&mut out);
    super::ap_forced(&out)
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

/// The rule that every setting in `settings` has its value there.
fn picked(settings: &Settings) -> Value {
    let words = (settings.known()).map(|(id, value)| json!({ "setting": word(id, value) }));
    all(words.collect())
}

/// Each start flag an option sets, and the settings that set it.
type FlagSettings = BTreeMap<String, Vec<Value>>;
/// Each item an option starts Link with, the settings and how many.
type ItemSettings = BTreeMap<String, Vec<(Value, u32)>>;

/// What each option adds to `base_seed`'s start, as the settings that set
/// it, and the start every option keeps. An item the base starts with
/// that an option takes away (the Power Bracelet, which shuffle-lift pools
/// instead) leaves that start: the base's own values for the option's
/// settings give it, as an option would.
fn option_starts(base: &Settings, base_seed: &Seed) -> Result<(FlagSettings, ItemSettings, Have)> {
    let mut flag_settings = FlagSettings::new();
    let mut item_settings = ItemSettings::new();
    let mut kept = base_seed.start.clone();
    // Each base item an option takes, and the rules it's held under.
    let mut taken: BTreeMap<String, (u32, Vec<Value>)> = BTreeMap::new();
    for overlay in values()? {
        let mut s = base.clone();
        s.lay(overlay.clone());
        let start = held::start(&zootr_edits::start_edits::new_game(&s)?);
        let rule = picked(&overlay);
        for f in (start.flags()).difference(base_seed.start.flags()) {
            flag_settings
                .entry(f.clone())
                .or_default()
                .push(rule.clone());
        }
        for (actor, n) in &base_seed.start.items {
            let now = start.items.get(actor).copied().unwrap_or(0);
            if now < *n {
                ensure!(now == 0, "{overlay:?} takes some of {actor} from the start");
                let unless = (overlay.known())
                    .map(|(id, _)| {
                        let was = base
                            .get(id)
                            .with_context(|| format!("{id} has no base value"))?;
                        Ok(json!({ "setting": word(id, was) }))
                    })
                    .collect::<Result<_>>()?;
                let held = taken.entry(actor.clone()).or_insert((*n, Vec::new()));
                held.1.push(any(unless));
            }
        }
        for (actor, n) in &start.items {
            let had = base_seed.start.items.get(actor).copied().unwrap_or(0);
            if *n > had {
                let given = item_settings.entry(actor.clone()).or_default();
                given.push((rule.clone(), n - had));
            }
        }
    }
    for (actor, (n, held)) in taken {
        kept.items.remove(&actor);
        let given = item_settings.entry(actor).or_default();
        given.push((all(held), n));
    }
    Ok((flag_settings, item_settings, kept))
}

/// What gives each item outside a pool: a source, or a check a deal
/// leaves holding its vanilla item, each an event, in any variant. And
/// every item any of `seeds` pools.
fn givers<'s>(seeds: &[&'s Seed]) -> (BTreeMap<&'s str, Vec<String>>, BTreeSet<ItemName>) {
    let mut givers: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let mut pooled = BTreeSet::new();
    for seed in seeds {
        for s in &seed.world.sources {
            givers.entry(&s.item).or_default().push(s.name.clone());
        }
        for (hash, item) in &seed.dealt.kept {
            givers.entry(item).or_default().push(vanilla(*hash));
        }
        pooled.extend(seed.dealt.pool.iter().copied());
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
        let given = |(actor, name): (&ItemName, &str)| {
            let events = givers.get(actor.get()).into_iter().flatten().cloned();
            [name.to_owned()].into_iter().chain(events).collect()
        };
        (line.to_owned(), steps.into_iter().map(given).collect())
    });
    Ok(levels.collect())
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

/// The edges of `w` but for those `moved`'s doors make, which the world
/// places itself, each as it reads.
fn kept_edges(w: &World, moved: &[usize]) -> BTreeMap<String, Edge> {
    let gone: BTreeSet<usize> = (w.vias.iter())
        .filter(|v| moved.contains(&v.door))
        .map(|v| v.edge)
        .collect();
    (w.edges.iter().enumerate())
        .filter(|(i, _)| !gone.contains(i))
        .map(|(_, e)| (format!("{:?} {} {}", e.from, e.to, e.need), e.clone()))
        .collect()
}

/// The edges a seed that moves doors adds beside `base`'s, past those its
/// moved doors make: a door left where it is may lead an age its map
/// lacks where its target's map has it. None when it changes or drops one.
fn added_edges(base: &World, doors: &World, moved: &[usize]) -> Option<Vec<Edge>> {
    let (base, doors) = (kept_edges(base, moved), kept_edges(doors, moved));
    (base.keys().all(|k| doors.contains_key(k))).then(|| {
        (doors.into_iter())
            .filter(|(k, _)| !base.contains_key(k))
            .map(|(_, e)| e)
            .collect()
    })
}

/// The event a check the deal leaves vanilla stands for.
fn vanilla(hash: u64) -> String {
    format!("vanilla-{hash}")
}

/// The base seed and each variant's. Each builds on its own, so they
/// build at once. A variant may not change the base's places or edges,
/// but for the edges of the doors in `moved`, so only the base and a seed
/// that moves doors keep their edges: the export holds every seed, and
/// the edges are most of one.
fn built(
    dump: &Dump,
    base: &Settings,
    variants: &[Variant],
    moved: &[usize],
) -> Result<(Seed, Vec<Seed>)> {
    let base_seed = Seed::build_in(dump, base, &open())?;
    let w = &base_seed.world;
    let built = par_map(variants, |v| {
        let mut seed = Seed::build_in(dump, &v.settings(), &open())?;
        let doors = Shuffle::of(&seed.dealt.new_game).any();
        let same = seed.world.places == w.places
            && match doors {
                true => added_edges(w, &seed.world, moved).is_some(),
                false => same_edges(&seed.world, w),
            };
        ensure!(same, "{:?} changes the world's places or edges", v.overlay);
        if !doors {
            seed.world.edges = Vec::new();
        }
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
    (zootr_content::map_copies::copies())
        .map(|copy| {
            let dungeon =
                zootr_content::map_copies::dungeon(&copy).context("a copy has a dungeon")?;
            Ok((names.item(&copy)?, zootr_ids::areas::area(&dungeon.area())?))
        })
        .collect()
}

/// The nine dungeon rewards by name, the nine checks that give them with
/// the ninth of them (Rauru's), and Link's Pocket with the rewards each of
/// its picks takes: what the world places ahead of AP's fill.
fn rewards(names: &Namer) -> Result<Value> {
    let named = |takes: &dyn Fn(&ItemName) -> bool| -> Result<Vec<&'static str>> {
        let items = boss_rewards::items().filter(|i| takes(i));
        items.map(|i| names.item(i)).collect()
    };
    let givers: Vec<&str> = (boss_rewards::givers())
        .map(|g| names.location(g.hash()))
        .collect::<Result<_>>()?;
    let picks: BTreeMap<&str, Vec<&str>> = boss_rewards::POCKET_PICKS
        .iter()
        .map(|(pick, takes)| Ok((pick.word(), named(takes)?)))
        .collect::<Result<_>>()?;
    Ok(json!({
        "items": named(&|_| true)?,
        "givers": givers,
        "ninth": names.location(boss_rewards::NINTH.hash())?,
        "pocket": names.location(Check::LinksPocket.hash())?,
        "picks": picks,
    }))
}

#[cfg(test)]
mod tests {
    use std::sync::OnceLock;

    use zootr_ids::settings::At;

    use super::*;

    /// The export of the committed ids, made once for every test.
    fn exported(romfs: &Romfs) -> &'static BTreeMap<&'static str, String> {
        static EXPORT: OnceLock<BTreeMap<&'static str, String>> = OnceLock::new();
        EXPORT.get_or_init(|| {
            let ids = std::fs::read_to_string(super::super::data_dir().join("ids.json")).unwrap();
            export(romfs, &ids).unwrap()
        })
    }

    /// A renamed item would drop out of the list without a word. One a rule
    /// asks for is progression instead.
    #[test]
    fn every_useful_item_is_one_of_the_world_s() {
        let items = std::fs::read(crate::data_dir().join("items.json")).unwrap();
        let items: Vec<Value> = serde_json::from_slice(&items).unwrap();
        for name in USEFUL {
            let item = items.iter().find(|i| i["name"] == *name);
            let class = item.and_then(|i| i["class"].as_str());
            assert!(matches!(class, Some("useful" | "progression")), "{name}");
        }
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
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        // A rule the world can't rebuild from its off form keeps both forms
        // (`Rules::collapse`): correct, but a sign `rule::lined` and
        // `rules::item` have drifted apart, and the world grows with it.
        let world = &exported(&romfs)["world.json"];
        let off = At::Off(Setting::ProgressiveItems).word();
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
        let Some(romfs) = zootr_game::game::dev_dump() else {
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

    /// Every check the export deals has a name, and every name is a dealt
    /// check (or a silver rupee spot, or a check that stays vanilla) starting
    /// with its area's prefix.
    #[test]
    fn names_and_dealt_checks_match_one_to_one() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let mut names = zootr_logic::check_names::all().clone();
        let checks = checks(&romfs).unwrap();
        let mut areas: BTreeMap<u64, &str> = (checks.iter())
            .map(|c| (c.hash, zootr_ids::areas::area(&c.area).unwrap()))
            .collect();
        // The silver rupee spots are named, but Archipelago holds the
        // setting that deals them, so its export has none.
        for (map, _, spot) in zootr_logic::holders::silver::spots(&romfs).unwrap() {
            areas.insert(
                spot,
                zootr_ids::areas::area(&zootr_logic::entrances::shared_area(map)).unwrap(),
            );
        }
        // A check that keeps its item on every seed is named, but never
        // dealt: Bonooru's song (EIE row 26).
        for c in zootr_logic::holders::roster::all(&romfs).unwrap() {
            if zootr_edits::narrowing::stays_vanilla(&c) {
                areas.insert(c.hash, zootr_ids::areas::area(&c.area).unwrap());
            }
        }
        let mut wrong: Vec<String> = (checks.iter())
            .filter(|c| !names.contains_key(&c.hash))
            .map(|c| format!("{} in {} has no name", c.hash, c.area))
            .collect();
        // Link's Pocket is in no area, so its name has no prefix.
        names.remove(&oot_api::Check::LinksPocket.hash());
        for (hash, name) in &names {
            match areas.get(hash) {
                None => wrong.push(format!("{hash} ({name}) isn't a dealt check")),
                Some(area) => {
                    let prefixes = zootr_logic::check_names::prefixes(area)
                        .unwrap_or_else(|| panic!("no prefix for {area}"));
                    if !prefixes.iter().any(|p| name.starts_with(&format!("{p} "))) {
                        wrong.push(format!(
                            "{name} doesn't start with {}",
                            prefixes.join(" or ")
                        ));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
