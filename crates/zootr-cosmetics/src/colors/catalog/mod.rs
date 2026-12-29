//! Every palette a seed can recolor, and what each one paints. See
//! `superpowers/specs/2026-11-24-colors-design.md`, The catalog.

mod bags;
pub(super) mod dogs;
mod effects;
mod epona;
mod gear;
mod hud;
mod link;
mod masks;
pub mod world;

use serde::Serialize;

use super::files::*;
use super::paint::{Color, Hues, Part};
use crate::known::{EFFECTS, ItemName, Name, SKY_PACK, field};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "lowercase")]
pub enum Group {
    Link,
    Gear,
    Masks,
    Bags,
    Epona,
    Dogs,
    Effects,
    World,
    Hud,
}

/// One thing a player recolors: its color in the vanilla game for each
/// slot, and the writes that paint it.
#[derive(Clone, Copy)]
pub struct Palette {
    pub id: &'static str,
    pub label: &'static str,
    pub group: Group,
    pub vanilla: &'static [Color],
    /// Each slot's name, when there's more than one: what Split shows.
    pub names: &'static [&'static str],
    pub writes: &'static [Write],
}

impl Palette {
    /// `other` moved as `from` moved to `to`, the way this palette's parts
    /// follow its slots. An effect's parts follow by hue alone: their
    /// brightness is their own, and a lighter pick would wash them white.
    pub fn follow(&self, to: Color, from: Color, other: Color) -> Color {
        match self.group {
            Group::Effects => super::oklch::follow_hue(to, from, other),
            Group::Link
            | Group::Gear
            | Group::Masks
            | Group::Bags
            | Group::Epona
            | Group::Dogs
            | Group::World
            | Group::Hud => super::oklch::follow(to, from, other),
        }
    }
}

/// One change a palette makes, following one of its slots.
pub struct Write {
    pub slot: usize,
    pub kind: Kind,
    /// The model's color for the part, where an icon's art draws it in
    /// another: what the part follows its slot by, in place of its own.
    pub like: Option<Color>,
}

/// What a write changes. Each holds what the dump has there, so a newer
/// dump fails the build instead of being painted wrong.
pub enum Kind {
    /// The texels in a part (a band of hues) moved to the color, keeping
    /// their grain. `vanilla` is the part's average color.
    Band {
        texture: &'static Tex,
        part: Part,
        vanilla: Color,
    },
    /// Every texel in a part (most often all of them) the color, by its
    /// brightness. `vanilla` is the part's average color. One that `lifts`
    /// goes past the texel's own brightness, so a dark part takes a light
    /// color.
    Tint {
        texture: &'static Tex,
        part: Part,
        vanilla: Color,
        lifts: bool,
    },
    /// A four-float color in every material named `material` in each of
    /// `models`, in linear light: its brightest channel kept, so a gem
    /// keeps its depth. `vanilla` is its color, linear.
    Param {
        models: Models,
        material: Material,
        hash: u64,
        vanilla: [f32; 3],
    },
    /// An effect's light. The game reads an effect's constants at run
    /// time only for its light: a particle's color is compiled into its
    /// shader, and these constants change nothing there. Every colored
    /// constant in `bundle`'s esets whose names start with one of
    /// `esets`: each turned as the slot turned from vanilla, by its own
    /// hue, its brightest channel kept as a param's is. Greys stay grey. `sum` is the crc32 of those esets' constants in the dump
    /// (`probe vfx BUNDLE --sum PREFIX`), so a newer dump fails the build.
    Vfx {
        bundle: &'static str,
        esets: &'static [&'static str],
        sum: u32,
    },
    /// Every palette entry holding `vanilla` in the layouts of `archive`
    /// whose names start with `prefix`, in every copy the archive stores.
    /// A UI material tints its one-channel texture with an entry, so the
    /// entry is the part's whole color. Stored as it shows, not in linear
    /// light, and its alpha kept. `count` is how many there are in one
    /// copy of each layout (`probe layout PREFIX`), so a newer dump fails
    /// the build.
    Layout {
        archive: &'static str,
        prefix: &'static str,
        vanilla: Color,
        count: usize,
    },
    /// The white effect `user` plays by `call`, which the game multiplies
    /// by a color the call holds. It holds none in the dump.
    Call {
        user: &'static ItemName,
        call: &'static Name,
    },
    /// The sky of its slot's hours, wherever the weather is clear.
    Sky,
}

impl Write {
    /// The albedo it paints, or none for a param, an effect or a layout.
    pub fn texture(&self) -> Option<&'static Tex> {
        match self.kind {
            Kind::Band { texture, .. } | Kind::Tint { texture, .. } => Some(texture),
            Kind::Param { .. }
            | Kind::Vfx { .. }
            | Kind::Layout { .. }
            | Kind::Call { .. }
            | Kind::Sky => None,
        }
    }

    /// The files that hold its part.
    pub fn files(&self) -> Vec<&'static str> {
        match self.kind {
            Kind::Band { texture, .. } | Kind::Tint { texture, .. } => vec![texture.path()],
            Kind::Param { models, .. } => models.paths(),
            Kind::Vfx { bundle, .. } => vec![bundle],
            Kind::Layout { archive, .. } => vec![archive],
            Kind::Call { .. } => vec![EFFECTS],
            Kind::Sky => vec![SKY_PACK],
        }
    }

    /// Its part's color in the vanilla game, as sRGB. None for an
    /// effect or a sky: each of its parts has its own.
    pub fn vanilla(&self) -> Option<Color> {
        match self.kind {
            Kind::Band { vanilla, .. }
            | Kind::Tint { vanilla, .. }
            | Kind::Layout { vanilla, .. } => Some(vanilla),
            Kind::Param { vanilla, .. } => Some(crate::paint::from_linear(vanilla)),
            Kind::Vfx { .. } | Kind::Sky => None,
            Kind::Call { .. } => Some(WHITE),
        }
    }

    /// The color its part follows its slot by.
    pub fn follows(&self) -> Option<Color> {
        self.like.or(self.vanilla())
    }

    /// The same write, landing where the model's part of color `like` does.
    const fn like(self, like: Color) -> Write {
        Write {
            like: Some(like),
            ..self
        }
    }

    /// The same write, following slot `slot`.
    const fn at(self, slot: usize) -> Write {
        Write { slot, ..self }
    }
}

// The four color params Link's and the gear's materials share, by name
// hash. What each means is the shader's: base, shade, rim or shine, tip.
const C0: u64 = ounce_formats::BASE_COLOR;
const C1: u64 = 0xe647_277d_46e8_c1d8;
const C2: u64 = 0x0187_464e_c654_1f6e;
const C3: u64 = 0x9613_83b7_9667_f911;

const fn tint(texture: &'static Tex, vanilla: Color) -> Write {
    Write {
        slot: 0,
        like: None,
        kind: Kind::Tint {
            texture,
            part: Part::ALL,
            vanilla,
            lifts: false,
        },
    }
}

const fn param(
    models: &'static [&'static str],
    material: &'static str,
    hash: u64,
    vanilla: [f32; 3],
) -> Write {
    in_material(
        Models::Files(models),
        Material::Text(material),
        hash,
        vanilla,
    )
}

/// The glow of the water drop a scale floats in: [`param`]'s base color, in
/// a model and a material that go by `known` names.
const fn bubble(models: Models, material: &'static Name, vanilla: [f32; 3]) -> Write {
    in_material(models, Material::Named(material), C0, vanilla)
}

const fn in_material(models: Models, material: Material, hash: u64, vanilla: [f32; 3]) -> Write {
    Write {
        slot: 0,
        like: None,
        kind: Kind::Param {
            models,
            material,
            hash,
            vanilla,
        },
    }
}

pub const WHITE: Color = [255; 3];

/// The trail `user` leaves by `call`.
const fn trail(user: &'static ItemName, call: &'static Name) -> Write {
    Write {
        slot: 0,
        like: None,
        kind: Kind::Call { user, call },
    }
}

const fn vfx(bundle: &'static str, esets: &'static [&'static str], sum: u32) -> Write {
    Write {
        slot: 0,
        like: None,
        kind: Kind::Vfx { bundle, esets, sum },
    }
}

const fn layout(
    archive: &'static str,
    prefix: &'static str,
    vanilla: Color,
    count: usize,
) -> Write {
    Write {
        slot: 0,
        like: None,
        kind: Kind::Layout {
            archive,
            prefix,
            vanilla,
            count,
        },
    }
}

const fn band(texture: &'static Tex, hues: Hues, vanilla: Color) -> Write {
    Write {
        slot: 0,
        like: None,
        kind: Kind::Band {
            texture,
            part: Part::hues(hues),
            vanilla,
        },
    }
}

pub use crate::ageless::files::GREEN;

/// A [`band`] over `part` of what a texture draws, an item's icon most
/// often: its clear texels stay.
const fn band_in(texture: &'static Tex, part: Part, vanilla: Color) -> Write {
    Write {
        slot: 0,
        like: None,
        kind: Kind::Band {
            texture,
            part: part.drawn(),
            vanilla,
        },
    }
}

/// A [`tint`] over `part` of what a texture draws, as [`band_in`].
const fn tint_in(texture: &'static Tex, part: Part, vanilla: Color) -> Write {
    Write {
        slot: 0,
        like: None,
        kind: Kind::Tint {
            texture,
            part: part.drawn(),
            vanilla,
            lifts: false,
        },
    }
}

/// A [`tint`] over `part` of a texture, as light as the color is.
const fn dye(texture: &'static Tex, part: Part, vanilla: Color) -> Write {
    Write {
        slot: 0,
        like: None,
        kind: Kind::Tint {
            texture,
            part,
            vanilla,
            lifts: true,
        },
    }
}

const BLUE: Hues = (0.5, 0.75);
/// Leather and wood, short of red and of green.
const BROWN: Hues = (0.02, 0.14);
/// A part wholly wood or clay, its reds and yellows with it.
const WOOD: Hues = (0.95, 0.2);

/// Palettes that move with another while not picked themselves:
/// (follower, leader).
pub const FOLLOWS: &[(&str, &str)] = &[("brows", "hair")];

/// Every group's palettes, a file each.
const GROUPS: &[&[Palette]] = &[
    link::PALETTES,
    gear::PALETTES,
    masks::PALETTES,
    bags::PALETTES,
    epona::PALETTES,
    dogs::PALETTES,
    effects::PALETTES,
    world::PALETTES,
    hud::PALETTES,
];

pub const PALETTES: &[Palette] = &{
    let mut all = [link::PALETTES[0]; count()];
    let (mut group, mut at) = (0, 0);
    while group < GROUPS.len() {
        let mut i = 0;
        while i < GROUPS[group].len() {
            all[at] = GROUPS[group][i];
            (i, at) = (i + 1, at + 1);
        }
        group += 1;
    }
    all
};

/// How many palettes `GROUPS` holds.
const fn count() -> usize {
    let (mut group, mut sum) = (0, 0);
    while group < GROUPS.len() {
        sum += GROUPS[group].len();
        group += 1;
    }
    sum
}
