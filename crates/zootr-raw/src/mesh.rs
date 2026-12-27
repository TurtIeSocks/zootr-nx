//! The collision meshes an actor's shapes name, and what each of a mesh's
//! materials does to Link.

use std::collections::HashMap;

use anyhow::Result;
use ounce_formats::{BymlMap, ShapeMesh, paths};
use ounce_romfs::{ActorPack, Romfs};

use crate::filter::{Filter, Touch};
use crate::key::{Field, Key};
use crate::physics::{
    BODY_SHAPE, ENTRY_NAME, FILE, Physics, RIGID_BODIES, SHAPES, maps, physics_of,
};

/// The sub-layer a body is on, and the one of an invisible wall.
const SUB_LAYER: Key = Key(0xa70d_1a01_27f3_c7d5);
const AIR_WALL: Key = Key(0x3482_8c0a_87bf_1493);
/// The masks a body names.
const LAYER_MASK: Key = Key(0x5870_6914_bae2_4244);
const SUB_LAYER_MASK: Key = Key(0x2a54_0ed1_d2e9_02ce);
/// A shape file's meshes, each a path.
const MESHES: Key = Key(0x8b3d_d6ff_48ff_a4c7);
const MESH_PATH: Key = Key(0x5439_dc25_b5e1_37f0);

/// One mesh of an actor's shapes: whether its rigid body stands on the
/// player's airwall sub-layer (an invisible wall), and that body's
/// `Enable` masks (all ones without a body). Its file is the one of its
/// name under `Phive/Shape/Dcc/`.
#[derive(Clone, Debug, PartialEq)]
pub struct MeshUse {
    pub name: String,
    pub air: bool,
    pub body: [u64; 2],
}

/// The file `file` names in `pack`, if it names one the pack holds.
fn resolved(pack: &ActorPack, file: Option<&str>) -> Result<Option<BymlMap>> {
    Ok(file.map(|f| pack.resolve(f)).transpose()?.flatten())
}

/// The meshes of `actor`'s shapes. A body or shape whose file the pack
/// lacks is left out: a shape with no body is no airwall and has all
/// ones for its masks, so it touches everything. Of two bodies that name
/// one shape, the last one's masks count.
pub fn mesh_names(romfs: &Romfs, filter: &Filter, actor: &str) -> Result<Vec<MeshUse>> {
    let Some(Physics { pack, set, .. }) = physics_of(romfs, actor)? else {
        return Ok(vec![]);
    };
    let mut bodies = HashMap::new();
    for body in maps(&set, RIGID_BODIES) {
        let Some(body) = resolved(&pack, FILE.text(body))? else {
            continue;
        };
        let Some(shape) = BODY_SHAPE.text(&body) else {
            continue;
        };
        let air = SUB_LAYER.text(&body).is_some_and(|n| AIR_WALL.is(n));
        let masks = [
            filter.layer_mask(LAYER_MASK.text(&body)),
            filter.sub_layer_mask(SUB_LAYER_MASK.text(&body)),
        ];
        bodies.insert(shape.to_owned(), (air, masks));
    }
    let mut out = vec![];
    for shape in maps(&set, SHAPES) {
        let name = ENTRY_NAME.text(shape).unwrap_or_default();
        let Some(param) = resolved(&pack, FILE.text(shape))? else {
            continue;
        };
        let (air, body) = bodies.get(name).copied().unwrap_or((false, [u64::MAX; 2]));
        for mesh in maps(&param, MESHES) {
            if let Some(path) = MESH_PATH.text(mesh) {
                out.push(MeshUse {
                    // `<piece>__Physical.phsh`, or `<piece>__eb.gen.phsh.usd`
                    // where it wobbles, as Jabu-Jabu's walls do.
                    name: paths::stem(path).to_owned(),
                    air,
                    body,
                });
            }
        }
    }
    Ok(out)
}

/// What each of a mesh's materials does to Link under a body with
/// `body` masks: its masks ANDed with the body's. One for a mesh with no
/// material table.
pub fn touches(filter: &Filter, body: [u64; 2], mesh: &ShapeMesh) -> Vec<Touch> {
    let one = |(layers, subs, tags): (u64, u64, u64)| {
        filter.touch(body[0] & layers, body[1] & subs, tags)
    };
    if mesh.materials.is_empty() {
        return vec![one((u64::MAX, u64::MAX, 0))];
    }
    (mesh.materials.iter())
        .map(|m| one((m.layers, m.sub_layers, m.tags)))
        .collect()
}
