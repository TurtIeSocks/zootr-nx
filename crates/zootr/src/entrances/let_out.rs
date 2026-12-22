//! The doors that would keep a Link inside for good. Until King Dodongo is
//! beaten the Bombchu Shop's door answers nobody, from either side, and
//! until Talon is back from the castle nor does his. The game never has Link
//! in there before that, but a shuffled door can. So with the rooms shuffled
//! each answers him from inside, and stays shut from outside until then.
//!
//! A sign hangs in both doorways till then, a thing of its own that stays
//! when the door swings open. He walks under the shop's. Talon's hangs at
//! his head and is solid, so it goes while the door stands open.
//!
//! It keeps its hash and its height: the map's baked collision holds its
//! solid part by that hash, which stays where it was when the sign moves,
//! and for good once no placement answers to it (both seen live).

use anyhow::{Context, Result, bail};
use oot_api::{Check, Placement};
use ounce_formats::Byml;
use ounce_formats::ainb::{File, Graph, Value};
use ounce_romfs::{ModBuilder, Romfs};

use crate::checks::{actors, hash_of, load_banc};
use crate::graphs::logic;
use crate::known::{Name, field, map};

/// Each map's graph that quiets a door, and the door's own graph it runs.
const QUIET: [(&Name, &Name); 2] = [
    (
        field::MARKET_CHILD_PREFAB_0C76,
        field::OBJ_DOOR_SHOP_BOMB_CHU_26FC,
    ),
    (
        field::LON_LON_RANCH_CHILD_NO_TERRAIN_PREFAB_72FC,
        field::RESTRICTED_DOOR_SINGLE_MINIGAME_LON_LON_RANCH_727F,
    ),
];

/// The sign on Talon's door, a check, and what his graph calls it.
const SIGN: Check = Check::LLRSign;
const CALLED: &str = "Rando_TalonsSign";
/// The two files of a map. Its groups name what is in the first alone.
const STATIC: &str = "_Static";
const DYNAMIC: &str = "_Dynamic";

/// Moves Talon's sign to the file of his ranch the graphs can name things
/// in, and names it in his door's group. `root` is the map file `rel`.
/// Whether it changed.
pub fn place(romfs: &Romfs, rel: &str, root: &mut Byml) -> Result<bool> {
    let ranch = format!("/{}", map::HYRULE_FIELD_CHILD.get());
    let is = |kind: &str| rel.contains(&format!("{ranch}{kind}."));
    let sign = |a: &Byml| hash_of(a) == Some(SIGN.hash());
    if !is(DYNAMIC) && !is(STATIC) {
        return Ok(false);
    }
    let list = root.as_mut_map()?.get_mut("Actors").context("no Actors")?;
    if is(DYNAMIC) {
        list.as_mut_array()?.retain(|a| !sign(a));
        return Ok(true);
    }
    let from = load_banc(romfs, &rel.replace(STATIC, DYNAMIC))?.root;
    let hung = actors(&from)?.iter().find(|a| sign(a));
    let hung = hung.context("no sign on Talon's door")?.clone();
    list.as_mut_array()?.push(hung);
    let groups = root.as_mut_map()?.get_mut(field::AI_GROUPS.get());
    for group in groups.context("no groups")?.as_mut_array()? {
        let Some(Byml::Array(refs)) = group.as_mut_map()?.get_mut("References") else {
            continue;
        };
        let door = Placement::LLRTalonsHouseChildDoor.hash();
        if refs.iter().any(|r| reference(r) == Some(door)) {
            refs.push(Byml::from_iter([
                ("Id", CALLED.into()),
                ("Path", CALLED.into()),
                ("Reference", Byml::U64(SIGN.hash())),
            ]));
            return Ok(true);
        }
    }
    bail!("no group runs Talon's door")
}

/// The placement a group's reference `r` names.
fn reference(r: &Byml) -> Option<u64> {
    r.as_map().ok()?.get("Reference")?.as_int().ok()
}

/// Has each answer Link from inside.
pub fn write(builder: &mut ModBuilder) -> Result<()> {
    for (graph, door) in QUIET {
        let rel = logic(graph);
        let mut let_out = answers(&builder.read(&rel)?, door).with_context(|| rel.clone())?;
        if graph == field::LON_LON_RANCH_CHILD_NO_TERRAIN_PREFAB_72FC {
            let_out = takes_down(&let_out, door)?;
        }
        builder.write(&rel, &let_out)?;
    }
    Ok(())
}

/// `graph` with its `door` answering whenever it opens from inside, and
/// asking from outside for what it waited on.
fn answers(graph: &[u8], door: &Name) -> Result<Vec<u8>> {
    let g = Graph::parse(graph)?;
    let class = |name: &str| g.nodes.iter().position(|n| n.name.starts_with(name));
    let at = class(door.get()).context("no such door")?;
    let reads = |input: &str| {
        let input = g.nodes[at].input(input)?;
        input.sources.first().map(|s| (s.node, s.output.as_str()))
    };
    let waits = reads(field::ENABLE_DO.get()).context("a door that always answers")?;
    let mut f = File::parse(graph)?;
    // The shop's asks for it already, and Talon's leaves it to the answer.
    if reads(field::ENABLE_OPEN.get()).is_none() {
        f.link(at, field::ENABLE_OPEN, waits.0, waits.1)?;
    }
    // Talon's opens from inside but for his game. The shop's always does:
    // its day or night is true at every hour.
    let opens = match reads(field::ENABLE_OPEN_INDOOR.get()) {
        Some(asks) => asks,
        None => (
            class(field::OPERATE_OR.get()).context("no day or night")?,
            field::TRUE.get(),
        ),
    };
    f.swap_source(at, field::ENABLE_DO, waits, opens)?;
    f.to_bytes()
}

/// `graph`, the ranch's, with the sign gone while the door stands open. The
/// game does the opposite there with an area, whose node this one copies.
fn takes_down(graph: &[u8], door: &Name) -> Result<Vec<u8>> {
    let g = Graph::parse(graph)?;
    let class = |name: &str| g.nodes.iter().position(|n| n.name.starts_with(name));
    let door = class(door.get()).context("no such door")?;
    let area = class(field::ACTOR_LOGIC_SIMPLE_ACTOR.get()).context("no area")?;
    let deleted = g.nodes[area].input(field::LOGIC_DELETE.get());
    let shut = deleted.and_then(|i| i.sources.first());
    let shut = shut.context("an area that stands for good")?;
    let mut f = File::parse(graph)?;
    let sign = f.duplicate(area)?;
    f.set_property(sign, field::INSTANCE_NAME, &Value::String(CALLED.into()))?;
    let shut = (shut.node, shut.output.as_str());
    let open = (door, field::IS_OPENED.get());
    f.swap_source(sign, field::LOGIC_DELETE, shut, open)?;
    f.to_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::banc_files;

    /// What feeds the `input` of `graph`'s `door`: a class and its output.
    fn feeds(graph: &[u8], door: &Name, input: &Name) -> Vec<(String, String)> {
        let g = Graph::parse(graph).unwrap();
        let door = (g.nodes.iter()).find(|n| n.name.starts_with(door.get()));
        let sources = &door.unwrap().input(input.get()).unwrap().sources;
        (sources.iter())
            .map(|s| (g.nodes[s.node].name.clone(), s.output.clone()))
            .collect()
    }

    #[test]
    fn a_quiet_door_answers_from_inside_and_waits_outside() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for (graph, door) in QUIET {
            let was = romfs.read(&logic(graph)).unwrap();
            let now = answers(&was, door).unwrap();
            let [before, after] = [&was, &now].map(|g| |input: &Name| feeds(g, door, input));
            let waited = before(field::ENABLE_DO);
            assert_ne!(after(field::ENABLE_DO), waited, "it still waits");
            assert_eq!(
                after(field::ENABLE_OPEN_INDOOR),
                before(field::ENABLE_OPEN_INDOOR)
            );
            let outside = match before(field::ENABLE_OPEN) {
                own if own.is_empty() => waited,
                own => own,
            };
            assert_eq!(after(field::ENABLE_OPEN), outside, "from outside");
        }
    }

    /// The sign keeps its hash, its height and its gate, in the one file
    /// his door's graph can name it from, and that graph has a node for it
    /// that goes while the door is open.
    #[test]
    fn talons_sign_goes_while_his_door_is_open() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let signs = |root: &Byml| -> Vec<Byml> {
            let sign = |a: &&Byml| hash_of(a) == Some(SIGN.hash());
            actors(root).unwrap().iter().filter(sign).cloned().collect()
        };
        let (mut was, mut now, mut named) = (Vec::new(), Vec::new(), 0);
        for rel in banc_files(&romfs).unwrap() {
            if !rel.contains(map::HYRULE_FIELD_CHILD.get()) {
                continue;
            }
            let mut root = load_banc(&romfs, &rel).unwrap().root;
            was.extend(signs(&root));
            assert!(place(&romfs, &rel, &mut root).unwrap(), "{rel}");
            let moved = signs(&root);
            assert_eq!(moved.is_empty(), !rel.contains(STATIC), "{rel}");
            now.extend(moved);
            let groups = root.as_map().unwrap().get(field::AI_GROUPS.get());
            for group in groups.map_or(&[][..], |g| g.as_array().unwrap()) {
                let refs = group.as_map().unwrap().get("References");
                let refs = refs.map_or(&[][..], |r| r.as_array().unwrap());
                named += (refs.iter())
                    .filter(|r| reference(r) == Some(SIGN.hash()))
                    .count();
            }
        }
        assert_eq!((was.len(), named), (1, 1));
        assert_eq!(was, now);

        let (graph, door) = QUIET[1];
        let graph = romfs.read(&logic(graph)).unwrap();
        let g = Graph::parse(&takes_down(&graph, door).unwrap()).unwrap();
        let sign = (g.nodes.iter()).find(|n| n.str(field::INSTANCE_NAME) == Some(CALLED));
        let goes = &sign.unwrap().input(field::LOGIC_DELETE.get()).unwrap();
        let [on] = &goes.sources[..] else {
            panic!("{:?}", goes.sources)
        };
        assert!(g.nodes[on.node].name.starts_with(door.get()));
        assert_eq!(on.output, field::IS_OPENED.get());
    }
}
