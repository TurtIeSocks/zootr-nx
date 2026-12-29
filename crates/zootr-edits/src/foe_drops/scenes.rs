//! The scenes that call an enemy by its actor's name, and its marked copy
//! goes by another. One that calls an enemy who isn't there passes him by,
//! but one that waits for him to be there waits for good.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, ensure};
use ounce_formats::{Actor, EventKind, Flowchart, Link, Value};
use ounce_romfs::Romfs;

use super::{kinds, marked};
use crate::checks::{self, ItemCheck, hash_of};
use crate::enemies::shuffle::EnemyMap;
use crate::flows::{self, GAME_DATA, IS_BOOL, IS_EXP, Model, Rewrites, params_mut, string};
use crate::holders::links::Links;
use crate::known::{ActorName, FlowName, actor, flow, scene};
use crate::marks;
use crate::picked::got;
use crate::pickups::foes;
use crate::settings::{NewGame, Setting};

/// Each flow that calls a mini-boss by its actor's name: its scenes, and
/// the doors that show it.
const MINI_BOSS_CALLS: [(&FlowName, &ActorName); 14] = [
    (
        flow::FIRE_TEMPLE_GIMMICK,
        actor::ENEMY_MIDDLE_BOSS_FLARE_DANCER,
    ),
    (
        flow::SAGE_OF_WATER_FOCUS_GIMMICK,
        actor::ENEMY_MIDDLE_BOSS_DARK_LINK,
    ),
    (flow::GET_STONE_OF_WATER, actor::ENEMY_MIDDLE_BOSS_BIG_OCTO),
    (
        scene::INSIDE_JABU_JABU_0030,
        actor::ENEMY_MIDDLE_BOSS_BIG_OCTO,
    ),
    (scene::FOREST_TEMPLE_0011, actor::ENEMY_POE_BETH),
    (scene::FOREST_TEMPLE_0012, actor::ENEMY_POE_JOELLE),
    (scene::FOREST_TEMPLE_0013, actor::ENEMY_POE_AMY),
    (scene::FOREST_TEMPLE_0014, actor::ENEMY_POE_AMY),
    (scene::FOREST_TEMPLE_0015, actor::ENEMY_MIDDLE_BOSS_POE_MEG),
    (scene::FOREST_TEMPLE_0017, actor::ENEMY_MIDDLE_BOSS_POE_MEG),
    (scene::FOREST_TEMPLE_0021, actor::ENEMY_POE_BETH),
    (scene::FOREST_TEMPLE_0022, actor::ENEMY_POE_BETH),
    (scene::FOREST_TEMPLE_0031, actor::ENEMY_POE_JOELLE),
    (scene::FOREST_TEMPLE_0032, actor::ENEMY_POE_JOELLE),
];

/// Have each mini-boss's scenes call its marked copy, the only one that
/// ever stands while its check is dealt.
fn mini_bosses(rewrites: &mut Rewrites, new_game: &NewGame) -> Result<()> {
    if !new_game.on.has(Setting::EnemyDropsMiniBosses) {
        return Ok(());
    }
    for (flow, foe) in MINI_BOSS_CALLS {
        let called = [Some(foe), marks::foes::worn(foe)];
        rewrites.edit(flow, |f| {
            for foe in called.into_iter().flatten() {
                ensure!(
                    flows::recast(f, foe, &marked(foe)?),
                    "it doesn't call {foe}"
                );
            }
            Ok(())
        })?;
    }
    Ok(())
}

/// Each flow that calls an enemy with a plain twin: the doors and switches
/// that show one, the hands' grabs, and three scenes.
const FLOWS: [&FlowName; 11] = [
    flow::COMMON_DUNGEON_OPEN_SHUTTER_MOVE,
    flow::DEFEAT_GANON,
    flow::DODONGO_CAVERN_FOCUS_ON_GIMMICK,
    flow::ENEMY_WALLMASTER_RETURN_TO_ENTRANCE,
    flow::FOREST_TEMPLE_GIMMICK,
    flow::INSIDE_JABU_JABU_BELLY_FOCUS_GIMMICK,
    flow::SAGE_OF_SPIRIT_FOCUS_ON_GIMMICK,
    flow::SAGE_OF_WATER_FOCUS_GIMMICK,
    scene::DODONGO_CAVE_0020,
    scene::FOREST_TEMPLE_0007,
    scene::SACRED_FOREST_0000,
];

/// Have every scene call the enemy that stands: the marked copy of each of
/// `pieces` until its item is picked up, the plain one from then on.
pub fn write(
    rewrites: &mut Rewrites,
    new_game: &NewGame,
    pieces: &[ItemCheck],
    links: &Links,
) -> Result<()> {
    mini_bosses(rewrites, new_game)?;
    let twinned = |foe: &&ActorName| !MINI_BOSS_CALLS.iter().any(|(_, mini)| *mini == *foe);
    let mut foes = kinds(pieces, &EnemyMap::new());
    foes.retain(twinned);
    if foes.is_empty() {
        return Ok(());
    }
    let romfs = rewrites.romfs();
    let taken = taken(romfs, pieces, links)?;
    let asks = flows::load(romfs, flow::DEFEAT_GANON)?.context("no asking")?;
    let asks = Model::first(&asks, IS_BOOL)?.asking(IS_EXP);
    for flow in FLOWS {
        rewrites.edit(flow, |f| {
            for foe in &foes {
                part(f, foe, &marked(foe)?, &asks, &taken)?;
            }
            Ok(())
        })?;
    }
    Ok(())
}

/// The BoolExp that holds once the item of an enemy is picked up, by his
/// actor and the name the scenes call his placement by. A few share a name,
/// and no scene calls those. By no name, his whole kind's.
type Taken = BTreeMap<(String, String), BTreeSet<String>>;

/// [`Taken`] of each of `pieces`.
fn taken(romfs: &Romfs, pieces: &[ItemCheck], links: &Links) -> Result<Taken> {
    let of: BTreeMap<u64, &ItemCheck> = (pieces.iter())
        .filter(|c| foes::holds(c))
        .map(|c| (c.placement(), c))
        .collect();
    let mut files: Vec<String> = of.values().map(|c| c.file.clone()).collect();
    files.sort();
    files.dedup();
    let named = checks::each_banc(romfs, &files, |_, doc| {
        let mut named = Vec::new();
        for actor in checks::actors(&doc.root)? {
            let check = hash_of(actor).and_then(|hash| of.get(&hash));
            let Some(check) = check else { continue };
            let foe = checks::str_field(actor, checks::GYAML).unwrap_or_default();
            let names = checks::str_field(actor, checks::LABEL)
                .into_iter()
                .chain([""]);
            for name in names {
                let called = (foe.to_owned(), name.to_owned());
                named.push((called, got(links.main(check.hash))));
            }
        }
        Ok(named)
    })?;
    let mut taken = Taken::new();
    for (called, flag) in named.into_iter().flatten() {
        taken.entry(called).or_default().insert(flag);
    }
    Ok(taken)
}

/// Have each event of `f` that calls `foe` call `to`, his marked copy, until
/// his flag of `taken` is set, asked as `asks` does. One that names no
/// placement means the only one of his kind. An action of whichever one is
/// there has both do it.
fn part(f: &mut Flowchart, foe: &str, to: &str, asks: &Model, taken: &Taken) -> Result<()> {
    for e in 0..f.events.len() as u16 {
        let Some(instance) = called(f, e, foe) else {
            continue;
        };
        let kind = &f.events[e as usize].kind;
        let acts =
            matches!(kind, EventKind::Action { actor, .. } if f.actor_of(*actor).name == foe);
        let unnamed = instance.is_empty();
        let either = unnamed && acts;
        let flags = taken.get(&(foe.to_owned(), instance));
        let flags = flags.filter(|flags| !unnamed || flags.len() == 1);
        ensure!(
            flags.is_none_or(|flags| flags.len() == 1),
            "{} calls two {foe}",
            f.name
        );
        let flag = flags.and_then(BTreeSet::first);
        if flag.is_none() && !either {
            continue;
        }
        let copy = f.push(f.events[e as usize].kind.clone());
        call(f, copy, foe, to);
        match flag {
            Some(flag) => {
                let links = f.links_to(e);
                let ask = asks.ask(f, [(GAME_DATA, string(flag))], e, copy)?;
                f.link_all(links, Some(ask))?;
            }
            None => f.link(Link::Next(e), Some(copy))?,
        }
    }
    Ok(())
}

/// The instance of `foe` event `e` calls, by its own actor or a param. An
/// actor the flow is handed is whoever its caller names.
fn called(f: &Flowchart, e: u16, foe: &str) -> Option<String> {
    let kind = &f.events[e as usize].kind;
    if let EventKind::Action { actor, .. } | EventKind::Switch { actor, .. } = kind {
        let actor = f.actor_of(*actor);
        if actor.name == foe {
            return (actor.argument.is_empty()).then(|| actor.secondary_name.clone());
        }
    }
    let params = flows::params_of(kind)?;
    let text = |key: &str| match params.iter().find(|(k, _)| k == key) {
        Some((_, Value::String(names))) => names.first().cloned(),
        _ => None,
    };
    params.iter().find_map(|(key, value)| match value {
        Value::ActorId { name, secondary } if name == foe => Some(secondary.clone()),
        Value::String(names) if names.iter().any(|n| n == foe) => {
            let of = key.strip_suffix("ActorName")?;
            let beside = ["InstanceName", "ActorInstanceName"].map(|name| format!("{of}{name}"));
            Some(beside.iter().find_map(|key| text(key)).unwrap_or_default())
        }
        _ => None,
    })
}

/// Have event `e` call `to` wherever it calls `foe`.
fn call(f: &mut Flowchart, e: u16, foe: &str, to: &str) {
    let renamed = |a: &Actor| Actor {
        name: to.to_owned(),
        ..a.clone()
    };
    let mut kind = f.events[e as usize].kind.clone();
    match &mut kind {
        EventKind::Action { actor, action, .. } if f.actor_of(*actor).name == foe => {
            let was = f.actor_of(*actor).clone();
            (*actor, *action) = f.action(&renamed(&was), &was.actions[*action as usize]);
        }
        EventKind::Switch { actor, query, .. } if f.actor_of(*actor).name == foe => {
            let was = f.actor_of(*actor).clone();
            (*actor, *query) = f.query(&renamed(&was), &was.queries[*query as usize]);
        }
        _ => {}
    }
    if flows::params_of(&kind).is_some() {
        for (_, value) in params_mut(&mut kind) {
            match value {
                Value::ActorId { name, secondary } if name == foe => {
                    let of = |a: &&Actor| a.name == foe && a.secondary_name == *secondary;
                    if let Some(was) = f.actors.iter().find(of).cloned() {
                        f.actor_like(&renamed(&was));
                    }
                    to.clone_into(name);
                }
                Value::String(names) => {
                    (names.iter_mut().filter(|n| *n == foe)).for_each(|n| to.clone_into(n));
                }
                _ => {}
            }
        }
    }
    f.events[e as usize].kind = kind;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::pickups::{SMALL, TOUGH};

    /// Each flow that calls one of `foes`, with whom it calls. Left out are
    /// the Dream World's own and Navi's hints, which only speak of them.
    fn calling(romfs: &Romfs, foes: &[&ActorName]) -> BTreeSet<(String, String)> {
        let names = flows::names(romfs).unwrap();
        let calling = ounce_formats::par_map(&names, |name| {
            let mut flow = flows::load(romfs, name).unwrap()?;
            let calls = |foe: &&&ActorName| flows::recast(&mut flow, foe, "FakeFoe");
            // A rewrite reaches a flow's 1.1.0 twin too.
            let name = name.trim_end_matches(".110");
            let calls = foes.iter().filter(calls);
            Some(
                calls
                    .map(|foe| (name.to_owned(), foe.to_string()))
                    .collect::<Vec<_>>(),
            )
        });
        (calling.into_iter().flatten().flatten())
            .filter(|(name, _)| {
                ![flow::DREAM_BOSS_STAGE, flow::SUB_EVENT_ALL_BOSS_BATTLE]
                    .iter()
                    .any(|f| f.get() == name)
            })
            .collect()
    }

    #[test]
    fn every_scene_calls_the_marked_mini_boss() {
        let Some(romfs) = dev_dump() else { return };
        let foes = MINI_BOSS_CALLS.map(|(_, foe)| foe);
        let ours = MINI_BOSS_CALLS.map(|(flow, foe)| (flow.to_string(), foe.to_string()));
        assert_eq!(calling(&romfs, &foes), ours.into());
    }

    #[test]
    fn every_scene_calls_the_enemy_that_stands() {
        let Some(romfs) = dev_dump() else { return };
        let calls = calling(&romfs, &[TOUGH.actors, SMALL.actors].concat());
        let named: BTreeSet<String> = calls.iter().map(|(flow, _)| flow.clone()).collect();
        assert_eq!(named, FLOWS.map(|f| f.to_string()).into());

        let mut pieces = TOUGH.checks(&romfs).unwrap();
        pieces.extend(SMALL.checks(&romfs).unwrap());
        let mut rewrites = Rewrites::new(&romfs);
        write(&mut rewrites, &NewGame::default(), &pieces, Links::apart()).unwrap();
        let ours = taken(&romfs, &pieces, Links::apart()).unwrap();
        for (name, foe) in calls {
            let flow = &rewrites.flow(&name).unwrap();
            assert!(flows::undeclared(flow).is_empty(), "{name}");
            // The hands of rooms with none placed are called as they were.
            let ours = |e: u16, who: &String| match who.is_empty() {
                true => matches!(flow.events[e as usize].kind, EventKind::Action { .. }),
                false => ours.contains_key(&(foe.clone(), who.clone())),
            };
            let whom = |by: &str| {
                let events = 0..flow.events.len() as u16;
                let mut whom: Vec<_> = events
                    .filter_map(|e| called(flow, e, by).filter(|who| ours(e, who)))
                    .collect();
                whom.sort();
                whom
            };
            let marked = whom(&marks::marked_actor(&foe).unwrap());
            assert_eq!(whom(&foe), marked, "{name} calls {foe}");
            assert!(!marked.is_empty(), "{name} calls no {foe}");
        }
    }
}
