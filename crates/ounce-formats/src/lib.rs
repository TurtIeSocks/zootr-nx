//! Readers and writers for the Ounce engine's romfs formats.
//!
//! The engine is the one Tears of the Kingdom ships on. The crate handles:
//!
//! - zstd frames compressed against one of four dictionaries
//! - BYML v7 documents and SARC archives
//! - BFEVFL event flows, AINB node graphs, ASB animation graphs and XLink
//!   sound and effect files
//! - MSBT text
//! - BFRES models, their materials and skeletal animations, and BNTX and
//!   DDS textures
//! - BARS sound banks and BWAV audio
//! - UI layouts
//! - Vfx3 effect bundles
//! - terrain height and ground files
//! - Havok tagfiles inside Phive physics files (navmeshes and shape meshes)
//! - the RESTBL size table, which must cover every file the game loads
//! - the save files GameData describes
//!
//! It works on bytes and never opens a file: `ounce-romfs` does that.

pub mod ainb;
pub mod amta;
pub mod asb;
pub mod bars;
mod bfres;
mod blocks;
mod bntx;
pub mod bwav;
mod byml_doc;
mod cityhash;
mod crc32;
pub mod curve;
mod dds;
mod dic;
mod evfl;
mod fields;
mod fnv;
pub mod fska;
mod hex;
pub mod layout;
mod material;
mod msbt;
mod murmur3;
mod navmesh;
mod par;
pub mod paths;
mod reader;
mod rename;
mod restbl;
mod sarc;
mod save;
mod shape_mesh;
mod stamp;
mod tagfile;
pub mod terrain;
pub mod vec3;
pub mod vfx;
pub mod xlink;
mod zs;

pub use bfres::{
    Affine, AnimParam, Attribute, Lod, NewBone, Paint, Parts, Shape, Skeleton, SkinnedLod,
    SkinnedVertex, Vertex, add_bones, angles, apply, attribute, attributes, bone_visibility, bones,
    bound_shape, cut, drawn_triangles, hide_shape, invert, level_triangles, lods, lone_clip,
    material_anim, model_vertices, move_smooth_matrix, multiply, pack, paint, pointers,
    posed_normals, posed_vertices, positions, replace_mesh, replace_mesh_like,
    replace_mesh_skinned, repose, scale_points, set_bone_translation, set_material_anim,
    shape_names, shapes_of, skeleton, skinned_lods, triangles, unpack, vertices, weights,
};
pub use bntx::{
    Texture, cutout, layers, levels, recolor, redraw, redraw_named, redraws, repaint, small,
    texture_format, texture_named, textures, textures_named, top_level,
};
pub use byml_doc::BymlDoc;
pub use cityhash::city_hash64;
pub use crc32::crc32;
pub use dds::dds_rgba;
pub use evfl::{
    Actor, EntryPoint, Event, EventKind, Flowchart, Link, Params, Value, relink,
    rename_timeline_actor, timeline_actors,
};
pub use fields::Fields;
pub use fnv::{fnv1a, fnv1a64};
pub use fska::{Base, bases, names as animation_names};
pub use hex::{hex, unhex};
pub use material::{
    BASE_COLOR, MATERIAL_COLORS, ModelMaterial, material_param, materials, param, retexture,
    set_material_param, set_param,
};
pub use msbt::{Msbt, Part, messages};
pub use murmur3::murmur3;
pub use navmesh::{Border, Connection, Edge, Face, Footing, Ground, NavMesh, closest};
pub use par::{par_batches, par_few, par_find, par_join, par_map, threads};
pub use reader::until_nul;
pub use rename::{rename, rename_keeping, rename_whole};
pub use restbl::Restbl;
pub use roead::byml::{Byml, Map as BymlMap};
pub use sarc::{Entry, add_file, copies, copies_where, replace_every, replace_file, table};
pub use save::{BOOL, Entry as SaveEntry, KEYED, Save, width as save_width};
pub use shape_mesh::{Material, ShapeMesh};
pub use stamp::{stamp, stamped_among};
pub use tagfile::{Field, Item, Obj, Tagfile, Type};
pub use zs::{Dicts, FRAME_START, PACK as DICT_PACK, frame_dict_id};

/// `data` with three floats at `at` set to `rgb`, the fourth after them
/// kept: an effect's color constant, a layout's palette entry.
pub fn set_rgb(data: &mut [u8], at: usize, rgb: [f32; 3]) {
    bfres::put_floats(data, at, &rgb);
}
