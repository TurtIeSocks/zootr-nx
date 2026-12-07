//! Game Over's Try Again keeps Link's progress (#551), in every seed.
//!
//! The game's Try Again reloads the map, then wipes the game's state and
//! loads the newest save into it: everything since the last autosave is
//! lost, an Archipelago check already sent to the room among it. The
//! randomizers on the original game never lose it, since its Continue
//! keeps the save in memory and only puts Link back.
//!
//! So the graph's load step runs the after-load step alone: the map still
//! reloads at the last save's spot and Life still comes back to three
//! hearts, but nothing is wiped or loaded.

use anyhow::{Context, Result, ensure};
use ounce_formats::ainb::{File, Graph};
use ounce_formats::{ModBuilder, Romfs};

use crate::known::{field, menu};

/// The Try Again graph's path.
fn path() -> String {
    format!("Sequence/{}.module.ainb", field::RETRY)
}

/// Writes Try Again's graph with its load step skipped.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    let rel = path();
    builder.write(&rel, &kept(&romfs.read(&rel)?)?)
}

/// `module` (Try Again's graph) with the node that wipes and loads the
/// save swapped for one running the after-load graph alone.
fn kept(module: &[u8]) -> Result<Vec<u8>> {
    let g = Graph::parse(module)?;
    let load = field::ON_LOAD_GAME_SAVE_DATA_MODULE.get();
    let loads: Vec<usize> = (g.nodes.iter().enumerate())
        .filter(|(_, n)| n.name == load)
        .map(|(i, _)| i)
        .collect();
    ensure!(
        loads.len() == 1,
        "Try Again loads a save {} times",
        loads.len()
    );
    let load = loads[0];
    let mut f = File::parse(module)?;
    let parent = parent_of(&f, load).context("nothing runs Try Again's load")?;
    let source = f.clone();
    let module = field::AFTER_LOAD_SAVE_DATA_MODULE.get();
    let after = f.copy_module(&source, load, module)?;
    f.repoint_child(parent, load, after)?;
    f.add_module(&format!("{module}.ainb"), menu::SEQUENCE.get())?;
    f.to_bytes()
}

/// The node with a child plug on `node`.
fn parent_of(f: &File, node: usize) -> Option<usize> {
    (0..f.node_count())
        .find(|&p| (f.children(p).ok().into_iter().flatten()).any(|(_, c)| c == node as i32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn try_again_settles_without_loading() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let new = kept(&romfs.read(&path()).unwrap()).unwrap();
        let (g, f) = (Graph::parse(&new).unwrap(), File::parse(&new).unwrap());
        let runs = |name: &str| {
            (g.nodes.iter().enumerate()).any(|(i, n)| n.name == name && parent_of(&f, i).is_some())
        };
        assert!(!runs(field::ON_LOAD_GAME_SAVE_DATA_MODULE.get()));
        assert!(runs(field::AFTER_LOAD_SAVE_DATA_MODULE.get()));
    }
}
