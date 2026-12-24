//! `zootr logic reviewed`: a place, or one room, signed off (hand-owned
//! places spec, A6).

use std::path::Path;

use anyhow::Result;

use zootr_game::durable;
use zootr_logic::rules::{Book, data};

pub(super) fn run(place: &str, room: Option<u32>, dir: &Path) -> Result<()> {
    let tree = data::read(dir)?;
    let book = Book::from_tree(&data::pairs(&tree))?;
    let files = zootr_logic::logic::reviewed::reviewed(&tree, &book, place, room)?;
    if files.is_empty() {
        println!("Nothing to clear: no entry there is unreviewed.");
    }
    for (path, text) in files {
        durable::replace(&dir.join(&path), text)?;
        println!("cleared {path}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use zootr_game::needs_names;
    use zootr_logic::rules::data::BUILT_IN;

    use super::*;

    /// A file cleared of its marks is a new one put in the old one's place,
    /// so a write that stops part way leaves the old one whole. A second
    /// link to the old one shows it was never written into.
    #[test]
    fn a_cleared_file_is_replaced_whole() {
        needs_names!();
        let dir = scratch::dir("zootr-cli-reviewed");
        for (path, text) in BUILT_IN {
            let path = dir.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let file = dir.join("areas/kakariko-village/map-child/links.drawn.toml");
        let was = std::fs::read(&file).unwrap();
        let kept = dir.join("kept");
        std::fs::hard_link(&file, &kept).unwrap();
        run("kakariko-village", None, &dir).unwrap();
        assert_ne!(std::fs::read(&file).unwrap(), was);
        assert_eq!(std::fs::read(&kept).unwrap(), was);
    }
}
