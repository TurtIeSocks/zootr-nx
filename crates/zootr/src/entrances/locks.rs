//! What keeps a boss room's door shut from inside, once boss doors are
//! shuffled (boss room doors spec). The game locks Link in with the boss,
//! and a shuffled boss door has to let him leave before he wins. The lattice
//! over the door follows the same input, so it stays up too. King Dodongo's
//! door never locks from the room, and Gohma's doorway has none.
//!
//! Five of the doors also hang on the boss key's chain, and offer no Open
//! while it hangs. In vanilla Link breaks it on his way in. Here he can come
//! in by another dungeon's boss door, so the chain goes once he has been in
//! the room. From the hallway it still wants the key.
//!
//! A chain taken away that way never reads dead, and only a dead one lets the
//! door offer Open (Volvagia's, played 2026-12-21). So the door's own module
//! also takes an input's word that no chain hangs: `IsNotChain`, which every
//! graph of the game leaves off and the module asked nothing with. The Fire
//! Temple's chain, which doesn't hang before Darunia's scene, still keeps its
//! door shut from the hallway.

use anyhow::{Context, Result, ensure};
use ounce_formats::Byml;
use ounce_formats::ainb::{File, Graph, Value};
use ounce_romfs::{ModBuilder, Romfs};

use super::blows::{INSIDE, find, latched};
use super::boss;
use crate::checks::str_field;
use crate::dungeon::Dungeon;
use crate::graphs::logic;
use crate::known::{Name, field, map};
use crate::world::node_of;

/// Each room's graph that locks its boss door, and the input it locks it by.
const LOCKS: [(&Name, &Name); 6] = [
    (
        map::INSIDE_JABU_JABU_BELLY_LEVEL_ROOM_15_PREFAB_39E3,
        field::LOCK_DOOR,
    ),
    (
        map::FOREST_TEMPLE_LEVEL_ROOM_22_PREFAB_BE60,
        field::LOCK_PLUS_Z,
    ),
    (
        map::FIRE_TEMPLE_LEVEL_ROOM_02_PREFAB_BDC7,
        field::LOCK_PLUS_Z,
    ),
    (
        map::WATER_TEMPLE_LEVEL_ROOM_23_PREFAB_EB85,
        field::CLOSE_SHUTTER,
    ),
    (
        map::SHADOW_TEMPLE_LEVEL_ROOM_B3FB4F_O_PREFAB_F595,
        field::LOCK_PLUS_Z,
    ),
    (
        map::SPIRIT_TEMPLE_LEVEL_ROOM_33_PREFAB_B8EC,
        field::LOCK_PLUS_Z,
    ),
];

/// Each graph that hangs a boss door's chain, by dungeon.
/// Morpha's is the fight's own.
const CHAINS: [(Dungeon, &Name); 5] = [
    (
        Dungeon::ForestTemple,
        map::FOREST_TEMPLE_LEVEL_ROOM_22_PREFAB_BE60,
    ),
    (
        Dungeon::FireTemple,
        map::FIRE_TEMPLE_LEVEL_ROOM_02_PREFAB_BDC7,
    ),
    (
        Dungeon::WaterTemple,
        map::ENEMY_DUNGEON_BOSS_MORPHA_PREFAB_870E,
    ),
    (
        Dungeon::ShadowTemple,
        map::SHADOW_TEMPLE_LEVEL_ROOM_B3FB4F_O_PREFAB_F595,
    ),
    (
        Dungeon::SpiritTemple,
        map::SPIRIT_TEMPLE_LEVEL_ROOM_33_PREFAB_B8EC,
    ),
];

/// Writes the graphs of both, over what the seed has made of them so far.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    let mut edit = |graph: &Name, change: &dyn Fn(&[u8]) -> Result<Vec<u8>>| {
        let rel = logic(graph);
        let made = change(&builder.read(&rel)?).with_context(|| rel.clone())?;
        builder.write(&rel, &made)
    };
    for (graph, input) in LOCKS {
        edit(graph, &|g| opened(g, input))?;
    }
    edit(
        map::DUNGEON_SWITCH_SHUTTER_BOSS_WITH_CHAIN_LOCK_SET_15E6,
        &told_of_no_chain,
    )?;
    let parts = romfs.read(&logic(map::BIG_POE_SET))?;
    for (_, graph) in CHAINS {
        edit(graph, &|g| unchained(g, &parts))?;
    }
    Ok(())
}

/// `graph` with nothing feeding `input`, which locks a door while it's on.
fn opened(graph: &[u8], input: &str) -> Result<Vec<u8>> {
    let g = Graph::parse(graph)?;
    let locked: Vec<usize> = (g.nodes.iter().enumerate())
        .filter(|(_, n)| n.input(input).is_some_and(|i| !i.sources.is_empty()))
        .map(|(at, _)| at)
        .collect();
    let [door] = locked[..] else {
        anyhow::bail!("{} doors lock by {input}", locked.len());
    };
    let mut f = File::parse(graph)?;
    f.unlink(door, input, &Value::Bool(false))?;
    f.to_bytes()
}

/// The chained door's module, `graph`, offering Open once its chain is dead
/// or [`field::IS_NOT_CHAIN`] says there's none.
fn told_of_no_chain(graph: &[u8]) -> Result<Vec<u8>> {
    let (mut f, own) = (File::parse(graph)?, File::parse(graph)?);
    let g = Graph::parse(graph)?;
    let chain = find(&own, field::ACTOR_LOGIC_DOOR_CHAIN_LOCK)?;
    let multi: &str = field::BOOL_MULTI;
    let offers: Vec<usize> = (g.nodes.iter().enumerate())
        .filter(|(_, n)| n.name == field::OPERATE_AND.get())
        .filter(|(_, n)| {
            let fed = n.input(multi).map(|i| &i.sources[..]).unwrap_or_default();
            fed.iter().any(|s| s.node == chain && s.output == "Dead")
        })
        .map(|(at, _)| at)
        .collect();
    let [offer] = offers[..] else {
        anyhow::bail!("{} nodes offer Open on a dead chain", offers.len());
    };
    let told = (g.nodes.iter())
        .find_map(|n| {
            let from = n.input("Bool")?.sources.first()?.node;
            (g.nodes[from].str("Name") == Some(field::IS_NOT_CHAIN.get())).then_some(from)
        })
        .context("no input says there's no chain")?;
    let either = f.copy_node(&own, find(&own, field::OPERATE_OR)?)?;
    f.link(either, multi, chain, "Dead")?;
    f.add_source(either, multi, told, "Bool")?;
    f.swap_source(offer, multi, (chain, "Dead"), (either, "True"))?;
    f.to_bytes()
}

/// `graph` with its boss door's chain gone once Link has been in the room,
/// or for whatever reason it went before. `parts` holds the nodes it asks
/// with.
fn unchained(graph: &[u8], parts: &[u8]) -> Result<Vec<u8>> {
    let (mut f, own) = (File::parse(graph)?, File::parse(graph)?);
    let class = field::DUNGEON_SWITCH_SHUTTER_BOSS_WITH_CHAIN_LOCK_SET_15E6_LOGIC_MODULE;
    let door = find(&f, class)?;
    let g = Graph::parse(graph)?;
    let delete: &str = field::DELETE_CHAIN;
    let gone = (g.nodes[door].input(delete)).context("a chain nothing takes away")?;
    let (inside, been) = latched(&mut f, &File::parse(parts)?)?;
    f.link(been, "Bool", inside, field::IS_HIT)?;
    f.link(door, field::IS_NOT_CHAIN, been, "True")?;
    match &gone.sources[..] {
        [] => f.link(door, delete, been, "True")?,
        [was] => {
            let either = f.copy_node(&own, find(&own, field::OPERATE_OR)?)?;
            f.link(either, field::BOOL_MULTI, was.node, &was.output)?;
            f.add_source(either, field::BOOL_MULTI, been, "True")?;
            f.swap_source(door, delete, (was.node, &was.output), (either, "True"))?;
        }
        many => anyhow::bail!("{} things take the chain away", many.len()),
    }
    f.to_bytes()
}

/// Puts the area [`unchained`] asks in Banc `rel`'s map in `root`, where one
/// of its groups hangs such a chain. The boss rush's Morpha runs the fight
/// the Water Temple does, so it gets one Link can't reach: its door stays as
/// it was. Whether `rel` has one.
pub fn place(rel: &str, root: &mut Byml) -> Result<bool> {
    let (node, _) = node_of(rel);
    if !rel.contains("_Static") {
        return Ok(false);
    }
    let here = CHAINS.iter().find(|(d, _)| d.name().get() == node);
    let area = match here {
        Some((d, _)) => boss::in_the_room(*d)?,
        None if node == map::MORPHA_STAGE.get() => boss::out_of_reach(Dungeon::WaterTemple),
        None => return Ok(false),
    };
    let map = root.as_mut_map()?;
    let hash = area.as_map()?["Hash"].clone();
    let groups = map.get_mut("AiGroups").context("no logic groups")?;
    let mut hung = 0;
    for group in groups.as_mut_array()? {
        let Some(Byml::Array(refs)) = group.as_mut_map()?.get_mut("References") else {
            continue;
        };
        let Some(path) = refs.iter().find_map(holder) else {
            continue;
        };
        refs.push(Byml::from_iter([
            ("Id", Byml::from(INSIDE)),
            ("Path", format!("{path}{INSIDE}").into()),
            (field::REFERENCE.get(), hash.clone()),
        ]));
        hung += 1;
    }
    ensure!(hung == 1, "{rel}: {hung} boss doors on a chain");
    let actors = map.get_mut("Actors").context("no placements")?;
    actors.as_mut_array()?.push(area);
    Ok(true)
}

/// Where `reference` is a boss door's chain, the path of the graph that
/// holds the door's module: the chain's own less the module and itself.
fn holder(reference: &Byml) -> Option<String> {
    let chain = field::CHAIN_LOCK_LOCATOR_BOSS_DOOR_FABE.get();
    if str_field(reference, "Id")? != chain {
        return None;
    }
    let (door, _) = str_field(reference, "Path")?.rsplit_once('/')?;
    Some(match door.rsplit_once('/') {
        Some((graph, _)) => format!("{graph}/"),
        None => String::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::{actors, banc_files, hash_of, load_banc};

    /// What feeds `input` of `graph`'s node `at`, as `node.output`.
    fn feeds(g: &Graph, at: usize, input: &str) -> Vec<String> {
        let input = g.nodes[at].input(input).unwrap();
        (input.sources.iter())
            .map(|s| format!("{}.{}", g.nodes[s.node].name, s.output))
            .collect()
    }

    #[test]
    fn each_boss_door_opens_from_the_room() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for (graph, input) in LOCKS {
            let was = romfs.read(&logic(graph)).unwrap();
            let now = Graph::parse(&opened(&was, input).unwrap()).unwrap();
            let was = Graph::parse(&was).unwrap();
            let mut cut = 0;
            for (a, b) in was.nodes.iter().zip(&now.nodes) {
                for (i, j) in a.inputs.iter().zip(&b.inputs) {
                    if i.name == input.get() && !i.sources.is_empty() {
                        assert!(j.sources.is_empty(), "{graph}");
                        assert_eq!(j.value, Value::Bool(false), "{graph}");
                        cut += 1;
                    } else {
                        assert_eq!(format!("{:?}", i.sources), format!("{:?}", j.sources));
                    }
                }
            }
            assert_eq!(cut, 1, "{graph}");
        }
    }

    /// The door offers Open on a dead chain, as it did, or on its input's
    /// word that there's none. Nothing else in the module changes.
    #[test]
    fn a_chained_door_takes_word_there_is_no_chain() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let module = map::DUNGEON_SWITCH_SHUTTER_BOSS_WITH_CHAIN_LOCK_SET_15E6;
        let was = romfs.read(&logic(module)).unwrap();
        let now = Graph::parse(&told_of_no_chain(&was).unwrap()).unwrap();
        let was = Graph::parse(&was).unwrap();
        assert_eq!(now.nodes.len(), was.nodes.len() + 1);
        let multi = field::BOOL_MULTI.get();
        let mut moved = Vec::new();
        for (at, node) in was.nodes.iter().enumerate() {
            for input in &node.inputs {
                let (a, b) = (feeds(&was, at, &input.name), feeds(&now, at, &input.name));
                if a != b {
                    moved.push((at, input.name.clone(), a, b));
                }
            }
        }
        let [(offer, input, a, b)] = &moved[..] else {
            panic!("{moved:?}");
        };
        assert_eq!(input, multi);
        assert_eq!(was.nodes[*offer].name, field::OPERATE_AND.get());
        let chain = field::ACTOR_LOGIC_DOOR_CHAIN_LOCK.get();
        assert!(a.contains(&format!("{chain}.Dead")));
        assert!(b.contains(&format!("{}.True", field::OPERATE_OR.get())));
        let either = now.nodes.last().unwrap().input(multi).unwrap();
        let from: Vec<_> = (either.sources.iter())
            .map(|s| {
                now.nodes[s.node]
                    .str("Name")
                    .unwrap_or(&now.nodes[s.node].name)
            })
            .collect();
        assert_eq!(from, [chain, field::IS_NOT_CHAIN.get()]);
    }

    #[test]
    fn a_chain_goes_once_link_has_been_in_the_room() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let parts = romfs.read(&logic(map::BIG_POE_SET)).unwrap();
        let latch = field::OPERATE_OR_FIX_INPUT_TRUE_WITH_RESET_MODULE.get();
        let (delete, multi) = (field::DELETE_CHAIN.get(), field::BOOL_MULTI.get());
        for (d, graph) in CHAINS {
            let was = romfs.read(&logic(graph)).unwrap();
            let g = Graph::parse(&unchained(&was, &parts).unwrap()).unwrap();
            let class = field::DUNGEON_SWITCH_SHUTTER_BOSS_WITH_CHAIN_LOCK_SET_15E6_LOGIC_MODULE;
            let at = |name: &str| g.nodes.iter().position(|n| n.name == name).unwrap();
            let been = format!("{latch}.True");
            // The Fire Temple's also stays away until its room hangs it.
            match d {
                Dungeon::FireTemple => {
                    let from = g.nodes[at(class)].input(delete).unwrap().sources[0].node;
                    let or = field::OPERATE_OR.get();
                    assert_eq!(feeds(&g, from, multi), [format!("{or}.False"), been]);
                }
                _ => assert_eq!(feeds(&g, at(class), delete), [been]),
            }
            let told = field::IS_NOT_CHAIN.get();
            assert_eq!(feeds(&g, at(class), told), [format!("{latch}.True")]);
            let inside = field::HOLD_ACTOR_OBSERVER_BY_SENSOR_HIT_INFO.get();
            let hit = field::IS_HIT.get();
            assert_eq!(
                feeds(&g, at(latch), "Bool"),
                [format!("{inside}.{hit}")],
                "{d}"
            );
        }
    }

    #[test]
    fn every_map_that_runs_a_changed_chain_has_its_area() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut placed = 0;
        for rel in banc_files(&romfs).unwrap() {
            let mut doc = load_banc(&romfs, &rel).unwrap();
            // Every group running one of the graphs, at any depth.
            let runs = |b: &Byml| {
                let named = |r: &Byml| {
                    str_field(r, "Logic")
                        .is_some_and(|l| CHAINS.iter().any(|(_, g)| l.contains(&***g)))
                };
                named(b)
                    || (b.as_map().ok())
                        .and_then(|m| m.get("References")?.as_array().ok())
                        .is_some_and(|refs| refs.iter().any(named))
            };
            let groups = |root: &Byml| -> usize {
                let list = root.as_map().unwrap().get("AiGroups");
                list.map_or(0, |l| {
                    l.as_array().unwrap().iter().filter(|g| runs(g)).count()
                })
            };
            let wanted = groups(&doc.root);
            let before = actors(&doc.root).map_or(0, |a| a.len());
            assert_eq!(place(&rel, &mut doc.root).unwrap(), wanted == 1, "{rel}");
            assert!(wanted < 2, "{rel}");
            if wanted == 1 {
                let all = actors(&doc.root).unwrap();
                assert_eq!(all.len(), before + 1);
                let area = hash_of(all.last().unwrap());
                assert_eq!(all.iter().filter(|a| hash_of(a) == area).count(), 1);
                placed += 1;
            }
        }
        assert_eq!(placed, CHAINS.len() + 1);
    }

    #[test]
    fn the_area_goes_beside_the_module_that_asks_it() {
        let chain = field::CHAIN_LOCK_LOCATOR_BOSS_DOOR_FABE.get();
        let at = |path: &str| {
            holder(&Byml::from_iter([
                ("Id", Byml::from(chain)),
                ("Path", format!("{path}{chain}").into()),
            ]))
        };
        assert_eq!(at("_b3dd/").unwrap(), "");
        assert_eq!(at("_ce78/_53e8/").unwrap(), "_ce78/");
    }
}
