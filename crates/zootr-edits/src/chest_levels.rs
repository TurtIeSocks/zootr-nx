//! A chest dealt a level of an upgrade line gives the level Link needs,
//! and one dealt a key ring or boss key copy credits its dungeon, both in
//! the chest's own flow rather than by the hook. A chest's get
//! event replaces its default one, and every event a chest runs to give its
//! item (each chest flow's `Success`, and Mido's, which sets a Navi flag
//! first) ends in one call naming the item. Each gets a copy per such item:
//! the call naming it, behind the pouch questions a gift asks
//! (`gifts/levels.rs`) or followed by the key's credit. An event row of the copy's name runs it, and each
//! chest holding the item names the copy of the event it runs.

use std::collections::{BTreeMap, HashMap};

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, EventKind, Flowchart, Value};
use ounce_romfs::Romfs;

use crate::checks::{self, DROP_ACTOR, Dropped, GYAML, str_field};
use crate::chest_twins::Twins;
use crate::copies::Sets;
use crate::events::Flows;
use crate::flows::{self, Model, Rewrites};
use crate::gifts::levels;
use crate::known::{EntryName, FlowName, ItemName, entry, field, scene};
use crate::progressive::Lines;
use crate::rsdb::{self, Events, Runs};

/// The chest flows.
const FLOWS: [&FlowName; 2] = [scene::SY_TREASUREBOX, scene::SY_TREASUREBOX_SMALL];

/// The event, and the entry it runs, standing in for `base` to give `item`
/// by level.
fn event(base: &str, item: &ItemName) -> String {
    format!("{base}_Zootr_{item}")
}

/// A chest event a copy stands in for: the row, and the flow and entry it
/// runs.
#[derive(Debug, PartialEq)]
pub(crate) struct Base {
    pub(crate) event: String,
    pub(crate) flow: String,
    pub(crate) entry: String,
}

/// The events in `runs` that run a chest flow's `Success`, or an entry
/// named for it (`Success_` and a suffix, as Mido's), not the shared `Success_` itself.
pub(crate) fn bases(runs: &BTreeMap<String, Runs>) -> Vec<Base> {
    let success = |e: &str| {
        e == entry::SUCCESS.get()
            || e.starts_with(entry::SUCCESS_.get()) && e != entry::SUCCESS_.get()
    };
    let chest = |f: &str| FLOWS.iter().any(|c| ***c == *f);
    (runs.iter())
        .filter_map(|(event, (flow, entry))| {
            let entry = entry.as_deref().filter(|e| success(e) && chest(flow))?;
            Some(Base {
                event: event.clone(),
                flow: flow.clone(),
                entry: entry.to_owned(),
            })
        })
        .collect()
}

/// What a copy does about its item.
#[derive(Debug, PartialEq)]
enum Gives {
    /// Picks the level Link needs.
    Level,
    /// Gives it, then sets its credit, a Bool.
    Bool(String),
    /// Gives it, then sets its credit, an Int.
    Int(String, i32),
    /// Gives it, then sets a key ring's two: its counter and its boss key.
    Ring(String, i32, String),
}

/// The items a seed's chests give through a copy, and the chest events
/// each gets a copy of.
pub struct Levels {
    items: BTreeMap<ItemName, Gives>,
    bases: Vec<Base>,
    lines: Lines,
}

impl Levels {
    /// The items in `drops` a copy gives: line items when progressive items
    /// are on, and the key copies `credits` names. The `twins` are bases
    /// too.
    pub fn new(
        romfs: &Romfs,
        drops: &HashMap<u64, Dropped>,
        progressive: Lines,
        credits: Vec<(ItemName, Sets)>,
        twins: &Twins,
    ) -> Result<Self> {
        // An add stays the hook's alone: it credits the copy from any holder,
        // so the chest adding too would count the key twice.
        let set = (credits.into_iter()).filter_map(|(key, sets)| match sets {
            Sets::Bool(name) => Some((key, Gives::Bool(name))),
            Sets::Int(name, value) => Some((key, Gives::Int(name, value))),
            Sets::Ring {
                counter,
                keys,
                boss,
            } => Some((key, Gives::Ring(counter, keys, boss))),
            Sets::Add(..) => None,
        });
        let mut credits: HashMap<ItemName, Gives> = set.collect();
        let mut items = BTreeMap::new();
        for item in drops.values().map(|d| &d.item) {
            let level = || progressive.climbs(item).map(|_| Gives::Level);
            let gives = credits.remove(item).or_else(level);
            if let Some(g) = gives {
                items.entry(*item).or_insert(g);
            }
        }
        let bases = if items.is_empty() {
            vec![]
        } else {
            let mut runs = rsdb::events(romfs)?;
            runs.extend(twins.runs());
            bases(&runs)
        };
        let lines = progressive;
        Ok(Self {
            items,
            bases,
            lines,
        })
    }

    /// Add each copy to its chest flow.
    pub fn give(&self, flows: &Flows, rewrites: &mut Rewrites) -> Result<()> {
        if self.items.is_empty() {
            return Ok(());
        }
        let models = Models {
            level: levels::model(flows)?,
            set_bool: setter(rewrites.romfs())?,
        };
        for base in &self.bases {
            for (item, gives) in &self.items {
                rewrites
                    .edit(&base.flow, |f| {
                        entry(f, &models, base, item, gives, self.lines)
                    })
                    .with_context(|| format!("{} giving {item}", base.event))?;
            }
        }
        Ok(())
    }

    /// Add the event row running each copy, like its base's row.
    pub fn events(&self, events: &mut Events) -> Result<()> {
        for base in &self.bases {
            for item in self.items.keys() {
                events.copy(&event(&base.event, item), &base.event)?;
            }
        }
        Ok(())
    }

    /// Name, as the get event of each chest in `root` holding one of the
    /// items, the copy of the event it runs: its own when it keeps one,
    /// else its holder's default. A chest whose event is no base (a scene)
    /// is left to the hook, and so is a Dream World chest: once it gave its
    /// item the hook makes it give its vanilla drop through `ContentName`,
    /// which a copy, naming its item, never reads. `defaults` caches each
    /// holder's default event.
    /// Returns how many were named.
    pub fn name(
        &self,
        romfs: &Romfs,
        root: &mut Byml,
        defaults: &mut HashMap<String, Option<String>>,
    ) -> Result<usize> {
        let mut named = 0;
        for actor in checks::actors_mut(root)? {
            if checks::hash_of(actor).is_some_and(crate::dream::is_check) {
                continue;
            }
            let gyaml = str_field(actor, GYAML).unwrap_or_default().to_owned();
            let Some(dynamic) = actor.as_mut_map()?.get_mut(checks::DYNAMIC) else {
                continue;
            };
            let held = str_field(dynamic, DROP_ACTOR).map(ItemName::of);
            let Some(item) = held.filter(|i| self.items.contains_key(i)) else {
                continue;
            };
            let kept = str_field(dynamic, field::GET_EVENT_NAME).map(str::to_owned);
            let runs = match kept {
                Some(event) => Some(event),
                None => default(romfs, &gyaml, defaults)?,
            };
            let Some(base) = runs.filter(|r| self.bases.iter().any(|b| b.event == *r)) else {
                continue;
            };
            let event = Byml::String(event(&base, &item).into());
            dynamic
                .as_mut_map()?
                .insert(field::GET_EVENT_NAME.get().into(), event);
            named += 1;
        }
        Ok(named)
    }
}

/// The get event chest `gyaml` runs when its placement names none, cached
/// in `defaults`.
pub(crate) fn default(
    romfs: &Romfs,
    gyaml: &str,
    defaults: &mut HashMap<String, Option<String>>,
) -> Result<Option<String>> {
    if let Some(d) = defaults.get(gyaml) {
        return Ok(d.clone());
    }
    let d = crate::tools::blackboard_string(romfs, gyaml, field::GET_EVENT_NAME)?;
    defaults.insert(gyaml.to_owned(), d.clone());
    Ok(d)
}

/// The flow events a copy is built from.
struct Models {
    /// The questions a level is picked by.
    level: levels::Asks,
    /// A GameData Bool setter.
    set_bool: Model,
}

/// The small chest flow's GameData Bool setter (Mido's Navi flag).
pub(crate) fn setter(romfs: &Romfs) -> Result<Model> {
    let small = flows::timeline(romfs, scene::SY_TREASUREBOX_SMALL)?;
    Model::first(&small, flows::SET_BOOL)
}

/// Add to chest flow `f` the copy of `base` giving `item`: its entry,
/// whose call to `Success_` names `item`, behind the pouch questions for a
/// level or followed by the credit for a key.
fn entry(
    f: &mut Flowchart,
    models: &Models,
    base: &Base,
    item: &ItemName,
    gives: &Gives,
    lines: Lines,
) -> Result<()> {
    let copied = flows::copy_entry(f, &base.entry, &event(&base.event, item))?;
    let mut calls = copied.into_values().filter(|&e| {
        matches!(&f.events[e as usize].kind, EventKind::SubFlow { entry_point, .. }
            if *entry_point == **entry::SUCCESS_)
    });
    let at = calls.next().context("never calls Success_")?;
    ensure!(calls.next().is_none(), "calls Success_ twice");
    let call = flows::params_mut(&mut f.events[at as usize].kind);
    flows::set(call, field::CONTENT_NAME, flows::string(item))?;
    let set_bool = |f: &mut Flowchart, name: &str| {
        flows::set_after(f, &models.set_bool, at, name, Value::Bool(vec![true]))
    };
    let set_int = |f: &mut Flowchart, name: &str, value: i32| {
        let set = int_setter(models, entry::EVENT_TRIGGER_SET_GAME_DATA_INT);
        flows::set_after(f, &set, at, name, Value::Int(vec![value]))
    };
    match gives {
        Gives::Level => levels::by_level_at(f, &models.level, item, at, lines),
        Gives::Bool(name) => set_bool(f, name),
        Gives::Int(name, value) => set_int(f, name, *value),
        // Each goes right after the call, so the counter's runs first.
        Gives::Ring(counter, keys, boss) => {
            set_bool(f, boss)?;
            set_int(f, counter, *keys)
        }
    }
}

/// The small chest's Bool setter retargeted to `action`, an Int action
/// taking the same params.
fn int_setter(models: &Models, action: &EntryName) -> Model {
    Model {
        name: action.get(),
        ..models.set_bool.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::KeyModes;
    use crate::known::{actor, item};
    use crate::settings::{BossKeys, DungeonKeys};

    /// What each key copy sets, with the temples' boss keys on their rings.
    fn sets() -> Vec<(ItemName, Sets)> {
        let modes = KeyModes::fixed(DungeonKeys::Rings).with_bosses(BossKeys::Rings);
        crate::key_tints::sets(true.into(), &modes, false)
    }

    /// The first boss key copy, the first ring alone and the first with its
    /// boss key, with what each sets.
    fn keys() -> Vec<(ItemName, Sets)> {
        let first = |kind: fn(&Sets) -> bool| sets().into_iter().find(|(_, s)| kind(s)).unwrap();
        vec![
            first(|s| matches!(s, Sets::Bool(_))),
            first(|s| matches!(s, Sets::Int(..))),
            first(|s| matches!(s, Sets::Ring { .. })),
        ]
    }

    /// A seed's copies with the Hookshot and [`keys`] dealt, and a rupee
    /// that needs none.
    fn hookshot(romfs: &Romfs) -> Levels {
        let mut drops = HashMap::from([
            (1, Dropped::from(item::HOOKSHOT)),
            (2, Dropped::from(item::OBJ_RUPEE_RED)),
        ]);
        for (n, (key, _)) in (3..).zip(keys()) {
            drops.insert(n, Dropped::from(key));
        }
        Levels::new(
            romfs,
            &drops,
            Lines::climbing(),
            sets(),
            &Twins::load(romfs).unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn keysanity_s_small_keys_are_left_to_the_hook() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let sets =
            crate::key_tints::sets(true.into(), &KeyModes::fixed(DungeonKeys::Singles), false);
        let drops = (1..)
            .zip(&sets)
            .map(|(n, (key, _))| (n, Dropped::from(key)));
        let twins = Twins::load(&romfs).unwrap();
        let drops = drops.collect();
        let levels = Levels::new(&romfs, &drops, Lines::default(), sets.clone(), &twins).unwrap();
        for (key, s) in &sets {
            let added = matches!(s, Sets::Add(..));
            assert_eq!(levels.items.contains_key(key), !added, "{key}");
        }
    }

    #[test]
    fn the_bases_are_both_chest_flows_and_mido_s_chests_in_both() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let levels = hookshot(&romfs);
        let mut runs: Vec<(&str, &str)> = (levels.bases.iter())
            .map(|b| (b.flow.as_str(), b.entry.as_str()))
            .collect();
        runs.sort();
        let (big, small) = (
            scene::SY_TREASUREBOX.get(),
            scene::SY_TREASUREBOX_SMALL.get(),
        );
        assert_eq!(runs.len(), 4, "{runs:?}");
        assert_eq!(runs[0], (big, entry::SUCCESS.get()));
        // Mido's twin, for a grown chest (`chest_twins`).
        assert!(runs[1].0 == big && runs[1].1.starts_with(entry::SUCCESS_.get()));
        assert_eq!(runs[2], (small, entry::SUCCESS.get()));
        assert!(runs[3].0 == small && runs[3].1.starts_with(entry::SUCCESS_.get()));
    }

    #[test]
    fn each_base_gives_a_line_item_by_the_pouch() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let flows = Flows::shared(&romfs).unwrap();
        let mut rewrites = Rewrites::new(&romfs);
        let levels = hookshot(&romfs);
        let twins = Twins::load(&romfs).unwrap();
        twins.write_moved(&mut rewrites).unwrap();
        levels.give(&flows, &mut rewrites).unwrap();
        for base in &levels.bases {
            let data = &rewrites[&flows::rel(&base.flow)];
            let flow = Flowchart::parse(data).unwrap().unwrap();
            let name = event(&base.event, item::HOOKSHOT);
            assert!(flow.entry(&name).is_some(), "{name}");
            let text = flows::render(&flow);
            let asks = format!("Actor=\"{}\"", item::HOOKSHOT.get());
            assert!(text.contains(&asks), "{} never asks {asks}", base.flow);
            let gives = format!("ContentName=\"{}\"", item::LONGSHOT.get());
            assert!(text.contains(&gives), "{} never gives {gives}", base.flow);
        }
    }

    #[test]
    fn each_base_credits_a_key_right_after_its_call() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let flows = Flows::shared(&romfs).unwrap();
        let mut rewrites = Rewrites::new(&romfs);
        let levels = hookshot(&romfs);
        let twins = Twins::load(&romfs).unwrap();
        twins.write_moved(&mut rewrites).unwrap();
        levels.give(&flows, &mut rewrites).unwrap();
        for base in &levels.bases {
            let data = &rewrites[&flows::rel(&base.flow)];
            let flow = Flowchart::parse(data).unwrap().unwrap();
            for (key, sets) in keys() {
                let mut after = (flow.events.iter())
                    .find_map(|e| match &e.kind {
                        EventKind::SubFlow { params, next, .. }
                            if flows::param(params, field::CONTENT_NAME) == Some(&key) =>
                        {
                            *next
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("{} never gives {key}", base.event));
                let bool = |n| {
                    let set = entry::EVENT_TRIGGER_SET_GAME_DATA_BOOL;
                    (set, n, Value::Bool(vec![true]))
                };
                let int = |n, v| {
                    let set = entry::EVENT_TRIGGER_SET_GAME_DATA_INT;
                    (set, n, Value::Int(vec![v]))
                };
                let runs = match &sets {
                    Sets::Bool(n) => vec![bool(n)],
                    Sets::Int(n, v) => vec![int(n, *v)],
                    Sets::Ring {
                        counter,
                        keys,
                        boss,
                    } => vec![int(counter, *keys), bool(boss)],
                    Sets::Add(..) => panic!("no add in keys()"),
                };
                for (setter, name, value) in runs {
                    let EventKind::Action {
                        actor,
                        action,
                        params,
                        next,
                    } = &flow.events[after as usize].kind
                    else {
                        panic!("{key}'s call isn't followed by a set of {name}");
                    };
                    let ran = &flow.actor_of(*actor).actions[*action as usize];
                    assert_eq!(ran, setter.get(), "{key}");
                    assert_eq!(flows::param(params, flows::GAME_DATA), Some(name.as_str()));
                    assert_eq!(flows::held(params, field::VALUE), Some(&value), "{key}");
                    after = next.unwrap_or(after);
                }
            }
        }
    }

    #[test]
    fn a_chest_holding_a_line_item_names_the_copy_of_the_event_it_runs() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let levels = hookshot(&romfs);
        let mido = (levels.bases.iter())
            .find(|b| b.entry != **entry::SUCCESS)
            .map(|b| b.event.clone())
            .unwrap();
        let placed = |hash: u64, gyaml: &str, item: &ItemName, event: Option<&str>| {
            let mut dynamic = vec![(DROP_ACTOR.get(), Byml::from(item.get()))];
            dynamic.extend(event.map(|e| (field::GET_EVENT_NAME.get(), Byml::from(e))));
            Byml::from_iter([
                ("Hash", Byml::from(hash)),
                (GYAML, gyaml.into()),
                (crate::checks::DYNAMIC, Byml::from_iter(dynamic)),
            ])
        };
        let chest =
            |gyaml: &str, item: &ItemName, event: Option<&str>| placed(1, gyaml, item, event);
        let small = actor::OBJ_T_BOX_A_01;
        let mut root = Byml::from_iter([(
            "Actors",
            Byml::from(vec![
                chest(actor::OBJ_T_BOX_A_02, item::HOOKSHOT, None),
                chest(small, item::HOOKSHOT, None),
                chest(small, item::HOOKSHOT, Some(&mido)),
                chest(small, item::HOOKSHOT, Some("FakeScene_Open")),
                chest(small, item::OBJ_RUPEE_RED, None),
                placed(crate::dream::CHESTS[0].hash(), small, item::HOOKSHOT, None),
            ]),
        )]);
        let n = levels.name(&romfs, &mut root, &mut HashMap::new()).unwrap();
        assert_eq!(n, 3);
        let actors = checks::actors_mut(&mut root).unwrap();
        let named: Vec<Option<&str>> = (actors.iter())
            .map(|a| {
                str_field(
                    &a.as_map().unwrap()[crate::checks::DYNAMIC],
                    field::GET_EVENT_NAME,
                )
            })
            .collect();
        let copy = |base: &str| event(base, item::HOOKSHOT);
        assert_eq!(named[0], Some(&*copy(scene::SY_TREASUREBOX)));
        assert_eq!(named[1], Some(&*copy(scene::SY_TREASUREBOX_SMALL)));
        assert_eq!(named[2], Some(&*copy(&mido)));
        assert_eq!(named[3], Some("FakeScene_Open"));
        assert_eq!(named[4], None);
        // The Dream World chest is the hook's.
        assert_eq!(named[5], None);
    }

    #[test]
    fn levels_need_progressive_items_and_keys_their_credits() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let drops = HashMap::from([(1, Dropped::from(item::HOOKSHOT))]);
        let twins = Twins::load(&romfs).unwrap();
        let off = Levels::new(&romfs, &drops, Lines::default(), vec![], &twins).unwrap();
        assert!(off.items.is_empty() && off.bases.is_empty());
        assert_eq!(
            hookshot(&romfs).items.get(item::HOOKSHOT),
            Some(&Gives::Level)
        );
        let (ring, Sets::Bool(flag)) = keys().swap_remove(0) else {
            panic!("a ring's credit is a Bool");
        };
        assert_eq!(hookshot(&romfs).items.get(&ring), Some(&Gives::Bool(flag)));
    }
}
