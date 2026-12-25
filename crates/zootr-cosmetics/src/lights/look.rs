//! What a town's lights look like: a model of our own, its glow and its
//! textures, each made from Goron City's furnace, whose coals glow the way a
//! bulb does.

use anyhow::{Context, Result, ensure};
use ounce_formats::vec3::{bounds, sub};
use ounce_formats::{
    BymlDoc, Lod, add_bones, hide_shape, lods, materials, redraw, rename, replace_mesh_like,
    set_material_anim, set_material_param, shapes_of, top_level, unpack, vertices,
};
use ounce_romfs::{ActorPack, ModBuilder};

use super::cast;
use super::layout::Layout;
use super::mesh::{COLORS, Mesh, bulbs};
use crate::actors::{COMPONENTS, PHYSICS, actor_path, shown_model, write_clone};
use crate::copies::pointed_at;
use crate::known::{Name, actor, field, texture};
use crate::paths;
use crate::textures;

/// The model project the towns' models are in. As long as the furnace's,
/// which a rename needs.
pub(super) const PROJECT: &str = "Land_Rando_Lights_A";

/// Each texture of the coals', and the one of ours painted over a copy.
pub(super) const TEXTURES: [(&Name, &str); 3] = [
    (texture::ROCK_GORON_COAL_A_ALB, "Rock_Rando_Bulb_A_Alb"),
    (texture::ROCK_GORON_COAL_E_ALB, "Rock_Rando_Bulb_E_Alb"),
    (texture::ROCK_GORON_COAL_D_EMC, GLOWS),
];
/// The texture that says what glows, and in what color.
const GLOWS: &str = "Rock_Rando_Bulb_D_Emc";

/// What a bulb's color is, in the order they hang: red, green, blue, gold.
const BULBS: [[u8; 3]; COLORS] = [[255, 12, 8], [10, 220, 30], [20, 60, 255], [255, 140, 12]];
/// The wire, then the topper's golds, bright to deep.
const REST: [[u8; 3]; COLORS] = [
    [14, 22, 14],
    [255, 216, 100],
    [255, 176, 48],
    [190, 104, 16],
];

/// How strongly a bulb glows when its turn comes.
const BRIGHT: f32 = 12.0;
/// How strongly the topper glows.
pub(super) const GLOW: f32 = 4.0;
/// How strongly a pair of colors glows through the loop: one is up while the
/// other is down. The last is the first again, so the loop has no jump.
const TURN: [bool; 9] = [true, true, true, false, false, false, false, true, true];
/// What a glow falls to between turns.
const DIM: f32 = 0.04 * BRIGHT;
/// How long the loop is: 4 seconds.
const FRAMES: u32 = 120;

/// The furnace's shapes that glow, in its order, by what each draws here:
/// two pairs of colors, the topper, one left empty, and the wire.
const PAIRS: usize = 2;
const TOPPER: usize = 2;
const WIRE: usize = 4;
const LIT: usize = 5;

/// Which bulbs of a string that's half out are: two in four of each color,
/// unevenly, so it reads as broken and not as a pattern.
const OUT: [bool; 16] = {
    let (o, x) = (false, true);
    [o, o, x, o, x, o, x, o, x, x, o, x, o, x, o, x]
};

/// How tall the topper is, in meters, and how much of its foot the stem
/// leaves clear.
const TALL: f32 = 1.35;
const CLEAR: f32 = 0.3;

/// The actor, and the model, of town `n`.
pub(super) fn actor(n: u8) -> String {
    format!("{PROJECT}_{n:02}")
}

fn anim_of(project: &str) -> String {
    format!("Model/{project}.anim.bfres.zs")
}

pub(super) fn anim_file() -> String {
    anim_of(PROJECT)
}

/// The shapes of `model` that glow, each with its material's name.
pub(super) fn lit(model: &[u8]) -> Result<Vec<(String, String)>> {
    let materials = materials(model)?;
    let shapes = shapes_of(model)?.into_iter().map(|s| {
        let material = materials.get(s.material);
        let material = material.with_context(|| format!("{} has no material", s.name))?;
        Ok((s.name, material.name.clone()))
    });
    let lit = shapes.filter(|s| s.as_ref().map_or(true, |(_, m)| m.contains("Coal")));
    let lit: Vec<_> = lit.collect::<Result<_>>()?;
    ensure!(lit.len() == LIT, "{} shapes glow, not {LIT}", lit.len());
    Ok(lit)
}

/// The furnace the lights are made from.
pub(super) struct Furnace {
    pack: ActorPack,
    /// Its model's file, project and name.
    file: String,
    project: String,
    fmdb: String,
    model: Vec<u8>,
}

/// A town's model, and the box that holds it.
pub(super) struct Model {
    data: Vec<u8>,
    pub low: [f32; 3],
    pub high: [f32; 3],
}

impl Furnace {
    pub fn load(builder: &ModBuilder) -> Result<Self> {
        let romfs = builder.romfs();
        let pack = ActorPack::load(romfs, actor::LAND_GORON_GROUND_A_10)?;
        let (project, fmdb) = shown_model(&pack)?.context("the furnace has no model")?;
        let file = paths::model_file(&project, &fmdb);
        Ok(Self {
            model: romfs.read(&file)?,
            pack,
            file,
            project,
            fmdb,
        })
    }

    /// What every town's model shares: how it glows, and its textures.
    pub fn write_shared(&self, builder: &mut ModBuilder) -> Result<()> {
        let like = anim_of(&self.project);
        let data = rename(&builder.romfs().read(&like)?, &self.project, PROJECT)?;
        let lit = lit(&self.model)?;
        let glow = |material: &str| {
            let group = lit.iter().position(|(_, m)| m == material)?;
            let turn = |up: bool| if up { BRIGHT } else { DIM };
            Some(match group < PAIRS {
                true => TURN.map(|up| turn(up == (group == 0))).to_vec(),
                false => vec![GLOW; TURN.len()],
            })
        };
        let anim = field::FLD_OBJ_AUTO_ANIM.get();
        let data = set_material_anim(&data, anim, FRAMES, glow)?;
        builder.add(&anim_file(), &data, &like)?;
        for (game, own) in TEXTURES {
            let like = textures::path(game);
            let data = rename(&builder.romfs().read(&like)?, game, own)?;
            let mut picture = top_level(&data)?;
            paint(&mut picture, own == GLOWS);
            let data = redraw(&data, &picture.rgba, |_, _| false)?;
            builder.add(&textures::path(own), &data, &like)?;
        }
        Ok(())
    }

    /// The model of `layout`, about `middle`, as town `n`'s.
    pub fn model(&self, layout: &Layout, middle: [f32; 3], n: u8) -> Result<Model> {
        let lit = lit(&self.model)?;
        let first = vertices(&self.model, &lit[0].0)?;
        let first = first.first().context("a shape with no vertices")?;
        let w = unpack(first.normal)[3];
        let meshes = meshes(layout, middle, w);
        let mut data = self.renamed(n)?;
        let mut corners = Vec::new();
        let mut shown = Vec::new();
        for ((shape, material), mesh) in lit.iter().zip(meshes) {
            // The game's own color would tint the painted ones.
            data = set_material_param(&data, material, TINT, [1.0; 4])?;
            let mesh = mesh.done()?;
            if mesh.vertices.is_empty() {
                continue;
            }
            let (low, high) = mesh.bounds();
            corners.extend([low, high]);
            data = drawing(&data, shape, &mesh)?;
            shown.push(shape);
        }
        for shape in shapes_of(&data)? {
            if !shown.contains(&&shape.name) {
                hide_shape(&mut data, &shape.name)?;
            }
        }
        let data = add_bones(&data, &cast::bones(layout, middle))?;
        let (low, high) = bounds(corners);
        Ok(Model { data, low, high })
    }

    /// The furnace's model named as town `n`'s, and sampling our textures.
    fn renamed(&self, n: u8) -> Result<Vec<u8>> {
        let own = actor(n);
        let data = rename(&self.model, &self.project, PROJECT)?;
        let part = self.fmdb.replace(&self.project, PROJECT);
        let data = rename(&data, &part, &own)?;
        (TEXTURES.iter()).try_fold(data, |data, (game, own)| rename(&data, game, own))
    }

    /// Writes town `n`'s model, and the actor that shows it: the furnace's,
    /// without its floor, which would hang in the air.
    pub fn write_town(&self, builder: &mut ModBuilder, n: u8, model: &Model) -> Result<()> {
        let name = actor(n);
        builder.add(&paths::model_file(PROJECT, &name), &model.data, &self.file)?;
        let mut files = pointed_at(&self.pack, &name, PROJECT, &name)?;
        let own = &mut files[0];
        ensure!(
            own.path == actor_path(&name),
            "{} isn't the actor's own",
            own.path
        );
        without_physics(&mut own.doc)?;
        write_clone(builder, &self.pack, &name, files)
    }
}

/// What each of the furnace's glowing shapes draws of `layout`, about
/// `middle`.
fn meshes(layout: &Layout, middle: [f32; 3], w: f32) -> [Mesh; LIT] {
    let mut meshes = [(); LIT].map(|()| Mesh::new(w));
    let mut hung = 0;
    for string in &layout.strings {
        let path: Vec<_> = string.points.iter().map(|p| sub(*p, middle)).collect();
        meshes[WIRE].wire(&path);
        for bulb in bulbs(&path) {
            if string.half_out && OUT[hung % OUT.len()] {
                meshes[WIRE].bulb(bulb, None);
            } else {
                let color = hung % COLORS;
                meshes[color % PAIRS].bulb(bulb, Some(color));
            }
            hung += 1;
        }
    }
    if let Some(topper) = &layout.topper {
        let at = sub(topper.at, middle);
        meshes[WIRE].wire(&[sub(topper.stem, middle), sub(at, [0.0, CLEAR, 0.0])]);
        meshes[TOPPER].triforce(at, TALL);
    }
    meshes
}

/// The parameter a coal's color is multiplied by.
const TINT: u64 = 0x5eab_22ce_f61f_894d;

fn without_physics(param: &mut BymlDoc) -> Result<()> {
    let parts = param.root.as_mut_map()?.get_mut(COMPONENTS);
    let parts = parts.context("no components")?.as_mut_map()?;
    parts.remove(PHYSICS.get()).context("no physics")?;
    Ok(())
}

/// `data` with `shape` drawing `mesh` however far off it is.
fn drawing(data: &[u8], shape: &str, mesh: &Lod) -> Result<Vec<u8>> {
    let levels = lods(data, shape)?.len();
    let like = vec![vec![0; mesh.vertices.len()]; levels];
    replace_mesh_like(data, shape, &vec![mesh.clone(); levels], &like)
}

/// Paints the palette [`Mesh`]'s swatches read: the bulbs over the rest. A
/// wire has a color and no glow.
fn paint(picture: &mut ounce_formats::Texture, glows: bool) {
    let (w, h) = (picture.width, picture.height);
    for (i, texel) in picture.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (column, lower) = (i % w * COLORS / w, i / w >= h / 2);
        let color = match (lower, column) {
            (false, _) => BULBS[column],
            (true, 0) if glows => [0; 3],
            (true, _) => REST[column],
        };
        texel[..3].copy_from_slice(&color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn string(half_out: bool) -> Layout {
        // Two rounds of the pattern bulbs go out in.
        let long = 32.0 * 0.33;
        let text = format!(
            "[[string]]\nname = \"Mine\"\nhalf_out = {half_out}\npoints = [[0, 5, 0], [{long}, 5, 0]]"
        );
        toml::from_str(&text).unwrap()
    }

    /// How many bulbs of each color `layout` has lit, and all its vertices.
    fn drawn(layout: &Layout) -> ([usize; COLORS], usize) {
        let meshes = meshes(layout, [0.0; 3], 0.0).map(|m| m.done().unwrap());
        let mut lit = [0; COLORS];
        for vertex in meshes[..PAIRS].iter().flat_map(|m| &m.vertices) {
            lit[(vertex.uv[0] * COLORS as f32) as usize] += 1;
        }
        // A bulb's five rings of six.
        let all = meshes.iter().map(|m| m.vertices.len()).sum();
        (lit.map(|n| n / 30), all)
    }

    #[test]
    fn a_string_half_out_keeps_all_its_bulbs_and_lights_two_in_four_of_each_color() {
        let (whole, sad) = (drawn(&string(false)), drawn(&string(true)));
        assert_eq!(whole.0, [8; COLORS]);
        assert_eq!(sad.0, [4; COLORS]);
        assert_eq!(whole.1, sad.1, "a bulb that's out still hangs");
    }
}
