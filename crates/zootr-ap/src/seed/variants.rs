//! The settings of each seed the export is built from: every option's
//! values, and the seeds that vary them.

use std::collections::BTreeSet;

use anyhow::{Context, Result};
use serde_json::Value;

use crate::deal::{base, parts};
use crate::when::{Domain, Variant};
use crate::{JOINT, OVER, SHUT, changes_no_row, exposed, offered, rolls, split_at, waits_on};
use zootr_ids::settings::{Id, Kind, Requires, Setting, Settings, Subject, def};

/// The value `id` needs of a setting: a split's part its option.
fn needed(id: Id) -> Option<(Setting, Value)> {
    match id {
        Id::Part(p, n) => Some((p, split_at(p, n)?.into())),
        Id::Setting(id) => def(id).needed(),
    }
}

impl Variant {
    /// The base with this variant's settings over it.
    pub fn settings(&self) -> Settings {
        let mut s = base();
        s.lay(self.overlay.clone());
        s
    }
}

/// Each exposed option at each value besides the base's, alone over the
/// base: what a setting `requires` comes along, and what that requires in
/// turn. The settings a start flag or item is read from.
pub(crate) fn values() -> Result<Vec<Settings>> {
    let domains = domains()?;
    let base = base();
    let mut out = Vec::new();
    for d in &domains {
        for value in d.values.iter().skip(1) {
            let mut overlay = Settings::from([(d.id, value.clone())]);
            let mut at = d.id;
            while let Some((p, v)) = parent(at, &domains, &base) {
                overlay.set(p, v);
                at = p.into();
            }
            // What the last of them waits on, the first way there is.
            let last = overlay.get(at).cloned().unwrap_or_default();
            if let Some(way) = ways(at, &last).into_iter().next() {
                overlay.lay(way);
            }
            out.push(overlay);
        }
    }
    Ok(out)
}

/// The value `id` needs of a setting, when the base doesn't hold it
/// already (Scrubs, pinned on; a price mode at its default).
fn parent(id: Id, domains: &[Domain], base: &Settings) -> Option<(Setting, Value)> {
    let (p, v) = needed(id)?;
    let first = domains
        .iter()
        .find(|d| d.id == p.into())
        .map(|d| &d.values[0]);
    (first.or(base.get(p)) != Some(&v)).then_some((p, v))
}

/// Every exposed option and the values the world offers, the base's first.
pub(crate) fn domains() -> Result<Vec<Domain>> {
    let base = base();
    let mut out = Vec::new();
    for id in exposed().into_iter().filter(|id| !changes_no_row(*id)) {
        let kind = &def(id).kind;
        let values: Vec<Value> = match kind {
            Kind::Toggle { .. } => {
                let first = base.get(id).and_then(Value::as_bool).unwrap_or(false);
                vec![first.into(), (!first).into()]
            }
            Kind::Choice { default, .. } => {
                let first = base.get(id).and_then(Value::as_str).unwrap_or(default);
                let mut v = vec![Value::String(first.to_owned())];
                let others =
                    offered(id, kind).filter(|o| o.id != first && rolls(id, &o.id).is_none());
                v.extend(others.map(|o| Value::String(o.id.clone())));
                v
            }
            Kind::Number {
                default, min, max, ..
            } => {
                let first = base.get(id).cloned().unwrap_or((*default).into());
                let ends = [*min, *max].map(Value::from).into_iter();
                let mut v = vec![first.clone()];
                v.extend(ends.filter(|e| *e != first));
                v
            }
            Kind::Inventory { .. } | Kind::Goal { .. } => continue,
        };
        out.push(Domain {
            id: id.into(),
            values,
        });
    }
    // Each part after its choice, which its seeds are varied from.
    out.extend(parts().map(|(id, among)| Domain {
        id,
        values: among.iter().map(|v| Value::from(*v)).collect(),
    }));
    Ok(out)
}

/// What `id` at `value` waits on, any one of them: [`waits_on`] for a
/// choice's option, else [`picks`] for its row, and for a split's part its
/// option where that waits on something itself.
fn waits(id: Id, value: &Value) -> Vec<(Setting, Value)> {
    let on = match (id, value) {
        (Id::Setting(id), Value::String(option)) => {
            let on = waits_on(id, option);
            if on.is_empty() { picks(id) } else { on }
        }
        (Id::Setting(id), Value::Bool(true)) => picks(id),
        (Id::Part(..), _) => {
            let split = needed(id).filter(|(p, v)| !waits((*p).into(), v).is_empty());
            return split.into_iter().collect();
        }
        _ => Vec::new(),
    };
    on.into_iter().map(|(p, v)| (p, v.into())).collect()
}

/// Each way to have what `id` at `value` waits on, with what that waits on
/// in turn: just one, empty, where it waits on nothing.
fn ways(id: Id, value: &Value) -> Vec<Settings> {
    let on = waits(id, value);
    if on.is_empty() {
        return vec![Settings::new()];
    }
    (on.into_iter())
        .flat_map(|(p, v)| {
            let before = ways(p.into(), &v).into_iter();
            before.map(move |way| way.with(p, v.clone()))
        })
        .collect()
}

/// The picks row `id` requires any one of, where it names several: a
/// lone one comes along as its parent ([`needed`]).
fn picks(id: Setting) -> Vec<(Setting, String)> {
    let pick = |r: &Requires| match (r.id, r.is) {
        (Subject::Setting(on), Some(is)) => Some((on, is.to_owned())),
        _ => None,
    };
    let picks: Vec<_> = def(id).requires.iter().filter_map(pick).collect();
    match picks.len() {
        0 | 1 => Vec::new(),
        _ => picks,
    }
}

/// The variant of `all` with `settings` and nothing else off the base's
/// values, `domains`' first. `None` for the base itself.
fn seed_with(all: &[Variant], domains: &[Domain], settings: &Settings) -> Result<Option<usize>> {
    let first = |id: Id| domains.iter().find(|d| d.id == id).map(|d| &d.values[0]);
    let off = |s: &Settings| -> Settings {
        let known = s.known().filter(|(id, v)| first(*id) != Some(*v));
        known.map(|(id, v)| (id, v.clone())).collect()
    };
    let want = off(settings);
    if want == Settings::new() {
        return Ok(None);
    }
    let at = all.iter().position(|v| off(&v.overlay) == want);
    Ok(Some(
        at.with_context(|| format!("no seed with {want:?} alone"))?,
    ))
}

/// The variants of pick `value` of `id`, which [`waits`] on something: one
/// from the seed of each of its [`ways`], and where a way has a choice the
/// world rolls part by part, one beside each part's own. Every variant
/// it's varied from is in `all`.
fn waiting(all: &[Variant], domains: &[Domain], id: Id, value: &Value) -> Result<Vec<Variant>> {
    let mut out = Vec::new();
    if waits(id, value).is_empty() {
        return Ok(out);
    }
    let whole = matches!(id, Id::Setting(_));
    for way in ways(id, value) {
        let key = way.clone().with(id, value.clone());
        let over = |at: Option<usize>| {
            let mut overlay = at.map(|at| all[at].overlay.clone()).unwrap_or_default();
            overlay.lay(key.clone());
            overlay
        };
        let from = seed_with(all, domains, &way)?;
        let own = all.len() + out.len();
        out.push(Variant {
            overlay: over(from),
            key: key.clone(),
            from,
            beside: None,
        });
        let split = |part: Id| needed(part).is_some_and(|(p, v)| way.get(p) == Some(&v));
        for (part, among) in parts().filter(|(part, _)| whole && split(*part)) {
            for &mode in &among[1..] {
                let beside = seed_with(all, domains, &way.clone().with(part, mode))?;
                out.push(Variant {
                    overlay: over(beside),
                    key: key.clone().with(part, mode),
                    from: Some(own),
                    beside,
                });
            }
        }
    }
    Ok(out)
}

/// The seeds the export is built from, beside the base: each option's
/// other values alone, and each [`JOINT`] group's combinations whole. A
/// setting that `requires` another is varied with that one on, from the
/// seed with it on, and so is each setting of [`OVER`] with each option it
/// changes, and then with what [`SHUT`] takes back. A pick that waits on
/// others is varied with each ([`waiting`]), and so is a toggle that
/// requires any one of several picks.
pub(crate) fn variants() -> Result<Vec<Variant>> {
    let domains = domains()?;
    let base = base();
    let domain = |id: Setting| domains.iter().find(|d| d.id == id.into());
    let mut out: Vec<Variant> = Vec::new();
    for group in JOINT {
        // The combination of every base value is the base.
        for overlay in combos(group, &domains)?.into_iter().skip(1) {
            out.push(Variant {
                key: overlay.clone(),
                overlay,
                from: None,
                beside: None,
            });
        }
    }
    let joint = |id: Setting| JOINT.iter().any(|g| g.contains(&id));
    let alone = |d: &&Domain| !matches!(d.id, Id::Setting(id) if joint(id));
    for d in domains.iter().filter(alone) {
        let needed = needed(d.id);
        for value in d.values.iter().skip(1) {
            if !waits(d.id, value).is_empty() {
                continue;
            }
            let mut overlay = Settings::from([(d.id, value.clone())]);
            let mut key = overlay.clone();
            let from = match (needed.clone(), parent(d.id, &domains, &base)) {
                (None, _) => None,
                // The base holds it already. A pick of an option that varies
                // still picks this one out: a fixed price only under Fixed.
                (Some((p, v)), None) => {
                    if domain(p).is_some() {
                        key.set(p, v);
                    }
                    None
                }
                (_, Some((p, v))) if joint(p) => {
                    key.set(p, v.clone());
                    let mut with_parent = Settings::from([(p, v)]);
                    // A parent in a group comes with its group's base values.
                    if let Some(g) = JOINT.iter().find(|g| g.contains(&p)) {
                        for &id in g.iter().filter(|id| **id != p) {
                            let first = domain(id).map(|x| x.values[0].clone());
                            with_parent.set(id, first.unwrap_or_default());
                        }
                    }
                    overlay.lay(with_parent.clone());
                    let at = out.iter().position(|v| v.overlay == with_parent);
                    Some(at.with_context(|| format!("no seed with {p} on for {}", d.id))?)
                }
                // Varied from the seed with its parent's value, and only
                // where that seed holds. The parent's own seed is the first
                // to hold it: options come in order, a parent first.
                (_, Some((p, v))) => {
                    let at = (out.iter().position(|o| o.key.get(p) == Some(&v)))
                        .with_context(|| format!("no seed with {p} at {v} for {}", d.id))?;
                    overlay.lay(out[at].overlay.clone());
                    key.lay(out[at].key.clone());
                    Some(at)
                }
            };
            out.push(Variant {
                overlay,
                key,
                from,
                beside: None,
            });
        }
    }
    for (over, kind) in (OVER.iter()).flat_map(|(over, on)| on.iter().map(move |&k| (*over, k))) {
        let alone = Settings::from([(Id::from(kind), Value::Bool(true))]);
        let from = (out.iter().position(|v| v.overlay == alone))
            .with_context(|| format!("no seed with {kind} alone"))?;
        let overlay = alone.with(over, true);
        out.push(Variant {
            key: overlay.clone(),
            overlay,
            from: Some(from),
            beside: None,
        });
    }
    let (over, shut, kinds) = SHUT;
    let freed = Settings::new().with(Setting::GerudoFortress, shut);
    let beside = seed_with(&out, &domains, &freed)?.context("the base shuts it already")?;
    for &kind in kinds {
        let both = Settings::from([(Id::from(kind), Value::Bool(true))]).with(over, true);
        let from = (out.iter().position(|v| v.overlay == both))
            .with_context(|| format!("no seed with {over} and {kind}"))?;
        let mut overlay = both.clone();
        overlay.lay(out[beside].overlay.clone());
        out.push(Variant {
            overlay,
            key: both.with(Setting::GerudoFortress, shut),
            from: Some(from),
            beside: Some(beside),
        });
    }
    // A split's parts right after its option: what waits on the option is
    // varied beside each.
    let place = |d: &&Domain| match d.id {
        Id::Setting(id) | Id::Part(id, _) => domains.iter().position(|d| d.id == id.into()),
    };
    let mut waiters: Vec<&Domain> = domains.iter().filter(alone).collect();
    waiters.sort_by_key(place);
    for d in waiters {
        for value in d.values.iter().skip(1) {
            let more = waiting(&out, &domains, d.id, value)?;
            out.extend(more);
        }
    }
    Ok(out)
}

/// Every combination of `group`'s values, the base's first.
fn combos(group: &[Setting], domains: &[Domain]) -> Result<Vec<Settings>> {
    let mut combos: Vec<Settings> = vec![Settings::new()];
    for &id in group {
        let d = (domains.iter().find(|d| d.id == id.into()))
            .with_context(|| format!("{id} in JOINT isn't offered"))?;
        combos = (combos.into_iter())
            .flat_map(|c| {
                d.values
                    .iter()
                    .map(move |v| c.clone().with(d.id, v.clone()))
            })
            .collect();
    }
    Ok(combos)
}

/// The [`JOINT`] variants golden's cases take: each group's combinations
/// cut to a greedy all-pairs cover, so every value of each member meets
/// every value of each other member in some case. The export still builds
/// every combination; only what the tests check thins out.
pub(crate) fn paired() -> Result<Vec<Settings>> {
    let domains = domains()?;
    let mut out = Vec::new();
    for group in JOINT {
        let combos = combos(group, &domains)?;
        let pairs = |c: &Settings| -> BTreeSet<String> {
            let one: Vec<String> = c.iter().map(|(k, v)| format!("{k}={v}")).collect();
            let mut out = BTreeSet::new();
            for (i, a) in one.iter().enumerate() {
                out.extend(one[i + 1..].iter().map(|b| format!("{a} {b}")));
            }
            out
        };
        let (base, rest) = combos.split_first().context("a group has no combination")?;
        let mut left: BTreeSet<String> = rest.iter().flat_map(pairs).collect();
        // The base is a case of its own.
        left.retain(|p| !pairs(base).contains(p));
        let mut picked = BTreeSet::new();
        while !left.is_empty() {
            let gain = |c: &Settings| pairs(c).intersection(&left).count();
            // The first of the most gained, so the cover is the same each run.
            let (at, best) = (rest.iter().enumerate())
                .rev()
                .max_by_key(|(_, c)| gain(c))
                .context("pairs no combination covers")?;
            left.retain(|p| !pairs(best).contains(p));
            picked.insert(at);
        }
        out.extend(picked.into_iter().map(|at| rest[at].clone()));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::OPTIONS;
    use zootr_ids::settings::{BossKeys, DungeonKeys, GerudoFortress, KeyMode, KeyRings, Scrubs};

    /// Every value of each joint member meets every value of each other
    /// member in a paired case or the base, from far fewer cases than
    /// every combination.
    #[test]
    fn paired_meets_every_pair_of_values() {
        let domains = domains().unwrap();
        let paired = paired().unwrap();
        for group in JOINT {
            let combos = combos(group, &domains).unwrap();
            let cases: Vec<&Settings> = std::iter::once(&combos[0])
                .chain(paired.iter().filter(|c| {
                    c.known()
                        .all(|(id, _)| group.iter().any(|&g| id == g.into()))
                }))
                .collect();
            for (i, a) in group.iter().enumerate() {
                for b in &group[i + 1..] {
                    let values = |id: Setting| {
                        let id = Id::from(id);
                        &domains.iter().find(|d| d.id == id).unwrap().values
                    };
                    for va in values(*a) {
                        for vb in values(*b) {
                            let met = cases
                                .iter()
                                .any(|c| c.get(*a) == Some(va) && c.get(*b) == Some(vb));
                            assert!(met, "{a}={va} never meets {b}={vb}");
                        }
                    }
                }
            }
            // A pair's pairs are its every combination.
            assert!(
                group.len() == 2 || cases.len() * 4 < combos.len(),
                "{group:?}: {} cases",
                cases.len()
            );
        }
    }

    /// Dream World Breakables waits on any of three, so each has its seed
    /// with it on: with the pots' alone, the world would lack the rest.
    #[test]
    fn dream_world_breakables_is_varied_with_each_kind() {
        let all = variants().unwrap();
        for kind in [Setting::Pots, Setting::Crates, Setting::Grass] {
            let both = Settings::from([(Id::from(kind), Value::Bool(true))])
                .with(Setting::DreamBreakables, true);
            let v = all.iter().find(|v| v.overlay == both);
            let from = &all[v.unwrap().from.unwrap()];
            assert_eq!(from.overlay.known().count(), 1, "{kind}");
        }
    }

    /// With every carpenter freed the Gerudo Thief's rematch never opens,
    /// so its pots and crates are varied with that too.
    #[test]
    fn the_thiefs_shut_room_is_varied_with_what_breaks_in_it() {
        let all = variants().unwrap();
        for kind in [Setting::Pots, Setting::Crates] {
            let key = Settings::from([(Id::from(kind), Value::Bool(true))])
                .with(Setting::DreamBreakables, true)
                .with(Setting::GerudoFortress, GerudoFortress::Freed);
            let v = all.iter().find(|v| v.key == key).unwrap();
            let beside = &all[v.beside.unwrap()];
            assert_eq!(beside.overlay.get(kind), None, "{kind}");
            assert_eq!(v.overlay.get(Setting::DreamBreakables), Some(&true.into()));
        }
    }

    /// Where `all` has the seed `key` picks out.
    fn at(all: &[Variant], key: &Settings) -> Option<usize> {
        all.iter().position(|v| v.key == *key)
    }

    /// The two picks that shuffle small keys, each with `rings`.
    fn shuffled(rings: KeyRings) -> [Settings; 2] {
        [DungeonKeys::OwnDungeon, DungeonKeys::Anywhere].map(|keys| {
            Settings::new()
                .with(Setting::Keys, keys)
                .with(Setting::KeyRings, rings)
        })
    }

    /// `id` at `value` is varied from random rings' own seed, and beside
    /// each dungeon's own ring.
    fn varied_with_each_ring(all: &[Variant], id: Setting, value: Value) {
        for random in shuffled(KeyRings::Random) {
            let held = random.clone().with(id, value.clone());
            let own = at(all, &held).unwrap();
            assert_eq!(all[own].from, at(all, &random));
            for d in zootr_ids::keys::DUNGEONS {
                let part = zootr_logic::keys::part(d);
                let ring = &all[at(all, &held.clone().with(part, KeyMode::Rings)).unwrap()];
                assert_eq!(ring.from, Some(own), "{d}");
                let alone = at(all, &random.clone().with(part, KeyMode::Rings));
                assert!(alone.is_some() && ring.beside == alone, "{d}");
            }
        }
    }

    /// Key rings wait for small keys to be shuffled, so each pick is
    /// varied with both that do, never alone.
    #[test]
    fn key_rings_are_varied_with_each_way_small_keys_are_shuffled() {
        let all = variants().unwrap();
        for rings in [KeyRings::On, KeyRings::Random] {
            for key in shuffled(rings) {
                let v = &all[at(&all, &key).unwrap()];
                let from = &all[v.from.unwrap()].overlay;
                assert_eq!(from.get(Setting::Keys), key.get(Setting::Keys));
                assert_eq!(from.get(Setting::KeyRings), None);
            }
        }
        assert!(
            (all.iter().filter(|v| v.key.has(Setting::KeyRings))).all(|v| v.key.has(Setting::Keys))
        );
    }

    /// Boss keys on their key rings wait for rings, so the pick is varied
    /// with each way there are some, never alone, and with random rings
    /// beside each dungeon's own.
    #[test]
    fn boss_keys_on_rings_are_varied_with_the_rings() {
        let all = variants().unwrap();
        let on_rings = Value::from(BossKeys::Rings);
        let held = |v: &&Variant| v.overlay.get(Setting::BossKeys) == Some(&on_rings);
        for v in all.iter().filter(held) {
            let rings = v.key.get(Setting::KeyRings);
            let dealt = [KeyRings::On, KeyRings::Random].map(Value::from);
            assert!(rings.is_some_and(|k| dealt.contains(k)), "{:?}", v.key);
        }
        for key in shuffled(KeyRings::On) {
            assert!(at(&all, &key.with(Setting::BossKeys, BossKeys::Rings)).is_some());
        }
        varied_with_each_ring(&all, Setting::BossKeys, on_rings);
    }

    /// A spare key comes where a dungeon's keys come one at a time, so the
    /// toggle is varied with no rings and with random ones, never alone,
    /// and with those beside each dungeon's own ring.
    #[test]
    fn spare_keys_are_varied_with_each_way_keys_come_one_at_a_time() {
        let all = variants().unwrap();
        for key in shuffled(KeyRings::Off) {
            assert!(at(&all, &key.with(Setting::SpareSmallKeys, true)).is_some());
        }
        varied_with_each_ring(&all, Setting::SpareSmallKeys, true.into());
        let on = Value::Bool(true);
        let held = |v: &&Variant| v.overlay.get(Setting::SpareSmallKeys) == Some(&on);
        let dungeons = zootr_ids::keys::DUNGEONS.len();
        assert_eq!(all.iter().filter(held).count(), 2 * (2 + dungeons));
    }

    /// Each player's world rolls the prices, and only the app reads the
    /// drops, so the export builds no seed for either.
    #[test]
    fn a_setting_that_changes_no_row_builds_no_seed() {
        assert!(OPTIONS.iter().any(|&id| changes_no_row(id)));
        let idle = |(id, _): (Id, &Value)| matches!(id, Id::Setting(id) if changes_no_row(id));
        for v in variants().unwrap() {
            assert!(!v.overlay.known().any(idle), "{:?}", v.overlay);
        }
    }

    /// A file from a world before these options opens with what that
    /// world always held: chests, Business Scrubs and the race.
    #[test]
    fn an_older_file_keeps_chests_scrubs_and_the_race() {
        let base = base();
        for id in [Setting::Chests, Setting::RunningRace] {
            assert_eq!(base.get(id), Some(&Value::Bool(true)), "{id}");
        }
        let all = Value::from(Scrubs::All);
        assert_eq!(base.get(Setting::Scrubs), Some(&all));
        let scrubs = domains()
            .unwrap()
            .into_iter()
            .find(|d| d.id == Setting::Scrubs.into());
        assert_eq!(scrubs.unwrap().values[0], all);
    }
}
