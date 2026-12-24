//! Edits to AINB logic graphs (`Logic/*.logic.module.ainb`): find a node by
//! a string it holds, and move what reads one output onto another. Also
//! prints a node the way `probe ainb` does.

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::ainb::{File, Graph, Node, Value};

use crate::known::{ModuleName, Name, field};

/// Node `i` on one line: index, kind, class, values, where each linked
/// input comes from, and its outputs.
pub fn node_line(i: usize, node: &Node) -> String {
    let show = |v: &Value| match v {
        Value::String(s) => format!("{s:?}"),
        Value::Pointer => "ptr".into(),
        v => format!("{v:?}"),
    };
    let props = (node.properties.iter()).map(|(n, v)| format!("{n}={}", show(v)));
    let inputs = node
        .inputs
        .iter()
        .map(|input| match input.sources.as_slice() {
            [] => format!("{}={}", input.name, show(&input.value)),
            links => {
                let from: Vec<_> = (links.iter())
                    .map(|l| format!("#{}.{}", l.node, l.output))
                    .collect();
                format!("{}<-{}", input.name, from.join("|"))
            }
        });
    let all: Vec<_> = props.chain(inputs).collect();
    let outputs: Vec<_> = node.outputs.iter().map(|o| o.name.as_str()).collect();
    format!(
        "#{i} {:?} {} {} -> {}",
        node.kind,
        node.name,
        all.join(" "),
        outputs.join(",")
    )
}

/// The romfs path of logic module `name`.
pub fn logic(name: &ModuleName) -> String {
    format!("Logic/{name}.logic.module.ainb")
}

/// The one node of class `name` whose string `key` is `value`.
pub fn node(graph: &Graph, (name, key): (&Name, &Name), value: &str) -> Result<usize> {
    let mut found = (0..)
        .zip(&graph.nodes)
        .filter(|(_, n)| n.name == name && n.str(key) == Some(value));
    let (i, _) = found
        .next()
        .with_context(|| format!("no {name} with {key} {value}"))?;
    ensure!(found.next().is_none(), "two {name} with {key} {value}");
    Ok(i)
}

/// `(node, input, source)` of the one link from `from`'s `output`.
pub fn link_from(graph: &Graph, from: usize, output: &str) -> Result<(usize, String, usize)> {
    let links = graph.nodes.iter().enumerate().flat_map(|(n, node)| {
        node.inputs.iter().filter_map(move |input| {
            let at = input
                .sources
                .iter()
                .position(|l| l.node == from && l.output == output);
            at.map(|i| (n, input.name.clone(), i))
        })
    });
    let links: Vec<_> = links.collect();
    match &links[..] {
        [one] => Ok(one.clone()),
        _ => bail!("{} links from node {from}'s {output}, not one", links.len()),
    }
}

/// `module` with the one Bool input that read `from.output` reading
/// `to.output` instead.
pub fn relinked(module: &[u8], from: (usize, &str), to: (usize, &str)) -> Result<Vec<u8>> {
    let mut f = File::parse(module)?;
    let (n, input, _) = link_from(&f.graph()?, from.0, from.1)?;
    f.swap_source(n, &input, from, to)?;
    f.to_bytes()
}

/// `module` with the string `key` of every node `on` picks set to `value`,
/// and how many those are.
pub fn with_value(
    module: &[u8],
    key: &Name,
    value: &str,
    on: impl Fn(&Node) -> bool,
) -> Result<(Vec<u8>, usize)> {
    let mut f = File::parse(module)?;
    let nodes = f.graph()?.nodes;
    let picked: Vec<usize> = (0..nodes.len()).filter(|&n| on(&nodes[n])).collect();
    for &n in &picked {
        f.set_value(n, key, value)?;
    }
    Ok((f.to_bytes()?, picked.len()))
}

/// `module` with each dungeon entrance set in `sets` (by instance name)
/// made always (`true`) or never (`false`), and never deleted, whatever
/// its group had linked to them. A map change starts its arrival from the
/// door bearing the arrival point's name, so a door a flag leaves unmade
/// hangs the arrival on a black screen.
pub fn entrance_sets_made(module: &[u8], sets: &[(&Name, bool)]) -> Result<Vec<u8>> {
    let class = field::COMMON_FIELD_DUNGEON_ENTRANCE_SET_BAD1_LOGIC_MODULE;
    let inputs = [field::PREFAB_ALL_CREATE, field::PREFAB_ALL_DELETE];
    nodes_made(module, class, inputs, sets)
}

/// `module` with the character `npc` (by instance name) standing always,
/// whatever its group had linked to them.
pub fn npc_made(module: &[u8], npc: &Name) -> Result<Vec<u8>> {
    let inputs = [field::LOGIC_CREATE, field::LOGIC_DELETE];
    nodes_made(module, field::ACTOR_LOGIC_NPC, inputs, &[(npc, true)])
}

/// `module` with each node of `class` in `nodes` (by instance name) made
/// always or never, and never deleted, through its `create` and `delete`
/// inputs.
pub fn nodes_made(
    module: &[u8],
    class: &Name,
    [create, delete]: [&Name; 2],
    nodes: &[(&Name, bool)],
) -> Result<Vec<u8>> {
    let mut f = File::parse(module)?;
    let g = f.graph()?;
    for &(name, made) in nodes {
        let at = node(&g, (class, field::INSTANCE_NAME), name)?;
        for (input, value) in [(create, made), (delete, false)] {
            let (name, value) = (input.get(), Value::Bool(value));
            let linked =
                (g.nodes[at].inputs.iter()).any(|i| i.name == name && !i.sources.is_empty());
            if linked {
                f.unlink(at, name, &value)?;
            } else {
                f.set_input(at, name, &value)?;
            }
        }
    }
    f.to_bytes()
}

#[cfg(test)]
mod tests {
    use ounce_formats::par_map;
    use ounce_romfs::files_with_suffix;

    use crate::game::dev_dump;

    /// The AINB reader and writer against every graph in the game, loose
    /// and in packs: each reads, comes back byte for byte, and every link the writer can
    /// make is made there the way the writer makes it.
    #[test]
    fn the_writer_matches_every_game_graph() {
        let Some(romfs) = dev_dump() else { return };
        let files = [".ainb", ".pack.zs"].map(|s| files_with_suffix(romfs.root(), s).unwrap());
        let found = par_map(&files.concat(), |path| {
            let rel = romfs.rel(path).unwrap();
            let data = romfs.read(&rel).unwrap();
            let graphs: Vec<(String, Vec<u8>)> = if rel.ends_with(".ainb") {
                vec![(rel, data)]
            } else {
                let sarc = roead::sarc::Sarc::new(&data).unwrap();
                let members = sarc.files().filter_map(|f| Some((f.name?, f.data)));
                let graphs = members.filter(|(name, _)| name.ends_with(".ainb"));
                graphs
                    .map(|(name, g)| (format!("{rel}/{name}"), g.to_vec()))
                    .collect()
            };
            let check = |(name, g): (String, Vec<u8>)| {
                let read = ounce_formats::ainb::Graph::parse(&g).map(|_| ());
                (read.and_then(|()| ounce_formats::ainb::check(&g)))
                    .map_err(|e| format!("{name}: {e:#}"))
            };
            graphs.into_iter().map(check).collect::<Vec<_>>()
        });
        let results: Vec<_> = found.into_iter().flatten().collect();
        let failed: Vec<_> = results.iter().filter_map(|r| r.as_ref().err()).collect();
        let links: usize = results.iter().flatten().sum();
        assert!(
            failed.is_empty(),
            "{} of {}: {:#?}",
            failed.len(),
            results.len(),
            &failed[..failed.len().min(10)]
        );
        assert!(
            results.len() > 9000 && links > 60_000,
            "{} graphs, {links} links",
            results.len()
        );
    }
}
