//! A model copied in a color: its albedo tinted by each texel's
//! brightness, and a corner of its textures redrawn where it has one.
//! Keys take their dungeon's color, another game's item its class's.

use anyhow::Result;
use ounce_formats::{Texture, materials, redraw, rename, rename_keeping, top_level};
use ounce_romfs::{ModBuilder, Romfs};

use super::{ALBEDO, Color, GLOW, METAL, ROUGH, flat};
use crate::known::{ItemName, Name};
use crate::paths::model_path;

/// One model to copy: the actor it's named like, its textures by suffix,
/// and the prefix of a copy, which with a two-digit number is as long as
/// the host so no offset in a copy moves.
pub(crate) struct Look {
    pub(crate) host: &'static ItemName,
    /// The material its textures are named by, before the host's name:
    /// `Mt` when `None`.
    pub(crate) material: Option<&'static Name>,
    pub(crate) kinds: &'static [&'static str],
    /// Textures named another way, `{}` for the host's or a copy's name,
    /// the kind after the last `_`.
    pub(crate) others: &'static [&'static str],
    pub(crate) copy: &'static str,
    /// The copy's metal map cleared, so its painted albedo shows as its
    /// own color. A metal reflects the room around it, which drowns a
    /// painted color (the Magic Meter's sigil stayed gold, live).
    pub(crate) matte: bool,
    /// The copy's glow maps (`Emc`) painted as its albedo, where the
    /// host's glow carries its color (the Silver Scale's sheen showed
    /// silver over a bronze albedo, live).
    pub(crate) glows: bool,
    /// Every map but the albedo made flat ([`flat`]): the
    /// copy's shapes carry another mesh, whose UVs the host's maps don't
    /// fit (Roc's Feather's quill on the Stone of Agony).
    pub(crate) flat: bool,
    /// With [`Self::flat`], what the flat metal, roughness and glow maps
    /// hold, in place of no metal and the host's roughness and glow.
    pub(crate) shine: Option<Shine>,
}

/// How a [`Look::flat`] copy takes the light. A metal shows only what's
/// around it, so full metal showed a dark room's black (the Triforce piece,
/// live): some `glow` keeps its color there.
pub(crate) struct Shine {
    pub(crate) metal: u8,
    pub(crate) rough: u8,
    pub(crate) glow: Color,
}

impl Look {
    /// Copy `n`, counting from 1.
    pub(crate) fn name(&self, n: usize) -> String {
        format!("{}{n:02}", self.copy)
    }

    /// Each texture of `name`, the host or a copy, by kind.
    fn textures(&self, name: &str) -> Vec<(&'static str, String)> {
        let material = self.material.map_or("Mt", |m| m.get());
        let named = (self.kinds.iter()).map(|k| (*k, format!("{material}_{name}_{k}")));
        let others = self.others.iter().map(|o| {
            let kind = o.rsplit('_').next().unwrap_or(o);
            (kind, o.replace("{}", name))
        });
        (named.chain(others))
            .map(|(kind, file)| (kind, crate::textures::path(&file)))
            .collect()
    }

    /// The model and texture files a copy is made from.
    #[cfg(test)]
    pub(crate) fn files(&self) -> impl Iterator<Item = String> {
        let textures = self.textures(self.host).into_iter().map(|(_, path)| path);
        std::iter::once(model_path(self.host)).chain(textures)
    }
}

/// A host model and its textures, read and decoded once.
pub(crate) struct Host {
    look: &'static Look,
    pub(crate) model: Vec<u8>,
    /// By kind and the host's path.
    textures: Vec<(&'static str, String, Vec<u8>, Texture)>,
}

impl Host {
    pub(crate) fn read(romfs: &Romfs, look: &'static Look) -> Result<Self> {
        let textures = (look.textures(look.host).into_iter())
            .map(|(kind, path)| {
                let data = romfs.read(&path)?;
                let top = top_level(&data)?;
                Ok((kind, path, data, top))
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            look,
            model: romfs.read(&model_path(look.host))?,
            textures,
        })
    }

    /// The host albedo's width and height.
    pub(crate) fn albedo_size(&self) -> (usize, usize) {
        (self.textures.iter())
            .find(|(kind, ..)| *kind == ALBEDO)
            .map_or((0, 0), |(_, _, _, t)| (t.width, t.height))
    }

    /// `model`, a copy of the host's, renamed `name`. A texture the host
    /// names that the look doesn't copy keeps the host's name: renamed, no
    /// file answers it, and the game never makes the copy (the Silver
    /// Scale's metal and emissive mask, which the dump has no file for).
    pub(crate) fn renamed(&self, model: &[u8], name: &str) -> Result<Vec<u8>> {
        let host = self.look.host.get();
        let copied = self.look.textures(host);
        let kept: Vec<_> = (materials(model)?.into_iter())
            .flat_map(|m| m.textures)
            .filter(|t| t.contains(host))
            .filter(|t| !copied.iter().any(|(_, p)| *p == crate::textures::path(t)))
            .collect();
        let kept: Vec<_> = kept.iter().map(String::as_str).collect();
        rename_keeping(model, host, name, &kept)
    }

    /// Model `n`, its albedo tinted `tint`. Returns its name.
    pub(crate) fn paint(&self, builder: &mut ModBuilder, n: usize, tint: Color) -> Result<String> {
        self.paint_with(builder, n, &|rgba| super::tint(rgba, tint))
    }

    /// Model `n`, its albedo's first level painted by `albedo`. Returns its
    /// name.
    pub(crate) fn paint_with(
        &self,
        builder: &mut ModBuilder,
        n: usize,
        albedo: Albedo,
    ) -> Result<String> {
        let name = self.look.name(n);
        self.write_with(builder, &name, &self.model, albedo, None)?;
        Ok(name)
    }

    /// `model`, a copy of the host's, written as `name` with the host's
    /// textures, the albedo tinted `tint`, and each with its `corner`
    /// redrawn.
    pub(crate) fn write_as(
        &self,
        builder: &mut ModBuilder,
        name: &str,
        model: &[u8],
        tint: Color,
        corner: Option<&Corner>,
    ) -> Result<()> {
        self.write_with(
            builder,
            name,
            model,
            &|rgba| super::tint(rgba, tint),
            corner,
        )
    }

    /// Each texture's first level by kind, as [`Self::write_as`] draws it
    /// with this `tint` and `corner`.
    pub(crate) fn painted(
        &self,
        tint: Color,
        corner: &Corner,
    ) -> Result<Vec<(&'static str, Texture)>> {
        (self.textures.iter())
            .map(|(kind, _, _, top)| {
                let mut t = top.clone();
                if *kind == ALBEDO {
                    super::tint(&mut t.rgba, tint);
                }
                (corner.draw)(&mut t, &top.rgba, kind)?;
                Ok((*kind, t))
            })
            .collect()
    }

    /// [`Self::write_as`] with the albedo painted by `albedo`.
    pub(crate) fn write_with(
        &self,
        builder: &mut ModBuilder,
        name: &str,
        model: &[u8],
        albedo: Albedo,
        corner: Option<&Corner>,
    ) -> Result<()> {
        let (look, host) = (self.look, self.look.host);
        builder.add(
            &model_path(name),
            &self.renamed(model, name)?,
            &model_path(host),
        )?;
        let copies = look.textures(name).into_iter().map(|(_, path)| path);
        for ((kind, like, data, top), path) in self.textures.iter().zip(copies) {
            let matte = look.matte && *kind == METAL;
            let painted = *kind == ALBEDO || (look.glows && kind.ends_with(GLOW));
            let renamed = rename(data, host, name)?;
            let data = if look.flat && *kind != ALBEDO {
                let texel = match (&look.shine, *kind) {
                    (Some(s), METAL) => [s.metal, 0, 0, 255],
                    (Some(s), ROUGH) => [s.rough, 0, 0, 255],
                    (Some(s), GLOW) => {
                        let [r, g, b] = s.glow;
                        [r, g, b, 255]
                    }
                    _ => flat(kind, &top.rgba),
                };
                redraw(&renamed, &texel.repeat(top.width * top.height), |_, _| {
                    false
                })?
            } else {
                texture(&renamed, top, kind, painted, albedo, corner, matte)?
            };
            builder.add(&path, &data, like)?;
        }
        Ok(())
    }
}

/// How a [`Corner`] draws on a texture: the texture, the host's own texels
/// and its kind.
type Draw<'a> = dyn Fn(&mut Texture, &[u8], &str) -> Result<()> + Sync + 'a;

/// A corner of a copy's textures drawn by the copy's own code, for what its
/// host's have no texels for (a key ring's iron and gold, the small keys on
/// one with a boss key).
pub(crate) struct Corner<'a> {
    /// Draws it on a first level, given the host's texels and the kind.
    pub(crate) draw: &'a Draw<'a>,
    /// Whether texel `x`, `y` of a `w` by `h` texture is in it.
    pub(crate) holds: &'a (dyn Fn(usize, usize, usize, usize) -> bool + Sync),
}

/// Paints an albedo's first level, its texels RGBA.
pub(crate) type Albedo<'a> = &'a dyn Fn(&mut [u8]);

/// A texture of `kind`, `top` its first level decoded: with `painted` (an
/// albedo), its first level painted by `albedo`, the other maps kept, so
/// the metal maps keep the shine. With a `corner`, any kind with it drawn.
/// `matte`, a metal map with no metal left.
fn texture(
    data: &[u8],
    top: &Texture,
    kind: &str,
    painted: bool,
    albedo_paint: Albedo,
    corner: Option<&Corner>,
    matte: bool,
) -> Result<Vec<u8>> {
    // Every texel redrawn: a painted map, or a metal map made matte.
    let whole = painted || matte;
    if !whole && corner.is_none() {
        return Ok(data.to_vec());
    }
    let mut t = top.clone();
    if painted {
        albedo_paint(&mut t.rgba);
    }
    if matte {
        super::matte(&mut t.rgba);
    }
    if let Some(corner) = corner {
        (corner.draw)(&mut t, &top.rgba, kind)?;
    }
    // A kind the corner has nothing for keeps the host's own blocks.
    if t.rgba == top.rgba {
        return Ok(data.to_vec());
    }
    let (w, h) = (t.width, t.height);
    redraw(data, &t.rgba, |x, y| {
        !whole && !corner.is_some_and(|c| (c.holds)(w, h, x, y))
    })
}
