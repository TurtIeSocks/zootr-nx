//! ASB animation graphs, version 0x41b: the node tree an actor's animation
//! state walks to pick each clip, choosing at each selector by a blackboard
//! value. Only what an edit of the selectors or a clip's pace needs is read.

use std::collections::HashSet;

use anyhow::{Context, Result, bail, ensure};

use crate::reader::{Reader, until_nul};

const MAGIC: &[u8] = b"ASB ";
const VERSION: u32 = 0x41b;
const NODE_SIZE: usize = 0x24;
/// How long each row of the states' table is.
const STATE_SIZE: usize = 0x30;
/// A blackboard property's flag word: set when the value is a blackboard
/// entry, whose index is the low half.
const FROM_BLACKBOARD: u32 = 1 << 31;
/// The flag word the game's own `UsingItem` selectors carry.
const INT_SELECTOR_FLAGS: u32 = 0xa000_0000;

/// Node types this module reads.
const CLIP: u16 = 3;
const INT_SELECTOR: u16 = 8;
const BOOL_SELECTOR: u16 = 21;
/// A clip's helper that says how it plays: its rate, where it starts and
/// ends, whether it loops.
const PACE: u16 = 12;
/// Which of a clip's four plug lists holds its helpers, the last.
const HELPERS: usize = 3;
/// A pace's params, the same size in every graph.
const PACE_SIZE: usize = 132;
/// Where its rate sits in them.
const PACE_RATE: usize = 4;
/// Where the frame it starts on does, after that frame's flag word.
const PACE_START: usize = 12;
/// What each node costs the game besides its bytes in the file: over every
/// graph, the RESTBL entry less the file's size grows by this much a node.
pub const NODE_COST: u32 = 40;
/// An int selector's plug size, and where it keeps the value its case
/// matches.
const INT_PLUG: usize = 12;
const CASE_VALUE: usize = 4;

/// Where a node type's plug table sits in its params, and where each plug
/// keeps its child.
struct Plugs {
    table: usize,
    child: usize,
}

/// A blackboard entry's kind, in the order the blackboard lists them.
#[derive(Clone, Copy)]
pub enum Kind {
    Int = 1,
    Bool = 4,
}

/// A node's part in the tree.
#[derive(Debug, PartialEq)]
pub enum Node {
    /// Plays the clip named.
    Clip(String),
    /// Picks its first child when the bool blackboard entry is true, its
    /// second when false.
    Bool {
        entry: Option<u16>,
        children: Vec<u32>,
    },
    /// Picks the child whose value the int blackboard entry equals.
    Int {
        entry: Option<u16>,
        children: Vec<(i32, u32)>,
    },
    /// Any other node, by its children.
    Other(Vec<u32>),
}

/// An actor's animation graph, its nodes read as they're asked for.
pub struct Asb<'a> {
    r: Reader<'a>,
    pool: usize,
    nodes: usize,
    count: usize,
    blackboard: usize,
}

impl<'a> Asb<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self> {
        let r = Reader(bytes);
        ensure!(r.bytes(0, 4)? == MAGIC, "not an ASB");
        ensure!(r.u32(4)? == VERSION, "ASB version {:#x}", r.u32(4)?);
        Ok(Self {
            pool: r.u32(0x3c)? as usize,
            count: r.u32(0x14)? as usize,
            nodes: r.u32(0x18)? as usize,
            blackboard: r.u32(0x38)? as usize,
            r,
        })
    }

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    fn string(&self, at: u32) -> Result<&'a str> {
        let rest = self.r.0.get(self.pool + at as usize..);
        let rest = (rest.filter(|r| !r.is_empty())).context("a string past the pool")?;
        Ok(std::str::from_utf8(until_nul(rest))?)
    }

    /// The name of each state the graph can play. A name elsewhere in the
    /// file may not be one: a Bubble's holds `Wait` and has no such state.
    pub fn states(&self) -> Result<Vec<&'a str>> {
        let (count, table) = (self.r.u32(0xc)? as usize, self.r.u32(0x10)? as usize);
        (0..count)
            .map(|i| self.string(self.r.u32(table + i * STATE_SIZE)?))
            .collect()
    }

    /// The index of the blackboard entry of `kind` named `name`.
    pub fn entry(&self, kind: Kind, name: &str) -> Result<Option<u16>> {
        let at = self.blackboard + kind as usize * 8;
        let (count, base) = (self.r.u16(at)?, self.r.u16(at + 2)?);
        for j in 0..count {
            let named = self
                .r
                .u32(self.blackboard + 0x38 + (base as usize + j as usize) * 4)?;
            if self.string(named & 0xff_ffff)? == name {
                return Ok(Some(j));
            }
        }
        Ok(None)
    }

    fn header(&self, i: usize) -> Result<(u16, usize)> {
        ensure!(i < self.count, "node {i} of {}", self.count);
        let at = self.nodes + i * NODE_SIZE;
        Ok((self.r.u16(at)?, self.r.u32(at + 8)? as usize))
    }

    /// The blackboard entry a selector's property reads, if it reads one.
    fn reads(&self, at: usize) -> Result<Option<u16>> {
        let flags = self.r.u32(at)?;
        Ok((flags & FROM_BLACKBOARD != 0 && flags & 0x0300_0000 == 0).then_some(flags as u16))
    }

    /// Node type `kind`'s plug layout. A type left out has no children
    /// this module follows.
    fn plugs(kind: u16) -> Option<Plugs> {
        let (table, child) = match kind {
            4 => (0, 0),
            9 | 10 => (0x8, 0),
            6 => (0xc, 0x10),
            1 => (0x14, 0x10),
            2 | INT_SELECTOR => (0x14, 0x8),
            BOOL_SELECTOR => (0x14, 0),
            7 => (0x18, 0),
            20 => (0x1c, 0),
            CLIP => (0x20, 0),
            16 => (0x4, 0x4),
            _ => return None,
        };
        Some(Plugs { table, child })
    }

    /// Each plug of node `i`: where it sits, and its child.
    fn children(&self, i: usize) -> Result<Vec<(usize, u32)>> {
        let (kind, params) = self.header(i)?;
        let Some(Plugs { table, child }) = Self::plugs(kind) else {
            return Ok(vec![]);
        };
        let table = params + table;
        let (count, base) = (self.r.u8(table + 4)?, self.r.u8(table + 5)?);
        (0..count as usize)
            .map(|k| {
                let plug = self.r.u32(table + 0xc + 4 * (base as usize + k))? as usize;
                Ok((plug, self.r.u32(plug + child)?))
            })
            .collect()
    }

    pub fn node(&self, i: usize) -> Result<Node> {
        let (kind, params) = self.header(i)?;
        let children = self.children(i)?;
        Ok(match kind {
            CLIP if self.r.u32(params)? & FROM_BLACKBOARD == 0 => {
                Node::Clip(self.string(self.r.u32(params + 4)?)?.to_string())
            }
            BOOL_SELECTOR => Node::Bool {
                entry: self.reads(params)?,
                children: children.into_iter().map(|(_, c)| c).collect(),
            },
            INT_SELECTOR => Node::Int {
                entry: self.reads(params)?,
                children: (children.into_iter())
                    .map(|(plug, c)| Ok((self.r.i32(plug + CASE_VALUE)?, c)))
                    .collect::<Result<_>>()?,
            },
            _ => Node::Other(children.into_iter().map(|(_, c)| c).collect()),
        })
    }

    /// Every plug of the plug table at `table`, over its four lists.
    fn plug_pointers(&self, table: usize) -> Result<Vec<u32>> {
        let mut total = 0usize;
        for list in 0..4 {
            let (count, base) = (
                self.r.u8(table + 4 + list * 2)?,
                self.r.u8(table + 5 + list * 2)?,
            );
            ensure!(
                count == 0 || usize::from(base) == total,
                "plug list {list} at {base}"
            );
            total += usize::from(count);
        }
        (0..total)
            .map(|k| self.r.u32(table + 0xc + 4 * k))
            .collect()
    }

    /// The pace clip `i` plays at: its plug's index over every list, and
    /// where its params sit. `None` for a clip without one.
    fn pace(&self, i: usize) -> Result<Option<(usize, usize)>> {
        let Plugs { table, .. } = Self::plugs(CLIP).expect("a clip has plugs");
        let table = self.header(i)?.1 + table;
        let plugs = self.plug_pointers(table)?;
        let helpers = self.r.u8(table + 4 + HELPERS * 2)? as usize;
        for (k, plug) in (plugs.iter().enumerate()).skip(plugs.len() - helpers) {
            let (kind, params) = self.header(self.r.u32(*plug as usize)? as usize)?;
            if kind == PACE {
                return Ok(Some((k, params)));
            }
        }
        Ok(None)
    }

    /// Each clip node's name, and the rate it plays at: 1 without a pace,
    /// `None` when a blackboard value feeds it.
    pub fn rates(&self) -> Result<Vec<(String, Option<f32>)>> {
        let mut out = vec![];
        for i in 0..self.count {
            let Node::Clip(name) = self.node(i)? else {
                continue;
            };
            let rate = match self.pace(i)? {
                None => Some(1.0),
                Some((_, at)) if self.r.u32(at)? & FROM_BLACKBOARD != 0 => None,
                Some((_, at)) => Some(self.r.f32(at + PACE_RATE)?),
            };
            out.push((name, rate));
        }
        Ok(out)
    }

    /// Every clip node `i` can reach.
    pub fn clips(&self, i: u32) -> Result<Vec<String>> {
        let (mut found, mut seen, mut todo) = (vec![], HashSet::new(), vec![i]);
        while let Some(i) = todo.pop() {
            if !seen.insert(i) || i as usize >= self.count {
                continue;
            }
            match self.node(i as usize)? {
                Node::Clip(name) => found.push(name),
                Node::Bool { children, .. } | Node::Other(children) => todo.extend(children),
                Node::Int { children, .. } => todo.extend(children.into_iter().map(|(_, c)| c)),
            }
        }
        Ok(found)
    }
}

/// A pace that leaves its clip as it plays without one: the params of the
/// game's own slowed walks, at rate 1.
fn own_pace() -> [u8; PACE_SIZE] {
    let mut words = [0u32; PACE_SIZE / 4];
    words[PACE_RATE / 4] = 1f32.to_bits();
    for unset in [5, 18, 20, 22, 25] {
        words[unset] = (-1f32).to_bits();
    }
    for none in [12, 14] {
        words[none] = u32::MAX;
    }
    let mut out = [0; PACE_SIZE];
    for (at, w) in out.as_chunks_mut::<4>().0.iter_mut().zip(words) {
        *at = w.to_le_bytes();
    }
    out
}

/// Play each clip of the graph in `bytes` whose name `moves` picks `n`
/// times as fast, and say how many nodes that added ([`NODE_COST`]). A clip
/// whose rate a blackboard value feeds is left to it.
pub fn retime(bytes: &mut Vec<u8>, n: f32, moves: impl Fn(&str) -> bool) -> Result<u32> {
    repace(bytes, moves, |_, pace| {
        let rate = word(pace, PACE_RATE);
        *rate = (f32::from_le_bytes(*rate) * n).to_le_bytes();
    })
}

/// Hold each clip of the graph in `bytes` still, on the frame `on` gives
/// its name, or with none on the frame it starts on. Says how many nodes
/// that added, and leaves a fed clip, as [`retime`] does.
pub fn hold(bytes: &mut Vec<u8>, on: impl Fn(&str) -> Option<f32>) -> Result<u32> {
    repace(
        bytes,
        |_| true,
        |name, pace| {
            *word(pace, PACE_RATE) = 0f32.to_le_bytes();
            if let Some(frame) = on(name) {
                *word(pace, PACE_START - 4) = [0; 4];
                *word(pace, PACE_START) = frame.to_le_bytes();
            }
        },
    )
}

/// The four bytes at `at` in a pace's params.
fn word(pace: &mut [u8; PACE_SIZE], at: usize) -> &mut [u8; 4] {
    pace[at..].first_chunk_mut().expect("inside the params")
}

/// Hand `edit` the name and the pace's params of each clip whose name
/// `moves` picks. Each gets a pace of its own, so one it shared with another
/// clip stays.
///
/// The node table grows, so it moves to the end, with the new params after
/// it. The old ones stay, unread.
fn repace(
    bytes: &mut Vec<u8>,
    moves: impl Fn(&str) -> bool,
    edit: impl Fn(&str, &mut [u8; PACE_SIZE]),
) -> Result<u32> {
    let asb = Asb::parse(bytes)?;
    let mut paces = vec![];
    for i in 0..asb.count {
        let name = match asb.node(i)? {
            Node::Clip(name) if moves(&name) => name,
            _ => continue,
        };
        let mut params = own_pace();
        let held = asb.pace(i)?;
        if let Some((_, at)) = held {
            if asb.r.u32(at)? & FROM_BLACKBOARD != 0 {
                continue;
            }
            params = asb.r.bytes(at, PACE_SIZE)?.try_into()?;
        }
        edit(&name, &mut params);
        paces.push((i, held.map(|(k, _)| k), params));
    }
    if paces.is_empty() {
        return Ok(0);
    }
    let Plugs { table, .. } = Asb::plugs(CLIP).expect("a clip has plugs");
    let mut nodes = asb.r.bytes(asb.nodes, asb.count * NODE_SIZE)?.to_vec();
    let start = bytes.len().next_multiple_of(8);
    let mut tail = vec![];
    let params_at = start + nodes.len() + paces.len() * NODE_SIZE;
    for (k, (i, held, pace)) in paces.iter().enumerate() {
        let (_, clip) = asb.header(*i)?;
        let id = (asb.count + k) as u32;
        // The new node: the clip's entry with no tags, its id's bits
        // flipped so it's nobody else's.
        let mut node: [u8; NODE_SIZE] = nodes[i * NODE_SIZE..][..NODE_SIZE].try_into()?;
        node[..8].copy_from_slice(&[PACE as u8, 0, 0, 1, 0, 0, 0, 0]);
        let at = (params_at + tail.len()) as u32;
        node[8..12].copy_from_slice(&at.to_le_bytes());
        node[0x14..].iter_mut().for_each(|b| *b = !*b);
        nodes.extend(node);
        tail.extend(pace);
        // The clip's params again, with a plug to the new node.
        let mut plugs = asb.plug_pointers(clip + table)?;
        let mut lists: [u8; 8] = asb.r.bytes(clip + table + 4, 8)?.try_into()?;
        let at = params_at + tail.len();
        let slot = held.unwrap_or(plugs.len());
        if held.is_none() {
            plugs.push(0);
            lists[HELPERS * 2] += 1;
            lists[HELPERS * 2 + 1] = plugs.len() as u8 - lists[HELPERS * 2];
        }
        plugs[slot] = (at + table + 0xc + plugs.len() * 4) as u32;
        tail.extend(asb.r.bytes(clip, table + 4)?);
        tail.extend(lists);
        tail.extend(plugs.iter().flat_map(|p| p.to_le_bytes()));
        tail.extend(id.to_le_bytes());
        nodes[i * NODE_SIZE + 8..][..4].copy_from_slice(&(at as u32).to_le_bytes());
    }
    let count = (asb.count + paces.len()) as u32;
    bytes.resize(start, 0);
    bytes.extend(nodes);
    bytes.extend(tail);
    bytes[0x14..0x18].copy_from_slice(&count.to_le_bytes());
    bytes[0x18..0x1c].copy_from_slice(&(start as u32).to_le_bytes());
    Ok(paces.len() as u32)
}

/// Make node `i` of the graph in `bytes` an int selector on blackboard
/// entry `entry`: each case's child when the entry equals its value, else
/// `otherwise`. Its new params go at the end; the old ones stay, unread.
pub fn select_int(
    bytes: &mut Vec<u8>,
    i: usize,
    entry: u16,
    cases: &[(i32, u32)],
    otherwise: u32,
) -> Result<()> {
    let asb = Asb::parse(bytes)?;
    // Only checks that node `i` is there.
    asb.header(i)?;
    let node = asb.nodes + i * NODE_SIZE;
    let layout = Asb::plugs(INT_SELECTOR).expect("an int selector has plugs");
    let Ok(count) = u8::try_from(cases.len() + 1) else {
        bail!("{} cases", cases.len())
    };
    bytes.resize(bytes.len().next_multiple_of(8), 0);
    let params = bytes.len();
    let table = params + layout.table;
    let plugs = table + 0xc + 4 * count as usize;
    let put = |b: &mut Vec<u8>, words: &[u32]| {
        for w in words {
            b.extend(w.to_le_bytes());
        }
    };
    // The selector, then 1: the last plug is the default.
    put(bytes, &[INT_SELECTOR_FLAGS | entry as u32, 0, 0, 1, 0]);
    debug_assert_eq!(bytes.len(), table);
    // The plug table: its count and first index, then its pointer counts.
    let header = u32::from_le_bytes([count, 0, 0, count]);
    let totals = u32::from_le_bytes([count, 0, count, 0]);
    put(bytes, &[0, header, totals]);
    let plug = |k: usize| (plugs + INT_PLUG * k) as u32;
    put(bytes, &(0..count as usize).map(plug).collect::<Vec<_>>());
    // Each plug: the case's value and its child where the reader looks.
    for &(value, child) in cases.iter().chain([&(0, otherwise)]) {
        let mut plug = [0; INT_PLUG];
        plug[CASE_VALUE..][..4].copy_from_slice(&value.to_le_bytes());
        plug[layout.child..][..4].copy_from_slice(&child.to_le_bytes());
        bytes.extend(plug);
    }
    bytes[node..node + 2].copy_from_slice(&INT_SELECTOR.to_le_bytes());
    bytes[node + 8..node + 12].copy_from_slice(&(params as u32).to_le_bytes());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A graph of `n` blank nodes, right after a 0x40-byte header.
    fn graph(n: usize) -> Vec<u8> {
        let mut bytes = vec![0; 0x40 + n * NODE_SIZE];
        bytes[..4].copy_from_slice(MAGIC);
        bytes[4..8].copy_from_slice(&VERSION.to_le_bytes());
        bytes[0x14..0x18].copy_from_slice(&(n as u32).to_le_bytes());
        bytes[0x18..0x1c].copy_from_slice(&0x40u32.to_le_bytes());
        bytes
    }

    #[test]
    fn a_node_made_an_int_selector_reads_back_its_cases_and_default() {
        let mut bytes = graph(2);
        select_int(&mut bytes, 1, 2, &[(5, 7), (-1, 8)], 3).unwrap();
        let asb = Asb::parse(&bytes).unwrap();
        assert_eq!(
            asb.node(1).unwrap(),
            Node::Int {
                entry: Some(2),
                children: vec![(5, 7), (-1, 8), (0, 3)],
            }
        );
        assert_eq!(asb.node(0).unwrap(), Node::Other(vec![]));
        assert!(select_int(&mut bytes, 2, 2, &[], 3).is_err());
    }

    #[test]
    fn the_states_are_the_table_s_not_every_name() {
        let mut bytes = graph(0);
        let (table, pool) = (bytes.len(), bytes.len() + 2 * STATE_SIZE);
        bytes.resize(pool, 0);
        for (at, value) in [(0xc, 2), (0x10, table), (0x3c, pool)] {
            bytes[at..at + 4].copy_from_slice(&(value as u32).to_le_bytes());
        }
        bytes[table + STATE_SIZE] = 5;
        bytes.extend(b"Move\0Walk\0Wait\0");
        let asb = Asb::parse(&bytes).unwrap();
        assert_eq!(asb.states().unwrap(), ["Move", "Walk"]);
    }

    #[test]
    fn a_name_past_the_end_is_refused() {
        // A clip whose name sits past the file, or right at its end.
        let mut bytes = graph(1);
        let params = bytes.len();
        bytes[0x40..0x42].copy_from_slice(&CLIP.to_le_bytes());
        bytes[0x48..0x4c].copy_from_slice(&(params as u32).to_le_bytes());
        // Its two params, then its plug table with no plugs.
        bytes.resize(params + 8 + 0x40, 0);
        for at in [0xffff, bytes.len() as u32] {
            bytes[params + 4..params + 8].copy_from_slice(&at.to_le_bytes());
            assert!(Asb::parse(&bytes).unwrap().node(0).is_err(), "{at:#x}");
        }
    }

    #[test]
    fn a_clip_s_pace_is_its_own_and_a_fed_one_stays() {
        // Nodes: a walk with no pace, a walk and an attack sharing one at
        // 0.5, a walk whose rate is fed, and the two paces.
        let mut bytes = graph(6);
        let pool = bytes.len();
        bytes[0x3c..0x40].copy_from_slice(&(pool as u32).to_le_bytes());
        bytes.extend(b"Walk\0Attack\0\0\0\0\0");
        let node = |bytes: &mut Vec<u8>, i: usize, kind: u16, params: &[u8]| {
            let at = bytes.len() as u32;
            let node = 0x40 + i * NODE_SIZE;
            bytes[node..node + 2].copy_from_slice(&kind.to_le_bytes());
            bytes[node + 8..node + 12].copy_from_slice(&at.to_le_bytes());
            bytes.extend(params);
        };
        for (i, name, helper) in [
            (0, 0, None),
            (1, 0, Some(4)),
            (2, 5, Some(4)),
            (3, 0, Some(5)),
        ] {
            let mut params = vec![0; 0x2c];
            params[4] = name;
            if let Some(helper) = helper {
                params[0x2a] = 1;
                let plug = bytes.len() as u32 + 0x30;
                params.extend(plug.to_le_bytes());
                params.extend(u32::to_le_bytes(helper));
            }
            node(&mut bytes, i, CLIP, &params);
        }
        let mut pace = own_pace();
        pace[PACE_RATE..][..4].copy_from_slice(&0.5f32.to_le_bytes());
        node(&mut bytes, 4, PACE, &pace);
        pace[3] = 0x80;
        node(&mut bytes, 5, PACE, &pace);

        let rates = |bytes: &[u8]| {
            let rates = Asb::parse(bytes).unwrap().rates().unwrap();
            rates.into_iter().map(|(_, r)| r).collect::<Vec<_>>()
        };
        assert_eq!(rates(&bytes), [Some(1.0), Some(0.5), Some(0.5), None]);
        let walks = |name: &str| name == "Walk";
        assert_eq!(retime(&mut bytes, 3.0, walks).unwrap(), 2);
        assert_eq!(rates(&bytes), [Some(3.0), Some(1.5), Some(0.5), None]);
        assert_eq!(Asb::parse(&bytes).unwrap().len(), 8);

        let before = bytes.clone();
        assert_eq!(retime(&mut bytes, 3.0, |_| false).unwrap(), 0);
        assert_eq!(bytes, before);

        // The attack held partway, the walks where they start.
        let on = |name: &str| (name == "Attack").then_some(200.0);
        assert_eq!(hold(&mut bytes, on).unwrap(), 3);
        assert_eq!(rates(&bytes), [Some(0.0), Some(0.0), Some(0.0), None]);
        let asb = Asb::parse(&bytes).unwrap();
        let start = |i| {
            let (_, at) = asb.pace(i).unwrap().unwrap();
            asb.r.f32(at + PACE_START).unwrap()
        };
        assert_eq!([0, 1, 2].map(start), [0.0, 0.0, 200.0]);
    }

    #[test]
    fn plug_lists_longer_than_a_count_can_hold_are_refused() {
        let mut bytes = graph(1);
        let table = bytes.len();
        bytes.resize(table + 0xc + 4 * 400, 0);
        // Two lists of 200: the second starts past what a byte counts.
        bytes[table + 4..table + 8].copy_from_slice(&[200, 0, 200, 200]);
        let asb = Asb::parse(&bytes).unwrap();
        assert_eq!(asb.plug_pointers(table).unwrap().len(), 400);
        bytes[table + 8..table + 10].copy_from_slice(&[1, 144]);
        let asb = Asb::parse(&bytes).unwrap();
        assert!(asb.plug_pointers(table).is_err());
    }
}
