//! The dev menu's card (dev menu spec step 1): its layout, its place in the
//! screen table, and its message file, in every seed. The hook opens the
//! card; the seed only gives the game what it needs to draw it.
//!
//! The card's data — the warp table and the set list — comes with its pages
//! (steps 2 and 4).

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, BymlDoc, ModBuilder};

use crate::known::menu;

mod layout;
mod text;

/// Our card's screen and layout. Our own names, in no dump.
const SCREEN: &str = zootr_hook::DEV_SCREEN;
const SCREENS: &str = "UIScreen";
/// The single files the card reads, besides the subtrees zootr extracts.
pub const FILES: [&str; 1] = [layout::CATEGORIES];

/// The card's layout, its place in the archives' list, and its screen row.
pub fn write(builder: &mut ModBuilder) -> Result<()> {
    layout::write(builder)?;
    screen(builder)
}

/// The card's message file, in every language: its title, the age words, a
/// day of hours, and the line's words.
pub fn page_text() -> crate::text::NewFile {
    text::file()
}

/// A screen row's name.
fn row_name(r: &Byml) -> Option<String> {
    let n = r.as_map().ok()?.get(menu::SCREEN_ROW_NAME.get())?;
    Some(n.as_string().ok()?.to_string())
}

/// The screen table with our card's row: Key Items', on our layout, with no
/// class of its own and loaded only once the hook opens it. Rows stay in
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
            ours.get(menu::BODY_LAYOUT_FILE.get()),
            Some(&Byml::String(SCREEN.into()))
        );
        assert!(with_screen(&mut doc).is_err(), "a second row");
    }

    #[test]
    fn the_hook_finds_our_screen_and_message_file_by_these_names() {
        assert_eq!(
            ounce_formats::murmur3(SCREEN.as_bytes()),
            zootr_hook::DEV_SCREEN_HASH
        );
        assert_eq!(format!("{}\0", page_text().file), zootr_hook::DEV_PAGE_FILE);
    }

    /// The card comes down while the game's own pause overlay is up, so the
    /// hook has to find that overlay: its name, and the hash it looks it up
    /// by.
    #[test]
    fn the_hook_finds_the_pause_overlay_by_its_name() {
        let Some(_romfs) = crate::game::dev_dump() else {
            return;
        };
        let name = menu::PAUSE_SCREEN.get();
        assert_eq!(
            ounce_formats::murmur3(name.as_bytes()),
            zootr_hook::PAUSE_SCREEN_HASH,
            "{name}"
        );
    }
}
