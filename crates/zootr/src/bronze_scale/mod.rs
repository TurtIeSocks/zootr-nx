//! The Bronze Scale (starting abilities spec): with swimming shuffled,
//! Link voids out of deep water until he finds it, the scale line's new
//! first level. It's the Silver Scale's pack and rows in bronze, with no
//! dive depth of its own: owning it lets Link swim (`zootr_hook`'s
//! `swim`), and he dives no deeper than he does with no scale.

use anyhow::{Context, Result, ensure};
use ounce_formats::{ActorPack, Byml, BymlDoc, ModBuilder, Romfs, redraw, top_level};

use crate::colors::paint::{self, Color};
use crate::copies::{self, copied};
use crate::gamedata;
use crate::key_tints::paint::{Host, Look};
use crate::known::{Name, actor, field, hash, item};
use crate::standins::{COMPONENTS, TABLE, Tables, clone_pack, components, doc, write_clone};
use crate::text::{CopyLine, Says};

mod look;
pub use look::FILES;
use look::ICON;

pub const NAME: &str = "Item_Rando_BronzeScale";
pub const SCALE: &Name = &Name(hash(NAME));
/// Its pause menu model, the Silver Scale's showing the copy's.
const PREVIEW: &str = "Pouch_Rando_BronzeScale";

/// The scale whose pack, rows and model the copy takes, and its save
/// entries and lines.
pub(crate) const LIKE: &Name = item::SCALE_SILVER;

/// The copy's model: the Silver Scale's, named as long.
pub(crate) static LOOK: Look = Look {
    host: LIKE,
    material: None,
    kinds: &["Alb", "AO", "Emc", "Nrm", "Rgh", "2_Emc"],
    others: &[],
    copy: "Item_Rando_Brz_",
    matte: false,
    glows: true,
    flat: false,
};

/// Bronze: the albedo's brightness in a warm brown.
const BRONZE: Color = [205, 127, 50];

/// The pouch row fields that make the Silver Scale dive deeper.
const DIVE_FIELDS: [&Name; 2] = [field::EXPANSION_AVILITY, field::DIVE_DEPTH];

/// `rgba` painted bronze.
pub fn paint(rgba: &mut [u8]) {
    paint::tint(rgba, BRONZE);
}

/// The copy's icon, decoded: the Silver Scale's with its scale in bronze,
/// in the same water drop.
pub fn icon(romfs: &Romfs) -> Result<ounce_formats::Texture> {
    painted(&romfs.read(ICON)?)
}

fn painted(data: &[u8]) -> Result<ounce_formats::Texture> {
    let mut t = top_level(data)?;
    for i in scale(&t) {
        paint(&mut t.rgba[i * 4..i * 4 + 4]);
    }
    Ok(t)
}

/// The icon's scale, its texels by index: those on the scale (opaque, and
/// pale or bright) joined to the icon's centre. A ring of the drop's water,
/// a deep saturated teal, keeps out the bright water and grey rim past it.
fn scale(t: &ounce_formats::Texture) -> Vec<usize> {
    let (w, h) = (t.width, t.height);
    let on = |i: usize| {
        let px = &t.rgba[i * 4..i * 4 + 4];
        let (_, s, v) = paint::hsv([px[0], px[1], px[2]]);
        px[3] > 200 && (s < 0.3 || v > 0.65)
    };
    let mut seen = vec![false; w * h];
    let (mut todo, mut found) = (vec![h / 2 * w + w / 2], vec![]);
    while let Some(i) = todo.pop() {
        if seen[i] || !on(i) {
            continue;
        }
        seen[i] = true;
        found.push(i);
        let (x, y) = (i % w, i / w);
        todo.extend((x > 0).then(|| i - 1));
        todo.extend((x + 1 < w).then(|| i + 1));
        todo.extend((y > 0).then(|| i - w));
        todo.extend((y + 1 < h).then(|| i + w));
    }
    found
}

/// The pause menu's table at `bytes` with the copy's row after the Silver
/// Scale's: a slot shows the first actor it lists that Link owns, and the
/// game lists the scales highest first.
fn menu_row(bytes: &[u8]) -> Result<Vec<u8>> {
    copies::with_menu_row(bytes, LIKE.get(), NAME, true, Some(PREVIEW))
}

fn icon_path() -> String {
    format!("{}{NAME}.bntx.zs", crate::sprites::ICONS)
}

fn model() -> String {
    LOOK.name(1)
}

/// The label naming the Bronze Scale: its pack lives only in the seed,
/// and it answers to its own name.
pub fn name_label(item: &str) -> Option<String> {
    (item == NAME).then(|| copies::label(NAME))
}

/// The copy's files: the Silver Scale's, as [`copied`] makes them, with
/// no GameParameterTable (its dive depth).
fn files(template: &ActorPack, model: &str) -> Result<Vec<(String, BymlDoc, String)>> {
    let mut files = copied(template, NAME, model)?;
    let (_, actor, _) = files.first_mut().context("no actor")?;
    let mut param = actor.root.as_map()?.clone();
    let mut refs = components(&param)?;
    ensure!(refs.remove(TABLE.get()).is_some(), "no {}", *TABLE);
    param.insert(COMPONENTS.into(), Byml::Map(refs));
    *actor = doc(param, actor);
    Ok(files)
}

/// The Bronze Scale's pack, if `item` is it, built as [`write`] writes it.
pub fn copy_pack(romfs: &Romfs, item: &str) -> Result<Option<ActorPack>> {
    if item != NAME {
        return Ok(None);
    }
    let template = ActorPack::load(romfs, LIKE)?;
    clone_pack(&template, NAME, files(&template, &model())?).map(Some)
}

/// Its `IsGet` and pouch count, as the Silver Scale's.
pub fn game_data(root: &mut Byml) -> Result<()> {
    gamedata::copy_item(root, LIKE.get(), NAME)
}

/// [`crate::magic::meter::copied_from`]'s, for the Bronze Scale.
pub fn copied_from(hash: u32) -> Option<u32> {
    gamedata::is_get_copied_from(hash, NAME, LIKE.get())
}

/// Its rows: the Silver Scale's, with no dive depth.
pub fn rows(tables: &mut Tables) -> Result<()> {
    tables.copy_item(NAME, LIKE)?;
    tables.name_itself(NAME)?;
    tables.show(NAME, LIKE, &model())?;
    let rows = tables.edit_pouch(|row| {
        let id = row
            .get(crate::rsdb::ROW_ID)
            .and_then(|v| v.as_string().ok());
        if id.map(|s| s.as_str()) != Some(NAME) {
            return false;
        }
        for f in DIVE_FIELDS {
            row.remove(f.get());
        }
        true
    })?;
    ensure!(rows == 1, "{rows} Bronze Scale rows");
    Ok(())
}

/// Its model, icon, pack and rows, and its row in the pause menu's scale
/// slot. Every seed has it, as the Magic Meter, so starting with it works
/// either way.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder, tables: &mut Tables) -> Result<()> {
    let model = Host::read(romfs, &LOOK)?.paint_with(builder, 1, &paint)?;
    let template = ActorPack::load(romfs, LIKE)?;
    write_clone(builder, &template, NAME, files(&template, &model)?)?;
    rows(tables)?;
    let table = builder.read(crate::game::POUCH_TABLE)?;
    let table = menu_row(&table)?;
    builder.write(crate::game::POUCH_TABLE, &table)?;
    let like = actor::POUCH_SCALE_SILVER;
    copies::write_preview(romfs, builder, tables, like, PREVIEW, &model)?;
    let data = romfs.read(ICON)?;
    let t = painted(&data)?;
    builder
        .add(&icon_path(), &redraw(&data, &t.rgba, |_, _| false)?, ICON)
        .context("the Bronze Scale's icon")
}

/// Its pause menu caption, which the Silver Scale's would get wrong.
/// Its name and get lines are `starter_bags`' `GET_TEXT`.
pub fn text() -> CopyLine {
    CopyLine {
        label: format!("{NAME}_Caption"),
        sources: vec![format!("{LIKE}_Caption")],
        says: Says::Text("A small Zora scale that lets you swim in deep water.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::copies::MADE;
    use crate::standins::path_of;

    #[test]
    fn the_extracted_files_are_the_look() {
        needs_names!();
        let mut files: Vec<_> = LOOK.files().collect();
        files.push(ICON.into());
        assert_eq!(files, FILES);
    }

    #[test]
    fn it_is_ours_and_its_model_as_long_as_the_silver_scales() {
        needs_names!();
        assert!(NAME.starts_with(MADE));
        assert_eq!(model().len(), LIKE.get().len());
    }

    /// The hook asks the pouch for the Bronze Scale by this name.
    #[test]
    fn the_hook_asks_for_it_by_name() {
        let hook = include_str!("../../../zootr-hook/src/game/swim.rs");
        assert!(hook.contains(&format!("b\"{NAME}\\0\"")));
    }

    /// No dive depth rides on the copy's pack: the Silver Scale's
    /// GameParameterTable holds it, and the copy has none.
    #[test]
    fn the_pack_dives_no_deeper() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let silver = ActorPack::load(&romfs, LIKE).unwrap();
        assert!(path_of(&silver, TABLE).is_ok());
        let pack = copy_pack(&romfs, NAME).unwrap().unwrap();
        assert!(copy_pack(&romfs, LIKE.get()).unwrap().is_none());
        assert!(path_of(&pack, TABLE).is_err());
        assert!(romfs.read(ICON).is_ok());
    }

    #[test]
    fn its_row_has_no_dive_depth() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut tables = Tables::load(&romfs).unwrap();
        rows(&mut tables).unwrap();
        let (mut seen, mut silver) = (0, 0);
        tables
            .edit_pouch(|row| {
                let id = row
                    .get(crate::rsdb::ROW_ID)
                    .and_then(|v| v.as_string().ok());
                let has = |f: &Name| row.get(f.get()).is_some();
                if id.map(|s| s.as_str()) == Some(NAME) {
                    seen += 1;
                    assert!(!DIVE_FIELDS.iter().any(|f| has(f)));
                }
                if id.map(|s| s.as_str()) == Some(LIKE.get()) {
                    silver += 1;
                    assert!(DIVE_FIELDS.iter().all(|f| has(f)));
                }
                false
            })
            .unwrap();
        assert_eq!((seen, silver), (1, 1));
    }

    #[test]
    /// A slot shows the first actor in its list that Link owns, and the
    /// game lists the Golden Scale before the Silver Scale: the copy goes
    /// last, so a higher scale shows once Link has one.
    fn the_pause_menu_lists_the_copy_after_the_silver_scale() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = romfs.read(crate::game::POUCH_TABLE).unwrap();
        let table = menu_row(&table).unwrap();
        let mut root = BymlDoc::parse(&table).unwrap().root;
        let rows = crate::ageless::rows(&mut root).unwrap();
        let names: Vec<_> = rows
            .iter()
            .filter_map(|r| crate::ageless::name(r))
            .collect();
        let at = names.iter().position(|n| *n == NAME).unwrap();
        assert_eq!(names[at - 1], LIKE.get());
        // Its menu model is its own, not the Silver Scale's.
        let preview = rows[at].get(field::POUCH_ACTOR_SHORT.get());
        assert_eq!(
            preview.and_then(|p| p.as_string().ok()).map(|s| s.as_str()),
            Some(PREVIEW)
        );
    }

    /// Every texture of the Silver Scale's own the model names and the
    /// dump has is one the look copies: one left out keeps the copy from
    /// loading at all, as the Power Bracelet's pause menu showed. The model
    /// also names a metal and an emissive mask the dump has no file for,
    /// for the Silver Scale too.
    #[test]
    fn the_look_copies_every_texture_the_model_names() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let materials = ounce_formats::materials(&romfs.read(FILES[0]).unwrap()).unwrap();
        let own = (materials.iter()).flat_map(|m| &m.textures);
        let shipped = |t: &&String| romfs.read(&format!("Tex/{t}.bntx.zs")).is_ok();
        let mut copied = 0;
        for texture in own.filter(|t| t.contains(LIKE.get())).filter(shipped) {
            let file = format!("Tex/{texture}.bntx.zs");
            assert!(FILES.contains(&file.as_str()), "{texture}");
            copied += 1;
        }
        assert!(copied >= LOOK.kinds.len());
    }

    /// A texture the copy's model names under its own name and the look
    /// doesn't ship is one no file answers, and the game never makes the
    /// copy: a chest holding it showed no prompt. The metal and emissive
    /// mask the dump has no file for keep the Silver Scale's names.
    #[test]
    fn the_copy_names_no_texture_it_doesnt_ship() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let host = Host::read(&romfs, &LOOK).unwrap();
        let copy = host.renamed(&host.model, &model()).unwrap();
        let shipped: Vec<_> = (FILES.iter())
            .map(|f| f.replace(LIKE.get(), &model()))
            .collect();
        let materials = ounce_formats::materials(&copy).unwrap();
        let named: Vec<_> = (materials.iter()).flat_map(|m| &m.textures).collect();
        for texture in named.iter().filter(|t| t.contains(&model())) {
            let file = format!("Tex/{texture}.bntx.zs");
            assert!(shipped.contains(&file), "{texture}");
        }
        assert!(named.iter().any(|t| t.contains(LIKE.get())));
    }

    /// The Silver Scale's sheen is its glow maps, not its albedo: the
    /// copy's glow is bronze too, or it shows silver in play.
    #[test]
    fn the_copy_glows_bronze() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = std::env::temp_dir().join(format!("zootr-bronze-{}", std::process::id()));
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        write(&romfs, &mut builder, &mut tables).unwrap();
        builder.finish().unwrap();
        let warm = |data: &[u8]| {
            let rgba = top_level(data).unwrap().rgba;
            let sum = |c: usize| rgba.chunks(4).map(|px| px[c] as u64).sum::<u64>();
            sum(0) > sum(2)
        };
        for host in [FILES[3], FILES[6]] {
            let copy = host.replace(LIKE.get(), &model());
            assert!(!warm(&romfs.read(host).unwrap()), "{host}");
            assert!(
                warm(&crate::game::read_built(&romfs, &dir, &copy)),
                "{copy}"
            );
        }
        std::fs::remove_dir_all(dir).ok();
    }

    /// The icon's scale turns bronze, and the water drop around it keeps
    /// its teal and its rim (nothing past the scale's reach is painted).
    #[test]
    fn the_icon_paints_only_the_scale() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let before = top_level(&romfs.read(ICON).unwrap()).unwrap();
        let after = icon(&romfs).unwrap();
        let w = before.width as usize;
        let (mut kept, mut warm, mut rim) = (0, 0, true);
        let texels = before.rgba.chunks(4).zip(after.rgba.chunks(4));
        for (i, (b, a)) in texels.enumerate() {
            match b == a {
                true => kept += 1,
                false => {
                    warm += (a[0] >= a[2]) as usize;
                    let h = before.height as usize;
                    let at = |p: usize, n: usize| (p as f32 + 0.5) / n as f32 * 2.0 - 1.0;
                    let (dx, dy) = (at(i % w, w), at(i / w, h));
                    rim &= dx * dx + dy * dy < 0.75 * 0.75;
                }
            }
        }
        let painted = before.rgba.len() / 4 - kept;
        assert!(rim, "a texel past the scale's disc was painted");
        assert_eq!(warm, painted);
        assert!(
            painted > 0 && kept > painted,
            "{painted} painted, {kept} kept"
        );
    }

    #[test]
    fn bronze_is_a_warm_brown() {
        let mut px = [200, 200, 200, 255];
        paint(&mut px);
        assert!(px[0] > px[1] && px[1] > px[2], "{px:?}");
        assert_eq!(px[3], 255);
    }
}
