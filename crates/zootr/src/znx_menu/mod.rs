//! The − menu's Randomizer tab (znx menu spec): a fourth tab left of Key
//! Items, on its own screen and layout. Step 1 is the empty tab: the header shows it,
//! L and ZL from Key Items reach it, and it leaves as Key Items does.

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, BymlDoc};
use ounce_romfs::ModBuilder;

use crate::known::menu;
use crate::text::{Copies, CopyLine, Says};

mod data;
mod graph;
mod header;
mod hops;
mod page;
mod panel;
mod rows;

/// Our page's module and screen. Our own names, in no dump.
const MODULE: &str = "ZnxMenu.module";
const SCREEN: &str = zootr_hook::ZNX_SCREEN;
/// The tab's label in the header's message file, as the hook looks it up.
const LABEL: &str = "Randomizer";
/// The header's message file.
const HEADER_TEXT: &str = "LayoutMsg/MenuOverlay_00";
const SCREENS: &str = "UIScreen";
/// The single files the tab reads, besides the subtrees zootr extracts.
pub const FILES: [&str; 1] = [page::CATEGORIES];

/// Our page's graph's path.
#[cfg(test)]
pub(crate) fn path() -> String {
    format!("Sequence/{MODULE}.ainb")
}

/// The tab's graphs, header and screen, with `randomizer-tab` on.
pub fn write(builder: &mut ModBuilder) -> Result<()> {
    graph::write(builder)?;
    header::write(builder)?;
    page::write(builder)?;
    screen(builder)
}

/// Our page's message file, in every language, with the tab's data for
/// the seed's `spots` (their stand-ins' taken flags on them), the ways
/// between their areas through its entrances, and its stones' `hints`.
pub fn page_text(
    romfs: &ounce_romfs::Romfs,
    gd: &crate::gamedata::GameData,
    spots: &[crate::generate::Spot],
    new_game: &crate::settings::NewGame,
    hints: &[crate::hints::Hint],
) -> Result<crate::text::NewFile> {
    let mut lines = data::lines(gd, spots)?;
    let panel = panel::lines(romfs, gd, spots, hints, &new_game.packs)?;
    lines.extend(panel.into_iter().map(crate::text::Line::from));
    let (folders, areas) = data::folders(spots);
    let [maps, hops] = hops::lines(romfs, &new_game.entrances, &folders, areas)?;
    lines.push((data::label(zootr_hook::ui::znx::MAPS), maps).into());
    lines.push((data::label(zootr_hook::ui::znx::HOPS), hops).into());
    let guide = [
        crate::known::pane::PA_GUIDE_00,
        crate::known::pane::T_GUIDE_00,
    ];
    let guide = guide.map(|n| n.get()).join("/");
    lines.push((data::label(zootr_hook::ui::znx::GUIDE_PANE), guide).into());
    Ok(page::text(lines))
}

/// The GameData entries the page keeps the player's order in, saved:
/// the sort key, its direction, the maps Link last entered and whether
/// the check view hides done checks.
pub fn game_data(root: &mut Byml) -> Result<()> {
    use zootr_hook::ui::znx::{HIDE_DONE, RECENT, RECENT_MAPS, SORT_DOWN, SORT_KEY};
    crate::gamedata::add_ints(root, &[SORT_KEY.0.into()])?;
    crate::gamedata::add_bools(root, &[SORT_DOWN.0.into(), HIDE_DONE.0.into()])?;
    crate::gamedata::add_u64_arrays(root, &[RECENT_MAPS.0.into()], RECENT)
}

/// The tab's label, beside Key Items' in the header's message file, and
/// its sort guides' (the names the patch points them at), beside Back's.
pub fn captions() -> Copies<'static> {
    let line = |label: String, source: String, says: &str| CopyLine {
        label,
        sources: vec![source],
        says: Says::Text(says.into()),
    };
    let guide = |(name, says)| line(format!("{GUIDE}{name}"), format!("{GUIDE}Back"), says);
    Copies {
        file: HEADER_TEXT,
        new: [line(
            LABEL.into(),
            menu::KEY_ITEMS_LABEL.get().into(),
            LABEL,
        )]
        .into_iter()
        .chain(GUIDES.map(guide))
        .collect(),
    }
}

/// Each sort guide's name and what it says.
const GUIDES: [(&str, &str); 2] = [("Key", "Sort"), ("Order", "Order")];
const GUIDE: &str = crate::return_start::GUIDE;

/// A screen row's name.
fn row_name(r: &Byml) -> Option<String> {
    let n = r.as_map().ok()?.get(menu::SCREEN_ROW_NAME.get())?;
    Some(n.as_string().ok()?.to_string())
}

/// The screen table with our screen's row: Key Items', on our layout, with
/// no class of its own and loaded only while the tab is up. Rows stay in
/// name order.
fn with_screen(doc: &mut BymlDoc) -> Result<()> {
    let rows = doc.root.as_mut_array()?;
    let key_items = (rows.iter())
        .find(|r| row_name(r).as_deref() == Some(menu::KEY_ITEMS_SCREEN.get()))
        .context("no Key Items screen")?;
    let mut row = key_items.as_map()?.clone();
    let layout = Byml::String(menu::KEY_ITEMS_LAYOUT.get().into());
    ensure!(
        row.get(menu::BODY_LAYOUT_FILE.get()) == Some(&layout),
        "Key Items' screen moved layout"
    );
    for gone in [
        menu::SCREEN_CLASS,
        menu::LIFETIME_GROUP,
        menu::IS_ENABLE_CONTROL,
    ] {
        row.remove(gone.get());
    }
    row.insert(menu::IS_HEAP_REVERSE.get().into(), Byml::Bool(true));
    row.insert(
        menu::BODY_LAYOUT_FILE.get().into(),
        Byml::String(SCREEN.into()),
    );
    row.insert(
        menu::SCREEN_ROW_NAME.get().into(),
        Byml::String(SCREEN.into()),
    );
    let at =
        rows.partition_point(|r| row_name(r).is_some_and(|n| n.as_bytes() < SCREEN.as_bytes()));
    ensure!(
        rows.get(at).and_then(row_name).as_deref() != Some(SCREEN),
        "a {SCREEN} row already"
    );
    rows.insert(at, Byml::Map(row));
    Ok(())
}

fn screen(builder: &mut ModBuilder) -> Result<()> {
    let at = crate::rsdb::path(SCREENS);
    let mut doc = BymlDoc::parse(&builder.read(&at)?)?;
    let before = doc.root.as_array()?.len();
    with_screen(&mut doc)?;
    builder.write(&at, &doc.to_binary())?;
    // The table's heap grows with its rows.
    builder.scale(&at, before, before + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_saved_entries_hashes_are_their_names() {
        use zootr_hook::ui::znx::{HIDE_DONE, SORT_DOWN, SORT_KEY};
        for (name, hash) in [SORT_KEY, SORT_DOWN, HIDE_DONE] {
            assert_eq!(ounce_formats::murmur3(name.as_bytes()), hash, "{name}");
        }
    }

    #[test]
    fn our_screen_row_is_key_items_without_its_class_in_name_order() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut doc = BymlDoc::parse(&romfs.read(&crate::rsdb::path(SCREENS)).unwrap()).unwrap();
        let before = doc.root.as_array().unwrap().len();
        with_screen(&mut doc).unwrap();
        let rows = doc.root.as_array().unwrap();
        assert_eq!(rows.len(), before + 1);
        let names: Vec<String> = rows.iter().filter_map(row_name).collect();
        assert!(names.windows(2).all(|w| w[0].as_bytes() < w[1].as_bytes()));
        let ours = rows
            .iter()
            .find(|r| row_name(r).as_deref() == Some(SCREEN))
            .unwrap();
        let ours = ours.as_map().unwrap();
        assert!(ours.get(menu::SCREEN_CLASS.get()).is_none());
        assert_eq!(
            ours.get(menu::IS_HEAP_REVERSE.get()),
            Some(&Byml::Bool(true))
        );
        assert_eq!(
            ours.get(menu::BODY_LAYOUT_FILE.get()),
            Some(&Byml::String(SCREEN.into()))
        );
        assert!(with_screen(&mut doc).is_err(), "a second row");
    }
}
