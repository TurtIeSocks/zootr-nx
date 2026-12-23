//! The tree a file finds its names through, in event flows, models and
//! textures: a patricia tree keyed on bits counted from each name's end.

use anyhow::{Context, Result};

/// One name's node: the bit it tests, then the nodes to go on to where
/// that bit is 0 and where it's 1. The root's bit is -1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Node {
    pub(crate) bit: i32,
    pub(crate) left: u16,
    pub(crate) right: u16,
}

impl Node {
    /// Its eight bytes in a file.
    pub(crate) fn to_bytes(self) -> [u8; 8] {
        let mut out = [0; 8];
        out[..4].copy_from_slice(&self.bit.to_le_bytes());
        out[4..6].copy_from_slice(&self.left.to_le_bytes());
        out[6..].copy_from_slice(&self.right.to_le_bytes());
        out
    }

    /// The node `name` goes on to.
    fn toward(self, name: &[u8]) -> usize {
        usize::from(if bit(name, self.bit) {
            self.right
        } else {
            self.left
        })
    }
}

/// Bit `b` of `name`, counted from its last byte's lowest bit, and zero
/// past its start.
fn bit(name: &[u8], b: i32) -> bool {
    let byte = (b >> 3) as usize;
    b >= 0 && byte < name.len() && name[name.len() - 1 - byte] >> (b & 7) & 1 == 1
}

/// The nodes `name`'s walk ends between, held to those that test a bit
/// below `stop`: the last one passed and the one it leads to.
fn walk(nodes: &[Node], name: &[u8], stop: i32) -> (usize, usize) {
    let (mut from, mut to) = (0, usize::from(nodes[0].left));
    while nodes[from].bit < nodes[to].bit && nodes[to].bit < stop {
        (from, to) = (to, nodes[to].toward(name));
    }
    (from, to)
}

/// The nodes for `names`, root first and one for each in turn, split where
/// it parts from the name its walk ends on. An error on an empty name or
/// one given twice: a walk can't tell those apart.
pub(crate) fn tree(names: &[&[u8]]) -> Result<Vec<Node>> {
    let mut nodes = vec![Node {
        bit: -1,
        left: 0,
        right: 0,
    }];
    for (i, name) in names.iter().enumerate() {
        let new = u16::try_from(i + 1)?;
        let (_, near) = walk(&nodes, name, i32::MAX);
        let near = near.checked_sub(1).map_or(&[][..], |n| names[n]);
        let split = (0..8 * name.len().max(near.len()) as i32)
            .find(|&b| bit(name, b) != bit(near, b))
            .with_context(|| {
                let name = String::from_utf8_lossy(name);
                format!("a dictionary can't hold {name:?}: it's empty or there twice")
            })?;
        let (parent, rest) = walk(&nodes, name, split);
        let rest = rest as u16;
        let (left, right) = match bit(name, split) {
            true => (rest, new),
            false => (new, rest),
        };
        nodes.push(Node {
            bit: split,
            left,
            right,
        });
        let parent = &mut nodes[parent];
        match bit(name, parent.bit) {
            true => parent.right = new,
            false => parent.left = new,
        }
    }
    Ok(nodes)
}

/// Where `name`'s walk through `nodes` ends: the root is 0, the first name 1.
#[cfg(test)]
pub(crate) fn find(nodes: &[Node], name: &str) -> usize {
    walk(nodes, name.as_bytes(), i32::MAX).1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(names: &[&str]) -> Result<Vec<Node>> {
        tree(&names.iter().map(|n| n.as_bytes()).collect::<Vec<_>>())
    }

    #[test]
    fn walking_the_tree_finds_every_name() {
        let names = ["Walk", "Talk", "A", "AB", "BA", "Event10", "Event1", "Flag"];
        let nodes = of(&names).unwrap();
        for (i, name) in (1..).zip(names) {
            assert_eq!(find(&nodes, name), i, "{name}");
        }
    }

    #[test]
    fn a_name_given_twice_or_empty_is_refused() {
        for names in [&["Walk", "Walk"][..], &[""]] {
            assert!(of(names).is_err(), "{names:?}");
        }
    }

    #[test]
    fn a_node_is_its_bit_then_its_two_sides() {
        let node = Node {
            bit: -1,
            left: 1,
            right: 0x203,
        };
        assert_eq!(node.to_bytes(), [255, 255, 255, 255, 1, 0, 3, 2]);
    }
}
