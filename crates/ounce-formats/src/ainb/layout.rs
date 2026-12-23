//! The numbers a graph's nodes go by: their kinds and flags, where an entry
//! keeps each field, what a plug hangs on, and the per-type tables their
//! properties, inputs and outputs are in.

use super::ParamType;
use crate::murmur3;

/// A command's entry, and a node's.
pub(super) const COMMAND_LEN: usize = 0x18;
pub(super) const NODE_LEN: usize = 0x3c;
/// A source node index at or below this points into the multi-source table.
pub(super) const MULTI: i16 = -100;

/// Node kinds.
pub mod kind {
    /// A node of a class, named by it.
    pub(in crate::ainb) const USER: u16 = 0;
    /// Picks a child by its int input.
    pub(in crate::ainb) const INT_SELECTOR: u16 = 1;
    /// Runs its children one after another, then its transition.
    pub const SEQUENTIAL: u16 = 2;
    /// Runs its children together.
    pub const SIMULTANEOUS: u16 = 3;
    /// Picks a child by its string input.
    pub(in crate::ainb) const STRING_SELECTOR: u16 = 5;
    /// Picks its `True` or `False` child by its `Input`.
    pub const BOOL_SELECTOR: u16 = 7;
    pub(in crate::ainb) const EXPRESSION: u16 = 20;
    /// Ends a module with its `TransitionCommand`.
    pub const STATE_END: u16 = 400;
}

/// Where a command keeps the node it starts at.
pub(super) const COMMAND_ROOT: usize = 0x14;

// Node entry fields.
pub(super) const INDEX: usize = 0x02;
pub(super) const ATTACHMENTS: usize = 0x04;
pub(super) const FLAGS: usize = 0x06;
pub(super) const NAME: usize = 0x08;
/// The node's body offset, rebuilt on write.
pub(super) const BODY: usize = 0x14;
pub(super) const EXPRESSIONS: usize = 0x18;
pub(super) const MULTI_COUNT: usize = 0x1c;
pub(super) const ATTACHMENT_BASE: usize = 0x20;
pub(super) const QUERY_BASE: usize = 0x24;
pub(super) const QUERY_COUNT: usize = 0x26;
/// The node's state offset, which only older versions use.
pub(super) const STATE: usize = 0x28;
pub(super) const GUID: usize = 0x2c;

// Bits of a node entry's flags.
/// A query: others wait on it.
pub(super) const QUERY: u8 = 1;
/// A module node, named by its module.
pub(super) const MODULE: u8 = 2;
/// A command's or a jump's target.
pub(super) const ROOT: u8 = 4;

// Plug kinds: what a node's plug record is for.
pub(super) const GENERIC: usize = 0;
pub(super) const CHILD: usize = 2;
pub(super) const TRANSITION: usize = 3;
pub(super) const STRINGS: usize = 4;
/// An int selector's linked input.
pub(super) const INTS: usize = 5;
/// Where an int selector's child plug keeps the value it matches.
pub(super) const CASE: usize = 0x0c;
/// Where a copied child plug points until it's set.
pub(super) const UNSET: i32 = -1;

/// What an input's source node reads when nothing is linked.
pub(super) const UNLINKED: i16 = -1;
/// An input's flag: it reads its own value, not a link.
pub(super) const USES_DEFAULT: u32 = 0x80_0000;
/// An input's flag: it holds its class's declared default, which the game
/// reads instead of the value.
pub(super) const DEFAULTED: u32 = 0x100_0000;
/// The flags of a property or input tied to its graph's blackboard or
/// expressions.
pub(super) const BOUND: u32 = 0xc200_0000;

/// An output's flag: something reads it.
pub(super) const READ: u32 = 0x8000_0000;
/// The flag bits in an output's name word.
pub(super) const OUTPUT_FLAGS: u32 = 0xc000_0000;

impl ParamType {
    /// How far a pointer's class name, after the entry's own name, pushes
    /// the fields behind it.
    fn class(self) -> usize {
        match self {
            ParamType::Pointer => 4,
            _ => 0,
        }
    }
    /// A property entry's value: after its name and flags.
    pub(super) fn property_value(self) -> usize {
        8 + self.class()
    }
    /// An input entry's source (node then output), flags and value.
    pub(super) fn input_fields(self) -> (usize, usize, usize) {
        let c = self.class();
        (4 + c, 8 + c, 12 + c)
    }
}

/// A param's table: one per type, of every node's entries of that type.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Table {
    Property,
    Input,
    Output,
}

impl Table {
    pub(super) const ALL: [Table; 3] = [Table::Property, Table::Input, Table::Output];

    /// An entry's length.
    pub(super) fn len(self, ty: ParamType) -> usize {
        match (self, ty) {
            (Table::Property, ParamType::Vec3) => 0x14,
            (Table::Property, _) => 0xc,
            (Table::Input, ParamType::Vec3) => 0x18,
            (Table::Input, ParamType::Pointer) => 0x14,
            (Table::Input, _) => 0x10,
            (Table::Output, ParamType::Pointer) => 8,
            (Table::Output, _) => 4,
        }
    }

    /// Where an entry keeps its strings.
    pub(super) fn strings(self, ty: ParamType) -> &'static [usize] {
        match (self, ty) {
            (_, ParamType::Pointer) => &[0, 4],
            (Table::Property, ParamType::String) => &[0, 8],
            (Table::Input, ParamType::String) => &[0, 12],
            _ => &[0],
        }
    }

    /// The flag bits sharing an entry's string word at `at`.
    pub(super) fn string_flags(self, at: usize) -> u32 {
        match (self, at) {
            (Table::Output, 0) => OUTPUT_FLAGS,
            _ => 0,
        }
    }

    /// Where an entry keeps its flags.
    pub(super) fn flags(self, ty: ParamType) -> Option<usize> {
        match self {
            Table::Property => Some(ty.property_value() - 4),
            Table::Input => Some(ty.input_fields().1),
            Table::Output => None,
        }
    }

    /// Which word of a node's body holds where its entries of type `t`
    /// start. The next one holds how many there are.
    pub(super) fn param(self, t: usize) -> usize {
        match self {
            Table::Property => 2 * t,
            Table::Input => 12 + 4 * t,
            Table::Output => 14 + 4 * t,
        }
    }
}

/// A multi-source entry: a source, then a word the game leaves 0.
pub(super) const SOURCE_LEN: usize = 8;

/// A source as an input's entry or the multi-source table holds it: a node,
/// then which of its outputs of the input's type.
pub(super) fn source_bytes(node: i16, output: i16) -> [u8; 4] {
    let ([a, b], [c, d]) = (node.to_le_bytes(), output.to_le_bytes());
    [a, b, c, d]
}

/// An id made from `seed`, the same on every run.
pub(super) fn guid(seed: &str) -> [u8; 16] {
    let mut guid = [0; 16];
    for (k, part) in guid.chunks_mut(4).enumerate() {
        part.copy_from_slice(&murmur3(format!("{seed}#{k}")).to_le_bytes());
    }
    guid
}

/// [`source_bytes`] read back from the start of `e`.
pub(super) fn source_of(e: &[u8]) -> (i16, i16) {
    let half = |at: usize| i16::from_le_bytes([e[at], e[at + 1]]);
    (half(0), half(2))
}
