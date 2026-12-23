//! The Power Bracelet (starting abilities spec): with lifting shuffled,
//! Link lifts nothing until he finds it, the strength line's new first
//! level. It's the Goron Bracelet's pack and rows in steel grey, with no
//! lift grade of its own: the hook lets a grade of `None` lift once Link
//! owns it (`zootr_hook`'s `lift_grade`), so bomb flowers still want the
//! Goron Bracelet. A bag bomb lifts without it (`lift_target`), as Ship
//! has it.

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, BymlDoc, Fields, redraw, top_level};
use ounce_romfs::{ActorPack, ModBuilder, Romfs};

use crate::actors::{
    COMPONENTS, POUCH, TABLE, Tables, clone_pack, components, doc, path_of, write_clone,
};
use crate::copies::{self, copied};
use crate::gamedata;
use crate::known::{ItemName, Name, field, item, ours};
use crate::made::Made;
use crate::paint::{self, Color, Host, Look};
use crate::text::{CopyLine, Says};

mod look;
mod push;
use look::ICON;

pub const BRACELET: &ItemName = ours::name::POWER_BRACELET;
/// Its pause menu model, the Goron Bracelet's showing the copy's.
const PREVIEW: &str = "Pouch_Rando_PowerBracelet";

/// The bracelet whose pack, rows and model the copy takes.
const LIKE: &ItemName = item::GAUNTLET_GORON;
/// The Goron Bracelet as Link owns it: its save entries and lines.
pub(crate) const WORN: &ItemName = item::ARMOR_CHILD_GAUNTLET_GORON;

/// The copy's model: the Goron Bracelet's, named as long.
pub(crate) static LOOK: Look = Look {
    host: LIKE,
    material: None,
    kinds: &["Alb", "AO", "Emc", "Mtl", "Nrm", "Rgh"],
    others: &[],
    copy: "Item_Rando_Brace_",
    matte: false,
    glows: false,
    flat: false,
    shine: None,
};

/// Steel: the albedo's brightness in a cool grey. The metal map stays, so
/// it shines as steel.
const STEEL: Color = [196, 200, 210];

/// The row and pouch fields that make the Goron Bracelet raise Link's
/// lift grade and open its bomb flower guide.
const GRADE_FIELDS: [&Name; 3] = [
    field::EXPANSION_AVILITY,
    field::LIFTABLE_GRADE,
    field::ACTION_GUIDE_TYPE,
];

/// `rgba` desaturated to steel.
pub fn paint(rgba: &mut [u8]) {
    paint::tint(rgba, STEEL);
}

/// The copy's icon, decoded: the Goron Bracelet's in steel, its red
/// emblem kept, as the model keeps it.
fn icon(romfs: &Romfs) -> Result<ounce_formats::Texture> {
    painted(&romfs.read(ICON)?)
}

fn painted(data: &[u8]) -> Result<ounce_formats::Texture> {
    let mut t = top_level(data)?;
    (t.rgba.chunks_mut(4))
        .filter(|px| !emblem(px))
        .for_each(paint);
    Ok(t)
}

/// Whether an icon texel is the Goron emblem's: a red or pink, where the
/// bracelet is gold.
fn emblem(px: &[u8]) -> bool {
    let (hue, s, _) = paint::hsv([px[0], px[1], px[2]]);
    s > 0.3 && !(0.05..0.9).contains(&hue)
}

fn icon_path() -> String {
    crate::paths::icon_path(BRACELET)
}

fn model() -> String {
    LOOK.name(1)
}

/// The copy's files: the Goron Bracelet's, as [`copied`] makes them,
/// with no GameParameterTable (its lift grade) and a pouch content with no
/// guide. It keeps the Goron Bracelet's deal (`GoronGauntlet`), which
/// puts it on a child's wrist when he gets it. The deal raises no grade:
/// that's the table's.
fn files(template: &ActorPack, model: &str) -> Result<Vec<(String, BymlDoc, String)>> {
    let mut files = copied(template, BRACELET, model)?;
    let (_, actor, _) = files.first_mut().context("no actor")?;
    let mut param = actor.root.as_map()?.clone();
    let mut refs = components(&param)?;
    ensure!(refs.remove(TABLE.get()).is_some(), "no {}", *TABLE);
    param.insert(COMPONENTS.into(), Byml::Map(refs));
    *actor = doc(param, actor);
    let pouch_at = path_of(template, POUCH)?;
    let pouch_at = crate::actors::renamed(&pouch_at, BRACELET);
    let (_, pouch, _) = (files.iter_mut())
        .find(|(at, ..)| *at == pouch_at)
        .context("no pouch content")?;
    let mut map = pouch.root.as_map()?.clone();
    map.insert(field::IS_OPEN_ACTION_GUIDE.get().into(), Byml::Bool(false));
    map.remove(field::ACTION_GUIDE_TYPE.get());
    *pouch = doc(map, pouch);
    Ok(files)
}

/// The Power Bracelet's pack, if `item` is it, built as [`write`] writes
/// it.
fn copy_pack(romfs: &Romfs, item: &ItemName) -> Result<Option<ActorPack>> {
    if item != BRACELET {
        return Ok(None);
    }
    let template = ActorPack::load(romfs, LIKE)?;
    clone_pack(&template, BRACELET, files(&template, &model())?).map(Some)
}

/// Its `IsGet` and pouch count, as the Goron Bracelet's.
fn game_data(root: &mut Byml) -> Result<()> {
    gamedata::copy_item(root, WORN, BRACELET)
}

/// Its rows: the Goron Bracelet's, deal and all, with no lift grade.
fn rows(tables: &mut Tables) -> Result<()> {
    tables.copy_item(BRACELET, LIKE)?;
    tables.name_itself(BRACELET)?;
    tables.show(BRACELET, LIKE, &model())?;
    let rows = tables.edit_pouch(|row| {
        let id = row.text(crate::rsdb::ROW_ID);
        if id != Some(BRACELET.get()) {
            return false;
        }
        for f in GRADE_FIELDS {
            row.remove(f.get());
        }
        true
    })?;
    ensure!(rows == 1, "{rows} Power Bracelet rows");
    Ok(())
}

/// The pause menu's table at `bytes` with the copy's row after the Goron
/// Bracelet's, both open to either age. A slot shows the first actor it
/// lists that Link owns and his age can use, else the last he owns
/// (`0xa6ef20`): the game lists its gauntlets strongest first, and with
/// the bracelets the child's alone, an adult holding both saw the Power
/// Bracelet. Either Link lifts with either one, as logic has it.
fn menu_row(bytes: &[u8]) -> Result<Vec<u8>> {
    let bytes = copies::with_menu_row(bytes, WORN.get(), BRACELET, true, Some(PREVIEW))?;
    let mut doc = BymlDoc::parse(&bytes)?;
    for row in crate::ageless::rows(&mut doc.root)? {
        if [WORN.get(), BRACELET].contains(&crate::copies::row_name(row).unwrap_or_default()) {
            crate::ageless::open(row);
        }
    }
    Ok(doc.to_binary())
}

/// Its model, icon, pack and rows, its row in the pause menu's strength
/// slot, and the block pushes it gates. Every seed has it, as the Magic
/// Meter, so starting with it works either way.
fn write(romfs: &Romfs, builder: &mut ModBuilder, tables: &mut Tables) -> Result<()> {
    let model = Host::read(romfs, &LOOK)?.paint_with(builder, 1, &paint)?;
    let template = ActorPack::load(romfs, LIKE)?;
    write_clone(builder, &template, BRACELET, files(&template, &model)?)?;
    rows(tables)?;
    let table = builder.read(crate::game::POUCH_TABLE)?;
    let table = menu_row(&table)?;
    builder.write(crate::game::POUCH_TABLE, &table)?;
    let like = item::POUCH_GAUNTLET_GORON;
    copies::write_preview(romfs, builder, tables, like, PREVIEW, &model)?;
    let data = romfs.read(ICON)?;
    let t = painted(&data)?;
    builder
        .add(&icon_path(), &redraw(&data, &t.rgba, |_, _| false)?, ICON)
        .context("the Power Bracelet's icon")?;
    push::write(builder)
}

/// Its pause menu caption, which the Goron Bracelet's would get wrong.
/// Its name and get lines are `starter_bags`' `GET_TEXT`.
pub fn text() -> CopyLine {
    CopyLine {
        label: format!("{BRACELET}_Caption"),
        sources: vec![format!("{WORN}_Caption")],
        says: Says::Text("A sturdy bracelet that lets you lift pots and rocks.".into()),
    }
}

/// The Power Bracelet. Every seed has it, so the hook patch never differs by
/// seed.
pub static OURS: Made = Made {
    items: || vec![*BRACELET],
    in_seed: |_, _| vec![*BRACELET],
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
    fn it_is_ours_and_its_model_as_long_as_the_goron_bracelets() {
        needs_names!();
        assert!(BRACELET.starts_with(MADE));
        assert_eq!(model().len(), LIKE.get().len());
    }

    /// No lift grade rides on the copy: no GameParameterTable, no guide.
    /// It keeps the Goron Bracelet's deal, which dresses a child in it.
    #[test]
    fn the_pack_lifts_nothing_by_itself() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let pack = copy_pack(&romfs, BRACELET).unwrap().unwrap();
        assert!(copy_pack(&romfs, LIKE).unwrap().is_none());
        assert!(path_of(&pack, TABLE).is_err());
        let pouch = pack.resolve(&path_of(&pack, POUCH).unwrap());
        let pouch = pouch.unwrap().unwrap();
        let goron = ActorPack::load(&romfs, LIKE).unwrap();
        let goron = goron.resolve(&path_of(&goron, POUCH).unwrap());
        let goron = goron.unwrap().unwrap();
        let deal = field::SPECIAL_DEAL.get();
        assert_eq!(pouch.get(deal), goron.get(deal));
        assert_eq!(
            pouch.get(field::IS_OPEN_ACTION_GUIDE.get()),
            Some(&Byml::Bool(false))
        );
        assert!(romfs.read(ICON).is_ok());
    }

    /// The hook knows the bracelet a child wears for the Goron Bracelet by
    /// its hash.
    #[test]
    fn the_hook_knows_the_goron_bracelet_worn() {
        needs_names!();
        let worn = WORN.get().as_bytes();
        assert_eq!(zootr_hook::fnv(worn), zootr_hook::GORON_WORN);
    }

    #[test]
    fn its_row_has_no_lift_grade() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut tables = Tables::load(&romfs).unwrap();
        rows(&mut tables).unwrap();
        let mut seen = 0;
        tables
            .edit_pouch(|row| {
                let id = row.text(crate::rsdb::ROW_ID);
                if id == Some(BRACELET.get()) {
                    seen += 1;
                    assert!(GRADE_FIELDS.iter().all(|f| row.get(f.get()).is_none()));
                }
                false
            })
            .unwrap();
        assert_eq!(seen, 1);
    }

    #[test]
    /// A slot shows the first actor in its list that Link owns, and the
    /// game lists its gauntlets strongest first: the copy goes after the
    /// Goron Bracelet, so the Goron Bracelet shows once Link has it.
    fn the_pause_menu_lists_the_copy_after_the_goron_bracelet() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = romfs.read(crate::game::POUCH_TABLE).unwrap();
        let table = menu_row(&table).unwrap();
        let mut root = BymlDoc::parse(&table).unwrap().root;
        let rows = crate::ageless::rows(&mut root).unwrap();
        let names: Vec<_> = rows
            .iter()
            .filter_map(|r| crate::copies::row_name(r))
            .collect();
        let at = names.iter().position(|n| *n == BRACELET).unwrap();
        assert_eq!(names[at - 1], WORN.get());
        // Its menu model is its own, not the Goron Bracelet's.
        let preview = rows[at].get(field::POUCH_ACTOR_SHORT.get());
        assert_eq!(
            preview.and_then(|p| p.as_string().ok()).map(|s| s.as_str()),
            Some(PREVIEW)
        );
    }

    /// Either Link lifts with either bracelet, so both rows open to the
    /// adult: with none his age can use, the slot shows the last held,
    /// the Power Bracelet over the Goron Bracelet.
    #[test]
    fn both_bracelets_open_to_the_adult() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = romfs.read(crate::game::POUCH_TABLE).unwrap();
        let table = menu_row(&table).unwrap();
        let mut root = BymlDoc::parse(&table).unwrap().root;
        let rows = crate::ageless::rows(&mut root).unwrap();
        let bracelets: Vec<_> = (rows.into_iter())
            .filter(|r| [WORN.get(), BRACELET].contains(&crate::copies::row_name(r).unwrap_or("")))
            .collect();
        assert_eq!(bracelets.len(), 2);
        for row in bracelets {
            assert_eq!(crate::ageless::ages(row), [true, true], "{row:?}");
        }
    }

    /// Every texture of the Goron Bracelet's own the model names is one the
    /// look copies: one left out (the gem's glow) keeps the copy from
    /// loading at all, as the pause menu showed.
    #[test]
    fn the_look_copies_every_texture_the_model_names() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let materials =
            ounce_formats::materials(&romfs.read(&crate::paths::model_path(LIKE)).unwrap())
                .unwrap();
        let own = (materials.iter()).flat_map(|m| &m.textures);
        for texture in own.filter(|t| t.contains(LIKE.get())) {
            let kind = texture.rsplit('_').next().unwrap();
            assert!(LOOK.kinds.contains(&kind), "{texture}");
        }
    }

    /// The icon turns steel, and the Goron emblem on it keeps its red, as
    /// it does on the model.
    #[test]
    fn the_icon_keeps_the_red_emblem() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let before = top_level(&romfs.read(ICON).unwrap()).unwrap();
        let after = icon(&romfs).unwrap();
        let (mut red, mut steel) = (0, 0);
        for (b, a) in before.rgba.chunks(4).zip(after.rgba.chunks(4)) {
            if b[3] == 0 {
                continue;
            }
            match emblem(b) {
                true => {
                    assert_eq!(a, b);
                    red += 1;
                }
                false => {
                    let (_, s, _) = paint::hsv([a[0], a[1], a[2]]);
                    assert!(s < 0.2, "{a:?}");
                    steel += 1;
                }
            }
        }
        assert!(red > 0 && steel > red, "{red} red, {steel} steel");
    }

    #[test]
    fn steel_has_no_color_left() {
        let mut px = [200, 150, 40, 255];
        paint(&mut px);
        let spread = px[..3].iter().max().unwrap() - px[..3].iter().min().unwrap();
        assert!(spread < 20, "{px:?}");
        assert_eq!(px[3], 255);
    }
}
