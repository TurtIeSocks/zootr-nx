//! What a fish dealt an item looks like (fishsanity spec, Display 1b): its
//! own model, skeleton and animations kept, so it still swims, bites and
//! lands, its one body shape drawing the item's shapes instead. Each of the
//! item's maps is packed into one texture of the fish's, a tile per
//! texture the item names, and the fish's material takes the item's
//! values: the shaders share their parameters. The item's variations
//! (a rupee's color, the Longshot's tip on the Hookshot's model) are baked
//! in: a color into its albedo, a hidden bone's shapes left out.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, ensure};
use ounce_formats::{
    ActorPack, AnimParam, BASE_COLOR, Byml, Lod, ModelMaterial, Romfs, Vertex, attribute,
    attributes, bone_visibility, lods, material_anim, materials, model_vertices, pack, positions,
    redraw, rename, rename_keeping, replace_mesh_like, set_material_param, shapes_of, skeleton,
    top_level, triangles, weights,
};

use crate::colors::{from_linear, to_linear};
use crate::known::{Name, actor, field};
use crate::model::model_file;
use crate::notes;
use crate::progressive;
use crate::settings::NewGame;
use crate::standins::{self, MODEL, path_of, resolved};

/// A model a look draws an item into: the actor's, its one body shape and
/// that shape's material, the maps it samples, and where the item stands.
pub struct Host {
    pub(crate) actor: &'static Name,
    /// Its model, named for its project: the actor's own, or one it shares.
    pub(crate) model: &'static Name,
    /// The name its maps are named for: its own, or the actor's whose maps
    /// it samples.
    stem: &'static Name,
    material: &'static Name,
    /// The maps the body samples, each the stem's file renamed, and what a
    /// tile holds where the item has no map of that kind.
    kinds: &'static [(&'static str, [u8; 4])],
    /// The materials of the shapes a look hides: they sample the body's
    /// maps, which the look retiles.
    hides: &'static [&'static Name],
    /// The kinds of the stem's maps only a hidden shape samples, kept under
    /// their own names.
    kept: &'static [&'static str],
    /// The longest side the item is drawn at, in metres.
    size: f32,
    /// Where the item stands in the host's model.
    middle: [f32; 3],
}

/// A bass is about 0.9 m long, so the item fills its middle. Statics, not
/// consts: a display tells its hosts apart by address.
pub static BASS: Host = fish(actor::ANIMAL_FISH_BASS);
pub static LOACH: Host = fish(actor::ANIMAL_FISH_LOACH);

/// Every host, for the files a look reads.
pub static HOSTS: [&Host; 5] = [&BASS, &LOACH, &FAIRY, &FOUNTAIN, &SPIRIT];

/// An oasis's or a fountain's fairy, both the loose fairy's model.
pub static FAIRY: Host = obj_fairy(actor::OBJ_FAIRY);
pub static FOUNTAIN: Host = obj_fairy(actor::OBJ_FAIRY_HIDING_HOLE_FAIRY_FOUNTAIN);
/// A fairy a song calls up: a body alone, sampling the loose fairy's maps.
pub static SPIRIT: Host = fairy(actor::OBJ_FAIRY_SPIRIT);

const fn fish(actor: &'static Name) -> Host {
    Host {
        actor,
        model: actor,
        stem: actor,
        material: field::MT_BODY,
        kinds: &FISH_KINDS,
        hides: &[],
        kept: &[],
        size: 0.5,
        middle: [0.0, 0.0, -0.05],
    }
}

/// A fairy is about 8 cm across, and its glow hides anything inside it:
/// the item stands well past the glow, to read from Link's camera.
const fn fairy(actor: &'static Name) -> Host {
    Host {
        actor,
        model: actor,
        stem: actor::OBJ_FAIRY,
        material: field::MT_BODY,
        kinds: &FAIRY_KINDS,
        hides: &[],
        kept: &[],
        size: 0.4,
        middle: [0.0, 0.0, 0.0],
    }
}

/// The loose fairy's model: its wings sample its body's maps.
const fn obj_fairy(actor: &'static Name) -> Host {
    Host {
        hides: &[field::MT_WINGS],
        kept: &["Mtl", "Emc"],
        model: actor::OBJ_FAIRY,
        ..fairy(actor)
    }
}

/// The maps a fish's material samples, and what a tile holds where the
/// item has no map of that kind: a flat normal, no occlusion, middling
/// roughness, no metal, no light through it.
const FISH_KINDS: [(&str, [u8; 4]); 6] = [
    ("Alb", [128, 128, 128, 255]),
    ("Nrm", [128, 128, 255, 255]),
    ("Rgh", [128, 128, 128, 255]),
    ("Mtl", [0, 0, 0, 255]),
    ("AO", [255, 255, 255, 255]),
    ("Trs", [0, 0, 0, 255]),
];

/// The maps a fairy's body samples: no glow where the item has none.
const FAIRY_KINDS: [(&str, [u8; 4]); 4] = [
    ("Alb", [128, 128, 128, 255]),
    ("Nrm", [128, 128, 255, 255]),
    ("Rgh", [128, 128, 128, 255]),
    ("Emm", [0, 0, 0, 255]),
];

/// The map a variation's color is painted into: the fish's shader reads
/// the item's color parameter as something else.
const ALBEDO: &str = "Alb";

/// A file the look writes: its path, its bytes, and the dump file it's
/// like.
pub(crate) type File = (String, Vec<u8>, String);

/// Reads a romfs file as the mod has it so far: a key copy's model is the
/// seed's, not the dump's (`ModBuilder::read`).
pub(crate) type Read<'a> = &'a dyn Fn(&str) -> Result<Vec<u8>>;

impl Host {
    /// The host's model and texture files.
    pub fn files(&self) -> Vec<String> {
        let name = self.model.get();
        let mut files = vec![model_file(name, name)];
        files.extend(
            self.kinds
                .iter()
                .map(|(k, _)| self.texture(self.stem.get(), k)),
        );
        files
    }

    /// Whether `other` samples maps of the same names, so their looks
    /// share a numbering.
    pub(crate) fn shares_maps(&self, other: &Host) -> bool {
        self.stem == other.stem
    }

    /// The body's shape: the model's one shape of the host's material.
    fn body(&self, model: &[u8]) -> Result<String> {
        let mats = materials(model)?;
        let mut bodies = (shapes_of(model)?.into_iter())
            .filter(|s| (mats.get(s.material)).is_some_and(|m| m.name == self.material.get()));
        let body = (bodies.next()).with_context(|| format!("no shape of {}", self.material))?;
        ensure!(bodies.next().is_none(), "two shapes of {}", self.material);
        Ok(body.name)
    }

    fn texture(&self, name: &str, kind: &str) -> String {
        format!("Tex/{}_{name}_{kind}.bntx.zs", self.material)
    }

    /// The name look `n`'s maps are named for, as long as the stem, as a
    /// rename needs. Looks of hosts sharing a stem are numbered together.
    fn look_stem(&self, n: usize) -> Result<String> {
        let stem = self.stem.get();
        let tail = format!("R{n:03}");
        ensure!(tail.len() < stem.len(), "look {n}: too many looks");
        let name = format!("{}{tail}", &stem[..stem.len() - tail.len()]);
        ensure!(name != stem, "look {n}: named as its host");
        Ok(name)
    }

    /// Look `n`'s model's name: the host's, its stem renamed as its maps.
    pub(crate) fn look_name(&self, n: usize) -> Result<String> {
        Ok((self.model.get()).replacen(self.stem.get(), &self.look_stem(n)?, 1))
    }

    /// Look `n`'s files: the host's model drawing `item`'s shapes, and its
    /// maps. The model stays in the host's project, so it plays the host's
    /// animations: without them the fish never bites down on the lure.
    pub(crate) fn build(&self, read: Read, item: &Shown, n: usize) -> Result<Vec<File>> {
        let host = self.model.get();
        let stem = self.stem.get();
        let (name, look) = (self.look_name(n)?, self.look_stem(n)?);
        let host_model = self.hide(&read(&model_file(host, host))?)?;
        let data = read(&item.model())?;
        let parts = parts(&data, &item.hidden(read)?)?;
        ensure!(!parts.is_empty(), "{}: no shapes", item.fmdb);
        let varied = item.varied(read)?;
        let tiles = Tiles::new(&parts, &materials(&data)?, &varied);
        let mut model = self.draw(&host_model, &parts, &tiles)?;
        model = self.take_values(&model, &data, &parts, &varied)?;
        let kept: Vec<String> = (self.kept.iter())
            .map(|k| format!("{}_{stem}_{k}", self.material))
            .collect();
        let kept: Vec<&str> = kept.iter().map(String::as_str).collect();
        let mut files = vec![(
            model_file(host, &name),
            rename_keeping(&model, stem, &look, &kept)?,
            model_file(host, host),
        )];
        for &(kind, blank) in self.kinds {
            let like = self.texture(stem, kind);
            let texture = rename(&read(&like)?, stem, &look)?;
            let top = top_level(&texture)?;
            let maps = tiles.maps(read, kind)?;
            let rgba = tiles.paint(&maps, top.width, top.height, blank, kind == ALBEDO);
            let drawn = redraw(&texture, &rgba, |_, _| false)
                .with_context(|| format!("{name}'s {kind}"))?;
            files.push((self.texture(&look, kind), drawn, like));
        }
        Ok(files)
    }

    /// The host's model, its body drawing `parts` at the fish's middle,
    /// each in its tile, every vertex on the bone the body's middle hangs
    /// from alone.
    fn draw(&self, model: &[u8], parts: &[Part], tiles: &Tiles) -> Result<Vec<u8>> {
        let all: Vec<[f32; 3]> = parts
            .iter()
            .flat_map(|p| p.vertices.iter().map(|v| v.position))
            .collect();
        let (lo, hi) = bounds(&all);
        let longest = (0..3).map(|a| hi[a] - lo[a]).fold(0.0, f32::max);
        ensure!(longest > 0.0, "a look with no size");
        let scale = self.size / longest;
        let centre: [f32; 3] = std::array::from_fn(|a| (lo[a] + hi[a]) / 2.0);
        let mut one = Lod::default();
        for (p, part) in parts.iter().enumerate() {
            let base = u16::try_from(one.vertices.len())?;
            one.indices.extend(part.indices.iter().map(|i| i + base));
            one.vertices.extend(part.vertices.iter().map(|v| Vertex {
                position: std::array::from_fn(|a| {
                    (v.position[a] - centre[a]) * scale + self.middle[a]
                }),
                uv: tiles.place(p, v.uv),
                ..*v
            }));
        }
        let body = self.body(model)?;
        let levels = lods(model, &body)?.len();
        let rigid = self.rigid(model, &body)?;
        let like = vec![vec![rigid; one.vertices.len()]; levels];
        replace_mesh_like(model, &body, &vec![one; levels], &like)
    }

    /// `model` with each shape of a material in `hides` drawn as nothing:
    /// one triangle with no area.
    fn hide(&self, model: &[u8]) -> Result<Vec<u8>> {
        let mats = materials(model)?;
        let mut out = model.to_vec();
        for shape in shapes_of(model)? {
            let hidden = (mats.get(shape.material))
                .is_some_and(|m| self.hides.iter().any(|h| m.name == h.get()));
            if !hidden {
                continue;
            }
            let levels = lods(&out, &shape.name)?;
            let first = (levels.first())
                .and_then(|l| l.vertices.first())
                .with_context(|| format!("{}: no vertices", shape.name))?;
            let none = Lod {
                vertices: vec![*first],
                indices: vec![0, 0, 0],
            };
            let like = vec![vec![0]; levels.len()];
            out = replace_mesh_like(&out, &shape.name, &vec![none; levels.len()], &like)?;
        }
        Ok(out)
    }

    /// The body's vertex nearest its middle that one bone holds alone.
    fn rigid(&self, model: &[u8], body: &str) -> Result<usize> {
        let at = positions(model, body)?;
        // A rigid skin (a fairy's) has no weights: each vertex is wholly on
        // its one bone.
        let weighed = (attributes(model, body)?.iter()).any(|a| a.name == "_w0");
        let held = match weighed {
            true => weights(model, body)?,
            false => vec![[u8::MAX, 0, 0, 0]; at.len()],
        };
        let distance = |p: &[f32; 3]| (0..3).map(|a| (p[a] - self.middle[a]).powi(2)).sum::<f32>();
        (at.iter().zip(&held).enumerate())
            .filter(|(_, (_, w))| w[0] == u8::MAX)
            .min_by(|(_, (a, _)), (_, (b, _))| distance(a).total_cmp(&distance(b)))
            .map(|(k, _)| k)
            .with_context(|| format!("{body}: no vertex on one bone"))
    }

    /// `model` with the host's material holding the values of the item's
    /// material drawing most of it, where the host's shader has them.
    fn take_values(
        &self,
        model: &[u8],
        item: &[u8],
        parts: &[Part],
        varied: &[AnimParam],
    ) -> Result<Vec<u8>> {
        let mut counts: BTreeMap<usize, usize> = BTreeMap::new();
        for p in parts {
            *counts.entry(p.material).or_default() += p.vertices.len();
        }
        let Some((&most, _)) = counts.iter().max_by_key(|(_, n)| **n) else {
            return Ok(model.to_vec());
        };
        let theirs = materials(item)?;
        let mine = materials(model)?;
        let ours = mine.iter().find(|m| m.name == self.material.get());
        let ours = ours.with_context(|| format!("no {}", self.material))?;
        let theirs = theirs.get(most).context("a shape's material")?;
        let mut out = model.to_vec();
        for (hash, value) in &theirs.params {
            let mut value = *value;
            let set = varied
                .iter()
                .filter(|v| v.material == theirs.name && v.param == *hash);
            for (k, v) in set.flat_map(|v| v.values.iter().enumerate()) {
                value[k] = v.unwrap_or(value[k]);
            }
            if ours.params.iter().any(|(h, _)| h == hash) {
                out = set_material_param(&out, self.material.get(), *hash, value)?;
            }
        }
        Ok(out)
    }
}

/// What an actor shows: its model, and the variations its model info
/// plays.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub(crate) project: String,
    pub(crate) fmdb: String,
    pub(crate) variations: Vec<Variation>,
}

/// A variation a model info plays: an animation in a project's archive,
/// held at a frame.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Variation {
    /// The project whose archive (`Model/{project}.anim.bfres.zs`) holds it.
    pub(crate) project: String,
    pub(crate) anim: String,
    pub(crate) frame: f32,
    pub(crate) kind: Anim,
}

/// What a variation's animation sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Anim {
    /// Material parameters (`.fmab`).
    Material,
    /// Which bones show (`.fvbb`).
    Visibility,
    /// Where the bones stand (`.fskb`): a pose held, as the enemy
    /// dictionary holds each boss.
    Pose,
}

impl Variation {
    pub(crate) fn archive(&self) -> String {
        format!("Model/{}.anim.bfres.zs", self.project)
    }
}

impl Shown {
    pub(crate) fn of(pack: &ActorPack) -> Result<Self> {
        let info = resolved(pack, &path_of(pack, MODEL)?)?;
        let text = |key: &Name| -> Result<String> {
            let v = info
                .get(key.get())
                .with_context(|| format!("{}: no {key}", pack.name))?;
            Ok(v.as_string()?.to_string())
        };
        let anims = info.get(field::MODEL_VARIATION_ANIMS.get());
        let anims = anims
            .map(|a| a.as_array().map(<[Byml]>::to_vec))
            .transpose()?
            .unwrap_or_default();
        Ok(Self {
            project: text(field::MODEL_PROJECT_NAME)?,
            fmdb: text(field::FMDB_NAME)?,
            variations: anims.iter().filter_map(variation).collect(),
        })
    }

    /// What a holder dealt `item` shows, as a stand-in does: a song's
    /// medallion, a worn item's own actor, a copy the seed makes (a key, a
    /// trap passing for something), else the item's pack.
    pub fn of_item(romfs: &Romfs, item: &str, new_game: &NewGame) -> Result<Self> {
        if let Some(medal) = notes::note(item) {
            return Ok(Self {
                project: medal.to_owned(),
                fmdb: medal.to_owned(),
                variations: Vec::new(),
            });
        }
        let pack = match progressive::worn(item) {
            Some(worn) => ActorPack::load(romfs, worn)?,
            None => standins::item_pack(romfs, item, new_game)?,
        };
        Self::of(&pack).with_context(|| format!("what {item} shows"))
    }

    pub fn model(&self) -> String {
        model_file(&self.project, &self.fmdb)
    }

    /// Whether the seed makes the model (a key's tinted copy, the Power
    /// Bracelet, a silver pouch), as only our own names say `_Rando_`. A
    /// seed reads it from the mod, made from files its maker lists for the
    /// extract, so the dump has none of it and the look list needs none.
    pub fn made(&self) -> bool {
        self.project.contains("_Rando_")
    }

    /// Every file a look of it reads beside the model: each archive its
    /// variations play from, and each map its materials sample.
    pub fn files(&self, read: Read) -> Result<BTreeSet<String>> {
        let mut out: BTreeSet<String> = self.variations.iter().map(Variation::archive).collect();
        out.insert(self.model());
        for m in materials(&read(&self.model())?)? {
            out.extend(
                m.textures
                    .iter()
                    .filter(|t| kind_of(t).is_some())
                    .map(|t| texture_file(t)),
            );
        }
        Ok(out)
    }

    /// What the variations set each of the item's material parameters to.
    fn varied(&self, read: Read) -> Result<Vec<AnimParam>> {
        let mut out = Vec::new();
        for v in self.variations.iter().filter(|v| v.kind == Anim::Material) {
            out.extend(material_anim(&read(&v.archive())?, &v.anim, v.frame)?);
        }
        Ok(out)
    }

    /// The bones the variations hide, by name.
    pub(crate) fn hidden(&self, read: Read) -> Result<BTreeSet<String>> {
        let mut out = BTreeSet::new();
        for v in self
            .variations
            .iter()
            .filter(|v| v.kind == Anim::Visibility)
        {
            let bones = bone_visibility(&read(&v.archive())?, &v.anim)?;
            out.extend(
                bones
                    .into_iter()
                    .filter(|(_, shown)| !shown)
                    .map(|(b, _)| b),
            );
        }
        Ok(out)
    }
}

/// Every item a fish may be dealt, by the name a seed deals it: the
/// vanilla item of every check any setting deals (pickups, every shop
/// slot and the cows too, not just [`crate::checks::all`]), the rupees a
/// pool fills with, and each level of a progressive line. A song shows its
/// medallion, which the seed makes.
pub fn items(romfs: &Romfs) -> Result<Vec<String>> {
    let shops = crate::shops::checks(&crate::shops::slots(romfs)?, crate::shops::Counts::EVERY);
    let mut items: Vec<String> = (crate::checks::all(romfs)?.into_iter())
        .chain(crate::pickups::every(romfs)?)
        .chain(shops)
        .chain(crate::cows::dealt(romfs, true)?)
        .chain(crate::signs::dealt(romfs, true)?)
        .map(|c| c.item)
        .collect();
    items.extend(RUPEES.map(|r| r.to_string()));
    // What settings add (masks, bottle contents) and the copies a seed
    // makes (keys, maps, silver pouches): no check holds them as its own.
    // A trap shows the item it passes for, never itself.
    let held = crate::ap::names::named().filter(|i| *i != crate::ice_traps::POOLED);
    items.extend(held.map(str::to_owned));
    let levels = progressive::LINES.iter().flat_map(|l| l.iter());
    items.extend(levels.map(|(level, _)| level.to_string()));
    items.retain(|i| notes::note(i).is_none());
    items.sort();
    items.dedup();
    Ok(items)
}

/// The rupees a pool fills with, which no check holds as its own.
const RUPEES: [&Name; 3] = [
    actor::T_BOX_RUPEE_BLUE,
    actor::T_BOX_RUPEE_GREEN,
    actor::T_BOX_RUPEE_RED,
];

/// A variation entry's animation, as its path names it
/// (`Work/Model/Item/{project}/output/{anim}.fmab`), and its frame.
fn variation(entry: &Byml) -> Option<Variation> {
    let map = entry.as_map().ok()?;
    let path = map.get(field::FMAB.get())?.as_string().ok()?;
    let (dir, file) = path.rsplit_once("/output/")?;
    let (anim, kind) = match file.rsplit_once('.')? {
        (anim, "fmab") => (anim, Anim::Material),
        (anim, "fvbb") => (anim, Anim::Visibility),
        (anim, "fskb") => (anim, Anim::Pose),
        _ => return None,
    };
    let frame = match map.get(field::FRAME.get()) {
        Some(Byml::I32(f)) => *f as f32,
        Some(Byml::U32(f)) => *f as f32,
        Some(Byml::Float(f)) => *f,
        _ => 0.0,
    };
    Some(Variation {
        project: dir.rsplit('/').next()?.to_owned(),
        anim: anim.to_owned(),
        frame,
        kind,
    })
}

/// A map's kind, as its texture's name ends: one a host's material samples.
fn kind_of(texture: &str) -> Option<&'static str> {
    let kind = texture.rsplit('_').next()?;
    (FISH_KINDS.iter().chain(&FAIRY_KINDS))
        .map(|(k, _)| *k)
        .find(|k| *k == kind)
}

fn texture_file(texture: &str) -> String {
    format!("Tex/{texture}.bntx.zs")
}

/// One shape of the item: its finest level's vertices in the model's
/// space, its triangles, its material and the maps that material samples.
struct Part {
    vertices: Vec<Vertex>,
    indices: Vec<u16>,
    material: usize,
    /// Each map's texture, by kind.
    maps: BTreeMap<String, String>,
}

/// Each shape of model `data` but those on a bone in `hidden`, and but the
/// see-through ones: a glass drawn solid hides what it holds (a heart
/// piece's heart). A solid lining with a glass's bounds is part of that
/// glass and goes too. An item that is all glass keeps it, drawn solid.
fn parts(data: &[u8], hidden: &BTreeSet<String>) -> Result<Vec<Part>> {
    let bones = skeleton(data)?;
    let mats = materials(data)?;
    let mut parts = Vec::new();
    let mut glass = Vec::new();
    for shape in shapes_of(data)? {
        if bones
            .names
            .get(shape.bone)
            .is_some_and(|b| hidden.contains(b))
        {
            continue;
        }
        let placed = model_vertices(data, &bones, &shape.name)?;
        // A shape with no UVs (the medallion's glass back) samples its
        // tile's corner.
        let uvs = attribute(data, &shape.name, "_u0").ok();
        let tangents = attribute(data, &shape.name, "_t0").ok();
        let first = triangles(data, &shape.name)?;
        let used = first.iter().max().map_or(0, |&i| i + 1);
        let vertices = (0..used)
            .map(|i| {
                let (p, n) = placed[i];
                let t = tangents.as_ref().map_or([1.0, 0.0, 0.0, 1.0], |t| t[i]);
                Vertex {
                    position: p,
                    uv: uvs.as_ref().map_or([0.0; 2], |uv| [uv[i][0], uv[i][1]]),
                    normal: pack([n[0], n[1], n[2], 0.0]),
                    tangent: pack(t),
                }
            })
            .collect();
        let indices = first
            .iter()
            .map(|&i| u16::try_from(i))
            .collect::<Result<_, _>>()?;
        let material = mats
            .get(shape.material)
            .context("a shape past the materials")?;
        let maps = (material.textures.iter())
            .filter_map(|t| Some((kind_of(t)?.to_owned(), t.clone())))
            .collect();
        let part = Part {
            vertices,
            indices,
            material: shape.material,
            maps,
        };
        if material.see_through {
            glass.push(part);
        } else {
            parts.push(part);
        }
    }
    let shells: Vec<_> = glass.iter().map(Part::bounds).collect();
    // A point draws nothing: a song's note empties its heart and frame so.
    parts.retain(|p| {
        let b = p.bounds();
        (0..3).any(|a| b.1[a] - b.0[a] > 0.0)
            && !shells.iter().any(|s| {
                (0..3).all(|a| (s.0[a] - b.0[a]).abs() < SAME && (s.1[a] - b.1[a]).abs() < SAME)
            })
    });
    Ok(if parts.is_empty() { glass } else { parts })
}

/// How near two bounds' corners are to be the same shell, in metres.
const SAME: f32 = 0.005;

impl Part {
    fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        bounds(&self.vertices.iter().map(|v| v.position).collect::<Vec<_>>())
    }
}

fn bounds(points: &[[f32; 3]]) -> ([f32; 3], [f32; 3]) {
    let mut lo = [f32::MAX; 3];
    let mut hi = [f32::MIN; 3];
    for p in points {
        for a in 0..3 {
            lo[a] = lo[a].min(p[a]);
            hi[a] = hi[a].max(p[a]);
        }
    }
    (lo, hi)
}

/// The fish's maps cut into a square grid of tiles, one per material the
/// item's shapes use.
struct Tiles {
    /// Each part's tile.
    of: Vec<usize>,
    /// Each tile's maps, by kind: its material's.
    maps: Vec<BTreeMap<String, String>>,
    /// Each tile's color in linear light, where a variation sets its
    /// material's (a blue rupee's blue), or where its material has no
    /// albedo map, its own color (a heart piece's red).
    tints: Vec<Option<[f32; 3]>>,
    side: usize,
}

impl Tiles {
    fn new(parts: &[Part], mats: &[ModelMaterial], varied: &[AnimParam]) -> Self {
        let mut materials: Vec<usize> = parts.iter().map(|p| p.material).collect();
        materials.sort_unstable();
        materials.dedup();
        let of = (parts.iter())
            .map(|p| materials.iter().position(|&m| m == p.material).unwrap_or(0))
            .collect();
        let maps = (materials.iter())
            .map(|&m| {
                parts
                    .iter()
                    .find(|p| p.material == m)
                    .map(|p| p.maps.clone())
                    .unwrap_or_default()
            })
            .collect();
        let tints = (materials.iter().zip(&maps))
            .map(|(&m, maps): (&usize, &BTreeMap<String, String>)| {
                let mat = mats.get(m)?;
                let v = varied
                    .iter()
                    .find(|v| v.material == mat.name && v.values[..3].iter().all(Option::is_some));
                match v {
                    Some(v) => Some([0, 1, 2].map(|k| v.values[k].unwrap_or(1.0))),
                    // No albedo map: the material's own color is all it has.
                    None if !maps.contains_key(ALBEDO) => {
                        let (_, c) = mat.params.iter().find(|(h, _)| *h == BASE_COLOR)?;
                        Some([c[0], c[1], c[2]])
                    }
                    None => None,
                }
            })
            .collect();
        let side = (1..).find(|s| s * s >= materials.len()).unwrap_or(1);
        Self {
            of,
            maps,
            tints,
            side,
        }
    }

    /// Part `p`'s `uv` in its tile. A coordinate past its texture's edge
    /// wraps, as the sampler would.
    fn place(&self, p: usize, uv: [f32; 2]) -> [f32; 2] {
        let t = self.of[p];
        let (col, row) = ((t % self.side) as f32, (t / self.side) as f32);
        let wrap = |x: f32| {
            if (0.0..=1.0).contains(&x) {
                x
            } else {
                x.rem_euclid(1.0)
            }
        };
        let side = self.side as f32;
        [(col + wrap(uv[0])) / side, (row + wrap(uv[1])) / side]
    }

    /// Each tile's map of `kind`, decoded, where its material has one.
    fn maps(&self, read: Read, kind: &str) -> Result<Vec<Option<ounce_formats::Texture>>> {
        (self.maps.iter())
            .map(|m| match m.get(kind) {
                // A map in a shared archive, not a file of its own
                // (`fish::FILES` leaves it out): the blank.
                Some(name) => match read(&texture_file(name)) {
                    Ok(data) => Ok(Some(top_level(&data)?)),
                    Err(_) => Ok(None),
                },
                None => Ok(None),
            })
            .collect()
    }

    /// A `w` by `h` texture of `maps`, each in its tile, `blank` where a
    /// tile has none or past the last tile.
    fn paint(
        &self,
        maps: &[Option<ounce_formats::Texture>],
        w: usize,
        h: usize,
        blank: [u8; 4],
        tinted: bool,
    ) -> Vec<u8> {
        let mut out = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                let (col, row) = (x * self.side / w, y * self.side / h);
                let t = row * self.side + col;
                let tint = self.tints.get(t).copied().flatten().filter(|_| tinted);
                let mut px = match maps.get(t).and_then(Option::as_ref) {
                    Some(m) => {
                        let fx = (x * self.side) as f32 / w as f32 - col as f32;
                        let fy = (y * self.side) as f32 / h as f32 - row as f32;
                        let sx = ((fx * m.width as f32) as usize).min(m.width - 1);
                        let sy = ((fy * m.height as f32) as usize).min(m.height - 1);
                        let at = 4 * (sy * m.width + sx);
                        [m.rgba[at], m.rgba[at + 1], m.rgba[at + 2], m.rgba[at + 3]]
                    }
                    // A color with no map is that color, not the blank's shade of it.
                    None if tint.is_some() => [255, 255, 255, blank[3]],
                    None => blank,
                };
                if let Some(tint) = tint {
                    let lin = to_linear([px[0], px[1], px[2]]);
                    let [r, g, b] = from_linear([0, 1, 2].map(|k| lin[k] * tint[k]));
                    px = [r, g, b, px[3]];
                }
                out.extend_from_slice(&px);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;

    /// `fish/files.rs` lists every file a look reads, so the cache holds
    /// them: rerun `zootr probe looks` when this fails.
    #[test]
    fn the_files_list_is_fresh() {
        let Some(romfs) = dev_dump() else { return };
        let new_game = NewGame::default();
        let read = |p: &str| romfs.read(p);
        let mut want: BTreeSet<String> = HOSTS.iter().flat_map(|h| h.files()).collect();
        for item in items(&romfs).unwrap() {
            let shown = Shown::of_item(&romfs, &item, &new_game).unwrap();
            if !shown.made() {
                want.extend(shown.files(&read).unwrap());
            }
        }
        let have: BTreeSet<u64> = super::super::FILES.into_iter().collect();
        let wanted: BTreeSet<u64> = want.iter().map(|f| crate::known::hash(f)).collect();
        let stale = have.difference(&wanted).count();
        assert_eq!(stale, 0, "rerun `zootr probe looks`: {stale} stale");
        // A map in a shared archive isn't a file of its own: never listed.
        let missing: Vec<&String> = (want.iter())
            .filter(|f| !have.contains(&crate::known::hash(f)))
            .filter(|f| !f.starts_with("Tex/") || romfs.read(f).is_ok())
            .collect();
        assert!(missing.is_empty(), "rerun `zootr probe looks`: {missing:?}");
    }

    /// A mask joins the pool by its setting, no check holds one: a seed
    /// dealing one to a fish failed for want of its model in the cache.
    /// Every item a seed can hold has a look, but a medallion (a song's)
    /// and a trap (the item it passes for).
    #[test]
    fn every_item_a_seed_can_hold_has_a_look() {
        let Some(romfs) = dev_dump() else { return };
        let items = items(&romfs).unwrap();
        let missing: Vec<&str> = (crate::ap::names::named())
            .filter(|i| notes::note(i).is_none() && *i != crate::ice_traps::POOLED)
            .filter(|i| !items.iter().any(|have| have == i))
            .collect();
        assert!(missing.is_empty(), "no look for {missing:?}");
    }

    /// A boss's heart is a pickup and a shop's wares are slots, neither in
    /// `checks::all`: a seed dealing one to a fish failed for want of its
    /// model in the cache.
    #[test]
    fn the_items_hold_pickups_shop_wares_and_milk() {
        let Some(romfs) = dev_dump() else { return };
        let items = items(&romfs).unwrap();
        let all: BTreeSet<String> = (crate::checks::all(&romfs).unwrap().into_iter())
            .map(|c| c.item)
            .collect();
        let more: Vec<&String> = items.iter().filter(|i| !all.contains(*i)).collect();
        assert!(items.iter().any(|i| i == actor::OBJ_HEART_CONTAINER.get()));
        assert!(more.len() > RUPEES.len(), "only {more:?} beyond the checks");
    }

    #[test]
    fn the_longshot_hides_nothing_the_hookshot_shows_but_its_tip() {
        let Some(romfs) = dev_dump() else { return };
        let read = |p: &str| romfs.read(p);
        let new_game = NewGame::default();
        let hidden = |item: &Name| {
            let shown = Shown::of_item(&romfs, item.get(), &new_game).unwrap();
            shown.hidden(&read).unwrap()
        };
        assert!(hidden(crate::known::item::LONGSHOT).contains(field::TIP_HOOK_SHOT.get()));
        assert!(hidden(crate::known::item::HOOKSHOT).contains("LongHook"));
    }

    #[test]
    fn a_blue_rupee_bakes_its_color_variation() {
        let Some(romfs) = dev_dump() else { return };
        let pack = ActorPack::load(&romfs, actor::OBJ_RUPEE_BLUE.get()).unwrap();
        let shown = Shown::of(&pack).unwrap();
        let color = Variation {
            project: field::OBJ_RUPEE.get().to_owned(),
            anim: field::OBJ_RUPEE_COLOR.get().to_owned(),
            frame: 1.0,
            kind: Anim::Material,
        };
        assert_eq!(shown.variations, [color]);
        let varied = shown.varied(&|p| romfs.read(p)).unwrap();
        let color = varied
            .iter()
            .find(|v| v.param == 0x68e1_31e7_2bcd_91ad)
            .unwrap();
        let rgb: Vec<f32> = color.values[..3].iter().map(|v| v.unwrap()).collect();
        assert!(rgb[2] > 0.9 && rgb[0] < 0.1 && rgb[1] < 0.1, "{rgb:?}");
    }

    /// A heart piece's glass, outer (blended) and inner (its lining), is
    /// left out, so its heart shows, painted its own red: it has no
    /// albedo map.
    #[test]
    fn a_heart_piece_shows_its_red_heart_not_its_glass() {
        let Some(romfs) = dev_dump() else { return };
        let pack = ActorPack::load(&romfs, actor::OBJ_HEART_PIECE.get()).unwrap();
        let data = romfs.read(&Shown::of(&pack).unwrap().model()).unwrap();
        let mats = materials(&data).unwrap();
        assert_eq!(mats.iter().filter(|m| m.see_through).count(), 1);
        let parts = parts(&data, &BTreeSet::new()).unwrap();
        assert_eq!(parts.len(), 2, "the heart and its frame");
        assert!(parts.iter().all(|p| !mats[p.material].see_through));
        let tiles = Tiles::new(&parts, &mats, &[]);
        let red = |t: &[f32; 3]| t[0] > 0.9 && t[1] < 0.1 && t[2] < 0.1;
        assert!(tiles.tints.iter().flatten().any(red), "{:?}", tiles.tints);
    }

    #[test]
    fn a_look_draws_the_item_on_the_fishs_bone() {
        let Some(romfs) = dev_dump() else { return };
        let pack = ActorPack::load(&romfs, actor::OBJ_RUPEE_BLUE.get()).unwrap();
        let shown = Shown::of(&pack).unwrap();
        let name = BASS.look_name(1).unwrap();
        let files = BASS.build(&|p| romfs.read(p), &shown, 1).unwrap();
        assert_eq!(files.len(), 1 + FISH_KINDS.len());
        // In the bass's project, so it plays the bass's animations.
        assert_eq!(files[0].0, model_file(BASS.model.get(), &name));
        let model = &files[0].1;
        let rupee = romfs
            .read(&model_file(&shown.project, &shown.fmdb))
            .unwrap();
        let body = BASS.body(model).unwrap();
        let drawn = positions(model, &body).unwrap();
        let levels = lods(model, &body).unwrap().len();
        assert_eq!(
            drawn.len(),
            positions(&rupee, "BodyMesh__Mt_Body").unwrap().len() * levels
        );
        let (lo, hi) = bounds(&drawn);
        let longest = (0..3).map(|a| hi[a] - lo[a]).fold(0.0, f32::max);
        assert!((longest - BASS.size).abs() < 0.01, "{longest}");
        let held = weights(model, &body).unwrap();
        assert!(held.iter().all(|w| w[0] == u8::MAX));
    }

    /// A song's note is a heart piece whose glass draws the note, its heart
    /// and frame each a point: a seed dealing a song to a fish failed, its
    /// look drawn from the two points alone.
    #[test]
    fn a_songs_note_draws_its_glass() {
        let Some(romfs) = dev_dump() else { return };
        let made: BTreeMap<String, Vec<u8>> = (notes::models(&romfs).unwrap().into_iter())
            .map(|(name, model)| (model_file(&name, &name), model))
            .chain(notes::normal_maps(&romfs).unwrap())
            .collect();
        let read = |p: &str| made.get(p).cloned().map_or_else(|| romfs.read(p), Ok);
        let song = crate::known::item::MELODY_STORM_SONG.get();
        let shown = Shown::of_item(&romfs, song, &NewGame::default()).unwrap();
        let files = BASS.build(&read, &shown, 1).unwrap();
        let (lo, hi) = bounds(&positions(&files[0].1, &BASS.body(&files[0].1).unwrap()).unwrap());
        let longest = (0..3).map(|a| hi[a] - lo[a]).fold(0.0, f32::max);
        assert!((longest - BASS.size).abs() < 0.01, "{longest}");
    }

    #[test]
    fn a_fairy_look_draws_the_item_in_its_glow_its_wings_hidden() {
        let Some(romfs) = dev_dump() else { return };
        let pack = ActorPack::load(&romfs, actor::OBJ_RUPEE_BLUE.get()).unwrap();
        let shown = Shown::of(&pack).unwrap();
        for (n, host) in [&FAIRY, &FOUNTAIN, &SPIRIT].into_iter().enumerate() {
            let files = host.build(&|p| romfs.read(p), &shown, n + 1).unwrap();
            assert_eq!(files.len(), 1 + FAIRY_KINDS.len());
            let model = &files[0].1;
            assert_eq!(
                files[0].0,
                model_file(host.model.get(), &host.look_name(n + 1).unwrap())
            );
            let (lo, hi) = bounds(&positions(model, &host.body(model).unwrap()).unwrap());
            let longest = (0..3).map(|a| hi[a] - lo[a]).fold(0.0, f32::max);
            assert!((longest - host.size).abs() < 0.01, "{longest}");
            let mats = materials(model).unwrap();
            let hidden: Vec<_> = (shapes_of(model).unwrap().into_iter())
                .filter(|s| host.hides.iter().any(|h| mats[s.material].name == h.get()))
                .collect();
            assert_eq!(hidden.len(), host.hides.len());
            for shape in hidden {
                let levels = lods(model, &shape.name).unwrap();
                assert!(
                    levels.iter().all(|l| l.vertices.len() == 1),
                    "{}",
                    shape.name
                );
            }
        }
    }
}
