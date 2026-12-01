//! Roc's Feather (Roc's Feather spec): with jumping shuffled, X doesn't
//! jump until Link finds it (`zootr_hook`'s `feather`). The game has no
//! feather item, so it's the Stone of Agony's pack and rows under its own
//! name, worn by the Graveyard house's quill in Ship's colors (`model`).

use anyhow::{Context, Result};
use ounce_formats::{ActorPack, Byml, ModBuilder, Romfs, redraw, top_level};

use crate::copies::{self, copied};
use crate::gamedata;
use crate::key_tints::paint::{Host, Look};
use crate::known::{Name, hash, item};
use crate::standins::{Tables, clone_pack, write_clone};
use crate::text::{CopyLine, Says};

mod look;
mod model;
mod outline;
pub use look::FILES;
use look::{ICON, QUILL_MODEL, QUILL_TEXTURE};

pub const NAME: &str = "Item_Rando_RocsFeather";
pub const FEATHER: &Name = &Name(hash(NAME));

/// The item whose pack, rows and model the copy takes: one that does
/// nothing by being owned under another name.
pub(crate) const LIKE: &Name = item::AGONY_STONE;

/// The copy's model: the Stone of Agony's, named as long, its maps made
/// flat (the quill's UVs don't fit them).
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

/// The copy's icon, decoded: the quill on the Stone of Agony's canvas.
pub fn icon(romfs: &Romfs) -> Result<ounce_formats::Texture> {
    let quill = top_level(&romfs.read(QUILL_TEXTURE)?)?;
    let mut t = top_level(&romfs.read(ICON)?)?;
    model::icon(&quill, &mut t);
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

/// Its rows: the Stone of Agony's, under its own name.
pub fn rows(tables: &mut Tables) -> Result<()> {
    tables.copy_item(NAME, LIKE)?;
    tables.name_itself(NAME)?;
    tables.show(NAME, LIKE, &model_name())
}

/// Its model, icon, pack and rows. Every seed has it, as the Bronze
/// Scale, so starting with it works either way.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder, tables: &mut Tables) -> Result<()> {
    let host = Host::read(romfs, &LOOK)?;
    let quill = top_level(&romfs.read(QUILL_TEXTURE)?)?;
    let mesh = model::mesh(&romfs.read(QUILL_MODEL)?, &quill, &host.model)?;
    let albedo = |rgba: &mut [u8]| {
        let (w, h) = host.albedo_size();
        rgba.copy_from_slice(&model::albedo(&quill, w, h));
    };
    let name = model_name();
    host.write_with(builder, &name, &mesh, &albedo, false)?;
    let template = ActorPack::load(romfs, LIKE)?;
    write_clone(builder, &template, NAME, copied(&template, NAME, &name)?)?;
    rows(tables)?;
    let data = romfs.read(ICON)?;
    let t = icon(romfs)?;
    builder
        .add(&icon_path(), &redraw(&data, &t.rgba, |_, _| false)?, ICON)
        .context("Roc's Feather's icon")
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
    fn the_quill_takes_the_stones_place() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let host = romfs.read(FILES[0]).unwrap();
        let quill = top_level(&romfs.read(QUILL_TEXTURE).unwrap()).unwrap();
        let card = romfs.read(QUILL_MODEL).unwrap();
        let built = model::mesh(&card, &quill, &host).unwrap();
        let lods = ounce_formats::skinned_lods(&built, look::FRAME).unwrap();
        // The feather's outline, not the card's 12 vertices, on each face.
        let n = lods[0].vertices.len();
        assert!(n.is_multiple_of(2) && n > 200, "{n} vertices");
        let ys = lods[0].vertices.iter().map(|v| v.position[1]);
        let (lo, hi) = ys.fold((f32::MAX, f32::MIN), |(l, h), y| (l.min(y), h.max(y)));
        assert!((hi - lo - 0.3).abs() < 1e-3, "{lo}..{hi}");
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
