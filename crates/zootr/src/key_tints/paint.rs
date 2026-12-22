//! A model copied in a color: its albedo tinted by each texel's
//! brightness, and a key ring's iron and gold corner where it has one.
//! Keys take their dungeon's color, another game's item its class's.

use anyhow::Result;
use ounce_formats::{Texture, materials, redraw, rename, rename_keeping, top_level};
use ounce_romfs::{ModBuilder, Romfs};

use super::rings;
use crate::colors::paint::{self, Color};
use crate::known::Name;
use crate::model::model_path;

/// One model to copy: the actor it's named like, its textures by suffix,
/// and the prefix of a copy, which with a two-digit number is as long as
/// the host so no offset in a copy moves.
pub(crate) struct Look {
    pub(crate) host: &'static Name,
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
    /// Every map but the albedo made flat ([`crate::model::flat`]): the
    /// copy's shapes carry another mesh, whose UVs the host's maps don't
    /// fit (Roc's Feather's quill on the Stone of Agony).
    pub(crate) flat: bool,
    /// With [`Self::flat`], the flat metal and roughness maps' red, 0 to
    /// 255, in place of no metal and the host's roughness. A flat face
    /// mirrors one view of the room, so full metal there showed a dark
    /// room's black (the Triforce piece, live).
    pub(crate) shine: Option<[u8; 2]>,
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
            .map(|(kind, file)| (kind, format!("Tex/{file}.bntx.zs")))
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

    /// `model`, a copy of the host's, renamed `name`. A texture the host
    /// names that the look doesn't copy keeps the host's name: renamed, no
    /// file answers it, and the game never makes the copy (the Silver
    /// Scale's metal and emissive mask, which the dump has no file for).
    /// The host albedo's width and height.
    pub(crate) fn albedo_size(&self) -> (usize, usize) {
        (self.textures.iter())
            .find(|(kind, ..)| *kind == ALBEDO)
            .map_or((0, 0), |(_, _, _, t)| (t.width, t.height))
    }

    pub(crate) fn renamed(&self, model: &[u8], name: &str) -> Result<Vec<u8>> {
        let host = self.look.host.get();
        let copied = self.look.textures(host);
        let kept: Vec<_> = (materials(model)?.into_iter())
            .flat_map(|m| m.textures)
            .filter(|t| t.contains(host))
            .filter(|t| !copied.iter().any(|(_, p)| *p == format!("Tex/{t}.bntx.zs")))
            .collect();
        let kept: Vec<_> = kept.iter().map(String::as_str).collect();
        rename_keeping(model, host, name, &kept)
    }

    /// Model `n`, its albedo tinted `tint`. Returns its name.
    pub(crate) fn paint(&self, builder: &mut ModBuilder, n: usize, tint: Color) -> Result<String> {
        self.paint_with(builder, n, &|rgba| paint::tint(rgba, tint))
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
        self.write_with(builder, &name, &self.model, albedo, false)?;
        Ok(name)
    }

    /// `model`, a copy of the host's, written as `name` with the host's
    /// textures, the albedo tinted `tint`, and with `ring` each with the
    /// ring's plain metal corner.
    pub(crate) fn write_as(
        &self,
        builder: &mut ModBuilder,
        name: &str,
        model: &[u8],
        tint: Color,
        ring: bool,
    ) -> Result<()> {
        self.write_with(builder, name, model, &|rgba| paint::tint(rgba, tint), ring)
    }

    /// [`Self::write_as`] with the albedo painted by `albedo`.
    pub(crate) fn write_with(
        &self,
        builder: &mut ModBuilder,
        name: &str,
        model: &[u8],
        albedo: Albedo,
        ring: bool,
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
                let texel = match (look.shine, *kind) {
                    (Some([metal, _]), METAL) => [metal, 0, 0, 255],
                    (Some([_, rough]), ROUGH) => [rough, 0, 0, 255],
                    _ => crate::model::flat(kind, &top.rgba),
                };
                redraw(&renamed, &texel.repeat(top.width * top.height), |_, _| {
                    false
                })?
            } else {
                texture(&renamed, top, kind, painted, albedo, ring, matte)?
            };
            builder.add(&path, &data, like)?;
        }
        Ok(())
    }
}

/// Paints an albedo's first level, its texels RGBA.
pub(crate) type Albedo<'a> = &'a dyn Fn(&mut [u8]);

/// The albedo's kind.
const ALBEDO: &str = "Alb";

/// A glow map's kind, after any prefix (`2_Emc`).
const GLOW: &str = "Emc";

/// The metal map's kind. Its red channel is how metal each texel is.
const METAL: &str = "Mtl";

/// The roughness map's kind. Its red channel is how rough each texel is.
const ROUGH: &str = "Rgh";

/// A texture of `kind`, `top` its first level decoded: with `painted` (an
/// albedo), its first level painted by `albedo`, the other maps kept, so
/// the metal maps keep the shine. With `ring`, any kind with the ring's iron and gold corner.
/// `matte`, a metal map with no metal left.
fn texture(
    data: &[u8],
    top: &Texture,
    kind: &str,
    painted: bool,
    albedo_paint: Albedo,
    ring: bool,
    matte: bool,
) -> Result<Vec<u8>> {
    // Every texel redrawn: a painted map, or a metal map made matte.
    let whole = painted || matte;
    if !whole && !ring {
        return Ok(data.to_vec());
    }
    let mut t = top.clone();
    if painted {
        albedo_paint(&mut t.rgba);
    }
    if matte {
        paint::matte(&mut t.rgba);
    }
    if ring {
        rings::paint(&mut t, &top.rgba, kind)?;
    }
    let (w, h) = (t.width, t.height);
    redraw(data, &t.rgba, |x, y| !whole && !rings::painted(w, h, x, y))
}

/// Every look whose copies keep their host's mesh, with the one copy it
/// paints where another look shares its prefix (`None`: any number). A
/// copy's model has no heights row of its own, so it measures as its host
/// ([`measured_as`]): on the ActorInfo box the copy's row carries, a key
/// sank a quarter metre into its plank and the Bronze Scale into the
/// ground. Roc's Feather and the Small Bombchu Bag carry meshes of their
/// own, which `probe heights` measures as the seed writes them.
static PAINTED: [(&Look, Option<usize>); 11] = [
    (&super::SMALL_LOOK, None),
    (&super::BOSS_LOOK, None),
    // A ring measures as the small key, as tall as the ring and centred
    // where it is ([`super::rings::model`]).
    (&super::RING_LOOK, None),
    (&crate::bronze_scale::LOOK, None),
    (&crate::power_bracelet::LOOK, None),
    (&crate::magic::meter::LOOK, None),
    (&crate::silver::items::LOOK, None),
    (&crate::foreign::CLASS_LOOK, None),
    (&crate::door_keys::LOOK, None),
    (&crate::bombchu_bags::LOOKS[1], Some(2)),
    (&crate::bombchu_bags::LOOKS[2], Some(3)),
];

/// The model a copy's model `model` measures as: the host it paints,
/// whose mesh it keeps. `None` for any other model.
pub(crate) fn measured_as(model: &str) -> Option<&'static Name> {
    let numbered = |n: &str| n.len() == 2 && n.bytes().all(|b| b.is_ascii_digit());
    (PAINTED.iter())
        .find(|(look, only)| match only {
            Some(n) => look.name(*n) == model,
            None => model.strip_prefix(look.copy).is_some_and(numbered),
        })
        .map(|(look, _)| look.host)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::heights::{self, Kind, Role, Shown};

    /// Each painted copy measures as a host the heights table read from
    /// its mesh.
    #[test]
    fn every_painted_copy_measures_as_its_hosts_mesh() {
        let Some(_romfs) = dev_dump() else { return };
        for (look, only) in &PAINTED {
            let copy = look.name(only.unwrap_or(1));
            let host = measured_as(&copy).unwrap_or_else(|| panic!("{copy} measures as itself"));
            assert_eq!(host, look.host, "{copy}");
            let shown = Shown {
                model: format!("{host}.{host}"),
                archives: Vec::new(),
                role: Role::Rest,
            };
            let kind = heights::rows(&shown).0;
            assert!(
                matches!(kind, Some(Kind::Mesh | Kind::Skinned)),
                "{copy} as {host}: {kind:?}"
            );
        }
    }

    /// The bags share a prefix, and the Small's bomb is a Bombchu, a mesh
    /// of its own: only the Medium and Large measure as their bomb bags.
    #[test]
    fn only_the_bags_that_keep_their_mesh_measure_as_it() {
        let Some(_romfs) = dev_dump() else { return };
        let bags = &crate::bombchu_bags::LOOKS;
        assert_eq!(measured_as(&bags[0].name(1)), None);
        assert_eq!(measured_as(&bags[1].name(2)), Some(bags[1].host));
        assert_eq!(measured_as(&bags[2].name(3)), Some(bags[2].host));
    }
}
