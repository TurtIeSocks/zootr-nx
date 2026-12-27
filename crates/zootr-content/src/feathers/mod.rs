//! The Progressive Feather (`2026-12-26-progressive-feather-design.md`):
//! with jumping shuffled, Link's jump, backflip, side hop and jump attack
//! wait for Kokiri's Feather, and Roc's Feather, its second stage, adds a
//! jump in midair (`zootr_hook`'s `feather`). The game has no feather item,
//! so each is the Stone of Agony's pack and rows under its own name.
//! Kokiri's is drawn as the feather on Link's cap (`kokiris`), Roc's as
//! Kaepora Gaebora's in Ship's colors (`rocs`).

use anyhow::{Context, Result};
use ounce_formats::{Byml, Texture, cutout, top_level};
use ounce_romfs::{ActorPack, ModBuilder, Romfs};

use crate::actors::{Tables, clone_pack, write_clone};
use crate::copies::copied;
use crate::gamedata;
use crate::known::{ItemName, actor, item, ours};
use crate::made::{Made, caption, own_rows, write_icon};
use crate::paint::{ALBEDO, Host, Look};
use crate::paths::model_file;
use crate::text::CopyLine;

pub(crate) mod cell;
pub mod flip;
mod kokiris;
mod look;
mod outline;
mod rocs;
mod sheet;
pub mod worn;
use look::{ADULT_CAP, CAP_MATERIAL, FEATHER_TEXTURE, ICON};
use sheet::Sheet;

pub const KOKIRIS: &ItemName = ours::name::KOKIRIS_FEATHER;
pub const ROCS: &ItemName = ours::name::ROCS_FEATHER;

/// The item whose pack, rows and model each copy takes: one that does
/// nothing by being owned under another name.
pub(crate) const LIKE: &ItemName = item::AGONY_STONE;

/// The copies' model: the Stone of Agony's, named as long, its maps made
/// flat (a feather's UVs don't fit them).
static LOOK: Look = Look {
    host: LIKE,
    material: None,
    kinds: &["Alb", "AO", "Emc", "Mtl", "Nrm", "Rgh"],
    others: &["Mt_{}_Inner_Nrm"],
    copy: "Item_Rando_Fe",
    matte: false,
    glows: false,
    flat: true,
    shine: None,
};

/// A stage of the line.
struct Stage {
    item: &'static ItemName,
    /// Its copy's number in [`LOOK`].
    copy: usize,
    /// Its pause menu caption, which the Stone of Agony's would get wrong.
    says: &'static str,
    draw: fn(&Romfs) -> Result<Drawn>,
}

/// What a stage is drawn from.
struct Drawn {
    /// Its texture, decoded.
    texture: Texture,
    sheet: Sheet,
    albedo: fn(&Texture, width: usize, height: usize) -> Vec<u8>,
    icon: fn(&Sheet, &Texture, canvas: &mut Texture),
}

/// Both, in the order Link gets them.
static STAGES: [Stage; 2] = [
    Stage {
        item: KOKIRIS,
        copy: 2,
        says: "Lets you jump, flip and hop.",
        draw: |romfs| {
            let link = actor::PLAYER_ADULT;
            let name = format!("{CAP_MATERIAL}_{link}_{ALBEDO}");
            let texture = cutout(&romfs.read(&crate::textures::path(&name))?)?;
            let body = romfs.read(&model_file(link, link))?;
            Ok(Drawn {
                sheet: kokiris::sheet(&body, ADULT_CAP, &texture)?,
                texture,
                albedo: kokiris::albedo,
                icon: kokiris::icon,
            })
        },
    },
    Stage {
        item: ROCS,
        copy: 1,
        says: "Lets you jump again in midair.",
        draw: |romfs| {
            let texture = kaepora(romfs)?;
            Ok(Drawn {
                sheet: rocs::sheet(&texture)?,
                texture,
                albedo: rocs::albedo,
                icon: |_, texture, canvas| rocs::icon(texture, canvas),
            })
        },
    },
];

/// Kaepora Gaebora's feather, decoded.
fn kaepora(romfs: &Romfs) -> Result<Texture> {
    top_level(&romfs.read(FEATHER_TEXTURE)?)
}

impl Stage {
    fn of(item: &ItemName) -> Option<&'static Stage> {
        STAGES.iter().find(|s| s.item == item)
    }

    fn model_name(&self) -> String {
        LOOK.name(self.copy)
    }

    /// Its rows: the Stone of Agony's, under its own name. The pouch row
    /// drops the Stone's deal, which had the Equipment page show the
    /// feather's cell only while Link held the Stone, and what the Stone
    /// wears: equipping the feather put the Stone on Link's head.
    fn rows(&self, tables: &mut Tables) -> Result<()> {
        own_rows(tables, self.item, LIKE, &self.model_name())?;
        tables.plain_deal(&[*self.item])?;
        tables.wear_nothing(self.item)
    }

    /// Its model, icon, pack and rows.
    fn write(
        &self,
        romfs: &Romfs,
        builder: &mut ModBuilder,
        tables: &mut Tables,
        host: &Host,
    ) -> Result<()> {
        let drawn = (self.draw)(romfs)?;
        let mesh = drawn.sheet.in_stone(&host.model)?;
        let (w, h) = host.albedo_size();
        let albedo = (drawn.albedo)(&drawn.texture, w, h);
        let name = self.model_name();
        let paint = |rgba: &mut [u8]| rgba.copy_from_slice(&albedo);
        host.write_with(builder, &name, &mesh, &paint, None)?;
        let template = ActorPack::load(romfs, LIKE)?;
        let files = copied(&template, self.item, &name)?;
        write_clone(builder, &template, self.item, files)?;
        self.rows(tables)?;
        write_icon(romfs, builder, self.item, ICON, |data| drawn.icon(data))
    }
}

impl Drawn {
    /// Its icon, decoded: on the canvas of the Stone of Agony's, whose
    /// file is `data`.
    fn icon(&self, data: &[u8]) -> Result<Texture> {
        let mut canvas = top_level(data)?;
        (self.icon)(&self.sheet, &self.texture, &mut canvas);
        Ok(canvas)
    }
}

/// A stage's pack, if `item` is one, built as [`write()`] writes it.
fn copy_pack(romfs: &Romfs, item: &ItemName) -> Result<Option<ActorPack>> {
    let Some(stage) = Stage::of(item) else {
        return Ok(None);
    };
    let template = ActorPack::load(romfs, LIKE)?;
    let files = copied(&template, stage.item, &stage.model_name())?;
    clone_pack(&template, stage.item, files).map(Some)
}

/// Each one's `IsGet` and pouch count, as the Stone of Agony's.
fn game_data(root: &mut Byml, items: &[ItemName]) -> Result<()> {
    (items.iter()).try_for_each(|item| gamedata::copy_item(root, LIKE, item))
}

/// Both stages and their pause menu cell. Every seed has them, as the
/// Bronze Scale, so starting with one works either way.
fn write(romfs: &Romfs, builder: &mut ModBuilder, tables: &mut Tables) -> Result<()> {
    let host = Host::read(romfs, &LOOK)?;
    for stage in &STAGES {
        (stage.write(romfs, builder, tables, &host)).with_context(|| stage.item.to_string())?;
    }
    cell::write(builder)
}

/// Each model's name and mesh, as [`write()`] writes it: the feather, not
/// the Stone of Agony it's painted over, so `probe heights` measures it.
fn models(romfs: &Romfs) -> Result<Vec<(String, Vec<u8>)>> {
    let host = Host::read(romfs, &LOOK)?;
    let model = |stage: &Stage| {
        let mesh = (stage.draw)(romfs)?.sheet.in_stone(&host.model)?;
        Ok((stage.model_name(), mesh))
    };
    STAGES.iter().map(model).collect()
}

fn icon(romfs: &Romfs, item: &ItemName) -> Result<Texture> {
    let stage = Stage::of(item).with_context(|| format!("{item} is no feather"))?;
    (stage.draw)(romfs)?.icon(&romfs.read(ICON)?)
}

/// Their pause menu captions. Their names and get lines are
/// `starter_bags`' `GET_TEXT`.
pub fn text() -> [CopyLine; 2] {
    STAGES.each_ref().map(|s| caption(s.item, LIKE, s.says))
}

/// The feathers, in every seed as the Power Bracelet is.
pub static OURS: Made = Made {
    items: || STAGES.iter().map(|s| *s.item).collect(),
    in_seed: |_, _| STAGES.iter().map(|s| *s.item).collect(),
    pack: |romfs, item, _| copy_pack(romfs, item),
    write: |romfs, builder, tables, _| write(romfs, builder, tables),
    game_data: Some(game_data),
    captions: None,
    icon: Some(icon),
    models: Some(models),
    looks: &[],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::copies::MADE;

    /// The Stone's deal on the feather's pouch row made the Equipment page
    /// show the feather's cell only while Link held the Stone.
    #[test]
    fn a_feather_s_pouch_row_keeps_no_deal_of_the_stone_s() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut tables = Tables::load(&romfs).unwrap();
        for stage in &STAGES {
            stage.rows(&mut tables).unwrap();
            let row = crate::actors::row(&tables.pouch, stage.item).unwrap();
            let deal = row.get(crate::known::field::POUCH_SPECIAL_DEAL.get());
            let deal = deal.unwrap().as_string().unwrap();
            assert_eq!(deal, crate::actors::PLAIN_DEAL);
        }
    }

    /// Equipping the feather put the Stone of Agony on Link's head.
    #[test]
    fn a_feather_wears_nothing_of_the_stone_s() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut tables = Tables::load(&romfs).unwrap();
        let stone = crate::actors::row(&tables.pouch, LIKE.get()).unwrap();
        use crate::known::field::{ACTION_GUIDE_TYPE, ADULT_EQUIPMENT, CHILD_EQUIPMENT};
        let worn = [ACTION_GUIDE_TYPE, ADULT_EQUIPMENT, CHILD_EQUIPMENT];
        assert!(worn.iter().all(|k| stone.contains_key(k.get())));
        for stage in &STAGES {
            stage.rows(&mut tables).unwrap();
            let row = crate::actors::row(&tables.pouch, stage.item).unwrap();
            assert!(worn.iter().all(|k| !row.contains_key(k.get())));
        }
    }

    #[test]
    fn each_is_ours_and_its_model_as_long_as_the_stones() {
        needs_names!();
        for stage in &STAGES {
            assert!(stage.item.starts_with(MADE));
            assert_eq!(stage.model_name().len(), LIKE.get().len());
        }
    }

    /// The hook knows them by the same names.
    #[test]
    fn the_hook_wears_these() {
        let hook = zootr_hook::Feather::ALL.map(|f| f.item().to_str().unwrap());
        assert_eq!(STAGES.each_ref().map(|s| s.item.get()), hook);
    }

    #[test]
    fn the_hook_knows_link_in_the_world_and_in_the_menu() {
        needs_names!();
        use crate::known::actor;
        for (link, child) in [
            (actor::PLAYER_CHILD, true),
            (actor::POUCH_PLAYER_CHILD, true),
            (actor::PLAYER_ADULT, false),
            (actor::POUCH_PLAYER_ADULT, false),
        ] {
            let known = zootr_hook::is_child(link.get().as_bytes());
            assert_eq!(known, Some(child), "{link}");
        }
    }

    /// Each model holds the feather's outline on both faces, in the
    /// frame's place, and its icon shows it in its colors on a clear
    /// canvas.
    #[test]
    fn each_feather_takes_the_stones_place() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        // How a covered texel of each looks: brown, violet.
        let colored: [fn(&[u8]) -> bool; 2] = [|px| px[0] > px[2], |px| px[2] > px[1]];
        let models = models(&romfs).unwrap();
        for ((stage, (_, built)), colored) in STAGES.iter().zip(models).zip(colored) {
            let name = stage.item;
            let lods = ounce_formats::skinned_lods(&built, look::FRAME).unwrap();
            // The feather's outline, on each face.
            let n = lods[0].vertices.len();
            assert!(n.is_multiple_of(2) && n > 200, "{name}: {n} vertices");
            let ys = lods[0].vertices.iter().map(|v| v.position[1]);
            let (lo, hi) = ys.fold((f32::MAX, f32::MIN), |(l, h), y| (l.min(y), h.max(y)));
            assert!((hi - lo - sheet::HEIGHT).abs() < 1e-3, "{name}: {lo}..{hi}");
            let t = icon(&romfs, stage.item).unwrap();
            let clear = t.rgba.chunks(4).filter(|px| px[3] == 0).count();
            assert!(clear > t.rgba.len() / 4 / 2, "{name}: a clear canvas");
            // Shown texels are the feather's colors: no black rim, no white.
            let shown = || t.rgba.chunks(4).filter(|px| px[3] > 0);
            assert!(shown().any(|px| px[3] > 128 && colored(px)), "{name}");
            let dark = shown().filter(|px| px[..3].iter().all(|&c| c < 30)).count();
            let white = shown().filter(|px| px[..3].iter().all(|&c| c > 240));
            assert_eq!((dark, white.count()), (0, 0), "{name}: dark and white");
        }
    }
}
