//! `zootr logic missing`: the checks a hand-owned place's rooms don't list
//! yet, and an entry for each.

use std::path::Path;

use anyhow::Result;
use ounce_romfs::Romfs;

use zootr_derive::derive::rooms::beans::every_check;
use zootr_derive::map::missing::missing;
use zootr_game::durable;
use zootr_logic::rules::Book;
use zootr_logic::rules::rooms::MAIN;

/// Prints each check no room lists as a row: its placement, what holds it,
/// its map, where it stands, its room and part, and how far off the floor
/// it is. With `write`, each gets an unreviewed entry in its room's
/// `checks.drawn.toml`.
pub(super) fn run(romfs: &Romfs, write: bool, dir: &Path) -> Result<()> {
    let book = Book::load_from(dir)?;
    for m in missing(romfs, &book, &every_check(romfs)?)? {
        let (hash, [x, y, z]) = (m.check.placement(), m.at);
        let (leaf, part) = match &m.stands {
            Some((leaf, part)) => (leaf.as_str(), part.to_string()),
            None => ("-", "-".to_owned()),
        };
        println!(
            "{hash}\t{}\t{}\t{x:.1},{y:.1},{z:.1}\t{leaf}\t{part}\t{:.1}",
            m.check.holder, m.map, m.off
        );
        if let (true, Some((leaf, part))) = (write, &m.stands) {
            let path = dir.join(leaf).join("checks.drawn.toml");
            let had = std::fs::read_to_string(&path).unwrap_or_default();
            let zone = match *part {
                MAIN => String::new(),
                part => format!("part = \"{part}\"\n"),
            };
            let entry = format!("[[check]]\nhash = {hash}\n{zone}guess = true\n");
            let gap = if had.is_empty() { "" } else { "\n" };
            durable::replace(&path, format!("{had}{gap}{entry}"))?;
        }
    }
    Ok(())
}
