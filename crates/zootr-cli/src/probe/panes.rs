//! `zootr probe panes` and `probe sarc`: a UI layout's panes (where each
//! sits and its size, which are text boxes, pictures or parts, each text
//! box's strings and each part's layout), and a SARC archive's table.

use std::path::Path;

use anyhow::{Context, Result};
use ounce_formats::Romfs;
use ounce_formats::layout::{Slot, Tree, pane_parent};

use crate::colors::files::COMMON_UI;

/// The root's dictionaries of panes and of each pane kind.
const PANES: usize = 0x20;
const KINDS: [(usize, &str); 3] = [(0x60, "picture"), (0x80, "text"), (0xc0, "part")];
/// A text record's and a part record's string fields.
const TEXT_FIELDS: [usize; 4] = [0, 0x10, 0x18, 0xa0];
const PART_LAYOUT: usize = 0;
/// A pane record's place in its parent (x, y; y up) and its size.
const PLACE: usize = 0x1c;
const SIZE: usize = 0x2c;

pub(super) fn panes(romfs: &Romfs, name: &str) -> Result<()> {
    let archive = romfs.read(COMMON_UI)?;
    let file = format!("{name}.buil");
    let copies = ounce_formats::copies(&archive, &file)?;
    let first = copies
        .first()
        .with_context(|| format!("no {file} in {COMMON_UI}"))?;
    let tree = Tree::parse(&archive[first.clone()])?;
    println!("{file}: {} copies", copies.len());
    let kinds: Vec<(&str, Vec<(String, usize)>)> = (KINDS.iter())
        .map(|&(slot, kind)| {
            let named = tree.dict(slot).map(|d| {
                (d.iter())
                    .map(|n| (tree.text(n.name).to_owned(), n.obj))
                    .collect()
            });
            Ok((kind, named?))
        })
        .collect::<Result<_>>()?;
    for (i, pane) in tree.dict(PANES)?.iter().enumerate() {
        let buf = tree.buf(pane.obj)?;
        let f = |at: usize| f32::from_le_bytes(buf[at..at + 4].try_into().unwrap());
        let pane = tree.text(pane.name);
        let hung = pane_parent(&tree, pane)?;
        let mut line = format!(
            "{i:4} {pane}  at ({}, {}) {}x{}",
            f(PLACE),
            f(PLACE + 4),
            f(SIZE),
            f(SIZE + 4)
        );
        if let Some(hung) = hung {
            line += &format!("  under {hung}");
        }
        for (kind, named) in &kinds {
            let Some(&(_, obj)) = named.iter().find(|(n, _)| n == pane) else {
                continue;
            };
            line += &format!("  [{kind}]");
            let fields: &[usize] = match *kind {
                "text" => &TEXT_FIELDS,
                "part" => &[PART_LAYOUT],
                _ => &[],
            };
            for &at in fields {
                if let Slot::Pool(p) = tree.slot(obj, at) {
                    line += &format!(" {at:#x}={:?}", tree.text(p));
                }
            }
        }
        println!("{line}");
    }
    Ok(())
}

/// `zootr probe sarc`: each SFAT node of the archive at `path` (a romfs
/// path): its name hash, name, data range and size. `out` gets the
/// archive, decompressed.
pub(super) fn sarc(romfs: &Romfs, path: &str, out: Option<&Path>) -> Result<()> {
    let data = romfs.read(path)?;
    if let Some(out) = out {
        std::fs::write(out, &data).with_context(|| format!("writing {}", out.display()))?;
    }
    for (i, e) in ounce_formats::table(&data)?.iter().enumerate() {
        let name = e.name.as_deref().unwrap_or("-");
        let (start, len) = (e.range.start, e.range.len());
        println!("{i:4} {:08x} {start:#9x} {len:8} {name}", e.hash);
    }
    Ok(())
}
