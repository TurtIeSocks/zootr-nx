//! What an actor shows: its model, and what its model info plays on it.

use std::collections::BTreeSet;

use anyhow::{Context, Result};
use ounce_formats::{AnimParam, Byml, Fields, bone_visibility, material_anim, paths};
use ounce_romfs::ActorPack;

use crate::actors::{MODEL, path_of, resolved};
use crate::known::{Name, field};
use crate::paths::model_file;

/// Reads a romfs file as the mod has it so far: a key copy's model is the
/// seed's, not the dump's (`ModBuilder::read`).
pub type Read<'a> = &'a dyn Fn(&str) -> Result<Vec<u8>>;

/// What an actor shows: its model, and the variations its model info
/// plays.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub project: String,
    pub fmdb: String,
    pub variations: Vec<Variation>,
}

/// A variation a model info plays: an animation in a project's archive,
/// held at a frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Variation {
    /// The project whose archive (`Model/{project}.anim.bfres.zs`) holds it.
    pub project: String,
    pub anim: String,
    pub frame: f32,
    pub kind: Anim,
}

/// What a variation's animation sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anim {
    /// Material parameters (`.fmab`).
    Material,
    /// Which bones show (`.fvbb`).
    Visibility,
    /// Where the bones stand (`.fskb`): a pose held, as the enemy
    /// dictionary holds each boss.
    Pose,
}

impl Variation {
    /// The archive it plays from.
    pub fn archive(&self) -> String {
        format!("Model/{}.anim.bfres.zs", self.project)
    }
}

impl Shown {
    /// What the actor of `pack` shows.
    pub fn of(pack: &ActorPack) -> Result<Self> {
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

    /// Its model's file.
    pub fn model(&self) -> String {
        model_file(&self.project, &self.fmdb)
    }

    /// Whether the seed makes the model (a key's tinted copy, the Power
    /// Bracelet, a silver pouch), as only our own names say `_Rando_`. A
    /// seed reads it from the mod: the dump has none of it.
    pub fn made(&self) -> bool {
        self.project.contains("_Rando_")
    }

    /// What the variations set each of the item's material parameters to.
    pub fn varied(&self, read: Read) -> Result<Vec<AnimParam>> {
        let mut out = Vec::new();
        for v in self.variations.iter().filter(|v| v.kind == Anim::Material) {
            out.extend(material_anim(&read(&v.archive())?, &v.anim, v.frame)?);
        }
        Ok(out)
    }

    /// The bones the variations hide, by name.
    pub fn hidden(&self, read: Read) -> Result<BTreeSet<String>> {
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

/// A variation entry's animation, as its path names it
/// (`Work/Model/Item/{project}/output/{anim}.fmab`), and its frame.
fn variation(entry: &Byml) -> Option<Variation> {
    let map = entry.as_map().ok()?;
    let path = map.text(field::FMAB)?;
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
        project: paths::file_name(dir).to_owned(),
        anim: anim.to_owned(),
        frame,
        kind,
    })
}
