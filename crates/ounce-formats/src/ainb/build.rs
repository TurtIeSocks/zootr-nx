//! Building a graph of our own: a blank graph to start from, its commands
//! and modules, root nodes and the transitions between them.
//!
//! A transition plug holds the node it goes to and an index into the jump
//! table. A jump names the command a module's state end gives (`Next`,
//! `Main`), or names nothing: a plain hop when a node ends.

use anyhow::{Result, ensure};

use super::COMMAND_LEN;
use super::edit::CHILD;
use super::file::{File, set_word, slot, word};
use crate::murmur3;

/// A jump the game settles in the same frame (every jump in its files).
const POST_CALC: u32 = 0x8000_0000;
/// A jump that names no command.
const PLAIN: u32 = 1;
/// The plug kind a transition hangs on.
const TRANSITION: usize = 3;
/// A node entry's flag byte, and its bit for a command's or a jump's target.
const FLAGS: usize = 6;
const ROOT: u8 = 4;
/// A module list entry: path, category, instance count.
const MODULE_LEN: usize = 12;

/// Node kinds a graph is built from.
pub mod kind {
    /// Runs its children one after another, then its transition.
    pub const SEQUENTIAL: u16 = 2;
    /// Runs its children together.
    pub const SIMULTANEOUS: u16 = 3;
    /// Picks its `True` or `False` child by its `Input`.
    pub const BOOL_SELECTOR: u16 = 7;
    /// Ends a module with its `TransitionCommand`.
    pub const STATE_END: u16 = 400;
}

impl File {
    /// A graph named `name` with nothing in it, on `base`'s header and its
    /// empty blackboard. Add nodes, then a command for its root.
    pub fn blank(base: &File, name: &str) -> Result<File> {
        ensure!(
            base.attachments.data.is_empty() && base.exb.is_none(),
            "a base with attachments or expressions"
        );
        ensure!(
            base.blackboard.iter().all(|&b| b == 0),
            "a base with a blackboard"
        );
        let mut f = File {
            header: base.header,
            commands: Vec::new(),
            nodes: Vec::new(),
            blackboard: base.blackboard.clone(),
            attachments: super::file::Attachments {
                was: None,
                list: 0,
                data: Vec::new(),
            },
            properties: Default::default(),
            inputs: Default::default(),
            outputs: Default::default(),
            multi: Vec::new(),
            jumps: Vec::new(),
            queries: Vec::new(),
            exb: None,
            // Modules, actions, the blackboard id and its count, the
            // replacement table, a word, the enum relocations.
            rest: [
                vec![0; 4],
                vec![0; 4],
                vec![0; 8],
                [0u32.to_le_bytes(), u32::MAX.to_le_bytes()].concat(),
                vec![0; 4],
                vec![0; 4],
            ],
            pool: Vec::new(),
        };
        f.rename(name);
        Ok(f)
    }

    /// Names the graph `name`, under a blackboard id no game graph shares.
    pub fn rename(&mut self, name: &str) {
        let at = self.intern(name);
        set_word(&mut self.header, slot::FILENAME, at);
        set_word(&mut self.rest[2], 0, murmur3(name.as_bytes()));
    }

    /// Adds the command `name`, starting at `root`.
    pub fn add_command(&mut self, name: &str, root: usize) -> Result<()> {
        self.node(root)?;
        let mut entry = vec![0; COMMAND_LEN];
        set_word(&mut entry, 0, self.intern(name));
        let seed = format!("{}:{name}", self.name()?);
        for (k, part) in entry[4..0x14].chunks_mut(4).enumerate() {
            part.copy_from_slice(&murmur3(format!("{seed}#{k}").as_bytes()).to_le_bytes());
        }
        entry[0x14..0x16].copy_from_slice(&u16::try_from(root)?.to_le_bytes());
        self.commands.extend(entry);
        self.set_root(root, true)
    }

    /// The first node of kind `kind` (see [`kind`]).
    pub fn find_kind(&self, kind: u16) -> Option<usize> {
        self.nodes.iter().position(|n| n.kind() == kind)
    }

    /// Drops every child plug of `node`, so `add_child` lists its own.
    pub fn clear_children(&mut self, node: usize) -> Result<()> {
        self.node(node)?;
        self.nodes[node].plugs[CHILD].clear();
        Ok(())
    }

    /// Marks `node` as a target a command or jump may start at, or not.
    pub fn set_root(&mut self, node: usize, root: bool) -> Result<()> {
        self.node(node)?;
        let flags = &mut self.nodes[node].entry[FLAGS];
        match root {
            true => *flags |= ROOT,
            false => *flags &= !ROOT,
        }
        Ok(())
    }

    /// Lets the graph run the module at `path` (`Name.module.ainb`) of
    /// `category`, once at a time. A module already listed stays as is.
    pub fn add_module(&mut self, path: &str, category: &str) -> Result<()> {
        let (path, category) = (self.intern(path), self.intern(category));
        let list = &mut self.rest[0];
        let count = word(list, 0) as usize;
        ensure!(
            list.len() == 4 + count * MODULE_LEN,
            "a module list of {} bytes for {count}",
            list.len()
        );
        if list[4..].chunks(MODULE_LEN).any(|e| word(e, 0) == path) {
            return Ok(());
        }
        let mut entry = vec![0; MODULE_LEN];
        set_word(&mut entry, 0, path);
        set_word(&mut entry, 4, category);
        set_word(&mut entry, 8, 1);
        list.extend(entry);
        set_word(list, 0, count as u32 + 1);
        Ok(())
    }

    /// Sends `node` to `target` when it gives `command` (a module's state
    /// end), or, with none, when it ends. `target` becomes a root.
    pub fn add_transition(
        &mut self,
        node: usize,
        command: Option<&str>,
        target: usize,
    ) -> Result<()> {
        self.node(node)?;
        self.set_root(target, true)?;
        let jump = match command {
            Some(c) => [POST_CALC.to_le_bytes(), self.intern(c).to_le_bytes()].concat(),
            None => (POST_CALC | PLAIN).to_le_bytes().to_vec(),
        };
        let mut plug = vec![0; 8];
        set_word(&mut plug, 0, target as u32);
        set_word(&mut plug, 4, self.jumps.len() as u32);
        self.jumps.push(jump);
        self.nodes[node].plugs[TRANSITION].push(plug);
        Ok(())
    }

    /// Each transition out of `node`: its command (none for a plain one)
    /// and the node it goes to.
    pub fn transitions(&self, node: usize) -> Result<Vec<(Option<String>, usize)>> {
        let plugs = &self.node(node)?.plugs[TRANSITION];
        plugs
            .iter()
            .map(|p| {
                let jump = (self.jumps.get(word(p, 4) as usize))
                    .ok_or_else(|| anyhow::anyhow!("a jump past the table"))?;
                let command = match word(jump, 0) & !POST_CALC {
                    PLAIN => None,
                    _ => Some(self.str(word(jump, 4))?.to_owned()),
                };
                Ok((command, word(p, 0) as usize))
            })
            .collect()
    }

    /// Each module the graph lists, by path.
    pub fn modules(&self) -> Result<Vec<String>> {
        let list = &self.rest[0];
        (list[4..].chunks(MODULE_LEN))
            .map(|e| Ok(self.str(word(e, 0))?.to_owned()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::file::tests::{Fake, fake};

    const SIMULTANEOUS: u16 = 3;

    fn two() -> File {
        fake(vec![
            Fake {
                kind: SIMULTANEOUS,
                ..Default::default()
            },
            Fake {
                name: "OneshotFakeEnd",
                ..Default::default()
            },
        ])
    }

    #[test]
    fn a_blank_graph_comes_back_with_its_command_module_and_transitions() {
        let base = two();
        let mut f = File::blank(&base, "FakePage.module").unwrap();
        let root = f.copy_node(&base, 0).unwrap();
        let end = f.copy_node(&base, 1).unwrap();
        f.add_command("Root", root).unwrap();
        f.add_transition(end, None, root).unwrap();
        f.add_transition(end, Some("Next"), end).unwrap();
        f.add_module("FakeOther.module.ainb", "Sequence").unwrap();
        f.add_module("FakeOther.module.ainb", "Sequence").unwrap();

        let back = File::parse(&f.to_bytes().unwrap()).unwrap();
        assert_eq!(back.name().unwrap(), "FakePage.module");
        assert_eq!(back.root().unwrap(), root);
        assert_eq!(
            back.transitions(end).unwrap(),
            [(None, root), (Some("Next".to_owned()), end)]
        );
        assert_eq!(back.modules().unwrap(), ["FakeOther.module.ainb"]);
        assert_eq!(back.nodes[root].entry[FLAGS] & ROOT, ROOT);
        assert_eq!(back.to_bytes().unwrap(), f.to_bytes().unwrap());
    }
}
