//! Rewiring a graph's bool links: a node duplicated with every link it
//! reads, a source added to an input, and one source swapped for another.
//!
//! An input fed by several outputs (an `OperateAND`'s `BoolMulti`) points
//! at a run of entries in the file's multi-source table, as its first
//! entry's place and a count. Its one plug, on the reader, names the input
//! and points at the first source, as the game's files do.
//!
//! As with every edit, one that fails can leave the file half-edited: drop
//! it then.

use anyhow::{Context, Result, ensure};

use super::file::{File, set_word, word};
use super::layout::{GENERIC, INTS, MULTI, MULTI_COUNT, SOURCE_LEN, Table, UNLINKED, source_bytes};
use super::{ParamType, TYPES};

/// A multi-source entry.
fn entry(node: i16, output: i16) -> [u8; SOURCE_LEN] {
    let mut e = [0; SOURCE_LEN];
    e[..4].copy_from_slice(&source_bytes(node, output));
    e
}

impl File {
    /// Copies node `node` onto the end of the graph, reading every link it
    /// reads, and gives the copy's index. Its child plugs point nowhere
    /// until `set_child` points them, or `to_bytes` refuses.
    pub fn duplicate(&mut self, node: usize) -> Result<usize> {
        self.duplicate_reading(node, (node, node))
    }

    /// [`File::duplicate`], reading `now` wherever `node` reads `was`.
    pub fn duplicate_reading(&mut self, node: usize, (was, now): (usize, usize)) -> Result<usize> {
        let graph = self.graph()?;
        let reads = &graph.nodes.get(node).context("no such node")?.inputs;
        let copy = self.copy_own(node)?;
        for input in reads {
            for s in &input.sources {
                let source = if s.node == was { now } else { s.node };
                match input.ty {
                    ParamType::Int => {
                        let plug = self.int_plug(node, &input.name, s.node);
                        self.feed(copy, &input.name, source, &s.output)?;
                        if let Some(mut plug) = plug {
                            set_word(&mut plug, 0, source as u32);
                            self.nodes[copy].plugs[INTS].push(plug);
                        }
                    }
                    _ => self.add_source(copy, &input.name, source, &s.output)?,
                }
            }
        }
        Ok(copy)
    }

    /// The plug `node`'s int `input` hangs on `source` by, if it has one: no
    /// one rule says which do, so a copy's is its original's.
    fn int_plug(&mut self, node: usize, input: &str, source: usize) -> Option<Vec<u8>> {
        let name = self.intern(input);
        let mut plugs = self.nodes[node].plugs[INTS].iter();
        plugs
            .find(|r| word(r, 4) == name && word(r, 0) == source as u32)
            .cloned()
    }

    /// Adds `source`'s `output` to what feeds `reader`'s bool `input`:
    /// a link if it reads none yet, after its sources if it reads some.
    pub fn add_source(
        &mut self,
        reader: usize,
        input: &str,
        source: usize,
        output: &str,
    ) -> Result<()> {
        let (t, i) = self.input(reader, input)?;
        let (node, count) = self.source_of(t, i)?;
        if node == UNLINKED {
            return self.link(reader, input, source, output);
        }
        ensure!(TYPES[t] == ParamType::Bool, "{input} isn't a bool input");
        let added = entry(
            i16::try_from(source)?,
            self.mark_read(reader, t, source, output)?,
        );
        let single = node > MULTI;
        let first = match single {
            // One link becomes a run of two.
            true => {
                let first = self.multi.len() / SOURCE_LEN;
                self.multi.extend(entry(node, count));
                self.multi.extend(added);
                first
            }
            false => {
                let first = (MULTI - node) as usize;
                let at = first + count as usize;
                self.multi.splice(at * SOURCE_LEN..at * SOURCE_LEN, added);
                self.shift_runs(at, (t, i))?;
                first
            }
        };
        let count = if single { 2 } else { count + 1 };
        self.set_source_of(t, i, MULTI - i16::try_from(first)?, count)?;
        let held = self.nodes[reader].u16_at(MULTI_COUNT);
        let grown = held + if single { 2 } else { 1 };
        self.nodes[reader].set_u16(MULTI_COUNT, grown);
        Ok(())
    }

    /// Has every bool input that read node `was` read the output of the same
    /// name of node `now`.
    pub fn reread(&mut self, was: usize, now: usize) -> Result<()> {
        let graph = self.graph()?;
        for (reader, node) in graph.nodes.iter().enumerate() {
            for input in &node.inputs {
                for s in input.sources.iter().filter(|s| s.node == was) {
                    self.swap_source(reader, &input.name, (was, &s.output), (now, &s.output))?;
                }
            }
        }
        Ok(())
    }

    /// Feeds `reader`'s bool `input` from `to` (a node and its output)
    /// where it read `from`.
    pub fn swap_source(
        &mut self,
        reader: usize,
        input: &str,
        from: (usize, &str),
        to: (usize, &str),
    ) -> Result<()> {
        let (t, i) = self.input(reader, input)?;
        ensure!(TYPES[t] == ParamType::Bool, "{input} isn't a bool input");
        let (was, _) = self.output(from.0, t, from.1)?;
        let old = entry(i16::try_from(from.0)?, i16::try_from(was)?);
        let to_node = i16::try_from(to.0)?;
        // Every step that can fail goes before the first edit to the graph:
        // a failure adds at most the input's name to the string pool.
        let (node, count) = self.source_of(t, i)?;
        let place = match node > MULTI {
            true => {
                ensure!(entry(node, count) == old, "{input} doesn't read that");
                None
            }
            false => {
                let start = (MULTI - node) as usize;
                let place = (start..start + count as usize)
                    .find(|&k| self.multi[k * SOURCE_LEN..k * SOURCE_LEN + 4] == old[..4])
                    .with_context(|| format!("{input} doesn't read that"))?;
                Some((place, start))
            }
        };
        // The plug follows the first source.
        let plug = match place {
            Some((place, start)) if place != start => None,
            _ => {
                let name = self.intern(input);
                let plugs = &self.nodes[reader].plugs[GENERIC];
                let plug = plugs.iter().position(|r| word(r, 4) == name);
                Some(plug.with_context(|| format!("{input} carries no plug"))?)
            }
        };
        let to_output = self.mark_read(reader, t, to.0, to.1)?;
        match place {
            None => self.set_source_of(t, i, to_node, to_output)?,
            Some((place, _)) => {
                let new = entry(to_node, to_output);
                self.multi[place * SOURCE_LEN..(place + 1) * SOURCE_LEN].copy_from_slice(&new);
            }
        }
        if let Some(k) = plug {
            set_word(&mut self.nodes[reader].plugs[GENERIC][k], 0, to.0 as u32);
        }
        Ok(())
    }

    /// Moves every run of sources starting at or past entry `at` one entry
    /// on, but `grown`'s (a type and an input), which an entry joined.
    fn shift_runs(&mut self, at: usize, grown: (usize, usize)) -> Result<()> {
        for (t, ty) in TYPES.iter().enumerate() {
            for i in 0..self.inputs[t].len() / Table::Input.len(*ty) {
                let (node, count) = self.source_of(t, i)?;
                if (t, i) != grown && node <= MULTI && (MULTI - node) as usize >= at {
                    self.set_source_of(t, i, node - 1, count)?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::Value;
    use crate::ainb::file::tests::{Fake, fake};

    use ParamType::{Bool, String as Str};

    /// Two made-up rocks, an AND reading the first's death and an OR
    /// reading nothing yet, which deletes the rocks.
    fn rocks() -> File {
        let rock = || Fake {
            name: "ActorLogicFakeRock",
            props: vec![(Str, "InstanceName")],
            inputs: vec![(Bool, "Fake_Delete", Some((3, 1)))],
            outputs: vec![(Bool, "Dead"), (Bool, "Lifted")],
            plugs: vec![(GENERIC, 3, "Fake_Delete", 8)],
            ..Default::default()
        };
        let gate = |name, source| Fake {
            name,
            inputs: vec![(Bool, "BoolMulti", source)],
            outputs: vec![(Bool, "False"), (Bool, "True")],
            plugs: source
                .map(|(n, _)| (GENERIC, n as i32, "BoolMulti", 8))
                .into_iter()
                .collect(),
            ..Default::default()
        };
        fake(vec![
            rock(),
            rock(),
            gate("OperateFakeAND", Some((0, 0))),
            gate("OperateFakeOR", None),
        ])
    }

    fn fed(f: &File, node: usize, input: &str) -> Vec<(usize, String)> {
        let g = f.graph().unwrap();
        let sources = &g.nodes[node].input(input).unwrap().sources;
        sources.iter().map(|s| (s.node, s.output.clone())).collect()
    }

    fn plug(f: &File, node: usize) -> u32 {
        word(&f.nodes[node].plugs[GENERIC][0], 0)
    }

    fn out(node: usize, name: &str) -> (usize, String) {
        (node, name.into())
    }

    #[test]
    fn a_duplicate_reads_its_original_links() {
        let mut f = rocks();
        let copy = f.duplicate(0).unwrap();
        f.set_property(copy, "InstanceName", &Value::String("FakeRock_Copy".into()))
            .unwrap();
        assert_eq!(fed(&f, copy, "Fake_Delete"), [out(3, "True")]);
        let g = f.graph().unwrap();
        assert_eq!(g.nodes[copy].str("InstanceName"), Some("FakeRock_Copy"));
        assert_ne!(g.nodes[0].str("InstanceName"), Some("FakeRock_Copy"));
    }

    #[test]
    fn inputs_grow_into_runs_that_keep_each_others_place() {
        let mut f = rocks();
        // A link becomes a run, a bare input a link and then a run behind it.
        f.add_source(2, "BoolMulti", 1, "Dead").unwrap();
        f.add_source(3, "BoolMulti", 0, "Lifted").unwrap();
        f.add_source(3, "BoolMulti", 1, "Lifted").unwrap();
        // The first run grows, so the second moves along.
        let copy = f.duplicate(0).unwrap();
        f.add_source(2, "BoolMulti", copy, "Dead").unwrap();

        let deaths = [out(0, "Dead"), out(1, "Dead"), out(copy, "Dead")];
        assert_eq!(fed(&f, 2, "BoolMulti"), deaths);
        let lifts = [out(0, "Lifted"), out(1, "Lifted")];
        assert_eq!(fed(&f, 3, "BoolMulti"), lifts);
        assert_eq!(f.nodes[2].u16_at(MULTI_COUNT), 3);
        assert_eq!(f.nodes[3].u16_at(MULTI_COUNT), 2);
        assert_eq!((plug(&f, 2), plug(&f, 3)), (0, 0), "the first source's");
        assert_eq!(File::parse(&f.to_bytes().unwrap()).unwrap(), f);
    }

    #[test]
    fn a_source_swaps_for_an_or_of_it_and_its_copy() {
        let mut f = rocks();
        f.add_source(2, "BoolMulti", 1, "Dead").unwrap();
        let copy = f.duplicate(0).unwrap();
        let or = f.copy_node(&rocks(), 3).unwrap();
        f.add_source(or, "BoolMulti", 0, "Dead").unwrap();
        f.add_source(or, "BoolMulti", copy, "Dead").unwrap();
        f.swap_source(2, "BoolMulti", (0, "Dead"), (or, "True"))
            .unwrap();
        f.swap_source(2, "BoolMulti", (1, "Dead"), (1, "Lifted"))
            .unwrap();

        assert_eq!(fed(&f, 2, "BoolMulti"), [out(or, "True"), out(1, "Lifted")]);
        assert_eq!(
            fed(&f, or, "BoolMulti"),
            [out(0, "Dead"), out(copy, "Dead")]
        );
        assert_eq!(plug(&f, 2), or as u32, "the plug follows the first source");
        assert!(
            f.swap_source(2, "BoolMulti", (0, "Dead"), (1, "Dead"))
                .is_err(),
            "no longer read"
        );
        assert_eq!(File::parse(&f.to_bytes().unwrap()).unwrap(), f);
    }

    #[test]
    fn a_single_link_swaps_in_place() {
        let mut f = rocks();
        f.swap_source(2, "BoolMulti", (0, "Dead"), (1, "Dead"))
            .unwrap();
        assert_eq!(fed(&f, 2, "BoolMulti"), [out(1, "Dead")]);
        assert_eq!(plug(&f, 2), 1);
        assert!(f.add_source(0, "InstanceName", 1, "Dead").is_err());
    }

    #[test]
    fn a_linked_input_takes_no_second_link() {
        let mut f = rocks();
        let was = f.clone();
        assert!(f.link(2, "BoolMulti", 1, "Dead").is_err());
        assert_eq!(f, was);
    }
}
