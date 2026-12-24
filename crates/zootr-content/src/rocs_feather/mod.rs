//! Roc's Feather (Roc's Feather spec): with jumping shuffled, X doesn't
//! jump until Link finds it (`zootr_hook`'s `feather`). The game has no
//! feather item, so it's the Stone of Agony's pack and rows under its own
//! name, worn by Kaepora Gaebora's feather in Ship's colors (`model`).

use anyhow::{Context, Result};
use ounce_formats::{Byml, Texture, redraw, top_level};
use ounce_romfs::{ActorPack, ModBuilder, Romfs};

use crate::actors::{Tables, clone_pack, write_clone};
use crate::copies::copied;
use crate::gamedata;
use crate::known::{ItemName, item, ours};
use crate::made::Made;
use crate::paint::{Host, Look};
use crate::text::{CopyLine, Says};

mod cell;
mod look;
mod model;
mod outline;
use look::{FEATHER_TEXTURE, ICON};

pub const FEATHER: &ItemName = ours::name::ROCS_FEATHER;

/// The item whose pack, rows and model the copy takes: one that does
/// nothing by being owned under another name.
pub(crate) const LIKE: &ItemName = item::AGONY_STONE;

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
    shine: None,
};

fn model_name() -> String {
    LOOK.name(1)
}

fn icon_path() -> String {
    crate::paths::icon_path(FEATHER)
}

/// The feather's texture, decoded.
fn feather(romfs: &Romfs) -> Result<Texture> {
    top_level(&romfs.read(FEATHER_TEXTURE)?)
}

/// The copy's icon, decoded: `feather` on the canvas of the Stone of
/// Agony's icon, whose file is `data`.
fn icon(feather: &Texture, data: &[u8]) -> Result<Texture> {
    let mut t = top_level(data)?;
    model::icon(feather, &mut t);
    Ok(t)
}

/// Roc's Feather's pack, if `item` is it, built as [`write`] writes it.
fn copy_pack(romfs: &Romfs, item: &ItemName) -> Result<Option<ActorPack>> {
    if item != FEATHER {
        return Ok(None);
    }
    let template = ActorPack::load(romfs, LIKE)?;
    clone_pack(
        &template,
        FEATHER,
        copied(&template, FEATHER, &model_name())?,
    )
    .map(Some)
}

/// Its `IsGet` and pouch count, as the Stone of Agony's.
fn game_data(root: &mut Byml) -> Result<()> {
    gamedata::copy_item(root, LIKE, FEATHER)
}

/// Its rows: the Stone of Agony's, under its own name. The pouch row drops
/// the Stone's deal, which had the Equipment page show the feather's cell
/// only while Link held the Stone, and what the Stone wears: equipping
/// the feather put the Stone on Link's head.
fn rows(tables: &mut Tables) -> Result<()> {
    tables.copy_item(FEATHER, LIKE)?;
    tables.name_itself(FEATHER)?;
    tables.plain_deal(&[*FEATHER])?;
    tables.wear_nothing(FEATHER)?;
    tables.show(FEATHER, LIKE, &model_name())
}

/// Its model, icon, pack, rows and pause menu cell. Every seed has it, as the Bronze
/// Scale, so starting with it works either way.
fn write(romfs: &Romfs, builder: &mut ModBuilder, tables: &mut Tables) -> Result<()> {
    let host = Host::read(romfs, &LOOK)?;
    let feather = feather(romfs)?;
    let mesh = model::mesh(&feather, &host.model)?;
    let albedo = |rgba: &mut [u8]| {
        let (w, h) = host.albedo_size();
        rgba.copy_from_slice(&model::albedo(&feather, w, h));
    };
    let name = model_name();
    host.write_with(builder, &name, &mesh, &albedo, None)?;
    let template = ActorPack::load(romfs, LIKE)?;
    write_clone(
        builder,
        &template,
        FEATHER,
        copied(&template, FEATHER, &name)?,
    )?;
    rows(tables)?;
    cell::write(builder)?;
    let data = romfs.read(ICON)?;
    let t = icon(&feather, &data)?;
    builder
        .add(&icon_path(), &redraw(&data, &t.rgba, |_, _| false)?, ICON)
        .context("Roc's Feather's icon")
}

/// Its model's name and mesh, as [`write`] writes it: the feather, not
/// the Stone of Agony it's painted over, so `probe heights` measures it.
fn own_model(romfs: &Romfs) -> Result<(String, Vec<u8>)> {
    let host = Host::read(romfs, &LOOK)?;
    let mesh = model::mesh(&feather(romfs)?, &host.model)?;
    Ok((model_name(), mesh))
}

/// Its pause menu caption, which the Stone of Agony's would get wrong.
/// Its name and get lines are `starter_bags`' `GET_TEXT`.
pub fn text() -> CopyLine {
    CopyLine {
        label: format!("{FEATHER}_Caption"),
        sources: vec![format!("{LIKE}_Caption")],
        says: Says::Text("Lets you jump over small walls or gaps.".into()),
    }
}

/// Roc's Feather, in every seed as the Power Bracelet is.
pub static OURS: Made = Made {
    items: || vec![*FEATHER],
    in_seed: |_, _| vec![*FEATHER],
    pack: |romfs, item, _| copy_pack(romfs, item),
    write: |romfs, builder, tables, _| write(romfs, builder, tables),
    game_data: Some(|root, _| game_data(root)),
    captions: None,
    icon: Some(|romfs, _| icon(&feather(romfs)?, &romfs.read(ICON)?)),
    models: Some(|romfs| Ok(vec![own_model(romfs)?])),
    looks: &[],
};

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
        let row = crate::actors::row(&tables.pouch, FEATHER).unwrap();
        let deal = row.get(crate::known::field::POUCH_SPECIAL_DEAL.get());
        let deal = deal.unwrap().as_string().unwrap();
        assert_eq!(deal, crate::actors::PLAIN_DEAL);
    }

    /// Equipping the feather put the Stone of Agony on Link's head.
    #[test]
    fn the_feather_wears_nothing_of_the_stone_s() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut tables = Tables::load(&romfs).unwrap();
        let stone = crate::actors::row(&tables.pouch, LIKE.get()).unwrap();
        use crate::known::field::{ACTION_GUIDE_TYPE, ADULT_EQUIPMENT, CHILD_EQUIPMENT};
        let worn = [ACTION_GUIDE_TYPE, ADULT_EQUIPMENT, CHILD_EQUIPMENT];
        assert!(worn.iter().all(|k| stone.contains_key(k.get())));
        rows(&mut tables).unwrap();
        let row = crate::actors::row(&tables.pouch, FEATHER).unwrap();
        assert!(worn.iter().all(|k| !row.contains_key(k.get())));
    }

    #[test]
    fn it_is_ours_and_its_model_as_long_as_the_stones() {
        needs_names!();
        assert!(FEATHER.starts_with(MADE));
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
        let host = romfs.read(&crate::paths::model_path(LIKE)).unwrap();
        let feather = top_level(&romfs.read(FEATHER_TEXTURE).unwrap()).unwrap();
        let built = model::mesh(&feather, &host).unwrap();
        let lods = ounce_formats::skinned_lods(&built, look::FRAME).unwrap();
        // The feather's outline, on each face.
        let n = lods[0].vertices.len();
        assert!(n.is_multiple_of(2) && n > 200, "{n} vertices");
        let ys = lods[0].vertices.iter().map(|v| v.position[1]);
        let (lo, hi) = ys.fold((f32::MAX, f32::MIN), |(l, h), y| (l.min(y), h.max(y)));
        assert!((hi - lo - model::HEIGHT).abs() < 1e-3, "{lo}..{hi}");
        let t = icon(&feather, &romfs.read(ICON).unwrap()).unwrap();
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
