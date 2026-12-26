//! The exits between places: the data's, each with its rule, the rule
//! files' added ones, and the dungeon doors once they shuffle.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use anyhow::{Context, Result, bail, ensure};

use super::doorways::{self, Doorways};
use super::rooms::is_made;
use super::{Edge, Scan, eras_of};
use crate::entrances::{Kind, Role, Table};
use crate::holders::silver::Puzzle;
use crate::keys;
use crate::known::{MapName, field, map};
use crate::rules::silver::need_behind;
use crate::rules::{Book, Ctx, Expr, Need};
use crate::world::{self, Era};

/// Jabu-Jabu's door copied for an adult (`adult_jabu`), as an exit
/// of the data's. It stands in every seed's world: the word
/// `adult-jabu-jabu` in its rule shuts it while the setting is off.
pub fn adult_jabu_door() -> world::Exit {
    world::Exit {
        from: *map::ZORA_FOUNTAIN_ADULT,
        era: Era::Adult,
        to: *map::INSIDE_JABU_JABU_BELLY,
        to_start: field::INSIDE_JABU_JABU_BELLY_FROM_ZORA_FOUNTAIN
            .get()
            .into(),
        // The child door's name, which the copy keeps.
        name: Some(
            field::ZORA_FOUNTAIN_FROM_INSIDE_JABU_JABU_BELLY
                .get()
                .into(),
        ),
        presence: None,
    }
}

/// Every arrival point the data's exits land at, by map.
pub(super) fn arrivals(exits: &BTreeSet<world::Exit>) -> HashSet<(MapName, &str)> {
    (exits.iter())
        .map(|e| (e.to, e.to_start.as_str()))
        .collect()
}

/// The map and arrival point `era`'s Link lands at through an exit's
/// `copy` that takes target `t`, or None when that era's map has no copy,
/// or no such arrival: a door in a map with no era writes the child's
/// landing, which an adult-only target's adult map may lack.
pub(super) fn arrival<'a>(
    t: &'a crate::entrances::Exit,
    copy: Era,
    era: Era,
    arrivals: &HashSet<(MapName, &str)>,
) -> Option<(MapName, &'a str)> {
    let to = t.lands_at(copy, era)?;
    arrivals.contains(&to).then_some(to)
}

/// Whether the seed's roll moves exit `x` or its way back, or hides or
/// hasn't placed one of them yet: a made door leads where its room file's
/// links do until then. With exits decoupled one way can lead home while
/// the other moves, and a room Link enters by another door still has to let
/// him out.
pub(super) fn moves(ctx: &Ctx, table: &Table, x: usize) -> bool {
    let exit = table.exit(x);
    let mut ways = std::iter::once(exit).chain(exit.pair.map(|p| table.exit(p)));
    (ctx.entrances.as_ref())
        .is_some_and(|m| ways.any(|e| m.targets(&e.id) != [e.id.as_str()] || m.hidden(&e.id)))
}

/// Edge `edge` of [`Graph::edges`](crate::engine::Graph::edges) goes through `door` to `target`, by
/// index in the [`crate::entrances::Table`].
#[derive(Clone, Debug, PartialEq)]
pub struct Via {
    pub edge: usize,
    pub door: usize,
    pub target: usize,
    /// With exits shuffled, its need in two: the door's own (its rule, a
    /// silver rupee puzzle) and its target's (a dungeon's inside, an
    /// alternative map's rule).
    pub parts: Option<(Need, Need)>,
    /// A boss door's room link through its own doorway, its keys aside,
    /// which the key calculator plays.
    pub link: Option<Expr>,
    /// Whether it lands in a boss's room.
    pub boss_room: bool,
}

/// Every exit's edge, for `ctx`'s seed, and each door edge's [`Via`]
/// (its `edge` counted in the edges given back). `at` finds a place's
/// index.
#[allow(clippy::too_many_arguments)]
pub(super) fn edges(
    book: &Book,
    ctx: &Ctx,
    scan: &Scan,
    alternatives: &BTreeMap<MapName, String>,
    exits: &BTreeSet<world::Exit>,
    table: &Table,
    rooms: &super::rooms::RoomPlaces,
    waters: &HashMap<String, Ctx>,
    at: &impl Fn(&str, Era) -> Result<usize>,
) -> Result<(Vec<Edge>, Vec<Via>)> {
    let (mut edges, mut vias) = (Vec::new(), Vec::new());
    // Exits the data has, each with its rule if the files give one.
    let rule_of = |from: &str, to: &str| book.exits.iter().find(|r| r.from == from && r.to == to);
    let mut ruled = HashSet::new();
    if let Some(stale) = book
        .alternatives
        .iter()
        .find(|a| !alternatives.contains_key(&MapName::of(&a.place)))
    {
        bail!("{} has an alternative rule but no alternative", stale.place);
    }
    let adult_jabu = adult_jabu_door();
    let arrivals = arrivals(exits);
    let doorways = Doorways {
        book,
        ctx,
        waters,
        rooms,
    };
    for e in exits.iter().chain([&adult_jabu]) {
        let rule = rule_of(&e.from, &e.to);
        if let Some(rule) = rule {
            // Its rule is the data's, even where the exit leads nowhere.
            ruled.insert((rule.from.as_str(), rule.to.as_str()));
        }
        // A moved exit leads where the exit it stands in for did, keeping
        // its own rule. While anything shuffles, an exit into a dungeon adds
        // what that dungeon needs inside, which its own door's rule had
        // covered.
        let exit = table.find(&e.from, e.era, &e.to, &e.to_start, e.name.as_deref());
        // The copy the writer writes in this map, whose landing Link takes.
        let copy = exit.map_or(e.era, |x| table.exit(x).copy_in(&e.from));
        // A door the writer makes stays its room file's links (a grotto's
        // fall, and no way out) until a roll moves it. One no map file
        // places leads nowhere.
        if let Some(x) = exit
            && let kind = table.exit(x).kind
            && is_made(kind)
            && (!moves(ctx, table, x) || !rooms.has_made(&e.from, kind))
        {
            continue;
        }
        // Through a boss's doorway, which its own rules cover.
        let boss = exit.and_then(|x| match table.exit(x).kind {
            Kind::Boss(way) => Some(way),
            _ => None,
        });
        // An exit not placed yet might lead to any target left: an edge each.
        let targets: Vec<Option<(usize, bool)>> = match (&ctx.entrances, exit) {
            (Some(moved), Some(x)) => {
                let id = &table.exit(x).id;
                (moved.targets(id).into_iter())
                    .map(|t| {
                        let t = table.index(t).context("a target not in the table")?;
                        Ok(Some((t, moved.hidden(id))))
                    })
                    .collect::<Result<_>>()?
            }
            // No rule of the adult fountain's copied door ever covered
            // Jabu's inside, so it adds it with nothing shuffled too. A boss
            // door is the same door whether or not any shuffles.
            (None, Some(x)) if boss.is_some() || std::ptr::eq(e, &adult_jabu) => {
                vec![Some((x, false))]
            }
            _ => vec![None],
        };
        let mut need = match &e.presence {
            Some(p) if !p.negated => Need::Flag(p.flag.clone()),
            // No gate, or one there while its flag is unset: flags only
            // ever get set, so such an exit is open from the start.
            _ => Need::Always,
        };
        // The rule's words stand for the edge only when nothing else adds
        // to its need.
        let gated = need != Need::Always;
        if let Some(rule) = rule {
            need = Need::All(vec![need, book.need(&rule.expr, ctx)?]);
        }
        let mut words = rule.filter(|_| !gated).map(|r| r.expr.clone());
        // A made door asks for its cover: a hole's rock or storm grass, a
        // house's lock and hours.
        if let Some(cover) = rooms.cover(&e.from, &e.to, &e.to_start) {
            let covered = book.need(cover, ctx)?;
            (need, words) = match need {
                Need::Always => (covered, Some(cover.clone())),
                need => (Need::All(vec![need, covered]), None),
            };
        }
        for target in targets {
            let mut need = need.clone();
            let mut words = words.clone();
            // With exits shuffled, its own part of the need and the
            // target's, for a world that rolls the doors itself.
            let (mut own, mut theirs) = (need.clone(), Need::Always);
            let (to_node, to_start, inside, hidden) = match target {
                Some((t, hidden)) => {
                    let t = table.exit(t);
                    // A target landing by age boots a marker in a map with
                    // no era, and the hook lands Link's age.
                    let copy = if t.splits() { e.era } else { copy };
                    let Some((to, start)) = arrival(t, copy, e.era, &arrivals) else {
                        continue;
                    };
                    let inside = match (t.kind, t.dungeon_inside()) {
                        (Kind::Boss(way), _) => Some(doorways.landing(way)?),
                        (_, Some(d)) => Some(book.inside(d.name(), ctx)?),
                        _ => None,
                    };
                    (to, start, inside, hidden)
                }
                None => (e.to, e.to_start.as_str(), None, false),
            };
            if let Some(inside) = inside {
                theirs = inside.clone();
                need = Need::All(vec![need, inside]);
                words = None;
            }
            if hidden {
                need = Need::Never;
                words = None;
            }
            // An exit behind a silver rupee door asks for the puzzle's rupees.
            let room = rooms.exit_room(&e.from, &e.to, &e.to_start);
            let behind =
                |p: &Puzzle| *p.map == e.from && room.is_some_and(|r| p.rooms.contains(&r));
            if let Some(rupees) = need_behind(behind, ctx) {
                own = Need::All(vec![own, rupees.clone()]);
                need = Need::All(vec![need, rupees]);
                words = None;
            }
            // A door left where it is leads to its own target.
            let leads_home = target.is_none_or(|(t, _)| Some(t) == exit);
            let mut via = |edge: usize, own: Need, theirs: Need, link: Option<&Expr>| {
                if let Some(door) = exit {
                    let target = target.map_or(door, |(t, _)| t);
                    vias.push(Via {
                        edge,
                        door,
                        target,
                        boss_room: matches!(table.exit(target).kind, Kind::Boss(Role::Into(_))),
                        parts: ctx.entrances.is_some().then_some((own, theirs)),
                        link: link.filter(|_| leads_home).cloned(),
                    });
                }
            };
            // Once its rule holds the game loads the _Alternative map
            // instead, which can have a floor at the spot where the plain
            // map has none: the thawed Zora's Domain's way in from the lake,
            // which the frozen one's ice covers.
            let alternative = (alternatives.contains_key(&to_node))
                .then(|| world::alternative_map(&to_node))
                .filter(|alt| to_node != e.to || rooms.lands(alt, to_start));
            // A spot the map lacks lands no one through any door, not only
            // the target's own: the child fountain's from the Ice Cavern.
            let lands_here = rooms.lands(&to_node, to_start);
            if !lands_here && alternative.is_none() {
                continue;
            }
            let beside_boss =
                target.is_some_and(|(t, _)| matches!(table.exit(t).kind, Kind::Boss(_)));
            // A live dungeon is left from the exit's room, at each water
            // level, and entered in its spot's, unless a moved door leads
            // in at the front: any door but a boss's. An overworld map is left from the exit's
            // region and entered in the spot's the door leads to, its own
            // or the one it stands in for.
            let ways: Vec<(String, Need, Option<Expr>)> = match boss {
                Some(way) => (doorways.ways(way, e.era)?.into_iter())
                    .map(|w| (w.from, w.need, Some(w.link)))
                    .collect(),
                None => (rooms.leave(&e.from, &e.to, &e.to_start)?.into_iter())
                    .map(|from| (from, Need::Always, None))
                    .collect(),
            };
            for (leaves, asks, link) in ways {
                let and = |need: &Need| match asks {
                    Need::Always => need.clone(),
                    _ => Need::All(vec![asks.clone(), need.clone()]),
                };
                let (need, own) = (and(&need), and(&own));
                // A dungeon's copy for an era its exit's map doesn't have,
                // like child Link leaving Ganon's Castle for the adult Market.
                let Ok(from) = at(&leaves, e.era) else {
                    continue;
                };
                if let Some(alternative) = &alternative {
                    let inside = to_node == e.to || rooms.area_lands(alternative, to_start);
                    let alternative = match inside {
                        true => rooms.arrive(alternative, to_start)?,
                        false => alternative.to_string(),
                    };
                    if let Ok(to) = at(&alternative, e.era) {
                        let swaps = book.alternative(&to_node, ctx)?;
                        let theirs = Need::All(vec![theirs.clone(), swaps.clone()]);
                        via(edges.len(), own.clone(), theirs, link.as_ref());
                        edges.push(Edge {
                            from: Some(from),
                            to,
                            need: Need::All(vec![need.clone(), swaps]),
                            words: None,
                        });
                    }
                }
                if !lands_here {
                    continue;
                }
                let inner = to_node == e.to || beside_boss;
                let lands = match inner || rooms.area_lands(&to_node, to_start) {
                    true => rooms.arrive(&to_node, to_start)?,
                    false => to_node.to_string(),
                };
                let Ok(to) = at(&lands, e.era) else {
                    continue;
                };
                via(edges.len(), own, theirs.clone(), link.as_ref());
                edges.push(Edge {
                    from: Some(from),
                    to,
                    need: need.clone(),
                    words: words.clone(),
                });
            }
        }
    }
    for rule in &book.exits {
        if ruled.contains(&(rule.from.as_str(), rule.to.as_str())) {
            ensure!(
                !rule.added,
                "{} to {} is in the data, so not added",
                rule.from,
                rule.to
            );
            continue;
        }
        ensure!(rule.added, "no exit from {} to {}", rule.from, rule.to);
        let need = book.need(&rule.expr, ctx)?;
        // Ganondorf's keys are asked here, and leave words that don't say
        // all it asks. Any other boss's are asked at his doorway.
        let locked = keys::boss_room_of(&rule.to).is_some() && !doorways::past(rooms, &rule.to);
        let words = (!locked).then(|| rule.expr.clone());
        let to_eras = eras_of(&scan.places, &rule.to);
        for era in eras_of(&scan.places, &rule.from) {
            let to_era = match to_eras.contains(&era) {
                true => era,
                false => *to_eras
                    .first()
                    .with_context(|| format!("no place {}", rule.to))?,
            };
            let keys = match locked {
                true => super::worst::boss_door_need(book, rooms, &rule.to, to_era, ctx)?,
                false => None,
            };
            let need = match keys {
                Some(keys) => Need::All(vec![need.clone(), keys]),
                None => need.clone(),
            };
            for from in rooms.leave(&rule.from, &rule.to, world::NO_START_POS)? {
                edges.push(Edge {
                    from: Some(at(&from, era)?),
                    to: at(&rule.to, to_era)?,
                    need: need.clone(),
                    words: words.clone(),
                });
            }
        }
    }
    Ok((edges, vias))
}
