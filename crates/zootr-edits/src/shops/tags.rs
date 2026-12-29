//! A count sign for each count the game has none of: its own sign, painted
//! with ours. The game paints one model eight ways and says which in each
//! sign's ModelInfo, so ours is a copy of the model with one albedo. It
//! stays in the game's model project, whose animations load with it: one of
//! them hides the "Sold Out" board, which is in the same model.

use std::collections::BTreeSet;

use anyhow::{Context, Result, ensure};
use ounce_formats::{
    Byml, BymlMap, Fields, Texture, materials, redraw, rename, rename_whole, top_level,
};
use ounce_romfs::{ActorPack, ModBuilder, Romfs};

use super::signs::{ANY_SIGN, Several};
use crate::actors::{Tables, row, write_clone};
use crate::copies::pointed_at;
use crate::known::field;
use crate::paint::luma;
use crate::paths::model_file;
use crate::shown::Shown;
use zootr_game::textures;

/// How many counts the game paints its sign with, each an albedo.
const PAINTED: usize = 8;

/// The ink's color, as the game's.
const INK: [f32; 3] = [30.0, 20.0, 8.0];
/// Half a stroke's width at most, how far its edge strays and how soft it
/// is, in texels.
const HALF: f32 = 10.5;
const STRAY: f32 = 2.0;
const SOFT: f32 = 3.0;
/// The rows the digits fill, in texels, and the columns they may.
const ROWS: (f32, f32) = (62.0, 184.0);
const COLUMNS: (f32, f32) = (190.0, 370.0);
/// How far left of the digits the parchment is bare in every sign.
const BARE: usize = 100;
/// The widest a digit is drawn, and what's left between two.
const WIDEST: f32 = 74.0;
const APART: f32 = 24.0;

/// Each digit as one brush stroke through these points, across and down its
/// box.
const DIGITS: [&[[f32; 2]]; 10] = [
    &[
        [0.5, 0.0],
        [0.1, 0.25],
        [0.1, 0.75],
        [0.5, 1.0],
        [0.9, 0.75],
        [0.9, 0.25],
        [0.5, 0.0],
    ],
    &[[0.25, 0.2], [0.6, 0.0], [0.6, 1.0]],
    &[
        [0.1, 0.25],
        [0.5, 0.0],
        [0.9, 0.25],
        [0.1, 1.0],
        [0.95, 1.0],
    ],
    &[
        [0.1, 0.15],
        [0.55, 0.0],
        [0.9, 0.25],
        [0.45, 0.45],
        [0.9, 0.75],
        [0.5, 1.0],
        [0.1, 0.85],
    ],
    &[[0.7, 1.0], [0.7, 0.0], [0.05, 0.68], [1.0, 0.68]],
    &[
        [0.9, 0.0],
        [0.2, 0.03],
        [0.15, 0.45],
        [0.6, 0.4],
        [0.9, 0.7],
        [0.5, 1.0],
        [0.1, 0.85],
    ],
    &[
        [0.8, 0.0],
        [0.3, 0.3],
        [0.1, 0.7],
        [0.5, 1.0],
        [0.9, 0.72],
        [0.55, 0.45],
        [0.15, 0.62],
    ],
    &[[0.05, 0.03], [0.95, 0.0], [0.4, 1.0]],
    &[
        [0.5, 0.45],
        [0.15, 0.22],
        [0.5, 0.0],
        [0.85, 0.22],
        [0.5, 0.45],
        [0.1, 0.75],
        [0.5, 1.0],
        [0.9, 0.75],
        [0.5, 0.45],
    ],
    &[
        [0.85, 0.4],
        [0.45, 0.55],
        [0.1, 0.28],
        [0.5, 0.0],
        [0.9, 0.3],
        [0.7, 0.7],
        [0.2, 1.0],
    ],
];

/// Writes the sign of each of `counts` the game has none for.
pub(super) fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    counts: BTreeSet<Several>,
) -> Result<()> {
    let ours = counts
        .into_iter()
        .filter(|n| row(&tables.actor, &n.sign()).is_err());
    let ours: Vec<Several> = ours.collect();
    if ours.is_empty() {
        return Ok(());
    }
    let template = ActorPack::load(romfs, ANY_SIGN)?;
    let host = Host::load(romfs, &template)?;
    for count in ours {
        let (name, model) = (count.sign(), host.copy(count)?);
        for (rel, like, data) in host.files(count, &model)? {
            builder.add(&rel, &data, &like)?;
        }
        let [actor, mut info] = pointed_at(&template, &name, &host.project, &model)?;
        plain(info.doc.root.as_mut_map()?)?;
        write_clone(builder, &template, &name, [actor, info])?;
        tables.copy(&name, ANY_SIGN)?;
        tables.point_at(&name, &host.project, &model)?;
        let mut rows = Ok(());
        tables.edit(&name, |actor, game| {
            actor.remove(field::MODEL_VARIATION_FMAB_NAME.get());
            actor.remove(field::MODEL_VARIATION_FMAB_FRAME.get());
            rows = plain(game);
        })?;
        rows?;
    }
    Ok(())
}

/// Takes the animation that swaps the albedo out of `shows`, a ModelInfo or
/// its row, and leaves the one that hides the "Sold Out" board.
fn plain(shows: &mut BymlMap) -> Result<()> {
    let Some(anims) = shows.get_mut(field::MODEL_VARIATION_ANIMS.get()) else {
        return Ok(());
    };
    let paints = |a: &Byml| {
        let file = a.look(field::FMAB).and_then(|f| f.as_string().ok());
        file.is_some_and(|f| f.ends_with(".fmab"))
    };
    anims.as_mut_array()?.retain(|a| !paints(a));
    Ok(())
}

/// The game's sign: its model, the albedo that says the count, and that
/// albedo with nothing written on it.
struct Host {
    project: String,
    model: String,
    file: Vec<u8>,
    albedo: String,
    data: Vec<u8>,
    blank: Texture,
}

/// A file to add: its path, the game's it's sized like, and what it holds.
type File = (String, String, Vec<u8>);

impl Host {
    fn load(romfs: &Romfs, template: &ActorPack) -> Result<Self> {
        let shown = Shown::of(template)?;
        let (project, model) = (shown.project, shown.fmdb);
        let file = romfs.read(&model_file(&project, &model))?;
        let worn = materials(&file)?.into_iter().flat_map(|m| m.textures);
        let albedo = (worn.into_iter().find(|t| t.contains("_Alb"))).context("no albedo")?;
        let data = romfs.read(&textures::path(&albedo))?;
        let stem = albedo.strip_suffix("0").context("a sign's first albedo")?;
        let painted = (0..PAINTED).map(|n| {
            let path = textures::path(&format!("{stem}{n}"));
            top_level(&romfs.read(&path)?)
        });
        let blank = blank(painted.collect::<Result<_>>()?)?;
        Ok(Self {
            project,
            model,
            file,
            albedo,
            data,
            blank,
        })
    }

    /// The name of `count`'s model, as long as the game's, which a rename
    /// keeps.
    fn copy(&self, count: Several) -> Result<String> {
        const OURS: &str = "Tag_Rando_";
        let digits = (self.model.len().checked_sub(OURS.len())).context("too short a name")?;
        Ok(format!("{OURS}{:0digits$}", count.0))
    }

    /// `count`'s albedo and the model that wears it, as `model`.
    fn files(&self, count: Several, model: &str) -> Result<[File; 2]> {
        let albedo = self.albedo.replace(&self.model, model);
        let mut drawn = self.blank.clone();
        write_on(&mut drawn, count)?;
        let data = redraw(
            &rename(&self.data, &self.albedo, &albedo)?,
            &drawn.rgba,
            |_, _| false,
        )?;
        let whole = |model: &str| format!("{}.{model}", self.project);
        let file = rename_whole(&self.file, &whole(&self.model), &whole(model))?;
        let file = rename_whole(&file, &self.model, model)?;
        let file = rename_whole(&file, &self.albedo, &albedo)?;
        let [path, like] = [model, &self.model].map(|m| model_file(&self.project, m));
        Ok([
            (textures::path(&albedo), textures::path(&self.albedo), data),
            (path, like, file),
        ])
    }
}

/// The parchment under the ink: each texel as the brightest of `painted`,
/// one of which leaves it bare, or of the parchment beside the digits for
/// the few that every digit covers.
fn blank(painted: Vec<Texture>) -> Result<Texture> {
    let mut painted = painted.into_iter();
    let mut blank = painted.next().context("no painted sign")?;
    for other in painted {
        ensure!(other.rgba.len() == blank.rgba.len(), "signs of two sizes");
        for (px, other) in blank.rgba.chunks_mut(4).zip(other.rgba.chunks(4)) {
            if luma(other) > luma(px) {
                px.copy_from_slice(other);
            }
        }
    }
    let beside = blank.rgba.clone();
    for y in ROWS.0 as usize - BARE / 5..ROWS.1 as usize + BARE / 5 {
        for x in COLUMNS.0 as usize + BARE / 2..COLUMNS.1 as usize - BARE / 2 {
            let at = 4 * (y * blank.width + x);
            let (px, bare) = (&mut blank.rgba[at..at + 4], &beside[at - 4 * BARE..][..4]);
            if luma(bare) > luma(px) {
                px.copy_from_slice(bare);
            }
        }
    }
    Ok(blank)
}

/// Writes `count` on `sign` beside its "x", which every sign has.
fn write_on(sign: &mut Texture, count: Several) -> Result<()> {
    let digits: Vec<usize> = (count.0.to_string().bytes())
        .map(|b| usize::from(b - b'0'))
        .collect();
    let (n, room) = (digits.len() as f32, COLUMNS.1 - COLUMNS.0);
    let wide = ((room - APART * (n - 1.0)) / n).min(WIDEST);
    ensure!(wide > 2.0 * HALF, "no room for {} on a sign", count.0);
    let half = HALF.min(wide / 5.0);
    let left = COLUMNS.0 + (room - n * wide - (n - 1.0) * APART) / 2.0;
    let strokes: Vec<Vec<[f32; 2]>> = (digits.iter().zip(0u8..))
        .map(|(&digit, at)| {
            let left = left + f32::from(at) * (wide + APART);
            let on = |&[x, y]: &[f32; 2]| [left + x * wide, ROWS.0 + y * (ROWS.1 - ROWS.0)];
            DIGITS[digit].iter().map(on).collect()
        })
        .collect();
    for (at, px) in sign.rgba.chunks_mut(4).enumerate() {
        let p = [(at % sign.width) as f32, (at / sign.width) as f32];
        let legs = strokes.iter().flat_map(|s| s.windows(2));
        let far = legs
            .map(|leg| off(p, leg[0], leg[1]))
            .fold(f32::MAX, f32::min);
        let inked = ((half + STRAY * rough(p) - far) / SOFT).clamp(0.0, 1.0);
        for (c, ink) in px.iter_mut().zip(INK) {
            *c = (f32::from(*c) + (ink - f32::from(*c)) * inked).round() as u8;
        }
    }
    Ok(())
}

/// How far `p` is from the line from `a` to `b`.
fn off(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (along, to) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
    let share = (to[0] * along[0] + to[1] * along[1]) / (along[0].powi(2) + along[1].powi(2));
    let share = share.clamp(0.0, 1.0);
    (to[0] - share * along[0]).hypot(to[1] - share * along[1])
}

/// How far the brush strays at `p`, -1 to 1: the same for the same spot, so
/// a seed's files don't change from run to run.
fn rough([x, y]: [f32; 2]) -> f32 {
    ((x * 0.41).sin() * (y * 0.33).cos() + (x * 0.13 - y * 0.19).sin() + (x * 1.1 + y * 0.9).sin())
        / 3.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;

    #[test]
    fn a_sign_says_a_count_the_game_never_paints() {
        let Some(romfs) = dev_dump() else { return };
        let host = Host::load(&romfs, &ActorPack::load(&romfs, ANY_SIGN).unwrap()).unwrap();
        let ink = |t: &Texture| t.rgba.chunks(4).filter(|px| luma(px) < 40).count();
        // Below the parchment is the "Sold Out" board, whose letters stay.
        let bare = ink(&host.blank);
        for count in [2, 6, 25, 99, 200] {
            let mut sign = host.blank.clone();
            write_on(&mut sign, Several(count)).unwrap();
            assert!(ink(&sign) > bare + 1500, "{count}");
        }
        assert!(write_on(&mut host.blank.clone(), Several(u32::MAX)).is_err());
    }

    /// The model swaps its albedo by name, so a sign left with that says the
    /// game's count. The game loads the animations of the model's own project
    /// only, so a sign in another shows the "Sold Out" board too.
    #[test]
    fn a_sign_of_ours_wears_its_own_count_and_hides_the_board() {
        let Some(romfs) = dev_dump() else { return };
        let dir = scratch::dir("zootr-tags");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        let counts = BTreeSet::from([Several(6), Several(20), Several(200)]);
        write(&romfs, &mut builder, &mut tables, counts).unwrap();
        for (count, model) in [(6, "Tag_Rando_000006"), (200, "Tag_Rando_000200")] {
            let sign = Several(count).sign();
            let pack = builder.pack(&sign).unwrap();
            let shown = Shown::of(&pack).unwrap();
            assert_eq!(shown.fmdb, model);
            let read = |rel: &str| builder.read(rel);
            assert_eq!(shown.variations.len(), 1, "{sign}");
            assert_eq!(shown.variations[0].project, shown.project);
            assert_eq!(shown.hidden(&read).unwrap().len(), 1, "{sign}");
            let worn = materials(&read(&shown.model()).unwrap()).unwrap();
            for texture in worn.iter().flat_map(|m| &m.textures) {
                let ours = texture.contains("_Alb");
                assert_eq!(texture.contains(model), ours, "{texture}");
            }
            assert!(row(&tables.actor, &sign).is_ok());
        }
        // The game has a sign for twenty.
        let host = Shown::of(&ActorPack::load(&romfs, ANY_SIGN).unwrap())
            .unwrap()
            .project;
        assert!(
            !dir.join("romfs")
                .join(model_file(&host, "Tag_Rando_000020"))
                .exists()
        );
    }
}
