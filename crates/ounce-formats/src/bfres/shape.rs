//! What a shape draws with: its material, the bone it hangs from, and how
//! many bones weigh each of its vertices.

use anyhow::{Context, Result};

use super::names::{shape_name, shapes};
use crate::reader::Reader;

/// A shape header's material index (u16), bone index (u16) and skin
/// count (u8): the bones weighing each vertex.
const MATERIAL: usize = 0x52;
const BONE: usize = 0x54;
const SKIN: usize = 0x5a;

/// One shape of a model, as its header has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shape {
    pub name: String,
    /// Its material, by index in the model's materials.
    pub material: usize,
    /// The bone it hangs from, by index in the skeleton.
    pub bone: usize,
    /// How many bones weigh each vertex. With 0 or 1 its vertices sit in
    /// a bone's space; with more, in the model's.
    pub skin: u8,
}

/// The shape of a model named `name`.
pub(super) fn shape_named(data: &[u8], name: &str) -> Result<Shape> {
    (shapes_of(data)?.into_iter())
        .find(|s| s.name == name)
        .with_context(|| format!("no shape {name}"))
}

/// Every shape of a model that [`super::shape_names`] names, in file order.
pub fn shapes_of(data: &[u8]) -> Result<Vec<Shape>> {
    let r = Reader(data);
    shapes(data)
        // A nameless one is its mark turning up by chance, as in one of the
        // game's animation files.
        .filter_map(|at| Some((at, shape_name(data, at)?)))
        .map(|(at, name)| {
            Ok(Shape {
                name: String::from_utf8_lossy(name).into_owned(),
                material: r.u16(at + MATERIAL)? as usize,
                bone: r.u16(at + BONE)? as usize,
                skin: r.u8(at + SKIN)?,
            })
        })
        .collect()
}
