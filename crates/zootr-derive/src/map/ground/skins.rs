//! What a dungeon's walls look like (map in 3D spec): the models of the
//! pieces its ground is made of, painted with the game's own pictures.

use std::collections::{BTreeMap, HashMap, HashSet};

use anyhow::{Context, Result, ensure};
use ounce_formats::vec3::{cross, sub};
use ounce_formats::{ModelMaterial, Skeleton, Texture, par_map};
use ounce_romfs::{ActorPack, Romfs};
use zootr_game::actors::shown_model;
use zootr_game::known::MapName;
use zootr_game::paths::model_file;
use zootr_game::placed::{Map, Pose};
use zootr_seed::map::rooms::Lookup;

use super::moved::Moves;
use super::walked::Walked;
use super::{Clip, Ground, Kind, keeping};
use crate::nav::floors::Tri;
use crate::nav::shape::place;

/// How wide and high every picture is, in pixels.
pub const SIDE: usize = 256;

/// Which of a model's levels of detail is drawn, 0 the finest: the coarsest
/// of the big rooms', a third as much to draw.
const LEVEL: usize = 7;

/// What an albedo's name ends with, before a variant's number.
const ALBEDO: &str = "_Alb";
/// The albedo of ground painted with the terrain's, which has no picture of
/// its own.
const TERRAIN: &str = "MaterialAlb";
/// The color of what has none.
const PLAIN: [u8; 4] = [120, 112, 102, 255];

/// How many m a picture covers on a piece whose own shape can't be read.
const WIDE: f32 = 4.;

/// A picture by its file's name, and whether its clear parts are cut out:
/// none for [`PLAIN`].
type Paint = Option<(String, bool)>;

/// What a ground's pieces look like.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Skins {
    /// How many of the triangles are each of the ground's pieces': none for
    /// one with no model, which looks as it is.
    pub pieces: Vec<Option<usize>>,
    pub points: Vec<[f32; 3]>,
    /// Where each point is on its picture.
    pub uvs: Vec<[f32; 2]>,
    /// Which picture that is.
    pub paints: Vec<u16>,
    /// Each triangle's corners, in `points`.
    pub corners: Vec<[u32; 3]>,
    /// The pictures' pixels, each [`SIDE`] by [`SIDE`], RGBA.
    pub pictures: Vec<u8>,
}

/// What an actor's model looks like.
#[derive(Default)]
struct Model {
    looks: Vec<Look>,
    /// What paints the first shape that can't be read: the game packs its
    /// cliffs and roots in a way of their own.
    unread: Option<Paint>,
}

/// Some triangles, all painted alike.
#[derive(Default)]
struct Look {
    paint: Paint,
    points: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    corners: Vec<[u32; 3]>,
}

impl Skins {
    /// What the pieces of `ground`, map `map`'s that `clip` leaves, look
    /// like. One that moves has none, nor one whose model can't be read.
    pub fn of(romfs: &Romfs, map: &MapName, clip: Option<&Clip>, ground: &Ground) -> Result<Self> {
        let opened = Map::open(romfs, map)?;
        let keeps = keeping(romfs, &opened, clip)?;
        let indoors = match clip {
            Some(_) => Lookup::of(romfs, map)?,
            None => None,
        };
        let walked = (indoors.as_ref())
            .map(|drawn| Walked::of(romfs, &opened, drawn))
            .transpose()?;
        let placed = opened.placements();
        let moves = Moves::of(map, &placed);
        let stands: HashMap<u64, (&str, &Pose)> = (placed.iter())
            .filter_map(|p| Some((p.hash?, (p.name.as_str(), &p.pose))))
            .filter(|(hash, _)| !moves.moves(*hash))
            .collect();
        let pieces: Vec<Option<u64>> = (ground.mesh.pieces.iter())
            .map(|p| (p.kind == Kind::Placed).then_some(p.placed).flatten())
            .collect();
        let mut actors: Vec<&str> = (pieces.iter().flatten())
            .filter_map(|hash| Some(stands.get(hash)?.0))
            .collect();
        actors.sort_unstable();
        actors.dedup();
        let models = par_map(&actors, |actor| model(romfs, actor).unwrap_or_default());
        let models: HashMap<&str, Model> = actors.into_iter().zip(models).collect();
        // A placement's triangles come with the first of its pieces.
        let mut seen = HashSet::new();
        let first: Vec<bool> = (pieces.iter())
            .map(|hash| hash.is_some_and(|h| seen.insert(h)))
            .collect();
        let numbered: Vec<usize> = (0..pieces.len()).collect();
        let stood = par_map(&numbered, |&i| {
            let (actor, pose) = stands.get(&pieces[i]?)?;
            let model = models.get(actor)?;
            if model.looks.is_empty() && model.unread.is_none() {
                return None;
            }
            let own = (model.unread.as_ref()).map(|paint| {
                let triangles = ground.mesh.pieces[i].triangles.clone();
                Look::wrapped(paint.clone(), triangles.map(|t| ground.mesh.triangle(t)))
            });
            let looks = if first[i] { &model.looks[..] } else { &[] };
            let mut looks: Vec<Look> = looks.iter().map(|l| l.stood(pose, &keeps)).collect();
            let fixed = ground.mesh.pieces[i].presence.is_none();
            if let Some(walked) = walked.as_ref().filter(|_| fixed) {
                drop_hanging(&mut looks, walked);
            }
            Some(looks.into_iter().chain(own).collect())
        });
        Self::joined(romfs, stood)
    }

    /// The looks of each piece as one, with their pictures.
    fn joined(romfs: &Romfs, stood: Vec<Option<Vec<Look>>>) -> Result<Self> {
        let mut paints: BTreeMap<&Paint, u16> = BTreeMap::new();
        for look in stood.iter().flatten().flatten() {
            paints.entry(&look.paint).or_default();
        }
        for (i, number) in paints.values_mut().enumerate() {
            *number = u16::try_from(i)?;
        }
        let wanted: Vec<&Paint> = paints.keys().copied().collect();
        let mut out = Self {
            pictures: par_map(&wanted, |paint| picture(romfs, paint)).concat(),
            ..Self::default()
        };
        for looks in &stood {
            out.pieces.push((looks.as_ref()).map(|looks| {
                let from = out.corners.len();
                for look in looks {
                    let base = out.points.len() as u32;
                    out.points.extend(&look.points);
                    out.uvs.extend(&look.uvs);
                    out.paints.resize(out.points.len(), paints[&look.paint]);
                    (out.corners).extend(look.corners.iter().map(|t| t.map(|i| base + i)));
                }
                out.corners.len() - from
            }));
        }
        Ok(out)
    }

    /// Its points (x, y, z), where each is on its picture, and each
    /// triangle's three corners in them: 32-bit. Then each point's picture,
    /// 16-bit, and the pictures. Little end first.
    pub fn body(&self) -> Vec<u8> {
        let mut out = vec![];
        for p in self.points.as_flattened() {
            out.extend(p.to_le_bytes());
        }
        for p in self.uvs.as_flattened() {
            out.extend(p.to_le_bytes());
        }
        for c in self.corners.as_flattened() {
            out.extend(c.to_le_bytes());
        }
        for p in &self.paints {
            out.extend(p.to_le_bytes());
        }
        out.extend(&self.pictures);
        out
    }
}

impl Look {
    /// It placed by `pose`, what of it `keeps` says stays.
    fn stood(&self, pose: &Pose, keeps: impl Fn(&Tri) -> bool) -> Self {
        let points: Vec<[f32; 3]> = self.points.iter().map(|&p| place(p, pose)).collect();
        let kept = (self.corners.iter()).filter(|t| keeps(&t.map(|i| points[i as usize])));
        Self::picked(self.paint.clone(), kept, |i| {
            (points[i as usize], self.uvs[i as usize])
        })
    }

    /// `triangles` with `paint` laid on each from the way it faces most.
    fn wrapped(paint: Paint, triangles: impl Iterator<Item = Tri>) -> Self {
        let mut out = Self {
            paint,
            ..Self::default()
        };
        for t in triangles {
            let [a, b, c] = t;
            let [x, y, z] = cross(sub(b, a), sub(c, a)).map(f32::abs);
            let from = out.points.len() as u32;
            for p in t {
                let on = if y >= x && y >= z {
                    [p[0], p[2]]
                } else if x >= z {
                    [p[2], -p[1]]
                } else {
                    [p[0], -p[1]]
                };
                out.points.push(p);
                out.uvs.push(on.map(|v| v / WIDE));
            }
            out.corners.push([from, from + 1, from + 2]);
        }
        out
    }

    /// The triangles `corners` alone, each corner where `at` has it and its
    /// picture there.
    fn picked<'a, I: Copy + Eq + std::hash::Hash + 'a>(
        paint: Paint,
        corners: impl Iterator<Item = &'a [I; 3]>,
        at: impl Fn(I) -> ([f32; 3], [f32; 2]),
    ) -> Self {
        let mut out = Self {
            paint,
            ..Self::default()
        };
        let mut numbers = HashMap::new();
        for t in corners {
            let t = t.map(|i| {
                *numbers.entry(i).or_insert_with(|| {
                    let (point, uv) = at(i);
                    out.points.push(point);
                    out.uvs.push(uv);
                    out.points.len() as u32 - 1
                })
            });
            out.corners.push(t);
        }
        out
    }
}

/// Leaves out of `looks`, one placement's, what only hangs over a room.
fn drop_hanging(looks: &mut [Look], walked: &Walked) {
    let triangles: Vec<Tri> = (looks.iter())
        .flat_map(|l| (l.corners.iter()).map(|t| t.map(|i| l.points[i as usize])))
        .collect();
    let mut hanging = walked.hanging(&triangles).into_iter();
    for look in looks {
        look.corners.retain(|_| hanging.next() != Some(true));
    }
}

/// The model `actor` shows, about its middle.
fn model(romfs: &Romfs, actor: &str) -> Result<Model> {
    let pack = ActorPack::load(romfs, actor)?;
    let (project, fmdb) = shown_model(&pack)?.context("it shows no model")?;
    let data = romfs.read(&model_file(&project, &fmdb))?;
    let materials = ounce_formats::materials(&data)?;
    let skeleton = ounce_formats::skeleton(&data)?;
    let mut out = Model::default();
    for shape in ounce_formats::shapes_of(&data)? {
        let material = materials.get(shape.material).context("no such material")?;
        let Some(paint) = paint(material) else {
            continue;
        };
        match look(&data, &skeleton, &shape.name, &paint) {
            Ok(look) => out.looks.push(look),
            Err(_) => out.unread = out.unread.or(Some(paint)),
        }
    }
    Ok(out)
}

/// The shape `shape` of the model `data`, painted with `paint`.
fn look(data: &[u8], skeleton: &Skeleton, shape: &str, paint: &Paint) -> Result<Look> {
    let points = ounce_formats::model_vertices(data, skeleton, shape)?;
    let uvs = ounce_formats::attribute(data, shape, "_u0")?;
    let corners = ounce_formats::drawn_triangles(data, shape, LEVEL)?;
    let past = corners.iter().any(|&i| i >= points.len());
    ensure!(!past, "{shape}: a corner past its points");
    Ok(Look::picked(
        paint.clone(),
        corners.as_chunks().0.iter(),
        |i| (points[i].0, [uvs[i][0], uvs[i][1]]),
    ))
}

/// What paints `material`: none for a fade, a sky or a stain on a wall,
/// which aren't the wall.
fn paint(material: &ModelMaterial) -> Option<Paint> {
    if material.see_through {
        return None;
    }
    let albedo = |t: &&String| t.split('.').next().is_some_and(|n| n.ends_with(ALBEDO));
    match material.textures.iter().find(albedo) {
        Some(name) => Some(Some((name.clone(), material.cut_out))),
        None => (material.textures.iter().any(|t| t == TERRAIN)).then_some(None),
    }
}

/// `paint`'s pixels, [`SIDE`] by [`SIDE`]: [`PLAIN`] where it can't be read.
fn picture(romfs: &Romfs, paint: &Paint) -> Vec<u8> {
    let read = |(name, cuts): &(String, bool)| -> Result<Vec<u8>> {
        let data = romfs.read(&format!("Tex/{name}.bntx.zs"))?;
        Ok(sized(&ounce_formats::small(&data, SIDE, *cuts)?, *cuts))
    };
    (paint.as_ref())
        .and_then(|paint| read(paint).ok())
        .unwrap_or_else(|| PLAIN.repeat(SIDE * SIDE))
}

/// `t` stretched to [`SIDE`] by [`SIDE`], solid unless `clear`: an albedo's
/// alpha is mostly something else.
fn sized(t: &Texture, clear: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(SIDE * SIDE * 4);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let at = (y * t.height / SIDE * t.width + x * t.width / SIDE) * 4;
            out.extend(&t.rgba[at..at + 3]);
            out.push(if clear { t.rgba[at + 3] } else { u8::MAX });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A wall's picture stands on it upright, and a floor's lies on it.
    #[test]
    fn a_shape_that_cant_be_read_is_painted_from_the_way_it_faces() {
        let wall = [[3., 0., 0.], [3., WIDE, 0.], [3., 0., WIDE]];
        let floor = [[0., 9., 0.], [WIDE, 9., 0.], [0., 9., WIDE]];
        let look = Look::wrapped(None, [wall, floor].into_iter());
        assert_eq!(look.points, [wall, floor].concat());
        assert_eq!(look.corners, [[0, 1, 2], [3, 4, 5]]);
        let on = [[0., 0.], [0., -1.], [1., 0.], [0., 0.], [1., 0.], [0., 1.]];
        assert_eq!(look.uvs, on);
    }

    #[test]
    fn a_picture_is_stretched_and_solid_unless_its_cut_out() {
        let t = Texture {
            name: String::new(),
            width: 2,
            height: 1,
            rgba: vec![1, 2, 3, 0, 4, 5, 6, 0],
        };
        let last = |clear| sized(&t, clear)[SIDE * SIDE * 4 - 4..].to_vec();
        assert_eq!(sized(&t, false).len(), SIDE * SIDE * 4);
        assert_eq!(last(false), [4, 5, 6, 255]);
        assert_eq!(last(true), [4, 5, 6, 0]);
    }
}
