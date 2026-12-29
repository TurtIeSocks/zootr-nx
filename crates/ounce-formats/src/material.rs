//! A model's material parameters (BFRES v10): the default values its shader
//! reads, like a glow's color, found by their names' hashes.

use anyhow::{Context, Result, ensure};

use crate::bfres::{find_magic, name_at, name_slots, put_floats};
use crate::reader::Reader;

const MAGIC: &[u8; 4] = b"FMAT";
/// Where a material points at its shader info and its parameters' values,
/// and where the shader info points at the parameter table.
const SHADER: usize = 0x10;
const VALUES: usize = 0x58;
const TABLE: usize = 0x20;
/// A table entry: its name's hash, then where its value is and its type.
const ENTRY: usize = 0x18;
const HASH: usize = 0x08;
const OFFSET: usize = 0x10;
const KIND: usize = 0x12;
/// The types of one float and of four.
const FLOAT: u8 = 0x0c;
const FLOAT4: u8 = 0x0f;

/// The first color parameter, by its name's hash: what most shaders draw
/// as the material's own color (a gem's red, a spirit's glow).
pub const BASE_COLOR: u64 = 0x68e1_31e7_2bcd_91ad;
/// The first three: a gem's shine and shade are the next two, and a glow's
/// light the second.
pub const MATERIAL_COLORS: [u64; 3] = [BASE_COLOR, 0xe647_277d_46e8_c1d8, 0x0187_464e_c654_1f6e];

/// Where a material points at its name, its textures' names, and the
/// texture count.
const NAME: usize = 0x08;
const TEXTURES: usize = 0x20;
const TEXTURE_COUNT: usize = 0xa2;
/// Where it points at its samplers' names, a dictionary: past its count and
/// its root, one node a texture, each with its name after its tree.
const SAMPLERS: usize = 0x38;
const SAMPLER_NAMES: usize = 0x20;
const SAMPLER_NODE: usize = 0x10;

/// Where a material points at its render settings' values, in its
/// shader's order. The first of them that is a blend mode says how it's
/// drawn: `custom` and `translucent` blend it over what's behind it.
const RENDER: usize = 0x40;
const RENDER_SCAN: usize = 16;
const MODES: [&str; 4] = ["opaque", "mask", "custom", "translucent"];
const CUT_OUT: &[u8] = b"mask";
const BLENDED: [&str; 2] = ["custom", "translucent"];

/// One material of a model: its name, the textures it samples, the sampler
/// (`_a0`) each is read through, its four-float parameters and its
/// one-float ones by their names' hashes, whether it's drawn blended over what's behind it (a glass, a glow) rather than solid, and
/// whether its albedo's alpha cuts it out (hair, lashes).
#[derive(Debug, Clone, PartialEq)]
pub struct ModelMaterial {
    pub name: String,
    pub textures: Vec<String>,
    pub samplers: Vec<String>,
    pub params: Vec<(u64, [f32; 4])>,
    pub numbers: Vec<(u64, f32)>,
    pub see_through: bool,
    pub cut_out: bool,
}

/// Every material in a model, in file order.
pub fn materials(data: &[u8]) -> Result<Vec<ModelMaterial>> {
    starts(data).map(|at| read(data, at)).collect()
}

/// Each material's offset, on an 8-byte boundary as every header is: at any
/// byte, Bongo Bongo's model held five `FMAT`s in its buffers.
fn starts(data: &[u8]) -> impl Iterator<Item = usize> + '_ {
    find_magic(data, MAGIC, MAGIC.len(), 8)
}

fn read(data: &[u8], material: usize) -> Result<ModelMaterial> {
    let r = Reader(data);
    let text = |at: usize| -> Result<String> {
        let name = name_at(data, at).with_context(|| format!("no name at {at:#x}"))?;
        Ok(String::from_utf8_lossy(name).into_owned())
    };
    let names = r.ptr(material + TEXTURES)?;
    let count = r.u8(material + TEXTURE_COUNT)? as usize;
    let textures = (0..count)
        .map(|i| text(names + 8 * i))
        .collect::<Result<_>>()?;
    let nodes = r.ptr(material + SAMPLERS)?;
    let samplers = (0..count)
        .map(|i| text(nodes + SAMPLER_NAMES + SAMPLER_NODE * i))
        .collect::<Result<_>>()?;
    let entries = entries(data, material)?;
    let of = |kind: u8| entries.iter().filter(move |e| e.kind == kind);
    let params = (of(FLOAT4))
        .map(|e| Ok((e.hash, r.f32s(e.value)?)))
        .collect::<Result<_>>()?;
    let numbers = (of(FLOAT))
        .map(|e| Ok((e.hash, r.f32s::<1>(e.value)?[0])))
        .collect::<Result<_>>()?;
    let render = r.ptr(material + RENDER)?;
    let mode = (0..RENDER_SCAN)
        .filter_map(|k| name_at(data, render + 8 * k))
        .find(|v| MODES.iter().any(|m| m.as_bytes() == *v));
    Ok(ModelMaterial {
        name: text(material + NAME)?,
        textures,
        samplers,
        params,
        numbers,
        cut_out: mode == Some(CUT_OUT),
        see_through: mode.is_some_and(|m| BLENDED.iter().any(|b| b.as_bytes() == m)),
    })
}

/// `data` with every material named `name` reading `texture` through
/// `sampler`, whatever the others read there.
pub fn retexture(data: &[u8], name: &str, sampler: &str, texture: &str) -> Result<Vec<u8>> {
    let r = Reader(data);
    let mut slots = Vec::new();
    for material in starts(data) {
        let read = read(data, material)?;
        if read.name == name {
            let i = read.samplers.iter().position(|s| s == sampler);
            let i = i.with_context(|| format!("{name} has no {sampler}"))?;
            slots.push(r.ptr(material + TEXTURES)? + 8 * i);
        }
    }
    ensure!(!slots.is_empty(), "no material {name}");
    name_slots(data, &slots, texture)
}

struct Entry {
    hash: u64,
    kind: u8,
    /// Where its value is in the file.
    value: usize,
}

/// A material's parameter table.
fn entries(data: &[u8], material: usize) -> Result<Vec<Entry>> {
    let r = Reader(data);
    let shader = r.ptr(r.ptr(material + SHADER)?)?;
    let table = r.ptr(shader + TABLE)?;
    let values = r.ptr(material + VALUES)?;
    // The table ends where an entry stops looking like one: its first
    // eight bytes are zero.
    let mut out = Vec::new();
    let mut at = table;
    while data.get(at..at + 8) == Some(&[0; 8]) {
        out.push(Entry {
            hash: r.u64(at + HASH)?,
            kind: r.u8(at + KIND)?,
            value: values + r.u16(at + OFFSET)? as usize,
        });
        at += ENTRY;
    }
    Ok(out)
}

/// Where the four floats of `material`'s parameter `hash` are.
fn locate_in(data: &[u8], material: usize, hash: u64) -> Result<usize> {
    let entry = entries(data, material)?
        .into_iter()
        .find(|e| e.hash == hash);
    let entry = entry.with_context(|| format!("no parameter {hash:016x}"))?;
    ensure!(entry.kind == FLOAT4, "not four floats");
    Ok(entry.value)
}

/// Where the value of the parameter whose name hashes to `hash` is, in a
/// model of one material.
fn locate(data: &[u8], hash: u64) -> Result<usize> {
    let mut found = starts(data);
    let material = found.next().context("no material")?;
    ensure!(found.next().is_none(), "more than one material");
    locate_in(data, material, hash)
}

/// Where the value of the parameter `hash` is in every material named
/// `name`. A model may hold one name more than once (a level of detail).
fn locate_named(data: &[u8], name: &str, hash: u64) -> Result<Vec<usize>> {
    let named = starts(data).filter(|&at| name_at(data, at + NAME) == Some(name.as_bytes()));
    let found: Vec<_> = named
        .map(|at| locate_in(data, at, hash))
        .collect::<Result<_>>()?;
    ensure!(!found.is_empty(), "no material {name}");
    Ok(found)
}

fn write(data: &[u8], at: &[usize], value: [f32; 4]) -> Result<Vec<u8>> {
    let mut out = data.to_vec();
    for &at in at {
        let slot = out.get_mut(at..at + 16).context("a value past the end")?;
        put_floats(slot, 0, &value);
    }
    Ok(out)
}

/// The four floats of the parameter whose name hashes to `hash`, in a
/// model of one material.
pub fn param(data: &[u8], hash: u64) -> Result<[f32; 4]> {
    Reader(data).f32s(locate(data, hash)?)
}

/// `data` with the parameter whose name hashes to `hash` set to `value`,
/// in a model of one material.
pub fn set_param(data: &[u8], hash: u64, value: [f32; 4]) -> Result<Vec<u8>> {
    write(data, &[locate(data, hash)?], value)
}

/// The parameter `hash` of the material named `material`: its first copy.
pub fn material_param(data: &[u8], material: &str, hash: u64) -> Result<[f32; 4]> {
    Reader(data).f32s(locate_named(data, material, hash)?[0])
}

/// `data` with the parameter `hash` set to `value` in every material
/// named `material`.
pub fn set_material_param(
    data: &[u8],
    material: &str,
    hash: u64,
    value: [f32; 4],
) -> Result<Vec<u8>> {
    write(data, &locate_named(data, material, hash)?, value)
}
