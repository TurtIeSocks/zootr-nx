//! Game Over's Try Again keeps Link's progress (#551), with
//! `keep-progress` on.
//!
//! The game's Try Again reloads the map, then wipes the game's state and
//! loads the newest save into it: everything since the last autosave is
//! lost, an Archipelago check already sent to the room among it. The
//! randomizers on the original game never lose it, since its Continue
//! keeps the save in memory and only puts Link back.
//!
//! So the graph's load step runs the after-load step alone: the map still
//! reloads and Life still comes back to three hearts, but nothing is wiped
//! or loaded. The map change's own resets still run: enemies come back.
//!
//! Without the load, `PlayerStatus.SavePos` is Link's last safe ground, not
//! the save's spot. So the map change names a spot: the arrival Link last
//! entered by, which the black screen rescue keeps in the save, as N64's
//! Continue does. Link stands on the spot itself: its walk-in, reserved
//! only by an event's map change, doesn't play. A name the map lacks
//! still lands him (live: the Deku Tree's entrance).

use anyhow::{Context, Result, ensure};
use ounce_formats::ainb::{File, Graph, Node, Value};
use ounce_romfs::{ModBuilder, Romfs};

use crate::known::{field, flag, menu};
use crate::saved::LAST_SPOT;
use crate::text::{Copies, CopyLine, Piece, Says};

/// Game Over's line for Try Again, and what it says now.
const TEXT: &str = "LayoutMsg/GameOver_00";
const LINE: &str = "0000";
const SAYS: &[Piece] = &[Piece::Words("Continue from this area.")];

/// Game Over's line under Try Again, which no longer loads the last save.
pub fn caption() -> Copies<'static> {
    let label = LINE.to_owned();
    let says = Says::Tagged(SAYS);
    let new = vec![CopyLine {
        label: label.clone(),
        sources: vec![label],
        says,
    }];
    Copies { file: TEXT, new }
}

/// The Try Again graph's path.
pub fn path() -> String {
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
    arrive_where_last_entered(&mut f, &source, &g)?;
    f.to_bytes()
}

/// Feeds the map change's spot from the rescue's last arrival, read by a
/// copy of the graph's query for the current map.
fn arrive_where_last_entered(f: &mut File, source: &File, g: &Graph) -> Result<()> {
    let change = f
        .find(field::CHANGE_BANC_MODULE.get())
        .context("Try Again changes no map")?;
    let current = (g.nodes.iter())
        .position(|n| reads(n, flag::SEQUENCE_CURRENT_BANC.get()))
        .context("Try Again reads no current map")?;
    let last = f.copy_node(source, current)?;
    // The spot of the last arrival that started.
    let name = Value::String(LAST_SPOT.name().into());
    f.set_input(last, field::GAME_DATA_FULL_NAME.get(), &name)?;
    let spot = field::OVERRIDE_TRAVERSE_START_POS_NAME.get();
    f.link(change, spot, last, "Value")
}

/// Whether `node` reads the GameData entry `name`.
fn reads(node: &Node, name: &str) -> bool {
    let full = field::GAME_DATA_FULL_NAME.get();
    (node.inputs.iter()).any(|i| i.name == full && i.value == Value::String(name.into()))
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

    #[test]
    fn try_again_arrives_where_link_last_entered() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let g = Graph::parse(&kept(&romfs.read(&path()).unwrap()).unwrap()).unwrap();
        let change = (g.nodes.iter()).find(|n| n.name == field::CHANGE_BANC_MODULE.get());
        let spot = field::OVERRIDE_TRAVERSE_START_POS_NAME.get();
        let input = (change.unwrap().inputs.iter())
            .find(|i| i.name == spot)
            .unwrap();
        let [from] = &input.sources[..] else {
            panic!("the spot has {} sources", input.sources.len());
        };
        assert!(reads(&g.nodes[from.node], LAST_SPOT.name()));
    }

    #[test]
    fn game_over_says_try_again_keeps_the_area() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let archives = crate::text::archives(&romfs).unwrap();
        let rel = archives.into_iter().find(|r| r.contains("USen")).unwrap();
        let data = crate::text::copied(&romfs.read(&rel).unwrap(), &rel, &caption()).unwrap();
        let sarc = roead::sarc::Sarc::new(&data).unwrap();
        let file = sarc.get_data(&format!("{TEXT}.msbt")).unwrap();
        let msbt = ounce_formats::Msbt::parse(file).unwrap();
        let parts = msbt.get(LINE).unwrap().unwrap();
        assert!(
            matches!(&parts[..], [ounce_formats::Part::Text(t)] if t == "Continue from this area."),
            "{parts:?}"
        );
    }
}
