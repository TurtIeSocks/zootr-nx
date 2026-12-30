//! An AINB file as its sections, so a graph can grow. `File::parse` then
//! `to_bytes` gives back the same bytes, and a node added in between moves
//! every section after it.
//!
//! Sections nothing here edits stay bytes. The header's counts and
//! offsets, each node body's plug offsets and the jump table's offsets are
//! rebuilt on write. Attachments hold absolute offsets this doesn't track:
//! a file with them round-trips, but can't grow.

use std::ops::Range;

use anyhow::{Context, Result, ensure};

use super::TYPES;
use super::layout::{BODY, COMMAND_LEN, COMMAND_ROOT, FLAGS, NODE_LEN, QUERY, STATE, Table};
use crate::reader::Reader;

const MAGIC: &[u8; 4] = b"AIB ";
const MIN_VERSION: u32 = 0x407;
/// The header's length.
const HEADER: usize = 0x74;

/// A node body's property and input/output base and count per type.
pub(super) const PARAMS: usize = 0x24;
/// Plug kinds, each with a count and a base in the node body.
pub(super) const PLUG_KINDS: usize = 10;
const PLUG_TABLE: usize = PARAMS * 4 + PLUG_KINDS * 2;

/// Where the header keeps each count and section offset.
pub(super) mod slot {
    pub const FILENAME: usize = 0x08;
    pub const COMMANDS: usize = 0x0c;
    pub const NODES: usize = 0x10;
    pub const QUERY_NODES: usize = 0x14;
    pub const BLACKBOARD: usize = 0x20;
    pub const POOL: usize = 0x24;
    pub const ENUMS: usize = 0x28;
    pub const PROPERTIES: usize = 0x2c;
    pub const JUMPS: usize = 0x30;
    pub const IO: usize = 0x34;
    pub const MULTI: usize = 0x38;
    pub const ATTACHMENT_LIST: usize = 0x3c;
    pub const ATTACHMENT_SLOTS: usize = 0x40;
    pub const EXB: usize = 0x44;
    pub const REPLACEMENTS: usize = 0x48;
    pub const QUERIES: usize = 0x4c;
    /// Always the jump table's offset again.
    pub const JUMPS_AGAIN: usize = 0x50;
    pub const ZERO: usize = 0x54;
    /// A section only older games use.
    pub const OLD: usize = 0x58;
    pub const MODULES: usize = 0x5c;
    pub const ACTIONS: usize = 0x68;
    pub const TAIL: usize = 0x6c;
    pub const IDS: usize = 0x70;

    /// Every slot rebuilt on write, cleared in a parsed header. The
    /// attachment count (0x18) and the output node count (0x1c), which in
    /// some files isn't quite the module outputs, stay as read.
    pub const DERIVED: [usize; 21] = [
        COMMANDS,
        NODES,
        QUERY_NODES,
        BLACKBOARD,
        POOL,
        ENUMS,
        PROPERTIES,
        JUMPS,
        IO,
        MULTI,
        ATTACHMENT_LIST,
        ATTACHMENT_SLOTS,
        EXB,
        REPLACEMENTS,
        QUERIES,
        JUMPS_AGAIN,
        MODULES,
        ACTIONS,
        TAIL,
        IDS,
        OLD,
    ];

    /// The small sections between the expressions and the pool, in order.
    pub const REST: [usize; 6] = [MODULES, ACTIONS, IDS, REPLACEMENTS, TAIL, ENUMS];

    /// The sections after the input/output table, in file order. The
    /// expression binary is the one that may be missing.
    pub const LATE: [usize; 11] = [
        MULTI,
        JUMPS,
        QUERIES,
        EXB,
        MODULES,
        ACTIONS,
        IDS,
        REPLACEMENTS,
        TAIL,
        ENUMS,
        POOL,
    ];
}

/// The replacement table, in [`File::rest`]: the parts cut from a graph as
/// it loads.
const REPLACEMENTS: usize = 3;
/// Where it says how many nodes are left, or -1 with none cut.
const NODES_LEFT: usize = 4;

/// The little-endian word at `at`.
pub(super) fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

pub(super) fn set_word(bytes: &mut [u8], at: usize, v: u32) {
    bytes[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

/// A plug record's shortest: the node it points at, then its name.
const PLUG_MIN: usize = 8;

/// Each kind's plug records, each starting with the node it points at.
pub(super) type Plugs = [Vec<Vec<u8>>; PLUG_KINDS];

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Node {
    /// The node's entry, with its body offset cleared.
    pub entry: [u8; NODE_LEN],
    /// Per type, the property base and count, then per type the input
    /// base and count and the output base and count.
    pub params: [u32; PARAMS],
    /// Each kind's plug records, each starting with the node it points at.
    pub plugs: Plugs,
}

impl Node {
    pub fn kind(&self) -> u16 {
        u16::from_le_bytes([self.entry[0], self.entry[1]])
    }
    pub fn is_query(&self) -> bool {
        self.entry[FLAGS] & QUERY != 0
    }
    pub fn u16_at(&self, at: usize) -> u16 {
        u16::from_le_bytes([self.entry[at], self.entry[at + 1]])
    }
    pub fn u32_at(&self, at: usize) -> u32 {
        word(&self.entry, at)
    }
    pub fn set_u16(&mut self, at: usize, v: u16) {
        self.entry[at..at + 2].copy_from_slice(&v.to_le_bytes());
    }
    pub fn set_u32(&mut self, at: usize, v: u32) {
        set_word(&mut self.entry, at, v);
    }

    /// Which of type `t`'s entries in `table` are this node's.
    pub fn range(&self, table: Table, t: usize) -> Range<usize> {
        let at = table.param(t);
        let (base, count) = (self.params[at] as usize, self.params[at + 1] as usize);
        base..base + count
    }

    fn parse(r: &Reader, at: usize, end: usize) -> Result<([u32; PARAMS], Plugs)> {
        let mut params = [0; PARAMS];
        for (i, p) in params.iter_mut().enumerate() {
            *p = r.u32(at + i * 4)?;
        }
        let mut plugs = Plugs::default();
        let counts = r.bytes(at + PARAMS * 4, PLUG_KINDS * 2)?;
        let total: usize = counts.chunks(2).map(|c| c[0] as usize).sum();
        let table = at + PLUG_TABLE;
        let mut next = table + 4 * total;
        let mut i = 0;
        for (kind, c) in counts.chunks(2).enumerate() {
            ensure!(c[1] as usize == i, "plug kinds out of order at {at:#x}");
            for _ in 0..c[0] {
                let start = r.u32(table + 4 * i)? as usize;
                ensure!(start == next, "plug records out of order at {at:#x}");
                i += 1;
                next = match i < total {
                    true => r.u32(table + 4 * i)? as usize,
                    false => end,
                };
                ensure!(
                    next >= start + PLUG_MIN && (next - start).is_multiple_of(4),
                    "a plug record at {start:#x} too short or not in words"
                );
                plugs[kind].push(r.bytes(start, next - start)?.to_vec());
            }
        }
        ensure!(next == end, "a node body at {at:#x} ends short of the next");
        Ok((params, plugs))
    }

    fn write(&self, out: &mut Vec<u8>) -> Result<()> {
        let at = out.len();
        out.extend(self.params.iter().flat_map(|p| p.to_le_bytes()));
        let mut base = 0usize;
        for kind in &self.plugs {
            let byte = |n: usize| u8::try_from(n).context("more than 255 plugs");
            out.extend([byte(kind.len())?, byte(base)?]);
            base += kind.len();
        }
        let mut next = at + PLUG_TABLE + 4 * base;
        for record in self.plugs.iter().flatten() {
            out.extend((next as u32).to_le_bytes());
            next += record.len();
        }
        out.extend(self.plugs.iter().flatten().flatten());
        Ok(())
    }
}

/// Attachments and their parameter blocks, with the offsets inside them.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Attachments {
    /// Where the section sat when read, when it holds anything: offsets
    /// inside it point there.
    pub(super) was: Option<usize>,
    /// The attachment list's offset from the section's start.
    pub(super) list: usize,
    pub(super) data: Vec<u8>,
}

/// A graph as the file's sections, each as bytes but the nodes: what an edit
/// changes, and [`File::to_bytes`] lays out again.
#[derive(Clone, Debug, PartialEq)]
pub struct File {
    /// The header, with every count and offset rebuilt on write cleared.
    pub(super) header: [u8; HEADER],
    pub(super) commands: Vec<u8>,
    pub(super) nodes: Vec<Node>,
    pub(super) blackboard: Vec<u8>,
    pub(super) attachments: Attachments,
    /// Each type's property entries.
    pub(super) properties: [Vec<u8>; 6],
    pub(super) inputs: [Vec<u8>; 6],
    pub(super) outputs: [Vec<u8>; 6],
    pub(super) multi: Vec<u8>,
    pub(super) jumps: Vec<Vec<u8>>,
    pub(super) queries: Vec<u8>,
    pub(super) exb: Option<Vec<u8>>,
    /// Modules, actions, the blackboard ids, the replacement table, an
    /// unknown word and the enum relocations, in file order.
    pub(super) rest: [Vec<u8>; 6],
    pub(super) pool: Vec<u8>,
}

impl File {
    /// The node the graph's first command starts at: its root.
    pub fn root(&self) -> Result<usize> {
        ensure!(
            self.commands.len() >= COMMAND_LEN,
            "a graph without a command"
        );
        let root = [self.commands[COMMAND_ROOT], self.commands[COMMAND_ROOT + 1]];
        Ok(u16::from_le_bytes(root) as usize)
    }

    /// Puts `node` on the end. A graph whose last nodes are cut as it loads
    /// says how many are left, and the game makes room for no more: a node
    /// past them ran as nothing, and stopped the graph (played: a Deku Baba
    /// at no life that never died). So the count takes in every node, the cut
    /// ones too, since they're no longer the last.
    pub(super) fn push_node(&mut self, node: Node) -> Result<()> {
        let left = &mut self.rest[REPLACEMENTS][NODES_LEFT..NODES_LEFT + 2];
        self.nodes.push(node);
        if i16::from_le_bytes([left[0], left[1]]) >= 0 {
            let count = i16::try_from(self.nodes.len()).context("too many nodes")?;
            left.copy_from_slice(&count.to_le_bytes());
        }
        Ok(())
    }

    /// A file on `header` and `blackboard` with nothing else in it.
    pub(super) fn empty(header: [u8; HEADER], blackboard: Vec<u8>) -> Self {
        Self {
            header,
            commands: Vec::new(),
            nodes: Vec::new(),
            blackboard,
            attachments: Attachments {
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
        }
    }

    pub fn parse(data: &[u8]) -> Result<Self> {
        let r = Reader(data);
        ensure!(r.bytes(0, 4)? == MAGIC, "not an AINB file");
        let version = r.u32(4)?;
        ensure!(
            version >= MIN_VERSION,
            "unsupported AINB version {version:#x}"
        );
        let slot_at = |s: usize| slot_at(&r, s);
        ensure!(slot_at(slot::ZERO)? == 0, "an unknown header word set");
        ensure!(slot_at(slot::OLD)? == 0, "a section only older games use");
        ensure!(
            slot_at(slot::JUMPS_AGAIN)? == slot_at(slot::JUMPS)?,
            "two jump tables"
        );
        ensure!(slot_at(slot::REPLACEMENTS)? != 0, "no replacement table");

        let commands = HEADER..HEADER + COMMAND_LEN * slot_at(slot::COMMANDS)?;
        let blackboard = slot_at(slot::BLACKBOARD)?;
        let (nodes, first_body) = nodes(&r, commands.end, blackboard)?;
        let blackboard_len =
            (first_body.checked_sub(blackboard)).context("a node body before the blackboard")?;

        let properties = slot_at(slot::PROPERTIES)?;
        let io = slot_at(slot::IO)?;
        let late = slot::LATE
            .iter()
            .map(|&s| slot_at(s))
            .collect::<Result<Vec<_>>>()?;
        let props = sections(&r, properties, TYPES.len(), io, "property")?;
        let io = sections(&r, io, 2 * TYPES.len(), late[0], "input/output")?;
        let (mut inputs, mut outputs): ([Vec<u8>; 6], [Vec<u8>; 6]) = Default::default();
        for (i, v) in io.into_iter().enumerate() {
            match i % 2 {
                0 => inputs[i / 2] = v,
                _ => outputs[i / 2] = v,
            }
        }
        let Late {
            multi,
            jumps,
            queries,
            exb,
            rest,
            pool,
        } = Late::parse(&r, &late)?;

        let mut header: [u8; HEADER] = r.bytes(0, HEADER)?.try_into()?;
        for s in slot::DERIVED {
            header[s..s + 4].fill(0);
        }
        let file = Self {
            header,
            commands: r.bytes(commands.start, commands.len())?.to_vec(),
            nodes,
            blackboard: r.bytes(blackboard, blackboard_len)?.to_vec(),
            attachments: Attachments::parse(&r, properties)?,
            properties: props
                .try_into()
                .map_err(|_| anyhow::anyhow!("property table"))?,
            inputs,
            outputs,
            multi,
            jumps,
            queries,
            exb,
            rest,
            pool,
        };
        for (t, ty) in TYPES.iter().enumerate() {
            for table in Table::ALL {
                let len = file.table(table, t).len();
                ensure!(
                    len.is_multiple_of(table.len(*ty)),
                    "a {ty:?} {table:?} table of {len:#x} bytes"
                );
            }
        }
        file.check_lists()?;
        ensure!(
            file.rest[REPLACEMENTS].len() >= NODES_LEFT + 4,
            "a short replacement table"
        );
        Ok(file)
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        if let Some((n, name)) = self.unset() {
            anyhow::bail!("node {n}'s child plug {name:?} points nowhere");
        }
        let mut out = self.header.to_vec();
        let queries = self.nodes.iter().filter(|n| n.is_query()).count();
        put(&mut out, slot::COMMANDS, self.commands.len() / COMMAND_LEN);
        put(&mut out, slot::NODES, self.nodes.len());
        put(&mut out, slot::QUERY_NODES, queries);
        out.extend(&self.commands);
        let entries = out.len();
        out.resize(entries + NODE_LEN * self.nodes.len(), 0);
        here(&mut out, slot::BLACKBOARD);
        out.extend(&self.blackboard);
        for (n, node) in self.nodes.iter().enumerate() {
            let at = entries + n * NODE_LEN;
            out[at..at + NODE_LEN].copy_from_slice(&node.entry);
            let body = out.len();
            put(&mut out, at + BODY, body);
            node.write(&mut out)?;
        }

        let slots = out.len();
        let attachments = self.attachments.at(slots)?;
        put(&mut out, slot::ATTACHMENT_SLOTS, slots);
        put(
            &mut out,
            slot::ATTACHMENT_LIST,
            slots + self.attachments.list,
        );
        out.extend(&attachments);

        here(&mut out, slot::PROPERTIES);
        table(&mut out, self.properties.iter());
        here(&mut out, slot::IO);
        let io = self.inputs.iter().zip(&self.outputs);
        table(&mut out, io.flat_map(|(i, o)| [i, o]));

        here(&mut out, slot::MULTI);
        out.extend(&self.multi);
        here(&mut out, slot::JUMPS);
        here(&mut out, slot::JUMPS_AGAIN);
        table(&mut out, self.jumps.iter());
        here(&mut out, slot::QUERIES);
        out.extend(&self.queries);
        if let Some(exb) = &self.exb {
            here(&mut out, slot::EXB);
            out.extend(exb);
        }
        for (&s, data) in slot::REST.iter().zip(&self.rest) {
            here(&mut out, s);
            out.extend(data);
        }
        here(&mut out, slot::POOL);
        out.extend(&self.pool);
        Ok(out)
    }

    /// Every node's type `t` entries.
    pub(super) fn table(&self, table: Table, t: usize) -> &Vec<u8> {
        match table {
            Table::Property => &self.properties[t],
            Table::Input => &self.inputs[t],
            Table::Output => &self.outputs[t],
        }
    }

    pub(super) fn table_mut(&mut self, table: Table, t: usize) -> &mut Vec<u8> {
        match table {
            Table::Property => &mut self.properties[t],
            Table::Input => &mut self.inputs[t],
            Table::Output => &mut self.outputs[t],
        }
    }

    /// Entry `i` of a type `t` table.
    pub(super) fn entry(&self, table: Table, t: usize, i: usize) -> Result<&[u8]> {
        let len = table.len(TYPES[t]);
        let entry = self.table(table, t).get(i * len..(i + 1) * len);
        entry.context("an entry past its table")
    }

    pub(super) fn entry_mut(&mut self, table: Table, t: usize, i: usize) -> Result<&mut [u8]> {
        let len = table.len(TYPES[t]);
        let entry = (self.table_mut(table, t)).get_mut(i * len..(i + 1) * len);
        entry.context("an entry past its table")
    }

    /// The name of `e`, an entry of `table`.
    pub(super) fn name_of(&self, table: Table, e: &[u8]) -> Result<&str> {
        self.str(word(e, 0) & !table.string_flags(0))
    }

    /// The string at `offset` in the pool.
    pub(super) fn str(&self, offset: u32) -> Result<&str> {
        Reader(&self.pool).cstr(offset as usize)
    }

    /// `s`'s offset in the pool, added to its end if it isn't there.
    pub(super) fn intern(&mut self, s: &str) -> u32 {
        let mut at = 0;
        while let Ok(held) = Reader(&self.pool).nul_terminated(at) {
            if held == s.as_bytes() {
                return at as u32;
            }
            at += held.len() + 1;
        }
        let end = self.pool.len() as u32;
        self.pool.extend(s.as_bytes());
        self.pool.push(0);
        end
    }

    /// The file's own name, from its header.
    pub(super) fn name(&self) -> Result<&str> {
        self.str(word(&self.header, slot::FILENAME))
    }
}

/// Header slot `s`'s count or offset.
fn slot_at(r: &Reader, s: usize) -> Result<usize> {
    Ok(r.u32(s)? as usize)
}

/// The `n` words of the offset table at `at`.
fn offsets(r: &Reader, at: usize, n: usize) -> Result<Vec<usize>> {
    (0..n).map(|i| Ok(r.u32(at + 4 * i)? as usize)).collect()
}

/// The node entries starting at `entries`, which the blackboard follows,
/// each with its body. Also gives where the first body starts.
fn nodes(r: &Reader, entries: usize, blackboard: usize) -> Result<(Vec<Node>, usize)> {
    let count = slot_at(r, slot::NODES)?;
    ensure!(
        blackboard == entries + NODE_LEN * count,
        "the blackboard isn't after the nodes"
    );
    let bodies = (0..count)
        .map(|n| r.u32(entries + n * NODE_LEN + BODY).map(|b| b as usize))
        .chain([slot_at(r, slot::ATTACHMENT_SLOTS)])
        .collect::<Result<Vec<_>>>()?;
    let mut nodes = Vec::with_capacity(count);
    for n in 0..count {
        let at = entries + n * NODE_LEN;
        let mut entry: [u8; NODE_LEN] = r.bytes(at, NODE_LEN)?.try_into()?;
        ensure!(r.u16(at + 2)? as usize == n, "node {n} has another index");
        ensure!(r.u32(at + STATE)? == 0, "node {n} has a state");
        entry[BODY..BODY + 4].fill(0);
        let (params, plugs) = Node::parse(r, bodies[n], bodies[n + 1])?;
        nodes.push(Node {
            entry,
            params,
            plugs,
        });
    }
    Ok((nodes, bodies[0]))
}

/// The `n` parts of the `what` table at `at`, the last running to `end`.
/// Its offsets come first, right before the parts.
fn sections(r: &Reader, at: usize, n: usize, end: usize, what: &str) -> Result<Vec<Vec<u8>>> {
    let mut starts = offsets(r, at, n)?;
    ensure!(starts[0] == at + 4 * n, "the {what} table has a gap");
    starts.push(end);
    slices(r, &starts)
}

impl Attachments {
    /// The section from the attachment slots to the property table at
    /// `properties`.
    fn parse(r: &Reader, properties: usize) -> Result<Self> {
        let slots = slot_at(r, slot::ATTACHMENT_SLOTS)?;
        let list = slot_at(r, slot::ATTACHMENT_LIST)?;
        ensure!(
            (slots..=properties).contains(&list),
            "attachments out of order"
        );
        let data = r.bytes(slots, properties - slots)?.to_vec();
        Ok(Self {
            was: (!data.is_empty()).then_some(slots),
            list: list - slots,
            data,
        })
    }

    /// The section's bytes with its offsets moved to `slots`. The list has a
    /// record for each attachment, which points at its block, and the blocks
    /// follow. One without parameters worked out as the graph runs points at
    /// the section's end for each type of them. Any other can't move.
    fn at(&self, slots: usize) -> Result<Vec<u8>> {
        const RECORD: usize = 0x10;
        const BLOCK: usize = 0x64;
        const TYPES: std::ops::Range<usize> = 0..6;
        let mut data = self.data.clone();
        let Some(was) = self.was.filter(|was| *was != slots) else {
            return Ok(data);
        };
        let held = data.len() - self.list;
        let count = held / (RECORD + BLOCK);
        let mut fits = held == count * (RECORD + BLOCK);
        for n in 0..count {
            let block = self.list + count * RECORD + n * BLOCK;
            let ends = TYPES.map(|t| (block + 0x38 + 8 * t, self.data.len()));
            let record = self.list + n * RECORD + 4;
            for (at, to) in std::iter::once((record, block)).chain(ends) {
                fits = fits && word(&data, at) as usize == was + to;
                if fits {
                    put(&mut data, at, slots + to);
                }
            }
        }
        ensure!(fits, "can't move this graph's attachments");
        Ok(data)
    }
}

/// The sections after the input/output table.
struct Late {
    multi: Vec<u8>,
    jumps: Vec<Vec<u8>>,
    queries: Vec<u8>,
    exb: Option<Vec<u8>>,
    rest: [Vec<u8>; 6],
    pool: Vec<u8>,
}

impl Late {
    /// The sections at `late`, the offsets of `slot::LATE`.
    fn parse(r: &Reader, late: &[usize]) -> Result<Self> {
        let mut starts: Vec<usize> = late.iter().copied().filter(|&s| s != 0).collect();
        starts.push(r.0.len());
        let mut late = slices(r, &starts)?.into_iter();
        let mut next = || late.next().context("a section missing");
        let multi = next()?;
        let jump_table = next()?;
        let queries = next()?;
        let exb = match slot_at(r, slot::EXB)? {
            0 => None,
            _ => Some(next()?),
        };
        let rest = [next()?, next()?, next()?, next()?, next()?, next()?];
        let pool = next()?;
        ensure!(rest[5] == [0; 4], "enum relocations");

        let jumps = match jump_table.is_empty() {
            true => Vec::new(),
            false => {
                let jumps_at = slot_at(r, slot::JUMPS)?;
                let first = r.u32(jumps_at)? as usize;
                let len = (first.checked_sub(jumps_at)).context("a jump before its table")?;
                let mut starts = offsets(r, jumps_at, len / 4)?;
                starts.push(jumps_at + jump_table.len());
                slices(r, &starts)?
            }
        };
        Ok(Self {
            multi,
            jumps,
            queries,
            exb,
            rest,
            pool,
        })
    }
}

/// The bytes between each start and the next, the last start ending them.
fn slices(r: &Reader, starts: &[usize]) -> Result<Vec<Vec<u8>>> {
    starts
        .windows(2)
        .map(|w| {
            ensure!(w[0] <= w[1], "sections out of order at {:#x}", w[0]);
            Ok(r.bytes(w[0], w[1] - w[0])?.to_vec())
        })
        .collect()
}

fn put(out: &mut [u8], at: usize, v: usize) {
    set_word(out, at, v as u32);
}

/// Points header slot `s` at the end of `out`.
fn here(out: &mut [u8], s: usize) {
    let at = out.len();
    put(out, s, at);
}

/// A table of absolute offsets, one per part, then the parts.
fn table<'a>(out: &mut Vec<u8>, parts: impl Iterator<Item = &'a Vec<u8>> + Clone) {
    let mut next = out.len() + 4 * parts.clone().count();
    for part in parts.clone() {
        out.extend((next as u32).to_le_bytes());
        next += part.len();
    }
    out.extend(parts.flatten());
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::ainb::ParamType;
    use crate::ainb::layout::{INDEX, NAME, QUERY_BASE, QUERY_COUNT, UNLINKED, USES_DEFAULT};

    /// An input's type, name, and the node and output feeding it.
    pub type FakeInput = (ParamType, &'static str, Option<(i16, i16)>);

    /// A made-up node: its kind, flags (1 for a query), class name,
    /// properties, inputs (unlinked, or fed by a node's output), outputs,
    /// plugs (kind, target, name, length) and query places.
    #[derive(Default)]
    pub struct Fake {
        pub kind: u16,
        pub flags: u8,
        pub name: &'static str,
        pub props: Vec<(ParamType, &'static str)>,
        pub inputs: Vec<FakeInput>,
        pub outputs: Vec<(ParamType, &'static str)>,
        pub plugs: Vec<(usize, i32, &'static str, usize)>,
        pub queries: Vec<u16>,
    }

    pub fn le(words: &[u32]) -> Vec<u8> {
        words.iter().flat_map(|w| w.to_le_bytes()).collect()
    }

    /// A graph of `nodes` named `FakeGraph`, every other section empty.
    pub fn fake(nodes: Vec<Fake>) -> File {
        let mut header = [0; HEADER];
        header[..4].copy_from_slice(MAGIC);
        header[4..8].copy_from_slice(&0x408u32.to_le_bytes());
        let mut f = File::empty(header, vec![0; 0x38]);
        let name = f.intern("FakeGraph");
        set_word(&mut f.header, slot::FILENAME, name);
        for (n, fake) in nodes.into_iter().enumerate() {
            let mut node = Node {
                entry: [0; NODE_LEN],
                params: [0; PARAMS],
                plugs: Default::default(),
            };
            node.set_u16(0, fake.kind);
            node.set_u16(INDEX, n as u16);
            node.entry[FLAGS] = fake.flags;
            node.set_u32(NAME, f.intern(fake.name));
            if !fake.queries.is_empty() {
                node.set_u16(QUERY_BASE, (f.queries.len() / 4) as u16);
                node.set_u16(QUERY_COUNT, fake.queries.len() as u16);
            }
            for q in &fake.queries {
                f.queries.extend(le(&[*q as u32]));
            }
            for (t, &ty) in TYPES.iter().enumerate() {
                let class = f.intern("FakeClass");
                for table in Table::ALL {
                    let held = f.table(table, t).len() / table.len(ty);
                    node.params[table.param(t)] = held as u32;
                }
                for (_, name) in fake.props.iter().filter(|p| p.0 == ty) {
                    let name = f.intern(name);
                    let words = match ty {
                        ParamType::Pointer => vec![name, class, 0],
                        ParamType::Vec3 => vec![name, 0, 0, 0, 0],
                        _ => vec![name, 0, 0],
                    };
                    f.properties[t].extend(le(&words));
                    node.params[Table::Property.param(t) + 1] += 1;
                }
                for (_, name, source) in fake.inputs.iter().filter(|i| i.0 == ty) {
                    let name = f.intern(name);
                    let (from, out) = source.unwrap_or((UNLINKED, 0));
                    let link = (from as u16 as u32) | ((out as u16 as u32) << 16);
                    let flags = if source.is_some() { 0 } else { USES_DEFAULT };
                    let empty = f.intern("");
                    let words = match ty {
                        ParamType::Pointer => vec![name, class, link, flags, 0],
                        ParamType::Vec3 => vec![name, link, flags, 0, 0, 0],
                        ParamType::String => vec![name, link, flags, empty],
                        _ => vec![name, link, flags, 0],
                    };
                    f.inputs[t].extend(le(&words));
                    node.params[Table::Input.param(t) + 1] += 1;
                }
                for (_, name) in fake.outputs.iter().filter(|o| o.0 == ty) {
                    let name = f.intern(name);
                    let words = match ty {
                        ParamType::Pointer => vec![name, class],
                        _ => vec![name],
                    };
                    f.outputs[t].extend(le(&words));
                    node.params[Table::Output.param(t) + 1] += 1;
                }
            }
            for (kind, target, name, len) in fake.plugs {
                let mut record = le(&[target as u32, f.intern(name)]);
                record.resize(len, 0);
                node.plugs[kind].push(record);
            }
            f.nodes.push(node);
        }
        f
    }

    #[test]
    fn a_fake_graph_comes_back_the_same() {
        let f = fake(vec![
            Fake {
                kind: 3,
                name: "",
                plugs: vec![(2, 1, "", 8)],
                ..Default::default()
            },
            Fake {
                flags: 1,
                name: "QueryFake",
                props: vec![(ParamType::Bool, "OutputOnlyOnEnter")],
                inputs: vec![(ParamType::String, "Name", None)],
                outputs: vec![(ParamType::Bool, "Value"), (ParamType::Pointer, "Actor")],
                ..Default::default()
            },
        ]);
        let bytes = f.to_bytes().unwrap();
        let back = File::parse(&bytes).unwrap();
        assert_eq!(back, f);
        assert_eq!(back.to_bytes().unwrap(), bytes);
        assert_eq!(back.name().unwrap(), "FakeGraph");
        let g = back.graph().unwrap();
        assert_eq!(g.nodes[1].name, "QueryFake");
        assert_eq!(g.nodes[1].outputs.len(), 2);
    }

    /// A graph that loses nodes as it loads counts an added one among those
    /// left, and one that loses none keeps its -1.
    #[test]
    fn an_added_node_counts_among_those_left() {
        let left = |f: &File| f.rest[REPLACEMENTS][NODES_LEFT..NODES_LEFT + 2].to_vec();
        for (was, now) in [(-1i16, -1i16), (1, 3)] {
            let mut f = fake(vec![Fake::default(), Fake::default()]);
            f.rest[REPLACEMENTS][NODES_LEFT..NODES_LEFT + 2].copy_from_slice(&was.to_le_bytes());
            let from = f.clone();
            f.copy_node(&from, 0).unwrap();
            let f = File::parse(&f.to_bytes().unwrap()).unwrap();
            assert_eq!((f.node_count(), left(&f)), (3, now.to_le_bytes().to_vec()));
        }
    }

    #[test]
    fn the_root_is_where_the_first_command_starts() {
        let mut f = fake(vec![Fake::default(), Fake::default()]);
        assert!(f.root().is_err());
        let mut command = vec![0; COMMAND_LEN];
        command[COMMAND_ROOT] = 1;
        f.commands = command;
        let back = File::parse(&f.to_bytes().unwrap()).unwrap();
        assert_eq!(back.root().unwrap(), 1);
    }

    #[test]
    fn an_empty_string_lands_in_the_pool() {
        let mut f = fake(vec![]);
        let empty = f.intern("");
        let next = f.intern("Fake");
        assert_eq!(f.str(empty).unwrap(), "");
        assert_eq!(f.intern(""), empty);
        assert_eq!(f.str(next).unwrap(), "Fake");
    }

    /// Parts too short for what reading them takes fail the parse, so no
    /// later read runs past one.
    #[test]
    fn refuses_a_short_module_list_jump_or_plug_record() {
        let parsed = |change: fn(&mut File)| {
            let mut f = fake(vec![Fake::default()]);
            change(&mut f);
            File::parse(&f.to_bytes().unwrap()).map(|_| ())
        };
        assert!(parsed(|_| ()).is_ok());
        assert!(parsed(|f| f.rest[0] = vec![0; 2]).is_err(), "no count");
        assert!(parsed(|f| f.rest[0] = le(&[1, 0])).is_err(), "no entry");
        assert!(parsed(|f| f.jumps = vec![vec![0; 2]]).is_err(), "no kind");
        assert!(parsed(|f| f.jumps = vec![le(&[0])]).is_err(), "no command");
        assert!(parsed(|f| f.nodes[0].plugs[2].push(vec![0; 10])).is_err());
    }

    #[test]
    fn attachments_move_with_the_offsets_inside_them() {
        let was = 0x100;
        let (list, record, block) = (4, 0x10, 0x64);
        let mut data = vec![0; list + 2 * (record + block)];
        let end = data.len();
        for n in 0..2 {
            let at = list + 2 * record + n * block;
            put(&mut data, list + n * record + 4, was + at);
            for t in 0..6 {
                put(&mut data, at + 0x38 + 8 * t, was + end);
            }
        }
        let was = Some(was);
        let held = Attachments { was, list, data };
        assert_eq!(held.at(0x100).unwrap(), held.data);
        let moved = held.at(0x180).unwrap();
        assert_eq!(word(&moved, list + 4) as usize, 0x180 + list + 2 * record);
        assert_eq!(word(&moved, end - 4) as usize, 0x180 + end);
        let back = Attachments {
            was: Some(0x180),
            list,
            data: moved,
        };
        assert_eq!(back.at(0x100).unwrap(), held.data);

        let mut odd = held.clone();
        put(&mut odd.data, end - 4, 0x100);
        assert!(odd.at(0x180).is_err());
        assert_eq!(odd.at(0x100).unwrap(), odd.data);
    }

    #[test]
    fn refuses_what_it_cant_write() {
        let f = fake(vec![Fake::default()]);
        let bytes = f.to_bytes().unwrap();
        let set = |at: usize, v: u32| {
            let mut b = bytes.clone();
            b[at..at + 4].copy_from_slice(&v.to_le_bytes());
            File::parse(&b).map(|_| ())
        };
        assert!(set(slot::OLD, 4).is_err());
        assert!(set(slot::ZERO, 1).is_err());
        assert!(set(slot::JUMPS_AGAIN, 0).is_err());
        assert!(set(4, 0x404).is_err());
        assert!(set(word(&bytes, slot::ENUMS) as usize, 1).is_err());
        assert!(File::parse(b"YB\x07\x00").is_err());
    }
}
