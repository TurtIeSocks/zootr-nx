//! Copying a node out of one graph into another: its entries and strings
//! read out, then pasted onto the end of the target.

use anyhow::{Result, ensure};

use super::unlink_entry;
use crate::ainb::file::{File, Node, PARAMS, set_word, word};
use crate::ainb::kind::{EXPRESSION, STRING_SELECTOR};
use crate::ainb::layout::{
    ATTACHMENT_BASE, ATTACHMENTS, BOUND, CHILD, EXPRESSIONS, FLAGS, GENERIC, GUID, INDEX, INTS,
    MODULE, MULTI_COUNT, NAME, NODE_LEN, QUERY_BASE, READ, STRINGS, TRANSITION, Table, UNSET, guid,
};
use crate::ainb::{NodeKind, TYPES};

/// A node read out of a graph, with every string it needs, for `insert`.
struct Copied {
    entry: [u8; NODE_LEN],
    name: String,
    /// Per type, its property, input and output entries.
    tables: Vec<Vec<Entry>>,
    /// Each child plug's record and name.
    children: Vec<(Vec<u8>, String)>,
}

/// A table entry, and the string each of its string words names.
struct Entry {
    bytes: Vec<u8>,
    strings: Vec<(usize, String)>,
}

impl File {
    /// Copies `from`'s node `node` onto the end of this graph and gives its
    /// index. The copy reads no links and no queries, and its child plugs
    /// point nowhere until `set_child` points them, or `to_bytes` refuses.
    pub fn copy_node(&mut self, from: &File, node: usize) -> Result<usize> {
        let copied = from.copied(node)?;
        self.insert(copied)
    }

    /// Copies `from`'s module node `node` as a node running the module
    /// `name` instead, with none of its properties, inputs or outputs.
    pub fn copy_module(&mut self, from: &File, node: usize, name: &str) -> Result<usize> {
        let mut copied = from.copied(node)?;
        ensure!(
            copied.entry[FLAGS] & MODULE != 0,
            "node {node} runs no module"
        );
        copied.name = name.into();
        copied.tables.iter_mut().for_each(Vec::clear);
        self.insert(copied)
    }

    /// [`Self::copy_node`] with none of its children: a sequence to fill.
    pub fn copy_bare(&mut self, from: &File, node: usize) -> Result<usize> {
        let mut copied = from.copied(node)?;
        copied.children.clear();
        self.insert(copied)
    }

    /// [`Self::copy_node`] from this same graph.
    pub(in crate::ainb) fn copy_own(&mut self, node: usize) -> Result<usize> {
        let copied = self.copied(node)?;
        self.insert(copied)
    }

    /// Node `node` read out for a copy, refusing what a copy can't carry.
    fn copied(&self, node: usize) -> Result<Copied> {
        let src = self.node(node)?;
        let kind = src.kind();
        let io = matches!(
            NodeKind::from(kind),
            NodeKind::ModuleInput | NodeKind::ModuleOutput
        );
        let plain = !matches!(kind, STRING_SELECTOR | EXPRESSION) && !io;
        ensure!(plain, "can't copy node {node} of kind {kind}");
        let extras = [ATTACHMENTS, EXPRESSIONS, EXPRESSIONS + 2];
        let extra = extras.iter().any(|&at| src.u16_at(at) != 0);
        ensure!(!extra, "node {node} has attachments or expressions");
        for (k, plugs) in src.plugs.iter().enumerate() {
            // Transitions are dropped: `add_transition` adds the copy's own.
            let links = matches!(k, GENERIC | CHILD | STRINGS | INTS | TRANSITION);
            ensure!(links || plugs.is_empty(), "node {node} has kind {k} plugs");
        }
        let mut tables = Vec::new();
        for t in 0..TYPES.len() {
            for table in Table::ALL {
                let entries = src.range(table, t).map(|i| self.read(table, t, i));
                tables.push(entries.collect::<Result<_>>()?);
            }
        }
        let children = src.plugs[CHILD]
            .iter()
            .map(|r| Ok((r.clone(), self.str(word(r, 4))?.to_owned())));
        Ok(Copied {
            entry: src.entry,
            name: self.str(src.u32_at(NAME))?.to_owned(),
            tables,
            children: children.collect::<Result<_>>()?,
        })
    }

    /// Entry `i` of a type `t` table, with its strings.
    fn read(&self, table: Table, t: usize, i: usize) -> Result<Entry> {
        let ty = TYPES[t];
        let bytes = self.entry(table, t, i)?.to_vec();
        let strings = table.strings(ty).iter().map(|&at| {
            let w = word(&bytes, at) & !table.string_flags(at);
            Ok((at, self.str(w)?.to_owned()))
        });
        let strings = strings.collect::<Result<_>>()?;
        if let Some(at) = table.flags(ty) {
            ensure!(
                word(&bytes, at) & BOUND == 0,
                "a param bound to its graph's blackboard"
            );
        }
        Ok(Entry { bytes, strings })
    }

    /// Puts `c` on the end of the graph, its strings moved to this pool,
    /// and gives its index.
    fn insert(&mut self, c: Copied) -> Result<usize> {
        let n = self.nodes.len();
        let mut copy = Node {
            entry: c.entry,
            params: [0; PARAMS],
            plugs: Default::default(),
        };
        copy.set_u16(INDEX, u16::try_from(n)?);
        copy.set_u32(NAME, self.intern(&c.name));
        copy.set_u32(ATTACHMENT_BASE, 0);
        copy.set_u32(QUERY_BASE, 0);
        copy.set_u16(MULTI_COUNT, 0);
        let id = guid(&format!("{}#{n}", self.name()?));
        copy.entry[GUID..].copy_from_slice(&id);
        let tables = (0..TYPES.len()).flat_map(|t| Table::ALL.map(|table| (t, table)));
        for ((t, table), entries) in tables.zip(c.tables) {
            copy.params[table.param(t)] = (self.table(table, t).len() / table.len(TYPES[t])) as u32;
            copy.params[table.param(t) + 1] = entries.len() as u32;
            for e in entries {
                self.paste(table, t, e);
            }
        }
        for (mut record, name) in c.children {
            set_word(&mut record, 0, UNSET as u32);
            set_word(&mut record, 4, self.intern(&name));
            copy.plugs[CHILD].push(record);
        }
        self.nodes.push(copy);
        Ok(n)
    }

    /// Appends `e` to a type `t` table, its strings moved to this pool and
    /// an input unlinked.
    fn paste(&mut self, table: Table, t: usize, e: Entry) {
        let mut bytes = e.bytes;
        for (at, s) in e.strings {
            let flags = table.string_flags(at);
            let w = word(&bytes, at);
            let s = self.intern(&s);
            set_word(&mut bytes, at, s | (w & flags & !READ));
        }
        if table == Table::Input {
            unlink_entry(&mut bytes, TYPES[t]);
        }
        self.table_mut(table, t).extend(bytes);
    }
}
