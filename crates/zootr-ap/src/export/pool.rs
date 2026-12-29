//! The export's pool: each item's count in each seed, the items with
//! their ids and classes, and `pool.json`.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::par_map;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{Ctx, USEFUL};
use crate::ids::Ids;
use crate::names;
use crate::rule;
use crate::seed::Seed;
use crate::when::{Counts, steps, sums};
use zootr_content::{filler, hunt::piece::PIECE, ice_traps};
use zootr_edits::pool;
use zootr_game::checks::Filler;
use zootr_game::known::{ItemName, item};
use zootr_game::worded::Worded;
use zootr_ids::living::{self, IDLE};
use zootr_ids::packs::{self, AMMO};
use zootr_ids::progressive::Lines;
use zootr_ids::settings::{
    Archipelago, Brings, FILLERS, Hunt, IceTraps, NewGame, Setting, Settings, Sizes, def,
};
use zootr_logic::holders::silver;
use zootr_logic::keys::{self, KeyModes};
use zootr_seed::ap_seed::options::archipelago;

/// How much an item asks of the world's fill, least first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Class {
    Filler,
    Trap,
    Useful,
    Progression,
}

/// Items a release shipped that no pool deals any more, with their class
/// then. Each keeps its id and name (`ap::released`), so players' YAMLs
/// naming it still load. Weird Egg ✅ holds the cucco now (`gifts::egg`).
const RETIRED: [(&ItemName, Class); 1] = [(item::WEIRD_EGG, Class::Progression)];

/// Items a setting counts, each with its count at that setting's default,
/// which every seed here has it at. Its row names the setting where a count
/// would be, so the world deals as many as the player asks.
const BY_SETTING: [(&ItemName, i32, Setting); 1] = [(PIECE, Hunt::TOTAL, Setting::TriforcePieces)];

/// `count` of `actor` in a pool row, or the setting that says how many.
fn number(actor: &ItemName, count: i64) -> Result<Value> {
    let Some((_, usual, setting)) = BY_SETTING.iter().find(|b| b.0 == actor) else {
        return Ok(count.into());
    };
    match count {
        0 => Ok(0.into()),
        n if n == i64::from(*usual) => Ok(json!(setting)),
        n => bail!("{n} of {actor}, which {setting} counts"),
    }
}

/// Each pool item's count in each seed, by its AP name: the pool before
/// the trade, then what settings add, which the world trades in for
/// rupees itself (`pool::swap_in`). Which rupee depends on every
/// other option, so no row could say it.
pub(super) struct Counted<'s> {
    counts: BTreeMap<Key<'s>, Count>,
    /// In `pool::added`'s order, the order the world trades them.
    added: Vec<(&'s str, Count)>,
    /// The names a trap may take the place of.
    trappable: BTreeSet<&'s str>,
}

/// What a pool row is keyed by, in the order that sorts the rows.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Key<'s> {
    name: &'s str,
    /// Whether the trade may take it: a chest's rupee, not a pot's, though
    /// both share a name, and not one dealt after the trade.
    junk: bool,
    /// What filled the slot, whose pick the world turns it into.
    source: Option<Filler>,
}

/// An item's count in each seed.
struct Count {
    /// Below 0 where the pool holds more keys than key chests: each takes
    /// a chest's own rupee, which the world nets.
    per_seed: Vec<i64>,
    actor: ItemName,
}

impl<'s> Counted<'s> {
    /// The counts in `seeds`, built with `settings`.
    pub(super) fn new(seeds: &[&'s Seed], settings: &[Settings]) -> Result<Self> {
        // A seed with progressive items on deals each line's first level, so
        // its pool reads from its twin with them off, which deals each check's
        // own item: the world names a line by it (`names::line`).
        let twin = |n: usize| -> Result<&'s Seed> {
            if !seeds[n].dealt.new_game.on.has(Setting::ProgressiveItems) {
                return Ok(seeds[n]);
            }
            let mut off = settings[n].clone();
            off.set(Setting::ProgressiveItems, false);
            let at = settings.iter().position(|s| *s == off);
            Ok(seeds[at.with_context(|| format!("no seed {off:?}"))?])
        };
        // Each seed's pool is named alone, on every core. The counts then
        // join in the seeds' order, which `added` keeps.
        let named = |&n: &usize| -> Result<(Vec<_>, Vec<_>)> {
            let seed = twin(n)?;
            let modes = KeyModes::of(&seed.dealt.new_game);
            let mut junk = seed.dealt.junk.clone();
            // A slot filled in for another item is junk only past the rest.
            let mut slots: Vec<_> = (seed.dealt.before.iter())
                .zip(&seed.dealt.filled.by)
                .collect();
            slots.sort_by_key(|(_, by)| matches!(by, Some(Filler::Keys | Filler::Started)));
            let before = slots.into_iter().map(|(raw, source)| {
                let actor = *names::same(raw);
                let name = names::dealt(&actor, false, &modes, Sizes::Vanilla)?;
                let key = Key {
                    name,
                    junk: (junk.iter().position(|j| j == raw))
                        .map(|at| junk.swap_remove(at))
                        .is_some(),
                    source: *source,
                };
                Ok((key, actor, seed.trappable.contains(raw)))
            });
            // Added items follow the seed's own settings, not the twin's:
            // a Magic Meter joins the pool for a progressive seed even with
            // magic coming from the first magic item, so its row reads
            // `progressive-items`.
            let added = (seeds[n].dealt.added.iter()).map(|a| {
                let actor = *names::same(a);
                Ok((names::item(&actor, false)?, actor))
            });
            Ok((
                before.collect::<Result<_>>()?,
                added.collect::<Result<_>>()?,
            ))
        };
        let mut counted = Self {
            counts: BTreeMap::new(),
            added: Vec::new(),
            trappable: BTreeSet::new(),
        };
        let mut wanted = BTreeSet::new();
        let each: Vec<usize> = (0..seeds.len()).collect();
        let none = |actor| Count {
            per_seed: vec![0; seeds.len()],
            actor,
        };
        for (n, named) in par_map(&each, named).into_iter().enumerate() {
            let (before, added) = named?;
            for (key, actor, trappable) in before {
                let name = key.name;
                let kind = match trappable {
                    true => &mut counted.trappable,
                    false => &mut wanted,
                };
                kind.insert(name);
                let row = counted.counts.entry(key).or_insert_with(|| none(actor));
                ensure!(row.actor == actor, "{name} names two items");
                row.per_seed[n] += 1;
            }
            for (name, actor) in added {
                let at = match counted.added.iter().position(|(n, _)| *n == name) {
                    Some(at) => at,
                    None => {
                        counted.added.push((name, none(actor)));
                        counted.added.len() - 1
                    }
                };
                counted.added[at].1.per_seed[n] += 1;
            }
        }
        // Each option's keys, key chests and bottles simply add up once the
        // key chests' row owes the chests' own for the keys past them, and
        // the bottles' the key chests' for theirs.
        let red = names::item(keys::INSTEAD, false)?;
        let rupees = |junk, source| Key {
            name: red,
            junk,
            source,
        };
        for n in 0..seeds.len() {
            let filled = &twin(n)?.dealt.filled;
            let (short, bottles) = (filled.short as i64, filled.bottles as i64);
            let (own, chests, others) = (
                rupees(true, None),
                rupees(true, Some(Filler::Keys)),
                rupees(false, Some(Filler::Keys)),
            );
            let left = counted.counts.get(&others).map_or(0, |c| c.per_seed[n]);
            let owed = bottles - left;
            for (key, by) in [(own, short), (chests, -short - owed), (others, owed)] {
                let row = (counted.counts.entry(key))
                    .or_insert_with(|| none(*names::same(keys::INSTEAD)));
                row.per_seed[n] += by;
            }
        }
        // The world picks what turns to traps by name.
        let both: Vec<_> = counted.trappable.intersection(&wanted).collect();
        ensure!(both.is_empty(), "a trap may take only some of {both:?}");
        Ok(counted)
    }

    /// The items, each once with its id and class by what the rules
    /// `used`, and the pool's rows.
    pub(super) fn items_and_pool(
        &self,
        cx: &Ctx,
        used: &BTreeSet<String>,
        ids: &mut Ids,
    ) -> Result<(Vec<Value>, Vec<Value>)> {
        let mut idle = Vec::new();
        let offered = |s: &&living::Soul| archipelago(def(s.setting)) == Some(Archipelago::Offered);
        for soul in living::by_turn().filter(offered) {
            if !used.contains(cx.names.item(soul.actor)?) {
                idle.push(soul.item);
            }
        }
        ensure!(
            idle == IDLE,
            "no rule asks for these souls, which `living::IDLE` should list: {idle:?}"
        );
        let mut items: Vec<Value> = Vec::new();
        let mut pool = Vec::new();
        let rows = (self.counts.iter()).map(|(&key, c)| (key, c, false));
        let added_rows = self.added.iter().map(|&(name, ref c)| {
            let key = Key {
                name,
                junk: false,
                source: None,
            };
            (key, c, true)
        });
        let rows: Vec<_> = rows.chain(added_rows).collect();
        // Each row's sum reads every variant under every assignment of the
        // options that change it, and no other row: they're summed at once.
        let summed = par_map(&rows, |(_, count, _)| {
            let counts = Counts {
                base: count.per_seed[0],
                by_variant: &count.per_seed[1..],
            };
            sums(cx.domains, cx.variants, &counts)
        });
        let mut keys: BTreeMap<&str, &ItemName> = BTreeMap::new();
        let class = |name: &str| match () {
            _ if used.contains(name) => Class::Progression,
            _ if USEFUL.contains(&name) => Class::Useful,
            _ => Class::Filler,
        };
        let rows = rows.into_iter().zip(summed);
        for ((key, count, added), (base, adds)) in rows {
            let (name, actor) = (key.name, &count.actor);
            if !items.iter().any(|i| i["name"] == name) {
                // A line's key level keeps its first id for the line's name.
                let line = names::line(actor)?;
                let plain = line.is_some_and(|(_, key)| key == actor);
                let id = match names::ring_name(actor) == Some(name) {
                    true => ids.ring(actor),
                    false => ids.item_as(actor, plain),
                };
                items.push(json!({ "id": id, "name": name, "class": class(name) }));
                if let Some((line, key)) = line {
                    keys.insert(line, key);
                }
            }
            if base == 0 && adds.is_empty() {
                continue;
            }
            let mut row = json!({ "item": name, "count": number(actor, base)? });
            if !adds.is_empty() {
                let add = |(n, when)| Ok(json!({ "count": number(actor, n)?, "when": when }));
                row["adds"] = adds.into_iter().map(add).collect::<Result<_>>()?;
            }
            if added {
                row["added"] = true.into();
                // By its turn: Link starts with it when the pool is short
                // (`shuffle::make_ap_room`).
                let mut idle = living::by_turn()
                    .filter(|s| IDLE.contains(&s.item) || living::woken_by(s.item).is_some());
                if let Some(turn) = idle.position(|s| *actor == s.actor) {
                    row["idle"] = (turn + 1).into();
                }
                let by = living::soul_of(actor).and_then(|s| living::woken_by(s.item));
                if let Some(by) = by {
                    row["woken"] = json!(by);
                }
            }
            if key.junk {
                row["junk"] = true.into();
            }
            // Dealt after the trade, in any Red Rupee's place.
            if !added && (keys::is_copy(actor) || silver::is_copy(actor)) {
                row["copy"] = true.into();
            }
            if let Some(source) = key.source {
                row["source"] = json!(FILLERS[source as usize]);
            }
            pool.push(row);
        }
        // With progressive items on, each line's levels go by its name, under
        // its key level's id.
        for (line, key) in keys {
            items.push(json!({ "id": ids.item(key), "name": line, "class": class(line) }));
        }
        // The names the world's packs go by at any Pack Sizes but Vanilla.
        for ammo in &AMMO {
            let name = names::pack_name(ammo.pack).context("a pack has a name")?;
            items.push(json!({ "id": ids.pack(ammo.pack), "name": name, "class": class(name) }));
        }
        // The traps the world swaps in for its trappable items.
        let trap = ice_traps::pooled();
        let name = cx.names.item(&trap)?;
        items.push(json!({ "id": ids.item(&trap), "name": name, "class": Class::Trap }));
        for (actor, class) in RETIRED {
            let name = cx.names.item(actor)?;
            items.push(json!({ "id": ids.item(actor), "name": name, "class": class }));
        }
        Ok((items, pool))
    }

    /// Fails unless a source that gives a pool item gives that item: it
    /// shares the item's name, so AP counts both.
    pub(super) fn check_sources(&self, seeds: &[&Seed]) -> Result<()> {
        for seed in seeds {
            for s in &seed.world.sources {
                let added = (self.added.iter())
                    .find(|(n, _)| *n == s.name)
                    .map(|(_, c)| c);
                let pooled = (self.counts.iter())
                    .find(|(k, _)| k.name == s.name)
                    .map(|(_, c)| c);
                if let Some(count) = pooled.or(added) {
                    ensure!(
                        count.actor.get() == s.item,
                        "{} names both an item and another's event",
                        s.name
                    );
                }
            }
        }
        Ok(())
    }
}

/// The `when` of each level of each line, in [`names::levels`]' order: a
/// seed's lines keep the levels its settings do (`progressive::Lines`).
pub(super) fn kept(cx: &Ctx, seeds: &[&Seed]) -> Result<Vec<Vec<Value>>> {
    let lines: Vec<Lines> = (seeds.iter())
        .map(|s| Lines::of(&s.dealt.new_game))
        .collect();
    let when = |actor: &ItemName| {
        let counts: Vec<i64> = lines.iter().map(|l| i64::from(l.in_line(actor))).collect();
        let counts = Counts {
            base: counts[0],
            by_variant: &counts[1..],
        };
        let held = steps(cx.domains, cx.variants, &counts).into_iter().next();
        held.map_or(Value::Bool(false), |(_, rule)| rule)
    };
    let levels = names::levels()?.into_iter();
    Ok(levels
        .map(|(_, l)| l.iter().map(|(actor, _)| when(actor)).collect())
        .collect())
}

/// What the world turns the rows into, all by name: at each Pack Sizes but
/// Vanilla each form of ammo and magic jar as its pack, every form of ammo in
/// the order the pool gives them up, the six packs a random one is drawn from,
/// each filler pick's item (none for ammo), and the rupees traded for ammo,
/// cheapest first.
fn turns() -> Result<Value> {
    // The game's own keys, so only a pack changes its name.
    let modes = KeyModes::of(&NewGame::default());
    let name = |actor: &ItemName| names::item(actor, false);
    let sized = |sizes: Sizes| -> Result<BTreeMap<&str, &str>> {
        let mut out = BTreeMap::new();
        for actor in names::named() {
            let given = packs::given(sizes, &actor).unwrap_or(&actor);
            let (was, now) = (name(&actor)?, names::dealt(given, false, &modes, sizes)?);
            if was != now {
                out.insert(was, now);
            }
        }
        Ok(out)
    };
    let mut packs = serde_json::Map::new();
    for &sizes in Sizes::ALL.iter().filter(|s| **s != Sizes::Vanilla) {
        packs.insert(sizes.word().to_owned(), json!(sized(sizes)?));
    }
    // In the order the pool gives them up (`zootr_edits::pool`).
    let mut ammo: Vec<&str> = Vec::new();
    for actor in packs::forms().filter(|f| names::named().any(|n| n == **f)) {
        for named in names::pack_name(actor).into_iter().chain([name(actor)?]) {
            if !ammo.contains(&named) {
                ammo.push(named);
            }
        }
    }
    let mut brings = serde_json::Map::new();
    for &pick in Brings::ALL {
        let item = pick.item().map(name).transpose()?;
        brings.insert(pick.word().to_owned(), json!(item));
    }
    let rolled: Vec<&str> = AMMO.iter().map(|a| name(a.pack)).collect::<Result<_>>()?;
    let traded: Vec<&str> = (filler::TRADED.iter())
        .map(|color| name(color[0]))
        .collect::<Result<_>>()?;
    Ok(json!({
        "packs": packs, "ammo": ammo, "rolled": rolled, "brings": brings, "traded": traded,
    }))
}

/// `pool.json`: the pool's rows, the junk the trade takes, what the rows
/// turn into ([`turns`]), the traps, what they take and their shares, and
/// each line's levels with the `when` each holds under ([`kept`]).
pub(super) fn pool_json(
    rows: Vec<Value>,
    counted: &Counted,
    levels: &[rule::Line],
    kept: &[Vec<Value>],
) -> Result<Value> {
    // Each line's levels by its name, each its own name then its events:
    // with progressive items on, the world deals each a seed keeps as the
    // line and reads its rules as `rule::lined` does.
    let level = |(names, when): (&Vec<String>, &Value)| match when {
        Value::Bool(true) => json!({ "names": names }),
        _ => json!({ "names": names, "when": when }),
    };
    let levels: serde_json::Map<String, Value> = (levels.iter().zip(kept))
        .map(|((line, steps), when)| (line.clone(), steps.iter().zip(when).map(level).collect()))
        .collect();
    // A share of the trappable items by Ice Traps' value (`IceTraps::of`).
    let shares: serde_json::Map<String, Value> = (IceTraps::ALL.iter())
        .map(|&v| (v.word().to_owned(), json!(v.share())))
        .collect();
    let junk: Vec<&str> = (pool::JUNK.iter())
        .map(|j| names::item(j, false))
        .collect::<Result<_>>()?;
    // A pack goes by two names, and a trap takes it by either.
    let mut trappable = counted.trappable.clone();
    for ammo in &AMMO {
        if trappable.contains(names::item(ammo.pack, false)?) {
            trappable.extend(names::pack_name(ammo.pack));
        }
    }
    Ok(json!({
        "junk": junk, "rows": rows, "turns": turns()?, "trap": ice_traps::NAME,
        "trappable": trappable, "shares": shares, "levels": levels,
    }))
}
