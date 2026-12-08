//! The HUD's and menus' layout archives: their colors written, each
//! checked first against the game's own archive.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, ensure};

use super::{Job, Kind, Write, hex};

/// `archive` with each of its layout jobs written, each checked first
/// against `game`, the archive as the game has it.
pub(super) fn paint_archive(archive: &[u8], game: &[u8], jobs: &[Job]) -> Result<Vec<u8>> {
    let mut data = archive.to_vec();
    for job in jobs {
        let at = check_layout(archive, game, job.write).with_context(|| job.palette.id)?;
        let rgb = job.goal.map(|c| c as f32 / 255.0);
        for at in at {
            ounce_formats::set_rgb(&mut data, at, rgb);
        }
    }
    Ok(data)
}

/// Where the entries `write` changes are in `archive`: each one holding
/// its color in a layout it names, in every copy. Fails unless the layouts
/// `game` (the archive as the game has it) holds too have as many as
/// recorded, or when a layout's copies differ. A layout the seed added (the
/// Randomizer tab's page) is painted with the rest but not counted.
pub(super) fn check_layout(archive: &[u8], game: &[u8], write: &Write) -> Result<Vec<usize>> {
    let Kind::Layout {
        prefix,
        vanilla,
        count,
        ..
    } = write.kind
    else {
        anyhow::bail!("not a layout");
    };
    let shows = |e: &&ounce_formats::layout::Entry| -> bool {
        (0..3).all(|i| (e.rgba[i] * 255.0).round() as u8 == vanilla[i])
    };
    let mut out = Vec::new();
    let mut per_layout = BTreeMap::new();
    let named = |n: &str| n.starts_with(prefix) && n.ends_with(LAYOUT);
    let games: BTreeSet<String> = (ounce_formats::copies_where(game, named)?.into_iter())
        .map(|(name, _)| name)
        .collect();
    let layouts = ounce_formats::copies_where(archive, named)?;
    for (name, copy) in layouts {
        let entries =
            ounce_formats::layout::palette(&archive[copy.clone()]).with_context(|| name.clone())?;
        let found: Vec<usize> = entries
            .iter()
            .filter(shows)
            .map(|e| copy.start + e.at)
            .collect();
        let first = *per_layout.entry(name.clone()).or_insert(found.len());
        ensure!(first == found.len(), "{name}'s copies differ");
        out.extend(found);
    }
    let got: usize = (per_layout.iter())
        .filter(|(name, _)| games.contains(*name))
        .map(|(_, n)| n)
        .sum();
    ensure!(
        got == count,
        "{} is in {got} entries of {prefix}* where {count} were recorded",
        hex(vanilla)
    );
    Ok(out)
}

/// A layout's file name ends so.
const LAYOUT: &str = ".buil";

#[cfg(test)]
mod tests {
    use ounce_formats::ModBuilder;

    use super::*;
    use crate::colors::{Colors, Picked, files, palette, write};
    use crate::game::Release;

    /// The menu text paints 1.0.0's layouts too, leaving out Zelda's
    /// Notes, which that build doesn't have.
    #[test]
    fn the_menu_text_paints_the_base_game_without_the_notes() {
        let Some(romfs) = crate::game::dev_dump_of(Release::V100) else {
            return;
        };
        let dir = scratch::dir("zootr-colors-base");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let colors: Colors = [("ui-text".to_owned(), Picked::of([230, 80, 170]))].into();
        write(&mut builder, &colors, &[]).unwrap();
        let written = builder.finish().unwrap();
        assert!(written.iter().any(|w| w == files::COMMON_UI), "{written:?}");
        assert!(!written.iter().any(|w| w == files::NOTES_UI), "{written:?}");
    }

    /// A layout the seed adds, as the Randomizer tab's page copies Key
    /// Items', is painted with the game's own, which alone are counted.
    #[test]
    fn a_layout_the_seed_adds_is_painted_but_not_counted() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = romfs.read(files::COMMON_UI).unwrap();
        let source = format!("{}.buil", crate::known::menu::KEY_ITEMS_LAYOUT.get());
        let copies = ounce_formats::copies(&game, &source).unwrap();
        let layout = &game[copies[0].clone()];
        let added =
            ounce_formats::add_file(&game, "FakeMenu_00.buil", layout, copies.len()).unwrap();
        let writes = palette("ui-text").unwrap().writes.iter();
        let common = writes.filter(
            |w| matches!(w.kind, Kind::Layout { archive, .. } if archive == files::COMMON_UI),
        );
        let mut checked = 0;
        for write in common {
            let theirs = check_layout(&game, &game, write).unwrap();
            let all = check_layout(&added, &game, write).unwrap();
            assert!(all.len() > theirs.len(), "the added layout is painted too");
            checked += 1;
        }
        assert!(checked > 0, "ui-text paints the Common layouts");
    }
}
