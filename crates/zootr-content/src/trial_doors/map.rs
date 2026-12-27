//! The doors' placements: bars on both sides of each, where the game hangs
//! the Light Trial's, and a point to ask on the lobby's.

use std::f32::consts::PI;

use anyhow::{Context, Result, ensure};
use ounce_formats::Byml;

use super::{BARRED, Side, TRIALS, Trial};
use crate::checks::{
    self, DYNAMIC, LABEL, ROTATE, TRANSLATE, actor_list, copy_hash, hash_of, linking, placement,
    reference, referring, triple,
};
use crate::known::{Name, actor, area, field, map};
use crate::placed::{Pose, static_file};
use crate::settings::NewGame;
use crate::shape;

/// How far from a door each of its bars hangs, along the door's Z.
const BARS: f32 = 0.44;
/// How far out the point to ask is.
const POINT: f32 = 0.6;

/// Each of the bars: its side, what the game calls it, and its node in the
/// door set.
const HUNG: [(Side, &Name, &Name); 2] = [
    (
        Side::Minus,
        field::SWITCH_SHUTTER_MINUS_Z,
        field::SHUTTER_LOCATOR_LATTICE_4B8B,
    ),
    (
        Side::Plus,
        field::SWITCH_SHUTTER_PLUS_Z,
        field::SHUTTER_LOCATOR_LATTICE_FF7D,
    ),
];

/// Bars the six doors in the castle's Banc `root`, at `rel`. Says whether it
/// was that one.
pub fn place(rel: &str, root: &mut Byml, new_game: &NewGame) -> Result<bool> {
    let lobby = static_file(area::INSIDE_GANON_CASTLE, map::INSIDE_GANON_CASTLE);
    if !super::on(new_game) || rel != lobby {
        return Ok(false);
    }
    let like = logic_of(root, BARRED.hash())?;
    for trial in &TRIALS {
        bar(root, trial, &like).with_context(|| format!("barring {:?}", trial.door))?;
    }
    Ok(true)
}

fn bar(root: &mut Byml, trial: &Trial, like: &str) -> Result<()> {
    let hash = trial.door.hash();
    let actors = actor_list(root)?.context("no actors")?;
    let door = (actors.iter_mut().find(|a| hash_of(a) == Some(hash))).context("no door")?;
    let pose = Pose {
        at: checks::vec3(door, TRANSLATE).context("a door that stands nowhere")?,
        rotate: checks::vec3(door, ROTATE).unwrap_or_default(),
        scale: [1.0; 3],
    };
    let mut made = Vec::new();
    let mut named = Vec::new();
    if trial.door != BARRED {
        let room = checks::room_of(door).context("a door in no room")?;
        let links = checks::list_mut(door, "Links")?;
        for (k, (side, name, node)) in HUNG.into_iter().enumerate() {
            let own = copy_hash(hash, 1 + k);
            links.push(linking(hash, own));
            made.push(hung(name, own, &pose, side, room));
            named.push((node, own));
        }
    }
    let out = trial.lobby.sign();
    let at = shape::place([0.0, 0.0, out * POINT], &pose);
    let (stands, runs) = trial.point.placed(hash, 3, at, facing(&pose, trial.lobby));
    let new: Vec<_> = made.into_iter().chain(stands).collect();
    let hashes: Vec<_> = new.iter().filter_map(hash_of).collect();
    actors.extend(new);
    for own in hashes {
        checks::stand_together(root, hash, own)?;
    }

    checks::list_mut(root, field::AI_GROUPS.get())?.push(runs);

    if named.is_empty() {
        return Ok(());
    }
    let group = checks::references_mut(root)?.find(|refs| at_hash(refs, hash).is_some());
    rewire(group.context("no logic runs the door")?, hash, like, &named)
}

/// The bars `name` on `side` of the door at `pose`, as the placement `hash`.
fn hung(name: &Name, hash: u64, pose: &Pose, side: Side, room: u32) -> Byml {
    let index = field::DEFAULT_DUNGEON_ROOM_INDEX.get();
    let more = vec![
        ("Bakeable", Byml::Bool(true)),
        (DYNAMIC, Byml::from_iter([(index, Byml::I32(room as i32))])),
        (LABEL, name.get().into()),
    ];
    let at = shape::place([0.0, 0.0, side.sign() * BARS], pose);
    let turn = triple([0.0, facing(pose, side), 0.0]);
    placement(
        actor::OBJ_SWITCH_SHUTTER_A_02.get(),
        hash,
        triple(at),
        turn,
        more,
    )
}

/// The turn of one who stands on `side` of the door at `pose` with his back
/// to it.
fn facing(pose: &Pose, side: Side) -> f32 {
    let yaw = shape::rotation(pose.rotate).map(|row| row[2] * side.sign());
    let turned = yaw[0].atan2(yaw[2]);
    debug_assert!(turned.abs() <= PI);
    turned
}

/// Has the door's references in `group` name the parts of the set with bars,
/// whose module is `like`, and adds its bars, `named` by node.
fn rewire(group: &mut Vec<Byml>, door: u64, like: &str, named: &[(&Name, u64)]) -> Result<()> {
    let at = at_hash(group, door).context("no door")?;
    let path = checks::str_field(&group[at], "Path").unwrap_or_default();
    let set = path
        .split_once('/')
        .context("a door of no set")?
        .0
        .to_owned();
    let inside = format!("{set}/");
    let mut parts = 0;
    for r in group.iter_mut() {
        if !checks::str_field(r, "Path").is_some_and(|p| p.starts_with(&inside)) {
            continue;
        }
        let door = reference(r) == Some(door);
        let map = r.as_mut_map()?;
        parts += 1;
        if map.contains_key("Logic") {
            map.insert("Logic".into(), like.into());
            continue;
        }
        let node = match door {
            true => field::SHUTTER_LOCATOR_DOOR_FB86,
            false => field::PUSH_AIR_WALL_DOOR_FRONT_6427,
        };
        map.insert("Id".into(), node.get().into());
        map.insert("Path".into(), format!("{inside}{node}").into());
    }
    ensure!(parts == 3, "the plain set has {parts} parts, not 3");
    group.extend(
        (named.iter()).map(|(node, own)| referring(node, &format!("{inside}{node}"), *own)),
    );
    Ok(())
}

/// The module of the set that runs `door`.
fn logic_of(root: &mut Byml, door: u64) -> Result<String> {
    let group = checks::references_mut(root)?.find(|refs| at_hash(refs, door).is_some());
    let group = group.context("no logic runs the door")?;
    let at = at_hash(group, door).context("no door")?;
    let path = checks::str_field(&group[at], "Path").unwrap_or_default();
    let set = path.split_once('/').context("a door of no set")?.0;
    let own = format!("{set}/{}", field::AI_GROUP.get());
    let set = group
        .iter()
        .find(|r| checks::str_field(r, "Path") == Some(&own));
    let module = set.and_then(|r| checks::str_field(r, "Logic"));
    Ok(module.context("a set of no module")?.to_owned())
}

/// Where `refs` name the placement `hash`.
fn at_hash(refs: &[Byml], hash: u64) -> Option<usize> {
    refs.iter().position(|r| reference(r) == Some(hash))
}
