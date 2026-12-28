//! A slot's graph made to play its new song whole. The game's own graph may
//! play a track in sections, each cut at a set time and followed by the
//! next, or in layers, several streams at once from a `Fork`. With one song
//! on every node, the first starts the song over at each cut and the second
//! plays it over itself (#2413). So a node plays the song for as long as it
//! lasts, one layer of a fork plays, and an intro gives way to what follows
//! it. What moves on a condition stays: a ranch quiet at night stays quiet,
//! and a minigame's end still ends its music. No node is moved, added or
//! renamed: a graph whose nodes changed played silence live.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, bail};
use ounce_formats::{Byml, BymlMap, Fields};

use super::HELD;
use super::write::nodes;

/// How a closing piece's key ends: what the game plays once a track's song
/// is over.
const CLOSING: &str = "Outro";

/// Whether `node` plays a stream of its own whatever its track's song is: a
/// get's build-up, or a closing piece, which nothing follows. A looping song
/// in a closing piece's place never ended.
pub(super) fn kept(node: &Byml) -> bool {
    let last = match node.look("Transition") {
        Some(Byml::Array(ways)) => ways.is_empty(),
        _ => true,
    };
    (node.text("Key")).is_some_and(|k| HELD.contains(&k) || last && k.ends_with(CLOSING))
}

/// What a graph's nodes do, by name, read before its nodes are changed.
struct Shape(BTreeMap<String, Node>);

struct Node {
    /// An asset node whose key is the slot's song.
    song: bool,
    /// An asset node whose key is kept: a closing piece, or a get's build-up.
    kept: bool,
    fork: bool,
    /// Waits until a condition moves it on.
    holds: bool,
    ways: Vec<Way>,
}

/// A node's transition to another.
#[derive(Clone)]
struct Way {
    to: String,
    /// Taken when the node ends, not while it plays.
    at_end: bool,
    conditional: bool,
}

/// Makes `graph`, whose keys name its new song, play that song whole.
pub(super) fn play(graph: &mut Byml) -> Result<()> {
    skip_intros(graph)?;
    keep_one_layer(graph)?;
    let shape = Shape::read(graph)?;
    for node in nodes(graph)? {
        let Some(name) = shape.song(node) else {
            continue;
        };
        let map = node.as_mut_map()?;
        // A held node lasts until a condition moves it on, whatever it plays.
        if map.flag("IsDurationInfinity") != Some(true) {
            last(map);
        }
        keep_ways(map, |way| {
            !(way.at_end && shape.first_song(&way.to, true).is_some())
        })
        .with_context(|| format!("music node {name}"))?;
    }
    Ok(())
}

/// The node lasts as long as its stream: a looping one until it's stopped.
fn last(node: &mut BymlMap) {
    if node.flag("IsDurationAuto") == Some(true) {
        return;
    }
    node.insert("IsDurationAuto".into(), Byml::Bool(true));
    node.remove("Duration");
    node.remove("StartOffset");
    // A section fades over its last moments, under the next one's start.
    let none = [
        ("Type", Byml::String("Second".into())),
        ("Value", Byml::Float(0.0)),
    ];
    let none = none.into_iter().map(|(k, v)| (k.into(), v)).collect();
    node.insert("FadeOutTime".into(), Byml::Map(none));
}

/// Sends each way into a section that only leads to another song node, an
/// intro, to that one: it has the ways out the intro lacks.
fn skip_intros(graph: &mut Byml) -> Result<()> {
    let shape = Shape::read(graph)?;
    let past = |name: &str| {
        let (mut at, mut seen) = (name, BTreeSet::from([name]));
        while let Some(next) = shape.only_leads_to(at)
            && seen.insert(next)
        {
            at = next;
        }
        at.to_owned()
    };
    for node in nodes(graph)? {
        for way in ways_mut(node.as_mut_map()?)? {
            redirect(way.as_mut_map()?, "DestinationNode", past)?;
        }
    }
    if let Some(Byml::Array(params)) = graph.as_mut_map()?.get_mut("TransitionParam") {
        for param in params {
            redirect(param.as_mut_map()?, "Dst", past)?;
        }
    }
    Ok(())
}

fn redirect(map: &mut BymlMap, field: &str, past: impl Fn(&str) -> String) -> Result<()> {
    let to = past(map.text(field).with_context(|| format!("no {field}"))?);
    map.insert(field.into(), Byml::String(to.into()));
    Ok(())
}

/// Leaves each fork that starts the song one way on: to the game's closing
/// piece if it plays one, else to the first layer that starts at once, else
/// to the first a layer comes to, which then plays without waiting for its
/// turn among the others.
fn keep_one_layer(graph: &mut Byml) -> Result<()> {
    let shape = Shape::read(graph)?;
    let mut alone = BTreeSet::new();
    for node in nodes(graph)? {
        let name = name_of(node)?;
        let ways = &shape.0[&name].ways;
        if !shape.0[&name].fork {
            continue;
        }
        let closing = |way: &Way| shape.0[&way.to].kept;
        let at_once = |way: &Way| !way.conditional && shape.0[&way.to].song;
        let direct = (ways.iter().position(closing)).or_else(|| ways.iter().position(at_once));
        let picked = match direct {
            Some(i) => Some((i, ways[i].to.clone())),
            None => (ways.iter().enumerate())
                .find_map(|(i, way)| Some((i, shape.first_song(&way.to, false)?.to_owned()))),
        };
        let Some((i, song)) = picked else {
            continue;
        };
        let Some(Byml::Array(ways)) = node.as_mut_map()?.get_mut("Transition") else {
            bail!("music node {name} forks nowhere");
        };
        let mut way = ways.swap_remove(i);
        let map = way.as_mut_map()?;
        map.insert("DestinationNode".into(), Byml::String(song.clone().into()));
        map.remove("ConditionBin");
        map.remove("TransitionParamIndex");
        *ways = vec![way];
        alone.insert(song);
    }
    // A layer goes quiet while the others play. The one left never does.
    for node in nodes(graph)? {
        let name = name_of(node)?;
        if alone.contains(&name) {
            keep_ways(node.as_mut_map()?, |way| {
                !shape.only_returns(&way.to, &name)
            })?;
        }
    }
    Ok(())
}

impl Shape {
    fn read(graph: &mut Byml) -> Result<Self> {
        let read = |node: &mut Byml| -> Result<_> {
            let name = name_of(node)?;
            let kind = node.text("Type").context("a music node without a Type")?;
            let kept = kept(node);
            let read = Node {
                song: kind == "Asset" && !kept,
                kept,
                fork: kind == "Fork",
                holds: node.flag("IsInfinity") == Some(true),
                ways: (ways_mut(node.as_mut_map()?)?.iter())
                    .map(way)
                    .collect::<Result<_>>()?,
            };
            Ok((name, read))
        };
        let shape = Self(nodes(graph)?.into_iter().map(read).collect::<Result<_>>()?);
        for way in shape.0.values().flat_map(|n| &n.ways) {
            if !shape.0.contains_key(&way.to) {
                bail!("a music graph leads to {}, which it lacks", way.to);
            }
        }
        Ok(shape)
    }

    /// `node`'s name, if it plays the song.
    fn song(&self, node: &Byml) -> Option<String> {
        let name = node.text("Name")?;
        self.0.get(name)?.song.then(|| name.to_owned())
    }

    /// The song node that's the only way out of the song node `name`.
    fn only_leads_to(&self, name: &str) -> Option<&str> {
        let node = &self.0[name];
        match &node.ways[..] {
            [way] if node.song && way.at_end && self.0[&way.to].song => Some(&way.to),
            _ => None,
        }
    }

    /// The first song node reached from `from`, itself included. With `now`,
    /// only one reached before a node that holds until a condition is met.
    fn first_song(&self, from: &str, now: bool) -> Option<&str> {
        let (from, _) = self.0.get_key_value(from)?;
        let (mut due, mut seen) = (vec![from], BTreeSet::new());
        while let Some(name) = due.pop() {
            let node = &self.0[name];
            if node.song {
                return Some(name);
            }
            if seen.insert(name) && !(now && node.holds) {
                due.extend(node.ways.iter().rev().map(|way| &way.to));
            }
        }
        None
    }

    /// Whether `name` is a pause of the song node `song`: it only goes back.
    fn only_returns(&self, name: &str, song: &str) -> bool {
        let node = &self.0[name];
        node.holds && node.ways.iter().all(|way| way.to == song)
    }
}

fn name_of(node: &Byml) -> Result<String> {
    Ok((node.text("Name").context("a music node without a Name")?).to_owned())
}

fn way(way: &Byml) -> Result<Way> {
    Ok(Way {
        to: (way.text("DestinationNode"))
            .context("a music transition without a DestinationNode")?
            .to_owned(),
        at_end: way.text("Type") == Some("End"),
        conditional: way.look("ConditionBin").is_some(),
    })
}

/// A node's transitions: none where it's the last.
fn ways_mut(node: &mut BymlMap) -> Result<&mut [Byml]> {
    match node.get_mut("Transition") {
        Some(Byml::Array(ways)) => Ok(ways),
        None | Some(Byml::Null) => Ok(&mut []),
        _ => bail!("a music node's Transition isn't an array"),
    }
}

fn keep_ways(node: &mut BymlMap, keep: impl Fn(&Way) -> bool) -> Result<()> {
    let read = (ways_mut(node)?.iter())
        .map(way)
        .collect::<Result<Vec<_>>>()?;
    let mut kept = read.iter().map(keep);
    if let Some(Byml::Array(ways)) = node.get_mut("Transition") {
        ways.retain(|_| kept.next().unwrap_or(true));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use ounce_formats::BymlDoc;

    use super::*;
    use crate::audio::write::rekey;
    use crate::audio::{Pool, TABLE, TRACKS, Via, track};

    const SONG: &str = "BGM_FakeSong";

    fn map(fields: Vec<(&str, Byml)>) -> Byml {
        Byml::Map(fields.into_iter().map(|(k, v)| (k.into(), v)).collect())
    }

    fn text(s: &str) -> Byml {
        Byml::String(s.into())
    }

    /// A graph of `(name, kind, ways)`: a `song` lasts 9 s, a `hold` waits
    /// for a condition, and a way is `>` at the end or `?` on a condition,
    /// then the name it leads to.
    fn graph(nodes: &[(&str, &str, &[&str])]) -> Byml {
        let way = |way: &&str| {
            let mut fields = vec![("DestinationNode", text(&way[1..]))];
            match way.as_bytes()[0] {
                b'>' => fields.push(("Type", text("End"))),
                b'?' => fields.extend([
                    ("Type", text("Playing")),
                    ("ConditionBin", Byml::BinaryData(vec![1])),
                ]),
                _ => fields.push(("Type", text("Playing"))),
            }
            map(fields)
        };
        let node = |(name, kind, ways): &(&str, &str, &[&str])| {
            let mut fields = vec![
                ("Name", text(name)),
                ("Transition", Byml::Array(ways.iter().map(way).collect())),
            ];
            match *kind {
                "song" => fields.extend([
                    ("Type", text("Asset")),
                    ("Key", text(SONG)),
                    ("IsDurationAuto", Byml::Bool(false)),
                    ("Duration", map(vec![("Value", Byml::Float(9.0))])),
                ]),
                "outro" => fields.extend([
                    ("Type", text("Asset")),
                    ("Key", text("BGM_FakeOutro")),
                    ("IsDurationAuto", Byml::Bool(true)),
                ]),
                "hold" => fields.extend([("Type", text("Wait")), ("IsInfinity", Byml::Bool(true))]),
                _ => fields.push(("Type", text(kind))),
            }
            map(fields)
        };
        map(vec![(
            "Node",
            Byml::Array(nodes.iter().map(node).collect()),
        )])
    }

    /// Where each of `name`'s ways leads once the graph plays its song.
    fn ways(graph: &mut Byml, name: &str) -> Vec<String> {
        let mut shape = Shape::read(graph).unwrap();
        let node = shape.0.remove(name).unwrap();
        node.ways.into_iter().map(|way| way.to).collect()
    }

    /// Hyrule Field's shape: sections that follow one another.
    #[test]
    fn a_section_plays_on_where_the_next_would_start() {
        let mut graph = graph(&[
            ("start", "Start", &["=a"]),
            ("a", "song", &["?quiet", ">pick"]),
            ("pick", "Random", &["=a", "=b"]),
            ("b", "song", &["?quiet", ">pick"]),
            ("quiet", "hold", &["?a"]),
        ]);
        play(&mut graph).unwrap();
        assert_eq!(ways(&mut graph, "a"), ["quiet"]);
        assert_eq!(ways(&mut graph, "quiet"), ["a"]);
        let node = nodes(&mut graph).unwrap().swap_remove(1);
        assert_eq!(node.flag("IsDurationAuto"), Some(true));
        assert!(node.look("Duration").is_none());
    }

    /// Lon Lon Ranch's: an intro, then two layers from a fork.
    #[test]
    fn a_fork_plays_the_song_once() {
        let mut graph = graph(&[
            ("start", "Start", &["=fork"]),
            ("fork", "Fork", &["=wait", "=near", "=far"]),
            ("wait", "hold", &["?far"]),
            ("near", "song", &["?quiet"]),
            ("far", "song", &[]),
            ("quiet", "hold", &["?fork"]),
        ]);
        play(&mut graph).unwrap();
        assert_eq!(ways(&mut graph, "fork"), ["near"]);
        assert_eq!(ways(&mut graph, "near"), ["quiet"]);
    }

    /// The Lost Woods': layers that each wait for their turn.
    #[test]
    fn a_layer_left_alone_waits_for_no_turn() {
        let mut graph = graph(&[
            ("fork", "Fork", &["=off", "=other"]),
            ("off", "hold", &["?on"]),
            ("on", "song", &["?off"]),
            ("other", "hold", &["?far"]),
            ("far", "song", &["?other"]),
        ]);
        play(&mut graph).unwrap();
        assert_eq!(ways(&mut graph, "fork"), ["on"]);
        assert!(ways(&mut graph, "on").is_empty());
    }

    /// The Ganon battle's end: its closing piece, a cymbal over it.
    #[test]
    fn a_fork_into_a_closing_piece_plays_no_song() {
        let mut graph = graph(&[
            ("fork", "Fork", &["=cymbal", "=outro"]),
            ("cymbal", "song", &[]),
            ("outro", "outro", &[]),
        ]);
        play(&mut graph).unwrap();
        assert_eq!(ways(&mut graph, "fork"), ["outro"]);
    }

    /// An intro has no way to the end of its track, what follows it does.
    #[test]
    fn an_intro_gives_way_to_what_follows() {
        let mut graph = graph(&[
            ("start", "Start", &["=intro"]),
            ("intro", "song", &[">main"]),
            ("main", "song", &["?outro"]),
            ("outro", "outro", &[]),
        ]);
        play(&mut graph).unwrap();
        assert_eq!(ways(&mut graph, "start"), ["main"]);
        assert_eq!(ways(&mut graph, "main"), ["outro"]);
    }

    /// Every slot of the music table: its song is never cut or followed by
    /// itself, never plays over itself, and still starts.
    #[test]
    fn each_track_plays_a_new_song_whole() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut doc = BymlDoc::parse(&romfs.read(TABLE).unwrap()).unwrap();
        let graphs = doc.root.as_mut_map().unwrap().get_mut("BGM").unwrap();
        for slot in TRACKS
            .iter()
            .filter(|t| t.via == Via::Table && t.pool != Pool::Fixed)
        {
            let graph = graphs.as_mut_map().unwrap().get_mut(slot.graph).unwrap();
            rekey(graph, SONG).unwrap();
            let one = nodes(graph).unwrap().len() == 2;
            let was = graph.clone();
            play(graph).unwrap_or_else(|e| panic!("{}: {e:#}", slot.id));
            if one {
                assert_eq!(*graph, was, "{}: one node needs no change", slot.id);
            }
            let shape = Shape::read(graph).unwrap();
            for node in nodes(graph).unwrap() {
                let Some(name) = shape.song(node) else {
                    continue;
                };
                let whole = ["IsDurationAuto", "IsDurationInfinity"];
                assert!(
                    whole.iter().any(|f| node.flag(f) == Some(true)),
                    "{}",
                    slot.id
                );
                let follows = |w: &&Way| w.at_end && shape.first_song(&w.to, true).is_some();
                assert_eq!(
                    shape.0[&name].ways.iter().filter(follows).count(),
                    0,
                    "{}",
                    slot.id
                );
            }
            for node in shape.0.values().filter(|n| n.fork) {
                let closes = node.ways.iter().any(|w| shape.0[&w.to].kept);
                assert!(
                    !closes || node.ways.len() == 1,
                    "{}: a song plays over its end",
                    slot.id
                );
                let layers = node
                    .ways
                    .iter()
                    .filter(|w| shape.first_song(&w.to, false).is_some());
                assert!(layers.count() <= 1, "{}: a fork plays it twice", slot.id);
            }
            let start = (nodes(graph).unwrap().into_iter())
                .find(|n| n.text("Type") == Some("Start"))
                .map(|n| name_of(n).unwrap())
                .unwrap();
            assert!(shape.first_song(&start, false).is_some(), "{}", slot.id);
        }
    }

    /// The minigame's music moves to its own closing piece, not the song.
    #[test]
    fn a_minigame_still_ends_its_music() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut doc = BymlDoc::parse(&romfs.read(TABLE).unwrap()).unwrap();
        let graphs = doc.root.as_mut_map().unwrap().get_mut("BGM").unwrap();
        let name = track("mini-game").unwrap().graph;
        let graph = graphs.as_mut_map().unwrap().get_mut(name).unwrap();
        rekey(graph, SONG).unwrap();
        play(graph).unwrap();
        let shape = Shape::read(graph).unwrap();
        let song = shape.0.values().find(|n| n.song).unwrap();
        let [way] = &song.ways[..] else {
            panic!("the song has one way out");
        };
        assert!(way.conditional && !shape.0[&way.to].song);
    }
}
