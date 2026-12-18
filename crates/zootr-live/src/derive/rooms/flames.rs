//! Stick-lit webs (derive blocks and webs spec, 2): a Deku Stick lit at a
//! flame burns a web Link carries it to before it burns out. A web's rule
//! takes `sticks` and what lighting the nearest flame in reach asks.

use std::collections::HashMap;

use anyhow::{Context, Result};
use ounce_formats::{ActorPack, Byml, BymlMap, Romfs};

use super::floor::Floor;
use super::tuning::NEAR;
use crate::derive::{ALWAYS, TORCHES};
use crate::items::follow;
use crate::known::{actor, field};
use crate::nav::Level;
use crate::nav::graph::{Graph, Via, dist};
use crate::nav::route::{Route, plan};
use crate::nav::shape::Solid;
use crate::rules::kinds::{Kind, Sets};
use crate::warp::Placement;

/// The game's frames a second, as its frame counts are read: the Hover
/// Boots' 84 floating frames are 1.4 s measured (`player/limits.toml`).
const FPS: f32 = 60.0;
/// How fast a child runs, in m/s: measured (the room science notes). Only
/// a child holds a Deku Stick.
const CHILD_RUN: f32 = 4.5;
/// The word a lit stick adds.
const STICKS: &str = "sticks";
/// The word a web fire burns uses.
const FIRE: &str = "fire";

/// A flame a stick is lit at: where it burns, and what lighting it asks.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Flame {
    pub at: [f32; 3],
    pub needs: String,
}

/// `needs` in brackets when it joins more than one word.
fn bracketed(needs: &str) -> String {
    match needs.contains(" or ") || needs.contains(" and ") {
        true => format!("({needs})"),
        false => needs.to_owned(),
    }
}

/// A web's `needs` with a stick lit at a flame that asks `flame`.
fn with_stick(uses: &str, flame: &str) -> String {
    let stick = match flame == ALWAYS {
        true => STICKS.to_owned(),
        false => format!("({STICKS} and {})", bracketed(flame)),
    };
    match uses.contains(" and ") {
        true => format!("({uses}) or {stick}"),
        false => format!("{uses} or {stick}"),
    }
}

/// How far along `route` a lit stick stays lit: all of it, unless it
/// swims in deep water, which puts it out (its wood's `IsNoExtinguish` is
/// false), or climbs ivy or a ladder. The remake's walkthrough carries one
/// through shallow water and up a ledge onto the basement block, keeping
/// it out of deep water (the Deku Tree, 5.4 and 7.5): a wade is a walk
/// here, and a pull-up no climb. A crawl puts it out too, inferred: Link
/// puts it away to crawl, as to climb, and no one has played it. So the
/// Deku Tree's lobby web, which the basement's candle reaches only up the
/// ivy, keeps its own rule (blocks and webs spec, 2).
fn carried(route: &Route) -> Option<f32> {
    let doused = |via: Via| matches!(via, Via::Swim(_) | Via::Climb(_) | Via::Crawl(_));
    let out = route.waypoints.iter().any(|w| doused(w.via));
    (!out).then_some(route.length)
}

/// The flame a stick lit at burns the web at `at` from: the nearest of
/// `flames` by a dry walk over `graph` of `reach` m or less.
pub(super) fn nearest<'f>(
    graph: &Graph,
    at: [f32; 3],
    flames: &'f [Flame],
    reach: f32,
) -> Option<&'f Flame> {
    let floor = |p: [f32; 3]| graph.nearest_floor(p, NEAR, |_| true).map(|s| s.at);
    let to = floor(at)?;
    let walk = |f: &Flame| {
        let from = floor(f.at)?;
        // No walk is shorter than the straight line: skip the route.
        (dist(from, to) <= reach).then_some(())?;
        carried(&plan(graph, from, to).ok()?)
    };
    (flames.iter())
        .filter_map(|f| Some((walk(f)?, f)))
        .filter(|(d, _)| *d <= reach)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, f)| f)
}

/// How far a child carries a lit Deku Stick before it burns out, in m:
/// its wood's burn time (`FixedBurningDuration`, in frames) at his run.
pub(super) fn stick_reach(romfs: &Romfs) -> Result<f32> {
    let stick = actor::WEAPON_DEKU_STICK.get();
    let frames = (chemistry(romfs, stick)?.iter())
        .find_map(|o| number(o.get(&**field::FIXED_BURNING_DURATION)?))
        .with_context(|| format!("{stick} names no burn time"))?;
    Ok(frames / FPS * CHILD_RUN)
}

/// An int or a float as a float.
fn number(b: &Byml) -> Option<f32> {
    match b {
        Byml::I32(i) => Some(*i as f32),
        Byml::Float(f) => Some(*f),
        _ => None,
    }
}

/// The chemical objects actor `gyaml`'s pack holds. A prop with no pack
/// of its own holds none.
fn chemistry(romfs: &Romfs, gyaml: &str) -> Result<Vec<BymlMap>> {
    let Ok(pack) = ActorPack::load(romfs, gyaml) else {
        return Ok(vec![]);
    };
    let Some(param) = pack.actor_param()? else {
        return Ok(vec![]);
    };
    let Some(chemical) = follow(&pack, &param, field::CHEMICAL_REF)? else {
        return Ok(vec![]);
    };
    let objects = chemical.get("Object").and_then(|o| o.as_array().ok());
    Ok((objects.into_iter().flatten())
        .filter_map(|o| o.as_map().ok().cloned())
        .collect())
}

/// Whether actor `gyaml` burns from the start: a lit torch.
fn burns_from_start(romfs: &Romfs, gyaml: &str) -> Result<bool> {
    let initial = |o: &BymlMap| o.get(&**field::INITIAL_BURN)?.as_bool().ok();
    Ok(chemistry(romfs, gyaml)?
        .iter()
        .any(|o| initial(o) == Some(true)))
}

/// Whether placement `p` is a torch or a candle.
fn torch(p: &Placement) -> bool {
    TORCHES.iter().any(|t| p.name.contains(t))
}

/// The flames in `level` a stick is lit at: each torch that burns from
/// the start, asking nothing, and each a level graph lights, asking what
/// the switches it reads ask (`kind`: those that set a flag). A torch
/// only fire lights is no flame for a stick.
pub(super) fn flames<'k>(
    romfs: &Romfs,
    level: &Level,
    flagmap: &crate::flagmap::Graph,
    kind: impl Fn(&Placement) -> Option<&'k Kind>,
) -> Result<Vec<Flame>> {
    let mut burning: HashMap<&str, bool> = HashMap::new();
    let mut out = vec![];
    for p in level.placed.iter().filter(|p| torch(p)) {
        let lit = match burning.get(p.name.as_str()) {
            Some(&b) => b,
            None => *burning
                .entry(&p.name)
                .or_insert(burns_from_start(romfs, &p.name)?),
        };
        let needs = match (lit, p.hash) {
            (true, _) => Some(ALWAYS.to_owned()),
            (false, Some(h)) => {
                let read = flagmap.lit_by(&p.name, h).into_iter();
                let read = read
                    .filter_map(|s| level.placement(s).ok())
                    .filter(|s| !torch(s));
                let switches = read.filter_map(&kind).filter(|k| k.sets == Sets::Flag);
                let needs: Vec<&str> = switches.map(|k| k.needs.as_str()).collect();
                (!needs.is_empty()).then(|| super::all_of(&needs))
            }
            (false, None) => None,
        };
        out.extend(needs.map(|needs| Flame {
            at: p.pose.at,
            needs,
        }));
    }
    Ok(out)
}

/// Whether obstacle `h` of kind `k` is a web fire burns.
fn is_web(level: &Level, h: u64, k: &Kind) -> bool {
    let mut words = (k.needs).split(|c: char| !c.is_ascii_alphanumeric() && c != '-');
    words.any(|w| w == FIRE)
        && (level.placement(h)).is_ok_and(|p| p.name.contains(field::SPIDER_WEB.get()))
}

/// Web kinds that take a lit stick too: one for each web kind and flame
/// rule a map holds, by the kind's hash and the flame's needs.
pub(super) struct Lit(HashMap<(u32, String), Kind>);

impl Lit {
    /// The lit kinds of each of `floors`' webs, with its map's `flames`.
    pub fn of(floors: &[Floor], flames: &[Vec<Flame>]) -> Result<Self> {
        let mut out = HashMap::new();
        for (floor, flames) in floors.iter().zip(flames) {
            for (h, k, _) in &floor.obstacles {
                if !is_web(&floor.level, *h, k) {
                    continue;
                }
                for f in flames {
                    if out.contains_key(&(k.hash, f.needs.clone())) {
                        continue;
                    }
                    let uses = with_stick(&k.needs, &f.needs);
                    let why = format!("{}, or a Deku Stick lit at a flame in reach", k.needs);
                    out.insert((k.hash, f.needs.clone()), k.needing(uses, why)?);
                }
            }
        }
        Ok(Self(out))
    }
}

/// Each web of `obstacles` that a stick lit at one of `flames` reaches
/// within `reach` m takes its lit kind from `lit`.
pub(super) fn light<'k>(
    obstacles: &mut [(u64, &'k Kind, Vec<Solid>)],
    level: &Level,
    graph: &Graph,
    flames: &[Flame],
    reach: f32,
    lit: &'k Lit,
) {
    for (h, k, _) in obstacles.iter_mut() {
        if !is_web(level, *h, k) {
            continue;
        }
        let Ok(web) = level.placement(*h) else {
            continue;
        };
        if let Some(f) = nearest(graph, web.pose.at, flames, reach)
            && let Some(l) = lit.0.get(&(k.hash, f.needs.clone()))
        {
            *k = l;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::fixture::{mesh, quad};
    use crate::nav::graph::step_up;

    /// A corridor 40 m long, in 2 m squares along x.
    fn corridor() -> ounce_formats::NavMesh {
        let squares: Vec<_> = (0..20)
            .map(|i| {
                let x = i as f32 * 2.0;
                quad(x, 0.0, x + 2.0, 2.0, 0.0)
            })
            .collect();
        mesh(&squares)
    }

    fn flame(x: f32, needs: &str) -> Flame {
        Flame {
            at: [x, 0.0, 1.0],
            needs: needs.into(),
        }
    }

    #[test]
    fn a_web_beside_a_lit_torch_takes_sticks() {
        let m = corridor();
        let g = Graph::build(&m, &[], step_up(true));
        let web = [38.0, 0.0, 1.0];
        let flames = [flame(13.0, ALWAYS)];
        let lit = nearest(&g, web, &flames, 30.0).expect("a torch 25 m off");
        assert_eq!(lit.needs, ALWAYS);
        assert_eq!(
            with_stick("explosives or fire", &lit.needs),
            "explosives or fire or sticks"
        );
    }

    #[test]
    fn a_web_past_the_sticks_reach_takes_none() {
        let m = corridor();
        let g = Graph::build(&m, &[], step_up(true));
        let web = [38.0, 0.0, 1.0];
        let flames = [flame(1.0, ALWAYS)];
        assert_eq!(nearest(&g, web, &flames, 30.0), None, "37 m off");
    }

    #[test]
    fn the_nearest_flame_says_what_lighting_it_asks() {
        let m = corridor();
        let g = Graph::build(&m, &[], step_up(true));
        let web = [38.0, 0.0, 1.0];
        let flames = [flame(20.0, ALWAYS), flame(33.0, "slingshot")];
        let lit = nearest(&g, web, &flames, 30.0).unwrap();
        assert_eq!(lit.needs, "slingshot");
        assert_eq!(
            with_stick("fire", &lit.needs),
            "fire or (sticks and slingshot)"
        );
        assert_eq!(
            with_stick("(a) and (b)", "c or d"),
            "((a) and (b)) or (sticks and (c or d))"
        );
    }

    /// A swim puts a lit stick out, and Link puts it away to climb: a
    /// route that swims or climbs carries none.
    #[test]
    fn a_stick_carried_through_water_or_up_a_climb_goes_out() {
        let leg = |x: f32, via| crate::nav::route::Waypoint {
            at: [x, 0.0, 0.0],
            via,
        };
        let dry = Route {
            waypoints: vec![leg(0.0, Via::Walk), leg(10.0, Via::Walk)],
            length: 10.0,
        };
        assert_eq!(carried(&dry), Some(10.0));
        let wet = Route {
            waypoints: vec![leg(0.0, Via::Walk), leg(10.0, Via::Swim(None))],
            length: 10.0,
        };
        assert_eq!(carried(&wet), None);
        let up = Route {
            waypoints: vec![leg(0.0, Via::Walk), leg(10.0, Via::Climb(Some(1)))],
            length: 10.0,
        };
        assert_eq!(carried(&up), None);
    }

    /// The stick's wood burns 1440 frames, 24 s, which a running child
    /// carries 108 m.
    #[test]
    fn a_lit_stick_burns_for_108_m_of_running() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        assert_eq!(stick_reach(&romfs).unwrap(), 108.0);
    }

    /// The Deku Tree's lit torches (rooms 7 and 8) and its switch candle,
    /// which a floor switch lights (room 4), all light a stick for
    /// nothing. The torch room's three candles only a flame lights.
    #[test]
    #[ignore = "reads the Deku Tree and the flag map from the dump: run with `--ignored` when changing derive"]
    fn the_deku_trees_flames_are_its_torches_and_its_switch_candle() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = std::path::Path::new("../../dump/oot.nup");
        let flagmap = crate::flagmap::Graph::dev().unwrap();
        let book = crate::rules::Book::load().unwrap();
        let kind_of = super::super::kinds_by_hash(&book);
        let kind = |p: &Placement| {
            kind_of
                .get(&ounce_formats::murmur3(p.name.as_bytes()))
                .copied()
        };
        let scope = super::super::Scope::of(&romfs, "deku-tree").unwrap();
        let level = Level::of(&romfs, game, &scope.maps[0].0).unwrap();
        let mut found: Vec<([i32; 3], String)> = flames(&romfs, &level, flagmap, kind)
            .unwrap()
            .into_iter()
            .map(|f| (f.at.map(|v| (v * 10.0).round() as i32), f.needs))
            .collect();
        found.sort();
        let always = || ALWAYS.to_owned();
        assert_eq!(
            found,
            [
                ([-681, 823, 132], always()),
                ([-636, 823, 413], always()),
                ([-129, 794, -105], always()),
            ]
        );
    }
}
