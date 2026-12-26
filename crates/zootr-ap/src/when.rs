//! When a row of the export holds: a rule over setting words, found from
//! the seeds the exporter built, one per variant of the offered options.
//!
//! A row's count in any settings is its count in the base plus, for each
//! variant those settings match, what that variant changed against the
//! seed it was varied from. Tests check that sum against real seeds.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::rule::{all, any};
use zootr_ids::settings::words::OFF;
use zootr_ids::settings::{Id, Settings, value_word};

/// One option the rows depend on, with every value it can take.
#[derive(Clone, Debug)]
pub struct Domain {
    pub id: Id,
    /// The first is the base's.
    pub values: Vec<Value>,
}

/// One built seed's settings over the base, and the seed it was varied
/// from.
#[derive(Clone, Debug)]
pub struct Variant {
    pub overlay: Settings,
    /// The settings that pick this variant out: its overlay, less the
    /// base values a parent's group came along with.
    pub key: Settings,
    /// Index into the variants, or `None` for the base.
    pub from: Option<usize>,
    /// An earlier variant whose settings this one holds beside `from`'s.
    /// Its own change counts already, so it's no part of this one's.
    pub beside: Option<usize>,
}

/// A variant's key over a row's options: each of its options' place among
/// them, with the value indexes that match it.
type Key = Vec<(usize, Vec<usize>)>;

impl Variant {
    /// This variant's key over `domains`. `None` when it names an option
    /// they lack, so no assignment of theirs matches it.
    fn key_in(&self, domains: &[&Domain]) -> Option<Key> {
        let at = |(id, value): (Id, &Value)| {
            let d = domains.iter().position(|d| d.id == id)?;
            let values = domains[d].values.iter().enumerate();
            Some((
                d,
                values
                    .filter(|(_, v)| *v == value)
                    .map(|(i, _)| i)
                    .collect(),
            ))
        };
        self.key.known().map(at).collect()
    }
}

/// A row's count in the base and in each variant's seed.
pub struct Counts<'a> {
    pub base: i64,
    pub by_variant: &'a [i64],
}

/// The row's `when` rules, one per count step past the count it always
/// has: `(count, rule)` pairs, the first with no rule. A row always
/// present once gives `[(1, true)]`.
pub fn steps(domains: &[Domain], variants: &[Variant], counts: &Counts) -> Vec<(u32, Value)> {
    let (touched, table) = table(domains, variants, counts);
    let low = table.iter().map(|r| r.1).min().unwrap_or(0).max(0);
    let high = table.iter().map(|r| r.1).max().unwrap_or(0).max(0);
    let mut out: Vec<(u32, Value)> = Vec::new();
    if low > 0 {
        out.push((low as u32, true.into()));
    }
    for step in low + 1..=high {
        let truth: Vec<(Vec<usize>, bool)> =
            table.iter().map(|(a, n)| (a.clone(), *n >= step)).collect();
        let rule = simplest(&touched, &truth);
        match out.last_mut() {
            Some(last) if last.1 == rule => last.0 += 1,
            _ => out.push((1, rule)),
        }
    }
    out
}

/// The options that change the row, and its count under each of their
/// assignments, in [`assignments`]' order.
fn table<'d>(
    domains: &'d [Domain],
    variants: &[Variant],
    counts: &Counts,
) -> (Vec<&'d Domain>, Vec<(Vec<usize>, i64)>) {
    let (touched, changes) = changes(domains, variants, counts);
    let count = |at: &[usize]| -> i64 {
        let holds = |key: &Key| key.iter().all(|(d, on)| on.contains(&at[*d]));
        let held = changes.iter().filter(|(_, key)| holds(key));
        counts.base + held.map(|(d, _)| d).sum::<i64>()
    };
    let table = (assignments(&touched).into_iter())
        .map(|a| {
            let n = count(&a);
            (a, n)
        })
        .collect();
    (touched, table)
}

/// The options of the variants that change the row, and each such
/// variant's change with its key over them, read once: a row most options
/// touch has thousands of assignments, each asked of every one. A variant
/// on an option outside them changes nothing here.
fn changes<'d>(
    domains: &'d [Domain],
    variants: &[Variant],
    counts: &Counts,
) -> (Vec<&'d Domain>, Vec<(i64, Key)>) {
    let deltas = deltas(variants, counts);
    let touched: Vec<&Domain> = (domains.iter())
        .filter(|d| (variants.iter().zip(&deltas)).any(|(v, d2)| *d2 != 0 && v.key.has(d.id)))
        .collect();
    let changes = (variants.iter().zip(&deltas))
        .filter(|(_, d)| **d != 0)
        .filter_map(|(v, d)| Some((*d, v.key_in(&touched)?)))
        .collect();
    (touched, changes)
}

/// What each variant changed against the seed it was varied from, less
/// what the variant beside it changes.
fn deltas(variants: &[Variant], counts: &Counts) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::with_capacity(variants.len());
    for (v, count) in variants.iter().zip(counts.by_variant) {
        let from = v.from.map_or(counts.base, |f| counts.by_variant[f]);
        let beside = v.beside.map_or(0, |b| out[b]);
        out.push(count - from - beside);
    }
    out
}

/// The row's count as a sum of effects: its count with every option at
/// the base's value, and `(effect, rule)` for each set of options off
/// their base values whose effect isn't 0, the rule their setting words.
/// An option's own effect names it alone; an interaction names the
/// options whose effects don't simply add up. Under some settings the
/// count is the base plus every effect whose rule holds, never below 0:
/// the same count [`steps`] reads from the same table.
///
/// An effect is each assignment's count less what its options add alone
/// and in smaller sets (inclusion-exclusion over its options off their
/// base values). Each change adds to it only where its key names every
/// one of those options: off a change's own options the terms cancel. So
/// each change adds to the assignments its key spans, never the whole
/// table, whose size multiplies every touched option's values (eight
/// shops' slots alone make 8^8).
pub fn sums(domains: &[Domain], variants: &[Variant], counts: &Counts) -> (i64, Vec<(i64, Value)>) {
    let (touched, changes) = changes(domains, variants, counts);
    let base = vec![0; touched.len()];
    // By assignment, in the table's order (the first option slowest).
    let mut effects: BTreeMap<Vec<usize>, i64> = BTreeMap::from([(base.clone(), 0)]);
    for (delta, key) in &changes {
        // Each assignment the key spans, with its weight: an option the key
        // names, at its base value, if the key allows that; or off it, by
        // whether the key allows that value less whether it allows the base.
        let mut spans = vec![(base.clone(), 1)];
        for (d, on) in key {
            let at_base = i64::from(on.contains(&0));
            let off = (1..touched[*d].values.len())
                .map(|v| (v, i64::from(on.contains(&v)) - at_base))
                .filter(|(_, w)| *w != 0);
            let off: Vec<(usize, i64)> = off.collect();
            spans = (spans.into_iter())
                .flat_map(|(at, w)| {
                    let kept = (at_base != 0).then(|| (at.clone(), w * at_base));
                    let moved = off.iter().map(move |&(v, by)| {
                        let mut at = at.clone();
                        at[*d] = v;
                        (at, w * by)
                    });
                    kept.into_iter().chain(moved.collect::<Vec<_>>())
                })
                .collect();
        }
        for (at, w) in spans {
            *effects.entry(at).or_default() += delta * w;
        }
    }
    let adds = (effects.iter())
        .filter(|(at, e)| **e != 0 && **at != base)
        .map(|(at, e)| {
            let words = (touched.iter().zip(at))
                .filter(|(_, i)| **i != 0)
                .map(|(d, i)| json!({ "setting": word(d.id, &d.values[*i]) }));
            (*e, all(words.collect()))
        })
        .collect();
    (counts.base + effects[&base], adds)
}

/// Every assignment of a value to each domain, by value index.
fn assignments(domains: &[&Domain]) -> Vec<Vec<usize>> {
    let mut out = vec![vec![]];
    for d in domains {
        out = (out.into_iter())
            .flat_map(|a| {
                (0..d.values.len()).map(move |i| {
                    let mut a = a.clone();
                    a.push(i);
                    a
                })
            })
            .collect();
    }
    out
}

/// Per domain, the value indexes a cube allows.
type Cube = Vec<Vec<usize>>;

fn inside(cube: &Cube, a: &[usize]) -> bool {
    cube.iter().zip(a).all(|(allowed, i)| allowed.contains(i))
}

/// Whether every assignment in `cube` is true.
fn valid(cube: &Cube, truth: &[(Vec<usize>, bool)]) -> bool {
    (truth.iter()).all(|(a, t)| *t || !inside(cube, a))
}

/// The shortest conjunction of setting words true in exactly the true
/// assignments, or a union of conjunctions when none is.
fn simplest(domains: &[&Domain], truth: &[(Vec<usize>, bool)]) -> Value {
    let trues: Vec<&Vec<usize>> = truth.iter().filter(|r| r.1).map(|r| &r.0).collect();
    if trues.is_empty() {
        return false.into();
    }
    // The smallest cube holding every true assignment.
    let hull: Cube = (0..domains.len())
        .map(|d| {
            let mut v: Vec<usize> = trues.iter().map(|a| a[d]).collect();
            v.sort();
            v.dedup();
            v
        })
        .collect();
    if valid(&hull, truth) {
        return conjunction(domains, &hull);
    }
    // Grow a cube from each true assignment not yet covered.
    let mut cubes: Vec<Cube> = Vec::new();
    for a in trues {
        if cubes.iter().any(|c| inside(c, a)) {
            continue;
        }
        let mut cube: Cube = a.iter().map(|i| vec![*i]).collect();
        for (d, domain) in domains.iter().enumerate() {
            for i in 0..domain.values.len() {
                if cube[d].contains(&i) {
                    continue;
                }
                let mut grown = cube.clone();
                grown[d].push(i);
                grown[d].sort();
                if valid(&grown, truth) {
                    cube = grown;
                }
            }
        }
        cubes.push(cube);
    }
    any(cubes.iter().map(|c| conjunction(domains, c)).collect())
}

fn conjunction(domains: &[&Domain], cube: &Cube) -> Value {
    let parts = (domains.iter().zip(cube))
        .filter(|(d, allowed)| allowed.len() < d.values.len())
        .map(|(d, allowed)| {
            let words = allowed
                .iter()
                .map(|i| json!({ "setting": word(d.id, &d.values[*i]) }));
            any(words.collect())
        });
    all(parts.collect())
}

/// The setting word for `id` at `value`: a toggle's id when on, `id=off`
/// when off, a choice's `id=option`.
pub fn word(id: Id, value: &Value) -> String {
    match value {
        Value::Bool(true) => id.to_string(),
        Value::Bool(false) => value_word(id, OFF),
        Value::String(option) => value_word(id, option),
        other => format!("{id}={other}"),
    }
}

#[cfg(test)]
/// Whether `rule`, a tree of setting words, holds for `settings` (each
/// offered option's value).
pub fn holds(rule: &Value, settings: &Settings) -> bool {
    match rule {
        Value::Bool(b) => *b,
        Value::Object(o) if o.contains_key("setting") => {
            let w = o["setting"].as_str().unwrap_or_default();
            let (id, value) = w.split_once('=').unwrap_or((w, ""));
            match Id::from_word(id).and_then(|id| settings.get(id)) {
                Some(Value::Bool(on)) => match value {
                    OFF => !*on,
                    _ => *on,
                },
                Some(Value::String(s)) => s == value,
                _ => false,
            }
        }
        Value::Object(o) if o.contains_key("all") => {
            (o["all"].as_array().into_iter().flatten()).all(|r| holds(r, settings))
        }
        Value::Object(o) if o.contains_key("any") => {
            (o["any"].as_array().into_iter().flatten()).any(|r| holds(r, settings))
        }
        _ => panic!("{rule} isn't a rule over setting words"),
    }
}

#[cfg(test)]
/// A pool row's count under `settings`: its `count` plus each add whose
/// `when` holds, never below 0, as the world reads it.
pub fn count(row: &Value, settings: &Settings) -> u64 {
    let adds = row
        .get("adds")
        .and_then(Value::as_array)
        .into_iter()
        .flatten();
    let held = adds.filter(|a| holds(&a["when"], settings));
    let sum =
        row["count"].as_i64().unwrap() + held.map(|a| a["count"].as_i64().unwrap()).sum::<i64>();
    sum.max(0) as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_ids::settings::Setting;

    fn toggle(id: Setting) -> Domain {
        Domain {
            id: id.into(),
            values: vec![false.into(), true.into()],
        }
    }

    fn on(pairs: &[(Setting, Value)]) -> Settings {
        pairs.iter().cloned().collect()
    }

    #[test]
    fn a_row_one_toggle_adds_holds_with_that_toggle() {
        let domains = [toggle(Setting::Songs)];
        let variants = [Variant {
            overlay: on(&[(Setting::Songs, true.into())]),
            key: on(&[(Setting::Songs, true.into())]),
            from: None,
            beside: None,
        }];
        let counts = Counts {
            base: 0,
            by_variant: &[1],
        };
        assert_eq!(
            steps(&domains, &variants, &counts),
            vec![(1, json!({ "setting": "songs" }))]
        );
    }

    #[test]
    fn a_base_row_a_toggle_removes_holds_with_it_off() {
        let domains = [toggle(Setting::NpcGifts)];
        let variants = [Variant {
            overlay: on(&[(Setting::NpcGifts, true.into())]),
            key: on(&[(Setting::NpcGifts, true.into())]),
            from: None,
            beside: None,
        }];
        let counts = Counts {
            base: 1,
            by_variant: &[0],
        };
        let off = json!({ "setting": "npc-gifts=off" });
        assert_eq!(steps(&domains, &variants, &counts), vec![(1, off)]);
    }

    #[test]
    fn counts_add_up_step_by_step() {
        let domains = [toggle(Setting::Songs), toggle(Setting::Cows)];
        let variants = [
            Variant {
                overlay: on(&[(Setting::Songs, true.into())]),
                key: on(&[(Setting::Songs, true.into())]),
                from: None,
                beside: None,
            },
            Variant {
                overlay: on(&[(Setting::Cows, true.into())]),
                key: on(&[(Setting::Cows, true.into())]),
                from: None,
                beside: None,
            },
        ];
        let counts = Counts {
            base: 2,
            by_variant: &[3, 4],
        };
        let rows = steps(&domains, &variants, &counts);
        assert_eq!(rows[0], (2, Value::Bool(true)));
        let at = |a: bool, b: bool| {
            let s = on(&[(Setting::Songs, a.into()), (Setting::Cows, b.into())]);
            rows.iter()
                .filter(|r| holds(&r.1, &s))
                .map(|r| r.0)
                .sum::<u32>()
        };
        assert_eq!(
            [
                at(false, false),
                at(true, false),
                at(false, true),
                at(true, true)
            ],
            [2, 3, 4, 5]
        );
    }

    /// Fails unless the row `sums` writes counts what `steps`' rows do,
    /// under every assignment of `domains`.
    fn sums_agree(domains: &[Domain], variants: &[Variant], counts: &Counts) {
        let (base, adds) = sums(domains, variants, counts);
        let adds: Vec<Value> = (adds.into_iter())
            .map(|(n, when)| json!({ "count": n, "when": when }))
            .collect();
        let row = json!({ "count": base, "adds": adds });
        let rows = steps(domains, variants, counts);
        for a in assignments(&domains.iter().collect::<Vec<_>>()) {
            let s: Settings = (domains.iter().zip(&a))
                .map(|(d, i)| (d.id, d.values[*i].clone()))
                .collect();
            let stepped: u64 = (rows.iter())
                .filter(|r| holds(&r.1, &s))
                .map(|r| u64::from(r.0))
                .sum();
            assert_eq!(count(&row, &s), stepped, "{s:?}: {row}");
        }
    }

    #[test]
    fn sums_count_what_steps_do() {
        let a = Variant {
            overlay: on(&[(Setting::Songs, true.into())]),
            key: on(&[(Setting::Songs, true.into())]),
            from: None,
            beside: None,
        };
        let b = Variant {
            overlay: on(&[(Setting::Cows, true.into())]),
            key: on(&[(Setting::Cows, true.into())]),
            from: None,
            beside: None,
        };
        // Both on, varied from `a`: the change both make together.
        let ab = Variant {
            overlay: on(&[(Setting::Songs, true.into()), (Setting::Cows, true.into())]),
            key: on(&[(Setting::Songs, true.into()), (Setting::Cows, true.into())]),
            from: Some(0),
            beside: None,
        };
        let domains = [toggle(Setting::Songs), toggle(Setting::Cows)];
        let variants = [a, b, ab];
        for by_variant in [[3, 4, 5], [0, 1, 0], [2, 2, 0], [1, 0, 3]] {
            let counts = Counts {
                base: 2,
                by_variant: &by_variant,
            };
            sums_agree(&domains, &variants, &counts);
        }
        let counts = Counts {
            base: 0,
            by_variant: &[1, 1, 0],
        };
        let (base, adds) = sums(&domains, &variants, &counts);
        assert_eq!(base, 0);
        let only_a = json!({ "setting": "songs" });
        let both = json!({ "all": [{ "setting": "songs" }, { "setting": "cows" }] });
        let only_b = json!({ "setting": "cows" });
        assert_eq!(adds, vec![(1, only_b), (1, only_a), (-1, both)]);
    }

    /// Two options add one each: a seed of both, with one beside it, has
    /// changed nothing of its own.
    #[test]
    fn what_the_variant_beside_changes_counts_once() {
        let alone = |id: Setting| Variant {
            overlay: on(&[(id, true.into())]),
            key: on(&[(id, true.into())]),
            from: None,
            beside: None,
        };
        let both = on(&[(Setting::Songs, true.into()), (Setting::Cows, true.into())]);
        let both = Variant {
            overlay: both.clone(),
            key: both,
            from: Some(0),
            beside: Some(1),
        };
        let variants = [alone(Setting::Songs), alone(Setting::Cows), both];
        let deltas = |by_variant: &[i64]| {
            let base = 0;
            deltas(&variants, &Counts { base, by_variant })
        };
        assert_eq!(deltas(&[1, 1, 2]), [1, 1, 0]);
        assert_eq!(deltas(&[1, 1, 1]), [1, 1, -1]);
    }

    #[test]
    fn a_choice_reads_as_the_other_options() {
        let fortress = Domain {
            id: Setting::GerudoFortress.into(),
            values: vec!["normal".into(), "fast".into(), "freed".into()],
        };
        let domains = [toggle(Setting::NpcGifts), fortress];
        let joint = |gifts: bool, f: &str| Variant {
            overlay: on(&[
                (Setting::NpcGifts, gifts.into()),
                (Setting::GerudoFortress, f.into()),
            ]),
            key: on(&[
                (Setting::NpcGifts, gifts.into()),
                (Setting::GerudoFortress, f.into()),
            ]),
            from: None,
            beside: None,
        };
        let variants = [
            joint(true, "normal"),
            joint(true, "fast"),
            joint(true, "freed"),
            joint(false, "fast"),
            joint(false, "freed"),
        ];
        let counts = Counts {
            base: 0,
            by_variant: &[1, 1, 0, 0, 0],
        };
        sums_agree(&domains, &variants, &counts);
        let rows = steps(&domains, &variants, &counts);
        assert_eq!(rows.len(), 1);
        let rule = &rows[0].1;
        for (gifts, f, want) in [
            (true, "normal", true),
            (true, "fast", true),
            (true, "freed", false),
            (false, "normal", false),
        ] {
            let s = on(&[
                (Setting::NpcGifts, gifts.into()),
                (Setting::GerudoFortress, f.into()),
            ]);
            assert_eq!(holds(rule, &s), want, "{gifts} {f}");
        }
        assert_eq!(rule["all"].as_array().unwrap().len(), 2, "{rule}");
    }
}
