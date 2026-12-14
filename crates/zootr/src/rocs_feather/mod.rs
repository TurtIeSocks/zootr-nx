//! Roc's Feather (Roc's Feather spec): with jumping shuffled, X doesn't
//! jump until Link finds it (`zootr_hook`'s `feather`). The game has no
//! feather item, so it's the Stone of Agony's pack and rows under its own
//! name, worn by Kaepora Gaebora's feather in Ship's colors (`model`).

use anyhow::{Context, Result, ensure};
use ounce_formats::{ActorPack, Byml, ModBuilder, Romfs, redraw, top_level};

use crate::copies::{self, copied};
use crate::gamedata;
use crate::key_tints::paint::{Host, Look};
use crate::known::{Name, hash, item};
use crate::standins::{Tables, clone_pack, write_clone};
use crate::text::{CopyLine, Says};

mod cell;
mod look;
mod model;
mod outline;
pub use look::FILES;
use look::{FEATHER_TEXTURE, ICON};

pub const NAME: &str = "Item_Rando_RocsFeather";
pub const FEATHER: &Name = &Name(hash(NAME));

/// The item whose pack, rows and model the copy takes: one that does
/// nothing by being owned under another name.
pub(crate) const LIKE: &Name = item::AGONY_STONE;

/// The copy's model: the Stone of Agony's, named as long, its maps made
/// flat (the feather's UVs don't fit them).
static LOOK: Look = Look {
    host: LIKE,
    material: None,
    kinds: &["Alb", "AO", "Emc", "Mtl", "Nrm", "Rgh"],
    others: &["Mt_{}_Inner_Nrm"],
    copy: "Item_Rando_Fe",
    matte: false,
    glows: false,
    flat: true,
};

fn model_name() -> String {
    LOOK.name(1)
}

fn icon_path() -> String {
    format!("{}{NAME}.bntx.zs", crate::sprites::ICONS)
}

/// The copy's icon, decoded: the feather on the Stone of Agony's canvas.
pub fn icon(romfs: &Romfs) -> Result<ounce_formats::Texture> {
    let feather = top_level(&romfs.read(FEATHER_TEXTURE)?)?;
    let mut t = top_level(&romfs.read(ICON)?)?;
    model::icon(&feather, &mut t);
    Ok(t)
}

/// The label naming Roc's Feather: its pack lives only in the seed, and
/// it answers to its own name.
pub fn name_label(item: &str) -> Option<String> {
    (item == NAME).then(|| copies::label(NAME))
}

/// Roc's Feather's pack, if `item` is it, built as [`write`] writes it.
pub fn copy_pack(romfs: &Romfs, item: &str) -> Result<Option<ActorPack>> {
    if item != NAME {
        return Ok(None);
    }
    let template = ActorPack::load(romfs, LIKE)?;
    clone_pack(&template, NAME, copied(&template, NAME, &model_name())?).map(Some)
}

/// Its `IsGet` and pouch count, as the Stone of Agony's.
pub fn game_data(root: &mut Byml) -> Result<()> {
    gamedata::copy_item(root, LIKE.get(), NAME)
}

/// [`crate::magic::meter::copied_from`]'s, for Roc's Feather.
pub fn copied_from(hash: u32) -> Option<u32> {
    gamedata::is_get_copied_from(hash, NAME, LIKE.get())
}

/// Its rows: the Stone of Agony's, under its own name. The pouch row drops
/// the Stone's deal, which had the Equipment page show the feather's cell
/// only while Link held the Stone, and what the Stone wears: equipping
/// the feather put the Stone on Link's head.
pub fn rows(tables: &mut Tables) -> Result<()> {
    tables.copy_item(NAME, LIKE)?;
    tables.name_itself(NAME)?;
    let plain = tables.plain_deal(&[NAME.to_owned()])?;
    ensure!(plain == 1, "{plain} feather pouch rows");
    tables.wear_nothing(NAME)?;
    tables.show(NAME, LIKE, &model_name())
}

/// Its model, icon, pack, rows and pause menu cell. Every seed has it, as the Bronze
/// Scale, so starting with it works either way.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder, tables: &mut Tables) -> Result<()> {
    let host = Host::read(romfs, &LOOK)?;
    let mesh = mesh(romfs, &host)?;
    let feather = top_level(&romfs.read(FEATHER_TEXTURE)?)?;
    let albedo = |rgba: &mut [u8]| {
        let (w, h) = host.albedo_size();
        rgba.copy_from_slice(&model::albedo(&feather, w, h));
    };
    let name = model_name();
    host.write_with(builder, &name, &mesh, &albedo, false)?;
    let template = ActorPack::load(romfs, LIKE)?;
    write_clone(builder, &template, NAME, copied(&template, NAME, &name)?)?;
    rows(tables)?;
    cell::write(builder)?;
    let data = romfs.read(ICON)?;
    let t = icon(romfs)?;
    builder
        .add(&icon_path(), &redraw(&data, &t.rgba, |_, _| false)?, ICON)
        .context("Roc's Feather's icon")
}

/// Its model's name and mesh, as [`write`] writes it: the feather, not
/// the Stone of Agony it's painted over, so `probe heights` measures it.
pub fn own_model(romfs: &Romfs) -> Result<(String, Vec<u8>)> {
    Ok((model_name(), mesh(romfs, &Host::read(romfs, &LOOK)?)?))
}

fn mesh(romfs: &Romfs, host: &Host) -> Result<Vec<u8>> {
    let feather = top_level(&romfs.read(FEATHER_TEXTURE)?)?;
    model::mesh(&feather, &host.model)
}

/// Its pause menu caption, which the Stone of Agony's would get wrong.
/// Its name and get lines are `starter_bags`' `GET_TEXT`.
pub fn text() -> CopyLine {
    CopyLine {
        label: format!("{NAME}_Caption"),
        sources: vec![format!("{LIKE}_Caption")],
        says: Says::Text("A feather from a great bird. Press X to jump.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::copies::MADE;

    /// The Stone's deal on the feather's pouch row made the Equipment page
    /// show the feather's cell only while Link held the Stone.
    #[test]
    fn the_feather_s_pouch_row_keeps_no_deal_of_the_stone_s() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut tables = Tables::load(&romfs).unwrap();
        rows(&mut tables).unwrap();
        let row = crate::standins::row(&tables.pouch, NAME).unwrap();
        let deal = row.get(crate::known::field::POUCH_SPECIAL_DEAL.get());
        let deal = deal.unwrap().as_string().unwrap();
        assert_eq!(deal, crate::standins::PLAIN_DEAL);
    }

    /// Equipping the feather put the Stone of Agony on Link's head.
    #[test]
    fn the_feather_wears_nothing_of_the_stone_s() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut tables = Tables::load(&romfs).unwrap();
        let stone = crate::standins::row(&tables.pouch, LIKE.get()).unwrap();
        use crate::known::field::{ACTION_GUIDE_TYPE, ADULT_EQUIPMENT, CHILD_EQUIPMENT};
        let worn = [ACTION_GUIDE_TYPE, ADULT_EQUIPMENT, CHILD_EQUIPMENT];
        assert!(worn.iter().all(|k| stone.get(k.get()).is_some()));
        rows(&mut tables).unwrap();
        let row = crate::standins::row(&tables.pouch, NAME).unwrap();
        assert!(worn.iter().all(|k| row.get(k.get()).is_none()));
    }

    #[test]
    fn the_extracted_files_are_the_look() {
        needs_names!();
        let mut files: Vec<_> = LOOK.files().collect();
        files.push(ICON.into());
        assert_eq!(files, FILES[..files.len()]);
    }

    #[test]
    fn it_is_ours_and_its_model_as_long_as_the_stones() {
        needs_names!();
        assert!(NAME.starts_with(MADE));
        assert_eq!(model_name().len(), LIKE.get().len());
    }

    /// The model holds the feather's outline on both faces, in the frame's
    /// place, and
    /// the icon shows the feather in its colors on a clear canvas.
    #[test]
    fn the_feather_takes_the_stones_place() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let host = romfs.read(FILES[0]).unwrap();
        let feather = top_level(&romfs.read(FEATHER_TEXTURE).unwrap()).unwrap();
        let built = model::mesh(&feather, &host).unwrap();
        let lods = ounce_formats::skinned_lods(&built, look::FRAME).unwrap();
        // The feather's outline, on each face.
        let n = lods[0].vertices.len();
        assert!(n.is_multiple_of(2) && n > 200, "{n} vertices");
        let ys = lods[0].vertices.iter().map(|v| v.position[1]);
        let (lo, hi) = ys.fold((f32::MAX, f32::MIN), |(l, h), y| (l.min(y), h.max(y)));
        assert!((hi - lo - model::HEIGHT).abs() < 1e-3, "{lo}..{hi}");
        let t = icon(&romfs).unwrap();
        let clear = t.rgba.chunks(4).filter(|px| px[3] == 0).count();
        let violet = (t.rgba.chunks(4))
            .filter(|px| px[3] > 128 && px[2] > px[1])
            .count();
        // Shown texels are the feather's colors: no black rim, no white.
        let shown = || t.rgba.chunks(4).filter(|px| px[3] > 0);
        let dark = shown().filter(|px| px[..3].iter().all(|&c| c < 30)).count();
        let white = shown()
            .filter(|px| px[..3].iter().all(|&c| c > 240))
            .count();
        assert!(clear > t.rgba.len() / 4 / 2, "a clear canvas");
        assert!(violet > 0, "no violet");
        assert_eq!((dark, white), (0, 0), "dark and white texels shown");
    }
}
