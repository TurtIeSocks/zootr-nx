//! Zora's Domain by the lake's tunnel while it's frozen. The pool's ice
//! hangs about a meter over its floor, so an adult who lands there doesn't
//! fit: it shoves him about and he can't walk back out. The game never
//! sends him, its own ice being over the lake's end, but a shuffled exit
//! can. So with those shuffled the way out reaches all of the floor he's
//! shoved over, and he leaves again by the exit he landed at.
//!
//! He lands inside it, and the request it makes at once is lost, his arrival
//! still being under way. So this one waits [`WAIT`] first.

use anyhow::{Context, Result};
use oot_api::Placement;
use ounce_formats::ainb::{File, Value};
use ounce_formats::{Byml, Fields};
use ounce_romfs::{ModBuilder, Romfs};

use super::blows::find;
use crate::checks::{
    DYNAMIC, LABEL, ROTATE, SCALE, TRANSLATE, actors, actors_mut, hash_of, list_mut, reference,
    references, triple,
};
use crate::graphs::logic;
use crate::known::{field, map, module};
use crate::placed::map_of;

/// The middle of the floor he's shoved over, where the box over it stands,
/// and how far it reaches each way. Whoever walks on the ice is over 6 m
/// above it.
const MIDDLE: [f32; 3] = [5.0, 93.5, -3.5];
const REACH: [f32; 3] = [8.0, 2.0, 7.5];

/// How long he stands in the box before it takes him, in 60ths of a second:
/// twice what was seen to be enough. A fifth of it wasn't.
const WAIT: f32 = 300.0;

/// The exit's own module, named as a module path names it.
const MODULE: &str = "ZootrFrozenLakeExit";

/// Writes the module.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    let set = logic(module::COMMON_FIELD_DUNGEON_ENTRANCE_SET_BAD1);
    let (graph, parts) = (
        romfs.read(&set)?,
        romfs.read(&logic(
            module::INSIDE_THE_DEKU_TREE_LEVEL_ROOM_A_PREFAB_66A2,
        ))?,
    );
    let path = format!("Logic/{MODULE}.logic.module.ainb");
    builder.add(&path, &waits(&graph, &parts)?, &set)?;
    Ok(())
}

/// The entrance set's graph, taking Link once he has stood in its area for
/// [`WAIT`]. `parts` holds the node that counts.
fn waits(set: &[u8], parts: &[u8]) -> Result<Vec<u8>> {
    let (mut f, parts) = (File::parse(set)?, File::parse(parts)?);
    let hit = find(&f, field::HOLD_ACTOR_OBSERVER_BY_SENSOR_HIT_INFO)?;
    let request = find(&f, field::ACTOR_LOGIC_EVENT_REQUEST_ACTOR)?;
    let delay = f.copy_node(&parts, find(&parts, field::HOLD_GENERAL_DELAY_BOOL)?)?;
    f.set_input(delay, field::FRAME, &Value::Float(WAIT))?;
    f.link(delay, "Bool", hit, field::IS_HIT)?;
    let trigger = field::EVENT_REQUEST_TRIGGER;
    f.swap_source(request, trigger, (hit, field::IS_HIT), (delay, "Bool"))?;
    f.to_bytes()
}

/// Spreads the exit's box in map file `rel` and has it wait, unless the exit
/// leads back to its own landing, where it would send him round for good.
/// Whether it did.
pub fn place(rel: &str, root: &mut Byml) -> Result<bool> {
    if map_of(rel) != map::ZORA_DOMAIN_ADULT.get() {
        return Ok(false);
    }
    let of = |p: Placement| move |a: &Byml| hash_of(a) == Some(p.hash());
    let exit = of(Placement::ZDFrozenLakeExit);
    let Some(door) = actors(root)?.iter().find(|a| exit(a)) else {
        return Ok(false);
    };
    // An exit bears its own landing's name.
    let lands = (door.look(DYNAMIC)).and_then(|d| d.text(field::NEXT_START_POS_NAME));
    if lands.is_some() && lands == door.text(LABEL) {
        return Ok(false);
    }
    let spread = of(Placement::ZDFrozenLakeExitBox);
    let area = actors_mut(root)?.iter_mut().find(|a| spread(a));
    let area = area
        .context("the frozen lake exit has no box")?
        .as_mut_map()?;
    for (key, value) in [(TRANSLATE, MIDDLE), (SCALE, REACH), (ROTATE, [0.0; 3])] {
        area.insert(key.into(), triple(value));
    }
    let groups = list_mut(root, field::AI_GROUPS.get())?;
    let group = (groups.iter_mut()).find(|g| {
        let mut runs = references(g).iter().filter_map(reference);
        runs.any(|hash| hash == Placement::ZDFrozenLakeExit.hash())
    });
    let group = group.context("no logic group runs the frozen lake exit")?;
    let own = super::made::module(MODULE)?;
    group.as_mut_map()?.insert("Logic".into(), own.into());
    Ok(true)
}

#[cfg(test)]
mod tests {
    use ounce_formats::ainb::Graph;

    use super::*;
    use crate::checks::{banc_files, load_banc, vec3};

    /// Where an adult came to rest under the ice, each seen in the game.
    const RESTS: [[f32; 3]; 4] = [
        [3.3, 93.6, -3.7],
        [7.2, 93.6, -0.7],
        [9.9, 93.6, -5.6],
        [7.3, 93.6, -7.5],
    ];
    /// How high the ice he'd walk on lies.
    const ICE: f32 = 100.0;

    fn boxed(root: &Byml) -> [[f32; 3]; 3] {
        let exit = Placement::ZDFrozenLakeExitBox.hash();
        let area = (actors(root).unwrap().iter()).find(|a| hash_of(a) == Some(exit));
        [TRANSLATE, SCALE, ROTATE].map(|key| vec3(area.unwrap(), key).unwrap())
    }

    #[test]
    fn the_frozen_exit_takes_him_from_wherever_the_ice_leaves_him() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut spread = 0;
        for rel in banc_files(&romfs).unwrap() {
            if !rel.contains(map::ZORA_DOMAIN_ADULT.get()) {
                continue;
            }
            let mut root = load_banc(&romfs, &rel).unwrap().root;
            let was = root.clone();
            if !place(&rel, &mut root).unwrap() {
                assert_eq!(root, was, "{rel}");
                continue;
            }
            spread += 1;
            let [door, _, _] = boxed(&was);
            let [middle, reach, turn] = boxed(&root);
            assert_eq!(turn, [0.0; 3]);
            for at in RESTS.into_iter().chain([door]) {
                let holds = |i: usize| (at[i] - middle[i]).abs() < reach[i];
                assert!((0..3).all(holds), "{at:?}");
            }
            assert!(middle[1] + reach[1] < ICE, "it reaches the ice's top");
        }
        assert_eq!(spread, 1, "the frozen map alone");
    }

    #[test]
    fn it_takes_him_once_he_has_stood_there() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let read = |name| romfs.read(&logic(name)).unwrap();
        let set = read(module::COMMON_FIELD_DUNGEON_ENTRANCE_SET_BAD1);
        let made = waits(
            &set,
            &read(module::INSIDE_THE_DEKU_TREE_LEVEL_ROOM_A_PREFAB_66A2),
        )
        .unwrap();
        let made = Graph::parse(&made).unwrap();
        let node = |name: &str| made.nodes.iter().position(|n| n.name == name).unwrap();
        let delay = node(field::HOLD_GENERAL_DELAY_BOOL.get());
        let from = |n: usize, input: &str| -> Vec<(usize, String)> {
            let input = made.nodes[n].inputs.iter().find(|i| i.name == input);
            (input.unwrap().sources.iter())
                .map(|s| (s.node, s.output.to_string()))
                .collect()
        };
        let request = node(field::ACTOR_LOGIC_EVENT_REQUEST_ACTOR.get());
        let trigger = field::EVENT_REQUEST_TRIGGER.get();
        assert_eq!(from(request, trigger), [(delay, "Bool".into())]);
        let hit = node(field::HOLD_ACTOR_OBSERVER_BY_SENSOR_HIT_INFO.get());
        assert_eq!(from(delay, "Bool"), [(hit, field::IS_HIT.get().into())]);
    }

    #[test]
    fn an_exit_to_its_own_landing_keeps_its_box() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut kept = 0;
        for rel in banc_files(&romfs).unwrap() {
            if map_of(&rel) != map::ZORA_DOMAIN_ADULT.get() {
                continue;
            }
            let mut root = load_banc(&romfs, &rel).unwrap().root;
            let exit = Placement::ZDFrozenLakeExit.hash();
            let door =
                (actors_mut(&mut root).unwrap().iter_mut()).find(|a| hash_of(a) == Some(exit));
            let Some(door) = door else {
                continue;
            };
            let own = Byml::String(door.text(LABEL).unwrap().into());
            let door = door.as_mut_map().unwrap().get_mut(DYNAMIC).unwrap();
            (door.as_mut_map().unwrap()).insert(field::NEXT_START_POS_NAME.get().into(), own);
            assert!(!place(&rel, &mut root).unwrap(), "{rel}");
            kept += 1;
        }
        assert_eq!(kept, 1);
    }
}
