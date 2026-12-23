//! `zootr logic reviewed`: a place, or one room, signed off (hand-owned
//! places spec, A6).

use std::path::Path;

use anyhow::Result;

use zootr_logic::rules::{Book, data};

pub(super) fn run(place: &str, room: Option<u32>, dir: &Path) -> Result<()> {
    let tree = data::read(dir)?;
    let book = Book::from_tree(&data::pairs(&tree))?;
    let files = zootr_logic::logic::reviewed::reviewed(&tree, &book, place, room)?;
    if files.is_empty() {
        println!("Nothing to clear: no entry there is unreviewed.");
    }
    for (path, text) in files {
        std::fs::write(dir.join(&path), text)?;
        println!("cleared {path}");
    }
    Ok(())
}
