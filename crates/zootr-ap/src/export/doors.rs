//! The doors the world rolls itself: where each one is left from at each
//! age, where Link lands when another door takes it as its target, and its
//! own edges while nothing moves. Every shuffle's doors: each dungeon's,
//! the overworld's, each boss's, each room's and each grotto's.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result};
use serde_json::{Value, json};

use super::Ctx;
use super::rule::Rules;
use zootr_ids::dungeon::Dungeon;
use zootr_ids::settings::DungeonEntrances;
use zootr_logic::entrances::{Kind, Role, Table, boss, grottos, interiors, pool, public};
use zootr_logic::logic::World;

/// The doors any entrance option moves: each dungeon's door and its way
/// out, Ganon's Castle's last, then the overworld's and the water beside
/// them, then each boss's, each room's and each grotto's.
pub(super) fn moved(table: &Table) -> Result<Vec<usize>> {
    let mut out = Vec::new();
    for &d in pool(DungeonEntrances::OnGanon) {
        out.extend([table.front_of(d)?, table.out_of(d)?]);
    }
    out.extend(table.of_kind(Kind::Overworld));
    out.extend(table.of_kind(Kind::Water));
    out.extend(boss::ways().filter_map(|way| table.boss(way)));
    out.extend(interiors::ways().filter_map(|way| table.interior(way)));
    out.extend(grottos::ways().filter_map(|way| table.grotto(way)));
    Ok(out)
}

/// The edges of `w` that `moved`'s doors make: each one's own, and the room
/// links a made door left where it is keeps.
pub(super) fn edges<'a>(w: &'a World, moved: &'a [usize]) -> impl Iterator<Item = usize> + 'a {
    let doors = w.vias.iter().filter(|v| moved.contains(&v.door));
    doors.map(|v| v.edge).chain(w.made.iter().map(|&(e, _)| e))
}

/// Each moved door by id: its pair, its kind (`into` a dungeon, `out` of
/// one, `overworld`, and the same pair behind `boss-`, `interior-` and
/// `grotto-` for a boss's room, a room and a grotto), whether it's Ganon's
/// Castle's, and by age the places it's left from (`leaves`, with the
/// door's own rule) and lands in as a target (`lands`, with what that
/// target adds), from `shuffled`, whose doors lead to any target. `vanilla`
/// is its edges in `base`, where nothing moves: a room's or a grotto's are
/// its room file's links. The river's water is the door beside it.
pub(super) fn doors(
    cx: &Ctx,
    rules: &mut Rules,
    table: &Table,
    base: &World,
    shuffled: &World,
) -> Result<Value> {
    let moved = moved(table)?;
    let ganon = [
        table.front_of(Dungeon::GanonsCastle)?,
        table.out_of(Dungeon::GanonsCastle)?,
    ];
    let fronts: BTreeSet<usize> = (pool(DungeonEntrances::OnGanon).iter())
        .map(|&d| table.front_of(d))
        .collect::<Result<_>>()?;
    let row = |door: usize| table.beside_water(door).unwrap_or(door);
    let (names, reach) = (cx.names, &cx.reach.places);
    let place = |i: usize| reach.contains(&i).then(|| names.place(i));
    // By door, then age: each (place, rule) once.
    type ByAge = BTreeMap<String, BTreeSet<(String, String)>>;
    let mut leaves: BTreeMap<usize, ByAge> = BTreeMap::new();
    let mut lands: BTreeMap<usize, ByAge> = BTreeMap::new();
    for v in shuffled.vias.iter().filter(|v| moved.contains(&v.door)) {
        let edge = &shuffled.edges[v.edge];
        let from = edge.from.context("a door's edge leaves from somewhere")?;
        let (Some(at), Some(to)) = (place(from), place(edge.to)) else {
            continue;
        };
        let (own, theirs) = v.parts.as_ref().context("a moved door's need in parts")?;
        let era = cx.era(from);
        // A rule is kept as its text, which sorts.
        let mut add = |by: &mut BTreeMap<usize, ByAge>, door, place, need| {
            let rule = rules.rule(need, era).to_string();
            (by.entry(door)
                .or_default()
                .entry(era.to_string())
                .or_default())
            .insert((place, rule));
        };
        add(&mut leaves, row(v.door), at, own);
        if moved.contains(&v.target) {
            add(&mut lands, row(v.target), to, theirs);
        }
    }
    let spots = |by: Option<&ByAge>, key: &str| -> Value {
        let ages = by.into_iter().flatten().map(|(era, spots)| {
            let spots = spots.iter().map(|(place, rule)| {
                let rule: Value = serde_json::from_str(rule).expect("a rule's own text");
                json!({ key: place, "rule": rule })
            });
            (era.clone(), Value::Array(spots.collect()))
        });
        Value::Object(ages.collect())
    };
    let mut out = serde_json::Map::new();
    for &door in moved.iter().filter(|&&door| row(door) == door) {
        let exit = table.exit(door);
        let pair = exit
            .pair
            .with_context(|| format!("{} has no way back", exit.id))?;
        let own = (base.vias.iter().filter(|v| row(v.door) == door)).map(|v| v.edge);
        let links = (base.made.iter().filter(|(_, kind)| *kind == exit.kind)).map(|&(e, _)| e);
        let vanilla = (own.chain(links)).map(|e| &base.edges[e]).filter_map(|e| {
            let from = e.from?;
            let (from_place, to) = (place(from)?, place(e.to)?);
            Some(json!({ "from": from_place, "to": to, "rule": rules.rule(&e.need, cx.era(from)) }))
        });
        let mut ways: Vec<Value> = Vec::new();
        for way in vanilla {
            if !ways.contains(&way) {
                ways.push(way);
            }
        }
        let mut row = json!({
                "pair": public(&table.exit(pair).id),
                "kind": match exit.kind {
                    Kind::Overworld => "overworld",
                    Kind::Boss(Role::Into(_)) => "boss-into",
                    Kind::Boss(Role::OutOf(_)) => "boss-out",
                    Kind::Interior(Role::Into(_)) => "interior-into",
                    Kind::Interior(Role::OutOf(_)) => "interior-out",
                    Kind::Grotto(Role::Into(_)) => "grotto-into",
                    Kind::Grotto(Role::OutOf(_)) => "grotto-out",
                    _ if fronts.contains(&door) => "into",
                    _ => "out",
                },
                "ganon": ganon.contains(&door),
                "leaves": spots(leaves.get(&door), "from"),
                "lands": spots(lands.get(&door), "to"),
                "vanilla": ways,
        });
        // A boss door's lock asks its dungeon's small keys, which a world
        // that lays them reads from the layout.
        if let Kind::Boss(Role::Into(d)) = exit.kind {
            row["dungeon"] = zootr_ids::areas::area(&d.area())?.into();
        }
        out.insert(public(&exit.id), row);
    }
    Ok(Value::Object(out))
}
