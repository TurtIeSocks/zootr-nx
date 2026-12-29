//! Growing a graph: nodes copied in from other graphs, an output linked to
//! an input, children hung under a node. Enough to add a branch built from
//! the game's own nodes.
//!
//! Links follow the game's own files, checked over every graph in the
//! dump: a bool, float or string input carries a plug on its reader, named
//! by the input and pointing at the source. A pointer or vec3 output carries
//! one plug, named for it and pointing at one of its readers. Int links
//! follow no one rule, so they aren't made here, but for an int selector's.
//!
//! Copying a node between graphs is in `copy`, and finding nodes and reading
//! back their queries, children and links in `read`; links, children and
//! params are here.
//!
//! An edit that fails can leave the file half-edited: drop it then.

use anyhow::{Context, Result, bail, ensure};

use super::file::{File, Node, set_word, word};
use super::kind::{BOOL_SELECTOR, INT_SELECTOR, SEQUENTIAL, SIMULTANEOUS, USER};
use super::layout::{
    CASE, CHILD, DEFAULTED, GENERIC, INTS, QUERY_BASE, QUERY_COUNT, READ, STRINGS, Table, UNLINKED,
    USES_DEFAULT, source_bytes, source_of,
};
use super::{ParamType, TYPES, Value};

mod copy;
mod read;

/// The plug a link carries.
#[derive(Debug, PartialEq)]
pub(super) struct Plug<'a> {
    pub holder: usize,
    pub kind: usize,
    pub name: &'a str,
    pub target: usize,
    pub len: usize,
    /// One plug per name, whichever reader it points at.
    pub shared: bool,
}

fn set_source(e: &mut [u8], ty: ParamType, node: i16, output: i16) {
    let (at, _, _) = ty.input_fields();
    e[at..at + 4].copy_from_slice(&source_bytes(node, output));
}

/// Cuts a type `ty` input entry's link, so it reads its own value.
fn unlink_entry(e: &mut [u8], ty: ParamType) {
    set_source(e, ty, UNLINKED, 0);
    let (_, flags, _) = ty.input_fields();
    set_word(e, flags, word(e, flags) | USES_DEFAULT);
}

impl Plug<'_> {
    /// Whether `record`, whose name is interned as `name`, is this plug.
    fn is(&self, record: &[u8], name: u32) -> bool {
        word(record, 4) == name && (self.shared || word(record, 0) == self.target as u32)
    }
}

/// Has a type `ty` input entry hold `raw`. One that changes no longer holds
/// its class's default, which the game would read in its place.
fn set_input_words(e: &mut [u8], ty: ParamType, raw: &[u32]) {
    let (_, flags, at) = ty.input_fields();
    if raw.iter().zip(0..).any(|(w, i)| word(e, at + 4 * i) != *w) {
        set_word(e, flags, word(e, flags) & !DEFAULTED);
    }
    set_words(e, at, raw);
}

/// Sets the words of `e` from `at` to `raw`.
fn set_words(e: &mut [u8], at: usize, raw: &[u32]) {
    for (w, i) in raw.iter().zip(0..) {
        set_word(e, at + 4 * i, *w);
    }
}

/// Checks the writer against one of the game's graphs, and gives how many
/// links it checked: the graph comes back byte for byte, and every link the
/// rules above cover already carries the plug `link` would add. One the
/// reader can't follow fails.
pub fn check(data: &[u8]) -> Result<usize> {
    let f = File::parse(data)?;
    ensure!(f.to_bytes()? == data, "doesn't come back byte for byte");
    let g = f.graph()?;
    let mut checked = 0;
    for (r, node) in g.nodes.iter().enumerate() {
        for input in node.inputs.iter().filter(|i| i.sources.len() == 1) {
            let link = &input.sources[0];
            let Ok(plug) = f.link_plug(r, input.ty, &input.name, link.node, &link.output) else {
                continue;
            };
            checked += 1;
            // A bool selector's plug ends in a word that's 1 in about one in
            // 150 of the game's, and 0 in the rest and in what `link` writes.
            let same = |rec: &&Vec<u8>| {
                f.str(word(rec, 4)).ok() == Some(plug.name)
                    && (plug.shared || word(rec, 0) == plug.target as u32)
                    && rec.len() == plug.len
                    && rec[8..plug.len.min(12)].iter().all(|&b| b == 0)
            };
            let records = &f.nodes[plug.holder].plugs[plug.kind];
            // 56 of the game's 8,103 int selector links hang no plug at all.
            // `link` writes the other 8,047's.
            if plug.kind == INTS && records.is_empty() {
                continue;
            }
            ensure!(
                records.iter().any(|r| same(&r)),
                "node {r}'s {} lacks {plug:?}",
                input.name
            );
        }
    }
    Ok(checked)
}

impl File {
    pub(super) fn node(&self, n: usize) -> Result<&Node> {
        self.nodes.get(n).with_context(|| format!("no node {n}"))
    }

    /// Type `t` input `i`'s source node and output (or, for several
    /// sources, the encoded first entry and the count).
    pub(super) fn source_of(&self, t: usize, i: usize) -> Result<(i16, i16)> {
        let (at, _, _) = TYPES[t].input_fields();
        Ok(source_of(&self.entry(Table::Input, t, i)?[at..]))
    }

    pub(super) fn set_source_of(
        &mut self,
        t: usize,
        i: usize,
        node: i16,
        output: i16,
    ) -> Result<()> {
        set_source(self.entry_mut(Table::Input, t, i)?, TYPES[t], node, output);
        Ok(())
    }

    /// `source`'s type `t` `output`, marked read by `reader`: its place
    /// among the node's outputs of that type. Fails before any write.
    pub(super) fn mark_read(
        &mut self,
        reader: usize,
        t: usize,
        source: usize,
        output: &str,
    ) -> Result<i16> {
        let (k, o) = self.output(source, t, output)?;
        let k = i16::try_from(k)?;
        if self.nodes[source].is_query() {
            self.add_query(reader, source)?;
        }
        let e = self.entry_mut(Table::Output, t, o)?;
        set_word(e, 0, word(e, 0) | READ);
        Ok(k)
    }

    /// `node`'s input `name`: its type and its index in that type's table.
    pub(super) fn input(&self, node: usize, name: &str) -> Result<(usize, usize)> {
        let found = self.find_param(Table::Input, node, name)?;
        found.with_context(|| format!("node {node} has no input {name}"))
    }

    /// `node`'s entry `name` in `table`: its type and its index in that
    /// type's part.
    fn find_param(&self, table: Table, node: usize, name: &str) -> Result<Option<(usize, usize)>> {
        let n = self.node(node)?;
        for t in 0..TYPES.len() {
            for i in n.range(table, t) {
                if self.name_of(table, self.entry(table, t, i)?)? == name {
                    return Ok(Some((t, i)));
                }
            }
        }
        Ok(None)
    }

    /// `node`'s type `t` output `name`: its place among the node's outputs
    /// of that type, and its index in the table.
    pub(super) fn output(&self, node: usize, t: usize, name: &str) -> Result<(usize, usize)> {
        for (k, i) in self.node(node)?.range(Table::Output, t).enumerate() {
            if self.name_of(Table::Output, self.entry(Table::Output, t, i)?)? == name {
                return Ok((k, i));
            }
        }
        bail!("node {node} has no {:?} output {name}", TYPES[t])
    }

    /// The plug the game's files put on a link from `source`'s `output` to
    /// `reader`'s `input`.
    pub(super) fn link_plug<'a>(
        &self,
        reader: usize,
        ty: ParamType,
        input: &'a str,
        source: usize,
        output: &'a str,
    ) -> Result<Plug<'a>> {
        let (r, s) = (self.node(reader)?.kind(), self.node(source)?.kind());
        Ok(match ty {
            ParamType::Pointer | ParamType::Vec3 => {
                ensure!(s == USER, "a {ty:?} link from a node of kind {s}");
                // Thirteen of the game's places read a number, by no plug.
                let t = TYPES.iter().position(|t| *t == ty).context("no type")?;
                self.output(source, t, output)?;
                let (holder, name, target) = (source, output, reader);
                Plug {
                    holder,
                    kind: GENERIC,
                    name,
                    target,
                    len: 8,
                    shared: true,
                }
            }
            ParamType::Bool | ParamType::Float | ParamType::String => {
                let len = match (ty, r) {
                    (_, USER) => 8,
                    (ParamType::Bool, BOOL_SELECTOR) => 16,
                    _ => bail!("a {ty:?} link into a node of kind {r}"),
                };
                let kind = if ty == ParamType::String {
                    STRINGS
                } else {
                    GENERIC
                };
                let (holder, name, target) = (reader, input, source);
                Plug {
                    holder,
                    kind,
                    name,
                    target,
                    len,
                    shared: false,
                }
            }
            // An int selector's input, as the game's files hang it.
            ParamType::Int if r == INT_SELECTOR => Plug {
                holder: reader,
                kind: INTS,
                name: input,
                target: source,
                len: 16,
                shared: false,
            },
            ParamType::Int => bail!("{ty:?} links follow no one rule"),
        })
    }

    /// Feeds `reader`'s `input` from `source`'s `output`. One that reads
    /// another output keeps it: [`File::swap_source`] moves it.
    pub fn link(&mut self, reader: usize, input: &str, source: usize, output: &str) -> Result<()> {
        let (t, _) = self.input(reader, input)?;
        let plug = self.link_plug(reader, TYPES[t], input, source, output)?;
        self.feed(reader, input, source, output)?;
        self.add_plug(plug)
    }

    /// [`File::link`], but for its plug.
    pub(super) fn feed(
        &mut self,
        reader: usize,
        input: &str,
        source: usize,
        output: &str,
    ) -> Result<()> {
        let (t, i) = self.input(reader, input)?;
        let (k, _) = self.output(source, t, output)?;
        let from = i16::try_from(source)?;
        let was = self.source_of(t, i)?;
        ensure!(
            was.0 == UNLINKED || was == (from, i16::try_from(k)?),
            "{input} already has a source"
        );
        let k = self.mark_read(reader, t, source, output)?;
        self.set_source_of(t, i, from, k)?;
        let (_, flags, _) = TYPES[t].input_fields();
        let e = self.entry_mut(Table::Input, t, i)?;
        set_word(e, flags, word(e, flags) & !USES_DEFAULT);
        Ok(())
    }

    /// Points `parent`'s child plug on `from` at `to` instead.
    pub fn repoint_child(&mut self, parent: usize, from: usize, to: usize) -> Result<()> {
        self.node(to)?;
        self.node(parent)?;
        let plugs = &mut self.nodes[parent].plugs[CHILD];
        let plug = (plugs.iter_mut()).find(|r| word(r, 0) == from as u32);
        set_word(
            plug.with_context(|| format!("#{parent} has no child #{from}"))?,
            0,
            to as u32,
        );
        Ok(())
    }

    /// Points `parent`'s child plug `index` at `child`. An int selector's
    /// plug matches `case` when given (its last plug is the default).
    pub fn point_case(
        &mut self,
        parent: usize,
        index: usize,
        child: usize,
        case: Option<i32>,
    ) -> Result<()> {
        self.node(child)?;
        self.node(parent)?;
        let plugs = &mut self.nodes[parent].plugs[CHILD];
        let plug =
            (plugs.get_mut(index)).with_context(|| format!("#{parent} has no plug {index}"))?;
        set_word(plug, 0, child as u32);
        if let Some(case) = case {
            ensure!(
                plug.len() >= CASE + 4,
                "#{parent}'s plug {index} holds no case"
            );
            set_word(plug, CASE, case as u32);
        }
        Ok(())
    }

    /// Cuts the link into `reader`'s `input`, which reads `value` from then
    /// on: what `link` does, undone. A query source stays among the
    /// reader's queries.
    pub fn unlink(&mut self, reader: usize, input: &str, value: &Value) -> Result<()> {
        let (t, i) = self.input(reader, input)?;
        let ty = TYPES[t];
        let raw = self.raw(ty, input, value)?;
        let (source, k) = self.source_of(t, i)?;
        ensure!(source >= 0, "{input} has no single source");
        let (source, k) = (source as usize, usize::try_from(k)?);
        let mut outputs = self.node(source)?.range(Table::Output, t);
        let o = outputs.nth(k).context("no such output")?;
        let output = self.name_of(Table::Output, self.entry(Table::Output, t, o)?)?;
        let output = output.to_owned();
        let plug = self.link_plug(reader, ty, input, source, &output)?;
        // A shared plug stays for whoever else reads the output.
        let next = if plug.shared {
            self.other_reader(reader, source, &output)?
        } else {
            None
        };
        let name = self.intern(plug.name);
        let records = &mut self.nodes[plug.holder].plugs[plug.kind];
        let of = |r: &Vec<u8>| plug.is(r, name);
        ensure!(records.iter().any(of), "{input} carries no plug");
        match next {
            Some(next) => (records.iter_mut())
                .filter(|r| of(r) && word(r, 0) == reader as u32)
                .for_each(|r| set_word(r, 0, next as u32)),
            None => records.retain(|r| !of(r)),
        }
        let e = self.entry_mut(Table::Input, t, i)?;
        unlink_entry(e, ty);
        set_input_words(e, ty, &raw);
        Ok(())
    }

    /// A node that reads `source`'s `output`, but for `reader`.
    fn other_reader(&self, reader: usize, source: usize, output: &str) -> Result<Option<usize>> {
        let nodes = self.graph()?.nodes;
        let reads = |n: &super::Node| {
            let mut links = n.inputs.iter().flat_map(|i| &i.sources);
            links.any(|l| l.node == source && l.output == output)
        };
        Ok((0..nodes.len()).find(|&n| n != reader && reads(&nodes[n])))
    }

    /// Adds `plug` unless its holder has it. A pointer output keeps the one
    /// plug it has, whichever reader that points at.
    fn add_plug(&mut self, plug: Plug) -> Result<()> {
        let name = self.intern(plug.name);
        let records = &self.nodes[plug.holder].plugs[plug.kind];
        if records.iter().any(|r| plug.is(r, name)) {
            return Ok(());
        }
        let mut record = vec![0; plug.len];
        set_word(&mut record, 0, plug.target as u32);
        set_word(&mut record, 4, name);
        self.nodes[plug.holder].plugs[plug.kind].push(record);
        Ok(())
    }

    /// Adds `source` to the query nodes `reader` waits on, inserting it
    /// after the reader's own and moving the ones behind, so the game's
    /// order stays. Fails before any write.
    pub(super) fn add_query(&mut self, reader: usize, source: usize) -> Result<()> {
        let place = self.nodes[..source].iter().filter(|n| n.is_query()).count();
        let place = u16::try_from(place)?;
        let node = &self.nodes[reader];
        let (base, count) = (node.u16_at(QUERY_BASE) as usize, node.u16_at(QUERY_COUNT));
        let held = self.queries.get(base * 4..(base + count as usize) * 4);
        let held = held.context("queries past the table")?;
        if held.chunks(4).any(|q| q[..2] == place.to_le_bytes()) {
            return Ok(());
        }
        let at = match count {
            0 => self.queries.len() / 4,
            _ => base + count as usize,
        };
        let new_base = u16::try_from(at - count as usize)?;
        let entry = [place.to_le_bytes(), [0, 0]].concat();
        self.queries.splice(at * 4..at * 4, entry);
        for (i, n) in self.nodes.iter_mut().enumerate() {
            let b = n.u16_at(QUERY_BASE);
            if i != reader && n.u16_at(QUERY_COUNT) > 0 && b as usize >= at {
                n.set_u16(QUERY_BASE, b + 1);
            }
        }
        let node = &mut self.nodes[reader];
        node.set_u16(QUERY_BASE, new_base);
        node.set_u16(QUERY_COUNT, count + 1);
        Ok(())
    }

    /// Points `parent`'s child plug `name` at `child`.
    pub fn set_child(&mut self, parent: usize, name: &str, child: usize) -> Result<()> {
        self.node(child)?;
        self.node(parent)?;
        // Interned first: the plug's name word is compared against it.
        let name = self.intern(name);
        let plugs = &mut self.nodes[parent].plugs[CHILD];
        let mut named = plugs.iter_mut().filter(|r| word(r, 4) == name);
        let (Some(plug), None) = (named.next(), named.next()) else {
            bail!("node {parent} hasn't exactly one such child plug");
        };
        set_word(plug, 0, child as u32);
        Ok(())
    }

    /// Hangs `child` under `parent` on a new child plug `name`.
    pub fn add_child(&mut self, parent: usize, name: &str, child: usize) -> Result<()> {
        let kind = self.node(parent)?.kind();
        ensure!(
            matches!(kind, USER | SEQUENTIAL | SIMULTANEOUS),
            "a child under kind {kind}"
        );
        self.node(child)?;
        let name = self.intern(name);
        let plugs = &mut self.nodes[parent].plugs[CHILD];
        ensure!(
            plugs.iter().all(|r| r.len() == 8),
            "node {parent}'s child plugs hold more"
        );
        let mut record = vec![0; 8];
        set_word(&mut record, 0, child as u32);
        set_word(&mut record, 4, name);
        plugs.push(record);
        Ok(())
    }

    /// `value` as a type `ty` param's words: three for a Vec3, else one.
    fn raw(&mut self, ty: ParamType, name: &str, value: &Value) -> Result<Vec<u32>> {
        Ok(match (ty, value) {
            (ParamType::Int, Value::Int(v)) => vec![*v as u32],
            (ParamType::Bool, Value::Bool(v)) => vec![*v as u32],
            (ParamType::Float, Value::Float(v)) => vec![v.to_bits()],
            (ParamType::Vec3, Value::Vec3(v)) => v.map(f32::to_bits).to_vec(),
            (ParamType::String, Value::String(s)) => vec![self.intern(s)],
            (ParamType::Pointer, Value::Pointer) => bail!("{name}: a {ty:?} value isn't written"),
            _ => bail!("{name} is {ty:?}, not {value:?}"),
        })
    }

    /// Sets `node`'s property `name` to `value`.
    pub fn set_property(&mut self, node: usize, name: &str, value: &Value) -> Result<()> {
        let found = self.find_param(Table::Property, node, name)?;
        let (t, i) = found.with_context(|| format!("node {node} has no property {name}"))?;
        let ty = TYPES[t];
        let raw = self.raw(ty, name, value)?;
        let e = self.entry_mut(Table::Property, t, i)?;
        set_words(e, ty.property_value(), &raw);
        Ok(())
    }

    /// Sets `node`'s property or unlinked input `name` to `value`: what
    /// [`super::Node::value`] reads.
    pub fn set_value(&mut self, node: usize, name: &str, value: impl Into<Value>) -> Result<()> {
        let value = value.into();
        match self.find_param(Table::Property, node, name)? {
            Some(_) => self.set_property(node, name, &value),
            None => self.set_input(node, name, &value),
        }
    }

    /// Sets `node`'s unlinked `input` to `value`.
    pub fn set_input(&mut self, node: usize, input: &str, value: &Value) -> Result<()> {
        let (t, i) = self.input(node, input)?;
        let ty = TYPES[t];
        let raw = self.raw(ty, input, value)?;
        let (_, flags, _) = ty.input_fields();
        let e = self.entry_mut(Table::Input, t, i)?;
        ensure!(word(e, flags) & USES_DEFAULT != 0, "{input} reads a link");
        set_input_words(e, ty, &raw);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::Link;
    use crate::ainb::file::tests::{Fake, fake};
    use crate::ainb::kind::STRING_SELECTOR;
    use crate::ainb::layout::{ATTACHMENTS, GUID};

    use ParamType::{Bool, Int, Pointer, String as Str};

    /// A made-up game graph holding every node a drop branch copies.
    fn game() -> File {
        fake(vec![
            Fake {
                kind: SIMULTANEOUS,
                plugs: vec![(CHILD, 3, "", 8)],
                ..Default::default()
            },
            Fake {
                flags: 1,
                name: "QueryFakeActor",
                outputs: vec![(Pointer, "Actor")],
                plugs: vec![(GENERIC, 2, "Actor", 8)],
                ..Default::default()
            },
            Fake {
                flags: 1,
                name: "QueryFakeName",
                inputs: vec![(Pointer, "Actor", Some((1, 0))), (Str, "Other", None)],
                outputs: vec![(Str, "Name")],
                queries: vec![0],
                ..Default::default()
            },
            Fake {
                name: "OneshotFakeNothing",
                props: vec![(Bool, "ExecuteEveryFrame")],
                ..Default::default()
            },
            Fake {
                kind: BOOL_SELECTOR,
                inputs: vec![(Bool, "Input", Some((5, 0)))],
                plugs: vec![
                    (GENERIC, 5, "Input", 16),
                    (CHILD, 3, "True", 8),
                    (CHILD, 3, "False", 8),
                ],
                queries: vec![2],
                ..Default::default()
            },
            Fake {
                flags: 1,
                name: "QueryFakeStartsWith",
                inputs: vec![(Str, "Input", Some((2, 0))), (Str, "Token", None)],
                outputs: vec![(Bool, "Result")],
                plugs: vec![(STRINGS, 2, "Input", 8)],
                queries: vec![1],
                ..Default::default()
            },
            Fake {
                name: "OneShotFakeDeath",
                inputs: vec![(Int, "Reason", None)],
                ..Default::default()
            },
            Fake {
                flags: 1,
                name: "QueryFakeOtherName",
                outputs: vec![(Str, "Name")],
                ..Default::default()
            },
        ])
    }

    fn plug(f: &File, node: usize, kind: usize) -> Vec<(i32, String, usize)> {
        let plugs = &f.nodes[node].plugs[kind];
        plugs
            .iter()
            .map(|r| {
                (
                    word(r, 0) as i32,
                    f.str(word(r, 4)).unwrap().into(),
                    r.len(),
                )
            })
            .collect()
    }

    #[test]
    fn a_node_has_the_one_parent_it_hangs_under() {
        let over = |child| Fake {
            kind: SIMULTANEOUS,
            plugs: vec![(CHILD, child, "", 8)],
            ..Default::default()
        };
        let leaf = Fake {
            name: "OneshotFakeNothing",
            ..Default::default()
        };
        let f = fake(vec![over(1), over(2), leaf, over(2)]);
        assert_eq!(f.parent(1).unwrap(), 0);
        assert!(f.parent(0).is_err(), "no parent");
        assert!(f.parent(2).is_err(), "two parents");
    }

    #[test]
    fn links_list_the_plugs_past_the_children() {
        let f = game();
        // The string input link, not the generic one or the children.
        assert_eq!(f.links(5).unwrap(), vec![(STRINGS, 2)]);
        assert!(f.links(4).unwrap().is_empty());
        assert!(f.links(0).unwrap().is_empty());
    }

    #[test]
    fn a_branch_of_copied_nodes_reads_back() {
        let game = game();
        let mut f = fake(vec![
            Fake {
                kind: SIMULTANEOUS,
                plugs: vec![(CHILD, 1, "", 8)],
                ..Default::default()
            },
            Fake {
                name: "OneshotFakeNothing",
                ..Default::default()
            },
        ]);
        let actor = f.copy_node(&game, 1).unwrap();
        let name = f.copy_node(&game, 2).unwrap();
        let starts = f.copy_node(&game, 5).unwrap();
        let select = f.copy_node(&game, 4).unwrap();
        let death = f.copy_node(&game, 6).unwrap();
        assert!(
            f.to_bytes().is_err(),
            "the selector's children point nowhere"
        );
        f.link(name, "Actor", actor, "Actor").unwrap();
        f.link(starts, "Input", name, "Name").unwrap();
        f.set_input(starts, "Token", &Value::String("Fake_".into()))
            .unwrap();
        f.link(select, "Input", starts, "Result").unwrap();
        f.set_child(select, "True", death).unwrap();
        f.set_child(select, "False", 1).unwrap();
        f.set_input(death, "Reason", &Value::Int(10)).unwrap();
        f.add_child(0, "", select).unwrap();

        let bytes = f.to_bytes().unwrap();
        let back = File::parse(&bytes).unwrap();
        assert_eq!(back, f);
        let g = back.graph().unwrap();
        let fed = |n: usize, input: &str| g.nodes[n].input(input).unwrap().sources.clone();
        let link = |node, output: &str| {
            vec![Link {
                node,
                output: output.into(),
            }]
        };
        assert_eq!(fed(name, "Actor"), link(actor, "Actor"));
        assert_eq!(fed(starts, "Input"), link(name, "Name"));
        assert_eq!(fed(select, "Input"), link(starts, "Result"));
        assert_eq!(g.nodes[name].str("Other"), Some(""));
        assert_eq!(g.nodes[starts].str("Token"), Some("Fake_"));
        assert_eq!(g.nodes[death].value("Reason"), Some(&Value::Int(10)));
        assert_eq!(g.nodes[select].name, "");
        assert_eq!(g.nodes[death].name, "OneShotFakeDeath");

        assert_eq!(back.queries(actor).unwrap(), Vec::<usize>::new());
        assert_eq!(back.queries(name).unwrap(), [actor]);
        assert_eq!(back.queries(starts).unwrap(), [name]);
        assert_eq!(back.queries(select).unwrap(), [starts]);
        assert_eq!(back.queries(death).unwrap(), Vec::<usize>::new());
        let children = back.children(select).unwrap();
        assert_eq!(
            children,
            [("True".into(), death as i32), ("False".into(), 1)]
        );
        assert_eq!(
            back.children(0).unwrap(),
            [("".into(), 1), ("".into(), select as i32)]
        );
        assert_eq!(
            plug(&back, actor, GENERIC),
            [(name as i32, "Actor".into(), 8)]
        );
        assert_eq!(
            plug(&back, starts, STRINGS),
            [(name as i32, "Input".into(), 8)]
        );
        assert_eq!(
            plug(&back, select, GENERIC),
            [(starts as i32, "Input".into(), 16)]
        );
        assert!(plug(&back, name, GENERIC).is_empty());
        let id = |n: usize| &back.nodes[n].entry[GUID..];
        assert_ne!(id(actor), id(name));
        assert_eq!(back.find("OneShotFakeDeath"), Some(death));
        assert_eq!(back.find_bool_selector(), Some(select));
    }

    #[test]
    fn a_new_query_keeps_the_others_in_place_and_fails_first() {
        let mut f = game();
        let before = [f.queries(4).unwrap(), f.queries(5).unwrap()];
        let (base, outputs) = (f.nodes[2].u16_at(QUERY_BASE), f.outputs.clone());
        f.nodes[2].set_u16(QUERY_BASE, 0xfff);
        assert!(
            f.link(2, "Other", 7, "Name").is_err(),
            "queries past the table"
        );
        assert_eq!(f.outputs, outputs, "a failed link marks no output read");
        f.nodes[2].set_u16(QUERY_BASE, base);
        f.link(2, "Other", 7, "Name").unwrap();
        assert_ne!(f.outputs, outputs);
        assert_eq!(f.queries(2).unwrap(), [1, 7]);
        assert_eq!([f.queries(4).unwrap(), f.queries(5).unwrap()], before);
        let base = |n: usize| f.nodes[n].u16_at(QUERY_BASE);
        assert_eq!([base(2), base(4), base(5)], [0, 2, 3]);
        f.link(2, "Other", 7, "Name").unwrap();
        assert_eq!(f.queries(2).unwrap(), [1, 7], "linking again adds nothing");
        assert_eq!(
            f.nodes[7].plugs[STRINGS].len() + f.nodes[2].plugs[STRINGS].len(),
            1
        );
    }

    #[test]
    fn refuses_what_the_game_does_no_one_way() {
        let game = game();
        let mut f = game.clone();
        assert!(
            f.link(6, "Reason", 1, "Actor").is_err(),
            "an int input fed a pointer"
        );
        assert!(f.link(2, "Nope", 1, "Actor").is_err());
        assert!(f.link(2, "Actor", 1, "Nope").is_err());
        assert!(
            f.set_input(2, "Actor", &Value::Int(1)).is_err(),
            "a linked input"
        );
        assert!(
            f.set_input(6, "Reason", &Value::Bool(true)).is_err(),
            "the wrong type"
        );
        assert!(
            f.add_child(4, "", 3).is_err(),
            "a selector's children are its cases"
        );
        assert!(f.set_child(0, "Nope", 3).is_err());
        assert!(
            f.set_child(4, "True", 99).is_err(),
            "a child past the nodes"
        );
        assert!(f.set_child(99, "True", 3).is_err());
        let mut odd = fake(vec![Fake {
            kind: STRING_SELECTOR,
            ..Default::default()
        }]);
        assert!(f.copy_node(&odd.clone(), 0).is_err());
        odd.nodes[0].set_u16(0, USER);
        odd.nodes[0].set_u16(ATTACHMENTS, 1);
        assert!(f.copy_node(&odd, 0).is_err());
    }

    #[test]
    fn a_bare_copy_keeps_its_kind_and_none_of_its_children() {
        let game = game();
        let mut f = game.clone();
        let bare = f.copy_bare(&game, 0).unwrap();
        assert_eq!(f.nodes[bare].kind(), SIMULTANEOUS);
        assert!(plug(&f, bare, CHILD).is_empty());
        f.add_child(bare, "", 3).unwrap();
        f.add_child(bare, "", 6).unwrap();
        let children = plug(&f, bare, CHILD).into_iter().map(|p| p.0);
        assert_eq!(children.collect::<Vec<_>>(), [3, 6]);
        assert_eq!(plug(&f, 0, CHILD).len(), 1, "the original keeps its own");
    }

    #[test]
    fn a_repointed_child_runs_the_other_node() {
        let mut f = game();
        f.repoint_child(4, 3, 7).unwrap();
        assert_eq!(
            plug(&f, 4, CHILD).iter().map(|p| p.0).collect::<Vec<_>>(),
            [7, 3]
        );
        assert!(f.repoint_child(4, 6, 7).is_err());
    }

    #[test]
    fn an_unlinked_input_reads_its_value_and_loses_its_plug() {
        let mut f = game();
        f.unlink(4, "Input", &Value::Bool(true)).unwrap();
        assert!(plug(&f, 4, GENERIC).is_empty());
        assert_eq!(plug(&f, 4, CHILD).len(), 2);
        let bytes = f.to_bytes().unwrap();
        assert_eq!(check(&bytes).unwrap(), 2);
        let input = &f.graph().unwrap().nodes[4].inputs[0];
        assert!(input.sources.is_empty());
        assert_eq!(input.value, Value::Bool(true));
        assert!(f.unlink(4, "Input", &Value::Bool(true)).is_err());
    }

    #[test]
    fn an_unlinked_place_leaves_its_plug_to_whoever_else_reads_it() {
        let vec3 = ParamType::Vec3;
        let reader = || Fake {
            inputs: vec![(vec3, "Pos", None)],
            ..Default::default()
        };
        let mut f = fake(vec![
            Fake {
                flags: 1,
                outputs: vec![(vec3, "Vector")],
                ..Default::default()
            },
            reader(),
            reader(),
        ]);
        f.link(1, "Pos", 0, "Vector").unwrap();
        f.link(2, "Pos", 0, "Vector").unwrap();
        let held = |f: &File| plug(f, 0, GENERIC).iter().map(|p| p.0).collect::<Vec<_>>();
        assert_eq!(held(&f), [1]);
        f.unlink(1, "Pos", &Value::Vec3([0.0; 3])).unwrap();
        assert_eq!(held(&f), [2]);
        assert_eq!(check(&f.to_bytes().unwrap()).unwrap(), 1);
        f.unlink(2, "Pos", &Value::Vec3([0.0; 3])).unwrap();
        assert!(held(&f).is_empty());
    }

    #[test]
    fn a_value_of_a_type_thats_never_written_says_so() {
        let mut f = fake(vec![Fake {
            inputs: vec![(Pointer, "Actor", None)],
            ..Default::default()
        }]);
        let err = f.set_value(0, "Actor", Value::Pointer).unwrap_err();
        let err = err.to_string();
        assert!(
            err.contains("Actor") && err.contains("isn't written"),
            "{err}"
        );
    }

    #[test]
    fn a_place_is_written_whole_beside_its_neighbours() {
        let vec3 = ParamType::Vec3;
        let mut f = fake(vec![Fake {
            props: vec![(vec3, "FakePlace"), (vec3, "FakeOther")],
            inputs: vec![(vec3, "FakeBy", None), (vec3, "FakeTo", None)],
            ..Default::default()
        }]);
        let at = |v: f32| Value::Vec3([v, -v, 0.5]);
        f.set_value(0, "FakePlace", at(1.0)).unwrap();
        f.set_value(0, "FakeBy", at(2.0)).unwrap();
        let f = File::parse(&f.to_bytes().unwrap()).unwrap();
        let node = &f.graph().unwrap().nodes[0];
        let zero = Value::Vec3([0.0; 3]);
        assert_eq!(node.value("FakePlace"), Some(&at(1.0)));
        assert_eq!(node.value("FakeOther"), Some(&zero));
        assert_eq!(node.value("FakeBy"), Some(&at(2.0)));
        assert_eq!(node.value("FakeTo"), Some(&zero));
    }

    #[test]
    fn a_changed_value_no_longer_holds_its_class_s_default() {
        let flags = |f: &File, name: &str| {
            let (t, i) = f.input(6, name).unwrap();
            let (_, flags, _) = TYPES[t].input_fields();
            word(&f.entry(Table::Input, t, i).unwrap()[flags..], 0)
        };
        let mut f = game();
        let (t, i) = f.input(6, "Reason").unwrap();
        let (_, at, _) = TYPES[t].input_fields();
        let e = f.entry_mut(Table::Input, t, i).unwrap();
        set_word(e, at, USES_DEFAULT | DEFAULTED);
        f.set_value(6, "Reason", Value::Int(0)).unwrap();
        assert_eq!(flags(&f, "Reason"), USES_DEFAULT | DEFAULTED, "unchanged");
        f.set_value(6, "Reason", Value::Int(4)).unwrap();
        assert_eq!(flags(&f, "Reason"), USES_DEFAULT);
    }

    #[test]
    fn checks_a_graph_against_the_link_rules() {
        let game = game();
        assert_eq!(check(&game.to_bytes().unwrap()).unwrap(), 3);
        let mut lost = game.clone();
        lost.nodes[5].plugs[STRINGS].clear();
        assert!(check(&lost.to_bytes().unwrap()).is_err());
        assert!(check(b"YB\x07\x00").is_err());
    }

    #[test]
    fn a_graph_that_no_longer_reads_fails_the_check() {
        let mut f = game();
        let (t, i) = f.input(4, "Input").unwrap();
        f.set_source_of(t, i, 99, 0).unwrap();
        assert!(check(&f.to_bytes().unwrap()).is_err());
    }
}
