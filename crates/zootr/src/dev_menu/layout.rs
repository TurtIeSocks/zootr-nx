//! Our card's own files: the `DevMenu_00` layout (the actor caption's
//! layout under our name — a text box drawn over the field, with no window
//! of its own — its own caption moved off screen and our panes added), and
//! its row in the layout archives' list. Its message file is in `text`.

use anyhow::{Context, Result, ensure};
use ounce_formats::layout::{NewText, Obj, Place, Slot, Tree, add_text, move_pane};
use ounce_formats::{Byml, BymlDoc, ModBuilder, add_file};

use super::SCREEN;
use crate::colors::files::COMMON_UI;
use crate::known::pane;
use zootr_hook::ui::dev;

/// Which layout archive loads each layout, by archive.
pub(super) const CATEGORIES: &str = "UI/LayoutArchiveCategory.Product.100.byml.zs";
const COMMON: &str = "Common";
/// How many copies of each layout the Common archive keeps.
const COPIES: usize = 4;
/// A layout root's animations.
const ANIMS: usize = 0x140;
/// Below the screen (2160 high, its middle 0).
const OFF_SCREEN: [f32; 2] = [0.0, -4000.0];
/// The card's header line, and the step down to the line under it, in the
/// layout's units (a 3840 by 2160 screen, its middle 0, y up). The live
/// round moves the card once it's on screen beside the game's own hint
/// band; these put it just above the band.
const TOP: f32 = -760.0;
const PITCH: f32 = 80.0;
const HEIGHT: f32 = 70.0;
/// Each pane, in [`dev::PANES`]' order: where it starts across the screen,
/// which line it's on, how wide its box is, and where its text sits in it.
const AT: [(f32, usize, f32, Place); 4] = [
    (-620.0, 0, 300.0, Place::Left),
    (-220.0, 0, 300.0, Place::Centre),
    (180.0, 0, 240.0, Place::Centre),
    (-620.0, 1, 1240.0, Place::Centre),
];

pub fn write(builder: &mut ModBuilder) -> Result<()> {
    let archive = builder.read(COMMON_UI)?;
    let source = format!("{}.buil", pane::PA_ACTOR_CAPTION_00.get());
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

/// The caption's layout as ours: its root's name, the one string that holds
/// it, no animations, its own caption out of the way, and our panes. Our
/// screen has no class, so its panes rest as the layout places them, shown.
fn ours(layout: &[u8]) -> Result<Vec<u8>> {
    let mut tree = Tree::parse(layout)?;
    let base = pane::PA_ACTOR_CAPTION_00.get();
    let Obj::Node { ptr, .. } = &tree.objs[tree.root] else {
        anyhow::bail!("the layout's root isn't a record");
    };
    let named: Vec<usize> = (ptr.iter())
        .filter(|(_, s)| matches!(s, Slot::Pool(p) if tree.text(*p) == base))
        .map(|(&at, _)| at)
        .collect();
    let [at] = named[..] else {
        anyhow::bail!("the root names its layout {base} {} times", named.len());
    };
    let ours = tree.intern(SCREEN);
    tree.set_slot(tree.root, at, Slot::Pool(ours))?;
    if tree.dict_mut(ANIMS).is_ok() {
        tree.dict_mut(ANIMS)?.clear();
    }
    // The caption the layout ships with: the actor's name the game fills.
    move_pane(&mut tree, pane::T_CAPTION_00.get(), OFF_SCREEN)?;
    panes(&mut tree)?;
    Ok(tree.build())
}

/// Our panes, each a copy of the caption's text box, keyed `@name` for the
/// hook to fill.
fn panes(tree: &mut Tree) -> Result<()> {
    for (i, name) in dev::PANES.iter().enumerate() {
        let (x, line, width, place) = AT[i];
        let key = format!("@{name}");
        add_text(
            tree,
            &NewText {
                source: pane::T_CAPTION_00.get(),
                name,
                at: [x, TOP - PITCH * line as f32],
                size: [width, HEIGHT],
                place,
                key: &key,
            },
        )?;
    }
    Ok(())
}

/// The Common archive's list with our layout, in its order: names
/// lowercased, `_` before any other character.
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
    fn our_layout_is_the_caption_under_our_name_with_our_panes() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let archive = romfs.read(COMMON_UI).unwrap();
        let source = format!("{}.buil", pane::PA_ACTOR_CAPTION_00.get());
        let copies = ounce_formats::copies(&archive, &source).unwrap();
        let ours = ours(&archive[copies[0].clone()]).unwrap();
        let tree = Tree::parse(&ours).unwrap();
        let texts: Vec<&str> = (0..tree.pool.len()).map(|i| tree.text(i)).collect();
        assert!(texts.contains(&SCREEN));
        assert!(!texts.contains(&pane::PA_ACTOR_CAPTION_00.get()));
        // Each of our panes is a text box naming itself, keyed for the hook.
        let panes: Vec<&str> = (tree.dict(0x20).unwrap().iter())
            .map(|n| tree.text(n.name))
            .collect();
        let texts = tree.dict(0x80).unwrap();
        for name in dev::PANES {
            assert!(panes.contains(&name), "{name}");
            let text = texts.iter().find(|n| tree.text(n.name) == name).unwrap();
            // Its key is a pool string the record points at.
            let Slot::Pool(key) = tree.slot(text.obj, TEXT_KEY) else {
                panic!("{name}'s text box has no key");
            };
            assert_eq!(tree.text(key), format!("@{name}"));
        }
        // The caption the layout shipped with is off the screen.
        let caption = tree
            .dict(0x20)
            .unwrap()
            .iter()
            .find(|n| tree.text(n.name) == pane::T_CAPTION_00.get())
            .unwrap();
        let buf = tree.buf(caption.obj).unwrap();
        let y = f32::from_le_bytes(buf[0x20..0x24].try_into().unwrap());
        assert!(y < -3000.0, "the caption rests at {y}");
    }

    /// A text record's key slot, as `layout::edit` keeps it.
    const TEXT_KEY: usize = 0x18;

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
    fn our_layout_writes_back_in_every_copy() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let archive = romfs.read(COMMON_UI).unwrap();
        let source = format!("{}.buil", pane::PA_ACTOR_CAPTION_00.get());
        let copies = ounce_formats::copies(&archive, &source).unwrap();
        let ours = ours(&archive[copies[0].clone()]).unwrap();
        let added = add_file(&archive, &format!("{SCREEN}.buil"), &ours, COPIES).unwrap();
        let found = ounce_formats::copies(&added, &format!("{SCREEN}.buil")).unwrap();
        assert_eq!(found.len(), COPIES);
        assert!(found.iter().all(|r| added[r.clone()] == ours[..]));
    }
}
