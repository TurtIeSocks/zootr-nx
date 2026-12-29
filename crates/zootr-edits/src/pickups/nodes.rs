//! A holder whose logic module writes or plays (a loud one) can't share
//! its `AiGroup` with a copy, as a quiet one does ([`super::groups`]): a
//! second run of the group would set its flags and play its events again.
//! So the copy (its picked twin, or a step's) gets a node of its own in the
//! graph: the holder's node duplicated under a name of its own, which the
//! group names beside the holder's.
//!
//! Only one of a holder and its copies stands at a time, and a node whose
//! actor its Presence keeps out reads not dead (research: upgrades off
//! chests, loud watchers). So whatever read the holder's node reads any of
//! them: an OR gains the copy's output, and anything else reads an OR of the
//! holder's and its copies'. A number has no OR, so what compares one gets a
//! copy of its own per copy, whose answers are joined the same way.
//!
//! A copy whose holder's own gate a GameData program can read stands on that
//! gate instead ([`gates`]), named by nothing and with no node of its own:
//! naming a copy in a module's group, or duplicating its node in that module's
//! graph, hung the map's load, either one alone, at the Deku Tree's heart
//! container dealt 10 Arrows (issue #539).
//!
//! A holder a nested module makes or watches is left out, a Gold Skulltula
//! aside: its copy stays a plain placement. A copy named through the module's path (`_1fdf/Name`)
//! hung its map's load, with its node or without, where the same at the
//! top of a group loads: the Deku Tree's regrowing shrubs in Gohma's room
//! against Bottom of the Well's (Mac, 2026-11-22). A Gold Skulltula's copy
//! has to be named there: the module out of its group is what frees it, once
//! the boulder over it breaks.
//!
//! A copy named here also joins the lists of what comes and goes together
//! its holder is in ([`stand_together`](crate::checks::stand_together)).
//!
//! A picked twin named here stands on an eager gate
//! ([`crate::checks::gate_eager`]): a group naming a placement whose lazy
//! gate reads false at load hung the map's load with Link nearby, at Goron
//! City's Deku Stick pot and four other holders (issue #458).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::ainb::{File, Graph, ParamType, Value};
use ounce_formats::{Byml, Fields};
use ounce_romfs::{ModBuilder, Romfs, files_with_suffix};

use super::groups::{REFERENCE, REFERENCES};
use crate::checks::{self, reference};
use crate::gamedata::{GameData, Op};
use crate::gates::Readable;
use crate::known::{Name, actor, field};
use crate::shows;

const ID: &str = "Id";
pub(super) const PATH: &str = "Path";
const LOGIC: &str = "Logic";
/// An OR's inputs and the output it reads true on.
const MULTI: &str = "BoolMulti";
const TRUE: &str = "True";

/// Graph edits gathered across the maps: per graph, each node a copy
/// duplicates and the suffix the copy's name takes.
#[derive(Default)]
pub struct Wiring {
    graphs: BTreeMap<String, BTreeSet<(usize, String)>>,
}

/// The suffix the `k`th copy of a holder adds to its node's and its
/// reference's names.
fn suffix(k: usize) -> String {
    format!("_Copy{k}")
}

impl Wiring {
    /// Names each copy in `copies` (by the holder it copies, in order)
    /// beside its holder in each of `root`'s groups naming the holder, and
    /// notes the node to duplicate in each graph `creators` (by holder:
    /// graph and node) runs it in. A copy in `unbound` stands on its own
    /// gate instead ([`gates`]): naming it or duplicating its node in a
    /// graph a module runs hangs that map's load (issue #539). Whether
    /// `root`, a map's doc, changed.
    pub fn refer(
        &mut self,
        root: &mut Byml,
        copies: &[(u64, u64)],
        creators: &HashMap<u64, Vec<(String, usize)>>,
        unbound: &HashSet<u64>,
    ) -> Result<bool> {
        let mut changed = false;
        let mut nth: HashMap<u64, usize> = HashMap::new();
        let wired = copies.iter().filter(|(_, copy)| !unbound.contains(copy));
        for (of, copy) in wired {
            let k = nth.entry(*of).or_default();
            *k += 1;
            let tail = suffix(*k);
            let mut named_any = false;
            let Some(Byml::Array(groups)) = root.as_mut_map()?.get_mut(field::AI_GROUPS.get())
            else {
                return Ok(false);
            };
            for group in groups.iter_mut() {
                let Some(Byml::Array(refs)) = group.as_mut_map()?.get_mut(REFERENCES) else {
                    continue;
                };
                let Some(own) = refs.iter().find(|r| reference(r) == Some(*of)) else {
                    continue;
                };
                if nested(own) && !skulltula(own) {
                    continue;
                }
                let mut named = own.clone();
                let map = named.as_mut_map()?;
                for key in [ID, PATH] {
                    let name = map.text(key).map(|s| s.to_string());
                    let name =
                        name.with_context(|| format!("holder {of}'s reference lacks {key}"))?;
                    map.insert(key.into(), Byml::String(format!("{name}{tail}").into()));
                }
                map.insert(REFERENCE.into(), Byml::U64(*copy));
                refs.push(named);
                named_any = true;
            }
            if named_any {
                changed = true;
                checks::stand_together(root, *of, *copy)?;
            }
            // A node no group names would never be bound to the copy.
            let creating = creators.get(of).filter(|_| named_any);
            for (graph, node) in creating.into_iter().flatten() {
                let edits = self.graphs.entry(graph.clone()).or_default();
                edits.insert((*node, tail.clone()));
            }
        }
        Ok(changed)
    }

    /// Writes each graph a copy needs a node in, over what the seed has
    /// made of it so far.
    pub fn write(&self, romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
        if self.graphs.is_empty() {
            return Ok(());
        }
        let donor = donor(romfs, field::OPERATE_OR)?;
        for (graph, edits) in &self.graphs {
            let rel = crate::gates::path(graph);
            let mut f = File::parse(&builder.read(&rel)?).with_context(|| rel.clone())?;
            for (node, tail) in edits {
                wire(&mut f, *node, tail, &donor).with_context(|| format!("{rel} node {node}"))?;
            }
            builder.write(&rel, &f.to_bytes()?)?;
        }
        Ok(())
    }
}

/// The creating nodes of each of `holders`, by its hash: graph and node.
pub fn creators(
    romfs: &Romfs,
    holders: &HashSet<u64>,
) -> Result<HashMap<u64, Vec<(String, usize)>>> {
    let mut out: HashMap<u64, Vec<(String, usize)>> = HashMap::new();
    for c in crate::gates::creators(romfs)?
        .into_iter()
        .filter(|c| holders.contains(&c.hash))
    {
        out.entry(c.hash).or_default().push((c.graph, c.node));
    }
    Ok(out)
}

/// Each loud holder a step copy can stand by a gate instead of a node, by its
/// hash: what every graph that makes it appear waits on, as far as a GameData
/// program can read it. A holder with more than one graph stands when any of
/// them would make it, so their terms join by OR.
///
/// A holder is left out when any graph that makes it gates on something a
/// program can't name (an actor's own `Dead`, a quest past a step) or branches
/// (`Or`, where a term on one branch isn't needed at all), or on nothing at
/// all: only the module can say when its copy may stand there, so the copy
/// keeps its node.
pub fn gates(romfs: &Romfs, gd: &GameData) -> Result<HashMap<u64, Vec<Op>>> {
    let mut by_holder: HashMap<u64, Vec<Vec<Op>>> = HashMap::new();
    let mut read: HashMap<u64, bool> = HashMap::new();
    for c in crate::gates::creators(romfs)?
        .into_iter()
        .filter(|c| !c.quiet)
    {
        let program = match c.gate.needs().filter(|n| !n.is_empty()) {
            Some(needs) => needs
                .iter()
                .map(|n| term(n, gd).ok())
                .collect::<Option<Vec<Vec<Op>>>>()
                .map(|terms| shows::all(terms.into_iter())),
            None => None,
        };
        *read.entry(c.hash).or_insert(true) &= program.is_some();
        by_holder
            .entry(c.hash)
            .or_default()
            .push(program.unwrap_or_default());
    }
    Ok(by_holder
        .into_iter()
        .filter(|(hash, _)| read[hash])
        .map(|(hash, programs)| (hash, shows::any(programs.into_iter())))
        .collect())
}

/// One term of a gate, as the program reads it.
fn term(need: &Readable, gd: &GameData) -> Result<Vec<Op>> {
    let value = match need {
        Readable::Bool(flag) | Readable::Exp(flag) => Op::read(gd, flag)?,
        Readable::Not(flag) => return Ok(vec![Op::read(gd, flag)?, Op::Not]),
    };
    Ok(vec![value])
}

/// Whether reference `r` names an actor of a module nested in the group's
/// own, by a path through the module (`_1fdf/Name`).
fn nested(r: &Byml) -> bool {
    let path = r.text(PATH);
    path.is_some_and(|p| p.contains('/'))
}

/// Whether reference `r` names a Gold Skulltula, by its instance name.
fn skulltula(r: &Byml) -> bool {
    let id = r.text(ID);
    id.is_some_and(|i| i.starts_with(actor::ENEMY_SKULLTULA_GOLD.get()))
}

/// A graph holding a node of class `class`, and its index there.
pub(crate) fn donor(romfs: &Romfs, class: &Name) -> Result<(File, usize)> {
    for path in files_with_suffix(&romfs.root().join(LOGIC), ".ainb")? {
        let f = File::parse(&romfs.read(&romfs.rel(&path)?)?)?;
        if let Some(node) = f.find(class) {
            return Ok((f, node));
        }
    }
    bail!("no graph holds an {class}")
}

/// Duplicates `node` under its name plus `tail`, and has whatever reads it
/// read the copy too.
fn wire(f: &mut File, node: usize, tail: &str, donor: &(File, usize)) -> Result<()> {
    let graph = f.graph()?;
    let name = graph.nodes[node]
        .str(field::INSTANCE_NAME)
        .context("no instance name")?;
    let name = format!("{name}{tail}");
    let copy = f.duplicate(node)?;
    f.set_property(copy, field::INSTANCE_NAME, &Value::String(name))?;
    share(f, &graph, node, copy, donor)
}

/// Has each node of `graph`, `f` before its copies, that reads `node` read
/// `copy` too. An OR reads it beside `node` at the input it reads several
/// by ([`MULTI`]): a module named like an OR has none. No OR joins two
/// numbers, so what reads one gets a copy of its own that reads `copy`'s,
/// and is shared in turn.
fn share(
    f: &mut File,
    graph: &Graph,
    node: usize,
    copy: usize,
    donor: &(File, usize),
) -> Result<()> {
    for (r, reader) in graph.nodes.iter().enumerate() {
        let read: Vec<_> = (reader.inputs.iter())
            .flat_map(|i| i.sources.iter().map(move |s| (i, s)))
            .filter(|(_, s)| s.node == node)
            .collect();
        if read.iter().any(|(i, _)| i.ty == ParamType::Int) {
            ensure!(
                reader.name.starts_with(field::OPERATE_COMPARE_INT.get()),
                "node {r}, a {}, reads a number of node {node}'s",
                reader.name
            );
            let twin = f.duplicate_reading(r, (node, copy))?;
            share(f, graph, r, twin, donor)?;
            continue;
        }
        for (input, s) in read {
            ensure!(
                input.ty == ParamType::Bool,
                "node {r} reads {} as {:?}",
                s.output,
                input.ty
            );
            if input.name == MULTI && reader.name.starts_with(&**field::OPERATE_OR) {
                f.add_source(r, &input.name, copy, &s.output)?;
                continue;
            }
            let either = f.copy_node(&donor.0, donor.1)?;
            f.add_source(either, MULTI, node, &s.output)?;
            f.add_source(either, MULTI, copy, &s.output)?;
            f.swap_source(r, &input.name, (node, &s.output), (either, TRUE))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use oot_api::Check;
    use ounce_formats::{Fields, murmur3};

    use super::*;
    use crate::game::dev_dump;
    use crate::known::flag;

    /// A group naming a top-level holder `1` and a nested one `2`.
    fn group() -> Byml {
        let map = |pairs: Vec<(&str, Byml)>| {
            Byml::Map(pairs.into_iter().map(|(k, v)| (k.into(), v)).collect())
        };
        let named = |path: &str, hash: u64| {
            let id = ounce_formats::paths::file_name(path);
            map(vec![
                (ID, Byml::String(id.into())),
                (PATH, Byml::String(path.into())),
                (REFERENCE, Byml::U64(hash)),
            ])
        };
        let refs = vec![named("FakePot_1a2b", 1), named("_3c4d/FakePot_5e6f", 2)];
        let group = map(vec![(REFERENCES, Byml::Array(refs))]);
        map(vec![(field::AI_GROUPS.get(), Byml::Array(vec![group]))])
    }

    fn paths(root: &Byml) -> Vec<String> {
        let groups = root.as_map().unwrap()[field::AI_GROUPS.get()]
            .as_array()
            .unwrap();
        let refs = groups[0].as_map().unwrap()[REFERENCES].as_array().unwrap();
        refs.iter()
            .map(|r| r.text(PATH).unwrap().to_owned())
            .collect()
    }

    /// A copy the module can't be handed a node for is named by nothing
    /// either: naming it alone hung the load as duplicating its node did.
    /// Its holder's other copies keep their names.
    #[test]
    fn an_unbound_copy_takes_no_name_and_no_node() {
        let creators = HashMap::from([(1, vec![("FakeRoom".to_owned(), 3)])]);
        let mut wiring = Wiring::default();
        let mut root = group();
        let unbound = HashSet::from([11]);
        assert!(
            !wiring
                .refer(&mut root, &[(1, 11)], &creators, &unbound)
                .unwrap()
        );
        assert_eq!(paths(&root), ["FakePot_1a2b", "_3c4d/FakePot_5e6f"]);
        assert!(wiring.graphs.is_empty());
        // The same holder's copy that does get a node is named as the first.
        let mut root = group();
        assert!(
            wiring
                .refer(&mut root, &[(1, 11), (1, 12)], &creators, &unbound)
                .unwrap()
        );
        assert_eq!(
            paths(&root),
            ["FakePot_1a2b", "_3c4d/FakePot_5e6f", "FakePot_1a2b_Copy1"]
        );
        assert_eq!(
            (wiring.graphs.len(), wiring.graphs["FakeRoom"].len()),
            (1, 1)
        );
    }

    /// Each loud holder whose every graph names what it waits on, so its step
    /// copies can stand by that instead of a node. One that gates on a quest
    /// past a step, or on nothing at all, keeps its node: only the module can
    /// say when its copy may stand there.
    #[test]
    fn a_readable_creator_gate_gives_a_holders_copies_a_gate() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let gates = gates(&romfs, &gd).unwrap();
        // Gohma's heart container, dealt 10 Arrows in the seed that hung
        // (issue #539): her room's module makes it once she's beaten.
        assert_eq!(
            gates.get(&Check::DekuTreeB2QueenGohmaHeart.hash()),
            Some(&vec![Op::Bool(murmur3(
                flag::GOHMA_DEFEAT_BOSS.get().as_bytes(),
            ))]),
        );
        // Morpha's waits on the quest being past a step, which no program says.
        assert!(!gates.contains_key(&Check::WaterTemple3FMorphaHeart.hash()));
        // Goron City's Deku Stick pot's module makes it outright: nothing to
        // read, so its copy keeps its node.
        assert!(!gates.contains_key(&Check::GCLowerStaircaseChildPot2.hash()));
        // A quiet holder's copy shares its group, so it needs no gate of its
        // own: Bottom of the Well's regrowing pot.
        assert!(!gates.contains_key(&Check::BotWB2BasementPot1.hash()));
        // Every holder counted here is one every graph that makes it gates on
        // something a program can name, and each gate says at least that.
        let every = crate::gates::creators(&romfs).unwrap();
        for (hash, program) in &gates {
            assert!(!program.is_empty(), "{hash}");
            for c in every.iter().filter(|c| c.hash == *hash && !c.quiet) {
                let readable = c.gate.needs().is_some_and(|n| !n.is_empty());
                assert!(readable, "{hash} {}#{}", c.graph, c.node);
            }
        }
        // Each boss heart but Morpha's stands on its boss's own flag or quest
        // BoolExp, so its copies need no node of their own.
        let hearts: Vec<u64> = (every.iter())
            .filter(|c| c.gyaml == crate::known::item::OBJ_HEART_CONTAINER.get())
            .filter(|c| !c.quiet)
            .map(|c| c.hash)
            .collect();
        assert_eq!(hearts.len(), 8);
        assert_eq!(
            hearts.iter().filter(|h| gates.contains_key(h)).count(),
            hearts.len() - 1,
        );
    }

    /// The Shadow Temple's freestanding small key appears once its skull jar
    /// breaks, while the key isn't taken. The jar's `Dead` is no program, but
    /// the key flag read false is: its copy stands on that, with no node.
    /// The node hung the temple's load with the Hookshot there.
    #[test]
    fn the_shadow_temple_key_stands_on_its_key_flag() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let got = murmur3(flag::SHADOW_TEMPLE_LEVEL_ROOM_13_GET_KEY);
        assert_eq!(
            gates(&romfs, &gd)
                .unwrap()
                .get(&Check::ShadowTempleB3FreestandingKey.hash()),
            Some(&vec![Op::Bool(got), Op::Not]),
        );
    }

    /// A top-level holder's copy is named beside it and gets a node. A
    /// nested module's holder gets neither: named through the module, its
    /// copy hung the Deku Tree's load.
    #[test]
    fn only_a_top_level_holder_names_its_copy() {
        let mut root = group();
        let creators = HashMap::from([
            (1, vec![("FakeRoom".to_owned(), 3)]),
            (2, vec![("FakeBoss".to_owned(), 4)]),
        ]);
        let mut wiring = Wiring::default();
        assert!(
            wiring
                .refer(&mut root, &[(1, 11), (2, 22)], &creators, &HashSet::new())
                .unwrap()
        );
        assert_eq!(
            paths(&root),
            ["FakePot_1a2b", "_3c4d/FakePot_5e6f", "FakePot_1a2b_Copy1"]
        );
        let edits: Vec<_> = wiring.graphs.keys().cloned().collect();
        assert_eq!(edits, ["FakeRoom"]);

        let mut root = group();
        assert!(
            !Wiring::default()
                .refer(&mut root, &[(2, 22)], &creators, &HashSet::new())
                .unwrap()
        );
    }

    /// A copy a group names joins its holder's lists of what comes and goes
    /// together, in order, and no other list. Left out of them, the map
    /// never finished loading: the Lost Woods' Gold Skulltula, dealt a
    /// progressive item (load test, 2026-12-21).
    #[test]
    fn a_named_copy_stands_with_its_holder() {
        let list = |hs: &[u64]| Byml::Array(hs.iter().map(|h| Byml::U64(*h)).collect());
        let mut root = group();
        let map = root.as_mut_map().unwrap();
        let keys = [field::SIMULTANEOUS_GROUPS, field::FAR_DELETE_GROUPS];
        for key in keys {
            let lists = vec![list(&[1, 2, 40]), list(&[5, 6])];
            map.insert(key.get().into(), Byml::Array(lists));
        }
        let creators = HashMap::from([(1, vec![("FakeRoom".to_owned(), 3)])]);
        let copies = [(1, 11), (2, 22)];
        Wiring::default()
            .refer(&mut root, &copies, &creators, &HashSet::new())
            .unwrap();
        for key in keys {
            let lists = root.as_map().unwrap()[key.get()].as_array().unwrap();
            assert_eq!(lists, &[list(&[1, 2, 11, 40]), list(&[5, 6])]);
        }
    }

    /// A Gold Skulltula a nested module makes has its copy named beside it,
    /// by the same path: the group's own module frees it from under a
    /// boulder, and one it doesn't name never came out (Death Mountain
    /// Trail's, dealt a Progressive Bow).
    #[test]
    fn a_nested_gold_skulltula_names_its_copy() {
        let id = format!("{}_7a8b", actor::ENEMY_SKULLTULA_GOLD.get());
        let path = format!("_3c4d/{id}");
        let mut root = group();
        let groups = root.as_mut_map().unwrap();
        let Some(Byml::Array(groups)) = groups.get_mut(field::AI_GROUPS.get()) else {
            panic!("no groups");
        };
        let Some(Byml::Array(refs)) = groups[0].as_mut_map().unwrap().get_mut(REFERENCES) else {
            panic!("no references");
        };
        let mut gold = refs[1].clone();
        let map = gold.as_mut_map().unwrap();
        map.insert(ID.into(), Byml::String(id.into()));
        map.insert(PATH.into(), Byml::String(path.clone().into()));
        map.insert(REFERENCE.into(), Byml::U64(3));
        refs.push(gold);

        let creators = HashMap::from([(3, vec![("FakeSkulltula".to_owned(), 0)])]);
        let mut wiring = Wiring::default();
        assert!(
            wiring
                .refer(&mut root, &[(3, 33)], &creators, &HashSet::new())
                .unwrap()
        );
        assert_eq!(paths(&root).last(), Some(&format!("{path}{}", suffix(1))));
        assert!(wiring.graphs.contains_key("FakeSkulltula"));
    }

    /// Every graph a loud holder's node sits in takes two copies of it,
    /// and comes back a graph the writer's check passes, where whatever
    /// read the holder reads each copy too.
    #[test]
    fn every_loud_holder_takes_copies() {
        let Some(romfs) = dev_dump() else { return };
        // A boulder takes no copy: its seat is a pickup nothing reads. Nor
        // does a mini-boss.
        let loud: HashSet<u64> = (crate::pickups::watched(&romfs).unwrap().into_iter())
            .filter(|c| c.watched == crate::checks::Watched::Loud)
            .filter(|c| !crate::pickups::seats::holds(c) && !crate::pickups::MINI_BOSSES.holds(c))
            .map(|c| c.hash)
            .collect();
        let mut by_graph: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
        let creators = creators(&romfs, &loud).unwrap();
        for nodes in loud.iter().filter_map(|h| creators.get(h)).cloned() {
            for (graph, node) in nodes {
                by_graph.entry(graph).or_default().insert(node);
            }
        }
        // Five of them lie loose: two of Hyrule Field's green rupees and
        // Lake Hylia's Deku Nut, Seed and Stick.
        // Ninety are every Gold Skulltula a module makes, and four the crate
        // a hidden one's death makes. Five are pots made once another breaks.
        // Three are trees: Kokiri Forest's tutorial tree in each age, whose
        // bonk a Navi tip follows, and Hyrule Field's Blue Rupee tree.
        // Twenty-one break in the Dream World: twelve pots and six grass a
        // boss's own module makes, and three grass the Wolfos' room's does.
        // 138 are tough enemies and 282 small ones.
        assert_eq!((loud.len(), by_graph.len()), (625, 168));
        take_copies(&romfs, &by_graph);
    }

    /// The signs a module drives are the ones [`crate::signs::driven`]
    /// names, and each one's graph takes its twin.
    #[test]
    fn every_driven_sign_s_graph_takes_its_twin() {
        let Some(romfs) = dev_dump() else { return };
        let signs = crate::signs::find(&romfs).unwrap();
        let hashes: HashSet<u64> = signs.iter().map(|s| s.hash).collect();
        let mut driven = BTreeSet::new();
        let mut by_graph: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
        let creators = creators(&romfs, &hashes).unwrap();
        for hash in hashes {
            for (graph, node) in creators.get(&hash).cloned().unwrap_or_default() {
                let bytes = romfs.read(&crate::gates::path(&graph)).unwrap();
                let nodes = Graph::parse(&bytes).unwrap().nodes;
                // A signpost's module cuts and mends the marked copy alone.
                if nodes[node].name == field::ACTOR_LOGIC_CUTTABLE_SIGN_BOARD.get() {
                    continue;
                }
                // One a module only makes feeds nothing and is told nothing.
                let told = nodes[node].inputs.iter().any(|i| !i.sources.is_empty());
                let read = (nodes.iter().flat_map(|n| &n.inputs))
                    .any(|i| i.sources.iter().any(|s| s.node == node));
                if told || read {
                    driven.insert(hash);
                    by_graph.entry(graph).or_default().insert(node);
                }
            }
        }
        let named: BTreeSet<u64> = crate::signs::driven(&signs).map(|(sign, _)| sign).collect();
        assert_eq!(driven, named);
        assert_eq!((driven.len(), by_graph.len()), (6, 4));
        take_copies(&romfs, &by_graph);
    }

    /// Gives each of `by_graph`'s nodes two copies, and holds each graph to
    /// the writer's check and to its readers reading every copy.
    fn take_copies(romfs: &Romfs, by_graph: &BTreeMap<String, BTreeSet<usize>>) {
        let donor = donor(romfs, field::OPERATE_OR).unwrap();
        for (graph, nodes) in by_graph {
            let rel = crate::gates::path(graph);
            let mut f = File::parse(&romfs.read(&rel).unwrap()).unwrap();
            let before = f.graph().unwrap();
            for &node in nodes {
                for k in [1, 2] {
                    wire(&mut f, node, &suffix(k), &donor)
                        .unwrap_or_else(|e| panic!("{rel} node {node}: {e:#}"));
                }
            }
            let bytes = f.to_bytes().unwrap();
            ounce_formats::ainb::check(&bytes).unwrap_or_else(|e| panic!("{rel}: {e:#}"));
            let after = Graph::parse(&bytes).unwrap();
            let name = |n: usize| after.nodes[n].str(field::INSTANCE_NAME).map(str::to_owned);
            // Only an input made for several gains a source. With two on the
            // truth spinner's latch, a fall never voided Link out (played
            // 2026-12-28).
            for (n, (was, is)) in before.nodes.iter().zip(&after.nodes).enumerate() {
                for (i, j) in was.inputs.iter().zip(&is.inputs) {
                    let same = i.sources.len() == j.sources.len();
                    assert!(same || j.name == MULTI, "{rel}: {n}.{}", j.name);
                }
            }
            for &node in nodes {
                let copies: Vec<usize> = (0..after.nodes.len())
                    .filter(|&n| {
                        let own = name(node).unwrap();
                        (1..=2).any(|k| name(n) == Some(format!("{own}{}", suffix(k))))
                    })
                    .collect();
                assert_eq!(copies.len(), 2, "{rel} node {node}");
                // Each output the holder fed still reaches a reader through
                // the holder and through each copy, straight or by an OR.
                let reads = |from: usize, out: &str| {
                    after.nodes.iter().any(|r| {
                        r.inputs
                            .iter()
                            .any(|i| i.sources.iter().any(|s| s.node == from && s.output == out))
                    })
                };
                for reader in &before.nodes {
                    for input in &reader.inputs {
                        for s in input.sources.iter().filter(|s| s.node == node) {
                            for &c in &copies {
                                assert!(reads(c, &s.output), "{rel}: {node}.{} copy {c}", s.output);
                            }
                        }
                    }
                }
            }
        }
    }
}
