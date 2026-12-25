//! The export's pool: each item's count in each seed, the items with
//! their ids and classes, and `pool.json`.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, ensure};
use ounce_formats::par_map;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{Ctx, Namer, USEFUL};
use crate::ids::Ids;
use crate::names;
use crate::rule;
use crate::seed::Seed;
use crate::when::{Counts, steps, sums};
use zootr_content::ice_traps;
use zootr_edits::pool;
use zootr_game::known::{ItemName, item};
use zootr_game::worded::Worded;
use zootr_ids::progressive::Lines;
use zootr_ids::settings::{IceTraps, Setting, Settings};
use zootr_logic::keys::KeyModes;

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

/// Each pool item's count in each seed, by its AP name: the pool before
/// the trade, then what settings add, which the world trades in for
/// rupees itself (`pool::swap_in`). Which rupee depends on every
/// other option, so no row could say it.
pub(super) struct Counted<'s> {
    counts: BTreeMap<Key<'s>, Count>,
    /// In `pool::added`'s order, the order the world trades them.
    added: Vec<(&'s str, Count)>,
}

/// What a pool row is keyed by, in the order that sorts the rows.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Key<'s> {
    name: &'s str,
    /// Whether the trade may take it: a chest's rupee, not a pot's, though
    /// both share a name, and not one dealt after the trade.
    junk: bool,
    /// Whether a trap may.
    trappable: bool,
}

/// An item's count in each seed.
struct Count {
    per_seed: Vec<u32>,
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
            let before = (seed.dealt.before.iter()).map(|raw| {
                let actor = *names::same(raw);
                let name = names::dealt(&actor, false, &modes)?;
                let key = Key {
                    name,
                    junk: (junk.iter().position(|j| j == raw))
                        .map(|at| junk.swap_remove(at))
                        .is_some(),
                    trappable: seed.trappable.contains(raw),
                };
                Ok((key, actor))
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
        };
        let each: Vec<usize> = (0..seeds.len()).collect();
        let none = |actor| Count {
            per_seed: vec![0; seeds.len()],
            actor,
        };
        for (n, named) in par_map(&each, named).into_iter().enumerate() {
            let (before, added) = named?;
            for (key, actor) in before {
                let name = key.name;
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
        let mut items: Vec<Value> = Vec::new();
        let mut pool = Vec::new();
        let rows = (self.counts.iter()).map(|(&key, c)| (key, c, false));
        let added_rows = self.added.iter().map(|&(name, ref c)| {
            let key = Key {
                name,
                junk: false,
                trappable: false,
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
            let mut row = json!({ "item": name, "count": base });
            if !adds.is_empty() {
                let adds = adds
                    .into_iter()
                    .map(|(n, when)| json!({ "count": n, "when": when }));
                row["adds"] = adds.collect();
            }
            if added {
                row["added"] = true.into();
            }
            if key.junk {
                row["junk"] = true.into();
            }
            if key.trappable {
                row["trappable"] = true.into();
            }
            pool.push(row);
        }
        // With progressive items on, each line's levels go by its name, under
        // its key level's id.
        for (line, key) in keys {
            items.push(json!({ "id": ids.item(key), "name": line, "class": class(line) }));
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
        let counts: Vec<u32> = lines.iter().map(|l| u32::from(l.in_line(actor))).collect();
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

/// `pool.json`: the pool's rows, the junk the trade takes, the traps and
/// their shares, and each line's levels with the `when` each holds under
/// ([`kept`]).
pub(super) fn pool_json(
    rows: Vec<Value>,
    levels: &[rule::Line],
    kept: &[Vec<Value>],
    names: &Namer,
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
        .map(|j| names.item(names::same(j)))
        .collect::<Result<_>>()?;
    let trap = names.item(&ice_traps::pooled())?;
    Ok(json!({ "junk": junk, "rows": rows, "trap": trap, "shares": shares, "levels": levels }))
}
