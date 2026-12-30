//! AINB node graphs (`Logic/*.ainb`, and the AI inside actor packs): each
//! node's name, properties, inputs and outputs, and the links from an input
//! to the outputs feeding it. Control flow (plugs), blackboards,
//! attachments and expressions are skipped. A `Graph` is what's read here,
//! and `File` holds every section, so a graph can change and grow.
//!
//! Version 0x407 and later. Every offset is absolute, and every string an
//! offset into the pool. Properties and parameters live in per-type tables,
//! and a node holds a base index and count into each.

use anyhow::{Context, Result};

mod build;
mod edit;
mod file;
mod layout;
mod rewire;

pub use edit::check;
pub use file::File;
pub use layout::kind;

use file::word;
use layout::{FLAGS, MODULE, MULTI, NAME, SOURCE_LEN, Table, source_of};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamType {
    Int,
    Bool,
    Float,
    String,
    Vec3,
    Pointer,
}

const TYPES: [ParamType; 6] = [
    ParamType::Int,
    ParamType::Bool,
    ParamType::Float,
    ParamType::String,
    ParamType::Vec3,
    ParamType::Pointer,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeKind {
    UserDefined,
    /// A module's input, named by its `Name` property.
    ModuleInput,
    /// A module's output, named by its `Name` property, fed by its input.
    ModuleOutput,
    /// Selectors, sequences and the rest of the control flow.
    Other(u16),
}

impl From<u16> for NodeKind {
    fn from(raw: u16) -> Self {
        match raw {
            0 => NodeKind::UserDefined,
            100..200 => NodeKind::ModuleInput,
            200..300 => NodeKind::ModuleOutput,
            r => NodeKind::Other(r),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Int(i32),
    Bool(bool),
    Float(f32),
    String(String),
    Vec3([f32; 3]),
    Pointer,
}

impl From<&str> for Value {
    fn from(s: &str) -> Self {
        Self::String(s.into())
    }
}

impl From<bool> for Value {
    fn from(b: bool) -> Self {
        Self::Bool(b)
    }
}

impl From<i32> for Value {
    fn from(i: i32) -> Self {
        Self::Int(i)
    }
}

impl From<f32> for Value {
    fn from(f: f32) -> Self {
        Self::Float(f)
    }
}

/// Another node's output.
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub node: usize,
    pub output: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Input {
    pub name: String,
    pub ty: ParamType,
    /// The value used when nothing is linked.
    pub value: Value,
    /// Every output feeding this input. Multi-input nodes, like `OperateAND`,
    /// have several.
    pub sources: Vec<Link>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    pub name: String,
    pub ty: ParamType,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub kind: NodeKind,
    /// The node's class, like `OperateAND`, or for a module the module's
    /// file name without `.ainb`. Empty on module inputs and outputs.
    pub name: String,
    pub module: bool,
    pub properties: Vec<(String, Value)>,
    pub inputs: Vec<Input>,
    pub outputs: Vec<Output>,
}

impl Node {
    /// A property's or an unlinked input's value.
    pub fn value(&self, name: &str) -> Option<&Value> {
        let props = self.properties.iter().map(|(n, v)| (n, v));
        let inputs = self.inputs.iter().filter(|i| i.sources.is_empty());
        let mut values = props.chain(inputs.map(|i| (&i.name, &i.value)));
        values.find(|(n, _)| *n == name).map(|(_, v)| v)
    }

    pub fn str(&self, name: &str) -> Option<&str> {
        match self.value(name)? {
            Value::String(s) => Some(s),
            _ => None,
        }
    }

    pub fn input(&self, name: &str) -> Option<&Input> {
        self.inputs.iter().find(|i| i.name == name)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Graph {
    pub nodes: Vec<Node>,
}

impl Graph {
    pub fn parse(data: &[u8]) -> Result<Self> {
        File::parse(data)?.graph()
    }
}

/// A node, and which of its outputs.
type Source = (usize, usize);
/// Per node, each input's sources, as a node and an output of its type.
type RawLinks = Vec<Vec<Vec<Source>>>;

impl File {
    /// Every node, with its values and what feeds it.
    pub fn graph(&self) -> Result<Graph> {
        let mut nodes = Vec::with_capacity(self.nodes.len());
        let mut links = Vec::with_capacity(self.nodes.len());
        for n in &self.nodes {
            let (node, sources) = self.read_node(n)?;
            nodes.push(node);
            links.push(sources);
        }
        self::link(&mut nodes, links)?;
        Ok(Graph { nodes })
    }

    /// `n` with none of its inputs linked, and each input's sources.
    fn read_node(&self, n: &file::Node) -> Result<(Node, Vec<Vec<Source>>)> {
        let mut node = Node {
            kind: NodeKind::from(n.kind()),
            name: self.str(n.u32_at(NAME))?.to_owned(),
            module: n.entry[FLAGS] & MODULE != 0,
            properties: Vec::new(),
            inputs: Vec::new(),
            outputs: Vec::new(),
        };
        let mut links = Vec::new();
        for (t, &ty) in TYPES.iter().enumerate() {
            for i in n.range(Table::Property, t) {
                let e = self.entry(Table::Property, t, i)?;
                let value = self.value(ty, &e[ty.property_value()..])?;
                let name = self.name_of(Table::Property, e)?;
                node.properties.push((name.to_owned(), value));
            }
            for i in n.range(Table::Input, t) {
                let e = self.entry(Table::Input, t, i)?;
                let (source, _, value) = ty.input_fields();
                node.inputs.push(Input {
                    name: self.name_of(Table::Input, e)?.to_owned(),
                    ty,
                    value: self.value(ty, &e[value..])?,
                    sources: Vec::new(),
                });
                links.push(self.sources(source_of(&e[source..]))?);
            }
            for i in n.range(Table::Output, t) {
                let e = self.entry(Table::Output, t, i)?;
                node.outputs.push(Output {
                    name: self.name_of(Table::Output, e)?.to_owned(),
                    ty,
                });
            }
        }
        Ok((node, links))
    }

    /// The sources an input's own `source` stands for: none, itself, or its
    /// run of the multi-source table.
    fn sources(&self, source: (i16, i16)) -> Result<Vec<Source>> {
        let sources = match source {
            (node, count) if node <= MULTI => {
                let from = (MULTI - node) as usize * SOURCE_LEN;
                let run = usize::try_from(count)
                    .ok()
                    .and_then(|n| self.multi.get(from..from + n * SOURCE_LEN));
                let run = run.context("sources past the end of their table")?;
                run.chunks(SOURCE_LEN).map(source_of).collect()
            }
            one => vec![one],
        };
        let linked = |(node, output): (i16, i16)| {
            (node >= 0 && output >= 0).then_some((node as usize, output as usize))
        };
        Ok(sources.into_iter().filter_map(linked).collect())
    }

    /// The type `ty` value `e` starts with.
    fn value(&self, ty: ParamType, e: &[u8]) -> Result<Value> {
        let f = |at: usize| f32::from_bits(word(e, at));
        Ok(match ty {
            ParamType::Int => Value::Int(word(e, 0) as i32),
            ParamType::Bool => Value::Bool(word(e, 0) != 0),
            ParamType::Float => Value::Float(f(0)),
            ParamType::String => Value::String(self.str(word(e, 0))?.to_owned()),
            ParamType::Vec3 => Value::Vec3([f(0), f(4), f(8)]),
            ParamType::Pointer => Value::Pointer,
        })
    }
}

/// Links every node's inputs, each to the outputs its raw sources reach.
fn link(nodes: &mut [Node], links: RawLinks) -> Result<()> {
    for (n, inputs) in links.into_iter().enumerate() {
        for (i, sources) in inputs.into_iter().enumerate() {
            let ty = nodes[n].inputs[i].ty;
            let sources = sources.into_iter().map(|(node, output)| {
                let src = nodes.get(node).context("link to a missing node")?;
                let output = linked_output(src, ty, output);
                Ok(Link { node, output })
            });
            nodes[n].inputs[i].sources = sources.collect::<Result<_>>()?;
        }
    }
    Ok(())
}

/// The output a link from `src` reaches: its `output`th output of the
/// input's type `ty`, or, for a link the game converts across types (a
/// Float read from a Vec3), its `output`th of the one type that has one.
/// When several types do, which one the game means isn't read yet (it's in
/// the graph's expressions), so the output is named `?N`.
fn linked_output(src: &Node, ty: ParamType, output: usize) -> String {
    let nth = |t: ParamType| src.outputs.iter().filter(|o| o.ty == t).nth(output);
    if let Some(o) = nth(ty) {
        return o.name.clone();
    }
    let mut others = TYPES.iter().filter_map(|&t| nth(t));
    match (others.next(), others.next()) {
        (Some(o), None) => o.name.clone(),
        _ => format!("?{output}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::file::tests::{Fake, fake};

    /// A node with one output per `(name, type)`.
    fn outputs(outs: &[(&str, ParamType)]) -> Node {
        Node {
            kind: NodeKind::UserDefined,
            name: "FakeQuery".into(),
            module: false,
            properties: Vec::new(),
            inputs: Vec::new(),
            outputs: (outs.iter())
                .map(|&(name, ty)| Output {
                    name: name.into(),
                    ty,
                })
                .collect(),
        }
    }

    #[test]
    fn a_link_reaches_its_types_output_then_the_one_type_that_has_it() {
        use ParamType::{Bool, Float, Int, Vec3};
        let src = outputs(&[
            ("Count", Int),
            ("Far", Float),
            ("Near", Float),
            ("At", Vec3),
        ]);
        assert_eq!(linked_output(&src, Float, 1), "Near");
        // A Float read from the only Vec3: the game converts it.
        let gravity = outputs(&[("Vector", Vec3)]);
        assert_eq!(linked_output(&gravity, Float, 0), "Vector");
        // A Bool from output 0, which Int, Float and Vec3 all have.
        assert_eq!(linked_output(&src, Bool, 0), "?0");
        assert_eq!(linked_output(&src, Bool, 1), "Near");
    }

    /// Two flag reads, a module both feed, and a module's input.
    fn wired() -> File {
        use ParamType::{Bool, String as Str};
        let flag = || Fake {
            name: "HoldGameDataGetBoolSimple",
            inputs: vec![(Str, "GameDataNameBool", None)],
            outputs: vec![(Bool, "Bool")],
            ..Default::default()
        };
        let mut f = fake(vec![
            flag(),
            flag(),
            Fake {
                flags: MODULE,
                name: "Sub.logic.module",
                props: vec![(Str, "InstanceName")],
                inputs: vec![(Bool, "BoolMulti", None)],
                outputs: vec![(Bool, "False"), (Bool, "True")],
                ..Default::default()
            },
            Fake {
                kind: 104,
                props: vec![(Str, "Name")],
                outputs: vec![(Bool, "Clear")],
                ..Default::default()
            },
        ]);
        f.set_value(1, "GameDataNameBool", "Flag_B").unwrap();
        f.set_value(2, "InstanceName", "Sub_1").unwrap();
        f.set_value(3, "Name", "Clear").unwrap();
        f.add_source(2, "BoolMulti", 0, "Bool").unwrap();
        f.add_source(2, "BoolMulti", 1, "Bool").unwrap();
        f
    }

    #[test]
    fn reads_nodes_values_and_every_multi_source() {
        let g = Graph::parse(&wired().to_bytes().unwrap()).unwrap();
        assert_eq!(g.nodes.len(), 4);
        assert_eq!(g.nodes[0].name, "HoldGameDataGetBoolSimple");
        assert_eq!(g.nodes[1].str("GameDataNameBool"), Some("Flag_B"));
        let sub = &g.nodes[2];
        assert!(sub.module && !g.nodes[0].module);
        assert_eq!(sub.str("InstanceName"), Some("Sub_1"));
        let input = sub.input("BoolMulti").unwrap();
        assert_eq!(input.ty, ParamType::Bool);
        let link = |node| Link {
            node,
            output: "Bool".into(),
        };
        assert_eq!(input.sources, [link(0), link(1)]);
        assert_eq!(sub.value("BoolMulti"), None, "a linked input has no value");
        let names: Vec<_> = sub.outputs.iter().map(|o| o.name.as_str()).collect();
        assert_eq!(names, ["False", "True"]);
        assert_eq!(g.nodes[3].kind, NodeKind::ModuleInput);
        assert_eq!(g.nodes[3].str("Name"), Some("Clear"));
    }

    #[test]
    fn a_new_string_only_grows_the_end_of_the_file() {
        let mut f = wired();
        let was = f.to_bytes().unwrap();
        // One already in the pool, then a new one.
        f.set_value(0, "GameDataNameBool", "Flag_B").unwrap();
        f.set_value(2, "InstanceName", "Sub_2").unwrap();
        let now = f.to_bytes().unwrap();
        assert_eq!(now.len(), was.len() + "Sub_2\0".len());
        let moved = was.iter().zip(&now).filter(|(a, b)| a != b).count();
        assert!(moved <= 8, "{moved} bytes past the two offsets changed");
        let g = Graph::parse(&now).unwrap();
        assert_eq!(g.nodes[0].str("GameDataNameBool"), Some("Flag_B"));
        assert_eq!(g.nodes[2].str("InstanceName"), Some("Sub_2"));
        assert!(f.set_value(0, "Nope", "").is_err());
        assert!(f.set_value(0, "GameDataNameBool", Value::Int(1)).is_err());
    }

    #[test]
    fn refuses_other_files() {
        assert!(Graph::parse(b"YB\x07\x00").is_err());
    }

    #[test]
    fn an_input_fed_from_past_the_multi_source_table_is_refused() {
        let mut f = wired();
        assert!(f.graph().is_ok());
        // The table one source shorter than the input says.
        f.multi.truncate(SOURCE_LEN);
        assert!(f.graph().is_err());
    }
}
