//! Our page's own files: the `ZnxMenu_00` layout (Key Items' layout under
//! our name with no animations and our rows added, every copy the archive
//! keeps), its row in the layout archives' list, and its message file.

use anyhow::{Context, Result, ensure};
use ounce_formats::layout::{Obj, Slot, Tree, move_pane};
use ounce_formats::{Byml, BymlDoc, add_file};
use ounce_romfs::ModBuilder;

use super::{SCREEN, rows};
use crate::known::{menu, pane};
use crate::paths::COMMON_UI;
use crate::text::{Color, Line, NewFile};
use zootr_hook::ui::znx;

/// Which layout archive loads each layout, by archive.
pub(super) const CATEGORIES: &str = "UI/LayoutArchiveCategory.Product.100.byml.zs";
const COMMON: &str = "Common";
/// How many copies of each layout the Common archive keeps.
const COPIES: usize = 4;
/// A layout root's animations.
const ANIMS: usize = 0x140;
/// Below the screen (2160 high, its middle 0).
const OFF_SCREEN: [f32; 2] = [0.0, -4000.0];
/// The page's title line (znx menu step 2a): its label, which each order's
/// title numbers, and its text.
pub const TITLE: (&str, &str) = (
    match std::str::from_utf8(znx::TITLE) {
        Ok(label) => label,
        Err(_) => unreachable!(),
    },
    "Randomizer",
);

pub fn write(builder: &mut ModBuilder) -> Result<()> {
    let archive = builder.read(COMMON_UI)?;
    let source = format!("{}.buil", menu::KEY_ITEMS_LAYOUT.get());
    let copies = ounce_formats::copies(&archive, &source)?;
    ensure!(
        copies.len() == COPIES,
        "{source} has {} copies",
        copies.len()
    );
    let layout = ours(&archive[copies[0].clone()])?;
    let archive = add_file(&archive, &format!("{SCREEN}.buil"), &layout, COPIES)?;
    builder.write(COMMON_UI, &archive)?;

    let mut doc = BymlDoc::parse(&builder.read(CATEGORIES)?)?;
    listed(&mut doc)?;
    builder.write(CATEGORIES, &doc.to_binary())
}

/// Our message file: Key Items' with our lines, the seed's `data` among
/// them.
pub fn text(data: Vec<Line>) -> NewFile {
    let words = [
        TITLE,
        znx::BLANK,
        znx::SLASH,
        znx::NO_DATA,
        znx::GUIDE_CHECKS,
        znx::GUIDE_AREAS,
        znx::GUIDE_HIDE,
    ];
    let line = |(label, text): (&str, &str)| Line::from((label.into(), text.into()));
    let mark = line(znx::MARK).colored(Color::Orange);
    NewFile {
        file: format!("LayoutMsg/{SCREEN}"),
        from: format!("LayoutMsg/{}", menu::KEY_ITEMS_LAYOUT.get()),
        lines: (words.map(line).into_iter())
            .chain([mark])
            .chain(znx::Sort::titles(TITLE.1).into_iter().map(Line::from))
            .chain(znx::WORDS.map(line))
            .chain(data)
            .collect(),
    }
}

/// Key Items' layout as ours: its root's name, the one string that holds
/// it, no animations, and our rows. Key Items' own screen class plays its state
/// animations (open, guide, detail), which hide every pane until it
/// does. Our screen has no class, so without them the panes rest as the
/// layout places them, shown.
fn ours(layout: &[u8]) -> Result<Vec<u8>> {
    let mut tree = Tree::parse(layout)?;
    let Obj::Node { ptr, .. } = &tree.objs[tree.root] else {
        anyhow::bail!("the layout's root isn't a record");
    };
    let named: Vec<usize> = (ptr.iter())
        .filter(
            |(_, s)| matches!(s, Slot::Pool(p) if tree.text(*p) == menu::KEY_ITEMS_LAYOUT.get()),
        )
        .map(|(&at, _)| at)
        .collect();
    let [at] = named[..] else {
        anyhow::bail!("the root names its layout {} times", named.len());
    };
    let ours = tree.intern(SCREEN);
    tree.set_slot(tree.root, at, Slot::Pool(ours))?;
    tree.dict_mut(ANIMS)?.clear();
    // Key Items' detail button, which Link stood over: our panel is there.
    move_pane(&mut tree, pane::PA_PARTS_00.get(), OFF_SCREEN)?;
    rows::add(&mut tree)?;
    Ok(tree.build())
}

/// The Common archive's list with our layout, in its order: names
/// lowercased, `_` before any other character (`ActionGuide_00` before
/// `ActionGuideTips_00`, `PlayerStatus_00` before `PlayerStatus3D_00`).
fn listed(doc: &mut BymlDoc) -> Result<()> {
    let list = doc.root.as_mut_map()?.get_mut(COMMON);
    let list = list.context("no Common layouts")?.as_mut_array()?;
    let name = |b: &Byml| b.as_string().ok().map(|s| s.to_string());
    let at = list.partition_point(|b| name(b).is_some_and(|n| order(&n) < order(SCREEN)));
    ensure!(
        list.get(at).and_then(name).as_deref() != Some(SCREEN),
        "{SCREEN} is listed already"
    );
    list.insert(at, Byml::String(SCREEN.into()));
    Ok(())
}

/// A layout name's place in the list.
fn order(name: &str) -> Vec<u8> {
    (name.bytes())
        .map(|b| if b == b'_' { 0 } else { b.to_ascii_lowercase() })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;

    #[test]
    fn our_layout_is_key_items_under_our_name_with_no_animations() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let archive = romfs.read(COMMON_UI).unwrap();
        let source = format!("{}.buil", menu::KEY_ITEMS_LAYOUT.get());
        let copies = ounce_formats::copies(&archive, &source).unwrap();
        let ours = ours(&archive[copies[0].clone()]).unwrap();
        let tree = Tree::parse(&ours).unwrap();
        assert!(tree.dict(ANIMS).unwrap().is_empty());
        // Each row's cell is a text box naming its own pane.
        let panes: Vec<&str> = (tree.dict(0x20).unwrap().iter())
            .map(|n| tree.text(n.name))
            .collect();
        let texts = tree.dict(0x80).unwrap();
        let materials: Vec<&str> = (tree.dict(0x40).unwrap().iter())
            .map(|n| tree.text(n.name))
            .collect();
        for row in 0..znx::ROWS {
            for cell in znx::Cell::ALL {
                let name = cell.pane(row);
                let at = panes.iter().position(|p| *p == name.text()).unwrap();
                let text = texts.iter().find(|n| tree.text(n.name) == name.text());
                let record = tree.buf(text.unwrap().obj).unwrap();
                assert_eq!(
                    record[0x8c..0x90],
                    (at as u32).to_le_bytes(),
                    "{}",
                    name.text()
                );
                // And has its own material, named after it.
                let material = u32::from_le_bytes(record[0x88..0x8c].try_into().unwrap());
                assert_eq!(materials[material as usize], name.text());
            }
        }
        let texts: Vec<&str> = (0..tree.pool.len()).map(|i| tree.text(i)).collect();
        assert!(texts.contains(&SCREEN));
        assert!(!texts.contains(&menu::KEY_ITEMS_LAYOUT.get()));
        let added = add_file(&archive, &format!("{SCREEN}.buil"), &ours, COPIES).unwrap();
        let found = ounce_formats::copies(&added, &format!("{SCREEN}.buil")).unwrap();
        assert_eq!(found.len(), COPIES);
        assert!(found.iter().all(|r| added[r.clone()] == ours[..]));
    }

    #[test]
    fn the_hook_finds_our_screen_and_message_file_by_these_names() {
        let hash = ounce_formats::murmur3(SCREEN);
        assert_eq!(hash, zootr_hook::ZNX_SCREEN_HASH);
        assert_eq!(
            format!("{}\0", text(vec![]).file),
            zootr_hook::ZNX_PAGE_FILE
        );
    }

    #[test]
    fn our_layout_is_listed_in_name_order_once() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let mut doc = BymlDoc::parse(&romfs.read(CATEGORIES).unwrap()).unwrap();
        listed(&mut doc).unwrap();
        let list = doc.root.as_map().unwrap().get(COMMON).unwrap();
        let names: Vec<String> = (list.as_array().unwrap().iter())
            .map(|b| b.as_string().unwrap().to_string())
            .collect();
        assert!(names.contains(&SCREEN.to_string()));
        let keys: Vec<Vec<u8>> = names.iter().map(|n| order(n)).collect();
        assert!(keys.windows(2).all(|w| w[0] < w[1]), "{names:?}");
        assert!(listed(&mut doc).is_err());
    }

    #[test]
    fn our_message_file_is_in_every_language_with_its_line() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let file = text(vec![]);
        for rel in crate::text::archives(&romfs).unwrap() {
            let data = crate::text::added(&romfs.read(&rel).unwrap(), &rel, &file).unwrap();
            let sarc = roead::sarc::Sarc::new(&data).unwrap();
            let msbt = sarc.get_data(&format!("{}.msbt", file.file)).unwrap();
            let lines = ounce_formats::messages(msbt).unwrap();
            assert_eq!(
                lines.get(TITLE.0).map(String::as_str),
                Some(TITLE.1),
                "{rel}"
            );
        }
    }
}
