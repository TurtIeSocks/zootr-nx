//! The Magic Meter: an item of our own that turns the meter on and does
//! nothing else, for seeds where the magic items don't. It's Doubled
//! Magic's pack and rows with the single meter, painted meter green.

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, Fields, redraw, top_level};
use ounce_romfs::{ActorPack, ModBuilder, Romfs};

use crate::actors::{PLAIN_DEAL, Tables, clone_pack, write_clone};
use crate::copies::copied;
use crate::gamedata;
use crate::known::{ItemName, field, item, ours};
use crate::made::Made;
use crate::paint::{self, Band, Host, Hues, Look};

use super::SIZE;
use super::look::ICON;

pub const NAME: &str = ours::MAGIC_METER;
pub const METER: &ItemName = ours::name::MAGIC_METER;

/// The item it's copied from, whose model and icon it wears.
pub const LIKE: &ItemName = item::FAIRY_BLESS_MP_DOUBLE;
/// The single meter's size, in the row's units (tenths of the saved max).
const SINGLE: i32 = 24;

/// The copy's model: Doubled Magic's, named as long.
pub(crate) static LOOK: Look = Look {
    host: LIKE,
    material: None,
    kinds: &["Alb", "AO", "Mtl", "Nrm", "Rgh", "Thc", "Trs"],
    others: &[],
    copy: "Item_Rando_MagicMeter_",
    matte: true,
    glows: false,
    flat: false,
    shine: None,
};

/// The gold and bark of the sigil and wreath, as hues. The leaves are
/// green already and keep theirs.
const GOLD: Hues = (10.0 / 360.0, 65.0 / 360.0);
/// The magic meter's green, as hue, saturation and value. Saturated: the
/// sigil is metal, so its color reaches the eye as reflected light, and
/// the gold's own pale saturation read as gold under a chest's beam (live).
const GREEN: (f32, f32, f32) = (125.0 / 360.0, 0.85, 0.7);

/// `rgba`'s gold moved to the meter's green, its grain kept.
pub fn paint(rgba: &mut [u8]) {
    paint::shift(
        rgba,
        &[Band {
            part: GOLD.into(),
            to: GREEN,
        }],
    );
}

/// The copy's icon, decoded: Doubled Magic's painted green.
fn icon(romfs: &Romfs) -> Result<ounce_formats::Texture> {
    painted(&romfs.read(ICON)?)
}

/// Doubled Magic's icon file `data`, decoded and painted green.
fn painted(data: &[u8]) -> Result<ounce_formats::Texture> {
    let mut t = top_level(data)?;
    paint(&mut t.rgba);
    Ok(t)
}

fn icon_path() -> String {
    ICON.replace(LIKE.get(), NAME)
}

fn model() -> String {
    LOOK.name(1)
}

/// The Magic Meter's pack, if `item` is it, built as [`write`] writes it.
fn copy_pack(romfs: &Romfs, item: &ItemName) -> Result<Option<ActorPack>> {
    if item != NAME {
        return Ok(None);
    }
    let template = ActorPack::load(romfs, LIKE)?;
    clone_pack(&template, NAME, copied(&template, NAME, &model())?).map(Some)
}

/// Its `IsGet` and pouch count, as Doubled Magic's.
fn game_data(root: &mut Byml) -> Result<()> {
    gamedata::copy_item(root, LIKE.get(), NAME)
}

/// Its model, icon, pack and rows. Its pouch row is Doubled Magic's with
/// the single meter and a plain deal: the deal is what makes a gift a
/// gift (Improved Spin's wave rides on its own).
pub fn write(romfs: &Romfs, builder: &mut ModBuilder, tables: &mut Tables) -> Result<()> {
    let model = Host::read(romfs, &LOOK)?.paint_with(builder, 1, &paint)?;
    let template = ActorPack::load(romfs, LIKE)?;
    write_clone(builder, &template, NAME, copied(&template, NAME, &model)?)?;
    tables.copy_item(NAME, LIKE)?;
    tables.name_itself(NAME)?;
    tables.show(NAME, LIKE, &model)?;
    let rows = tables.edit_pouch(|row| {
        if row.text(crate::rsdb::ROW_ID) != Some(NAME) {
            return false;
        }
        row.insert(SIZE.into(), Byml::I32(SINGLE));
        row.insert(field::POUCH_SPECIAL_DEAL.get().into(), PLAIN_DEAL.into());
        true
    })?;
    ensure!(rows == 1, "{rows} Magic Meter rows");
    let data = romfs.read(ICON)?;
    let t = painted(&data)?;
    builder
        .add(&icon_path(), &redraw(&data, &t.rgba, |_, _| false)?, ICON)
        .context("the Magic Meter's icon")
}

/// The Magic Meter, in every seed as the Power Bracelet is: starting with it
/// works with magic apart or not.
pub static OURS: Made = Made {
    names: || vec![NAME],
    in_seed: |_, _| vec![NAME],
    pack: |romfs, item, _| copy_pack(romfs, item),
    write: |romfs, builder, tables, _| write(romfs, builder, tables),
    game_data: Some(|root, _| game_data(root)),
    captions: None,
    icon: Some(|romfs, _| icon(romfs)),
    models: None,
    looks: &[(&LOOK, None)],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::copies::MADE;

    #[test]
    fn it_is_ours_and_its_model_as_long_as_doubled_magics() {
        needs_names!();
        assert!(NAME.starts_with(MADE));
        assert_eq!(model().len(), LIKE.get().len());
    }

    /// The copy is matte, so the green shows instead of the room it
    /// would reflect, and the host keeps its metal.
    #[test]
    fn the_copy_has_no_metal() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-meter");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        write(&romfs, &mut builder, &mut tables).unwrap();
        builder.finish().unwrap();
        let metal = |data: &[u8]| {
            let t = top_level(data).unwrap();
            t.rgba.chunks(4).map(|px| px[0]).max().unwrap()
        };
        let host = &LOOK.files().nth(3).unwrap();
        let copy = host.replace(LIKE.get(), &model());
        let written = crate::game::read_built(&romfs, &dir, &copy);
        assert_eq!(metal(&written), 0);
        assert!(metal(&romfs.read(host).unwrap()) > 0);
    }

    /// The sigil's and wreath's gold turns green, in the model and icon.
    #[test]
    fn the_gold_turns_green() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        // The albedo, after the model.
        let mut rgba = top_level(&romfs.read(&LOOK.files().nth(1).unwrap()).unwrap())
            .unwrap()
            .rgba;
        assert!(paint::mean(&rgba, GOLD).is_some());
        paint(&mut rgba);
        assert!(paint::mean(&rgba, GOLD).is_none(), "gold left");
        let green = (GREEN.0 - 0.05, GREEN.0 + 0.05);
        let (_, s, _) = paint::mean(&rgba, green).unwrap();
        assert!(s > 0.7, "a pale green, {s}");
        let icon = icon(&romfs).unwrap();
        assert!(
            paint::mean(&icon.rgba, GOLD).is_none(),
            "the icon kept gold"
        );
    }
}
