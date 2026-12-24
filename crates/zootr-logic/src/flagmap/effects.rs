//! What an event does by itself: the states it and every event it calls
//! write, and the events it hands off to, without following what reads
//! those states (`flagmap down` follows readers too, so a door's walk
//! there spreads across the whole game).

use std::collections::BTreeSet;

use serde::Serialize;

use super::{Graph, Link, Node};

/// The `runs` labels that call an event and come back to the caller: a
/// flow's call, and an event row playing its entry point. Any other `runs`
/// hands off (a scene's transition, a map change's boot event).
const CALLS: [&str; 2] = [CALL, PLAY];

/// The `runs` label of a flow calling an entry point.
pub(super) const CALL: &str = "calls";

/// The `runs` label of an event row playing its entry point.
pub(super) const PLAY: &str = "plays";

#[derive(Serialize)]
pub struct Write<'a> {
    pub state: &'a Node,
    /// The write: `SetGameDataBool = true`, `ExecuteProgressChallengeStep to X`.
    pub label: &'a str,
}

#[derive(Serialize)]
pub struct Effects<'a> {
    pub writes: Vec<Write<'a>>,
    /// Events handed off to, not followed.
    pub plays: Vec<&'a Node>,
}

impl Graph {
    /// What `node`, an event, does by itself.
    pub fn effects(&self, node: usize) -> Effects<'_> {
        let (mut seen, mut todo) = (BTreeSet::from([node]), vec![node]);
        let (mut writes, mut plays) = (BTreeSet::new(), BTreeSet::new());
        while let Some(n) = todo.pop() {
            for edge in self.outs[n].iter().map(|&e| &self.edges[e]) {
                match edge.link {
                    Link::Writes => {
                        writes.insert((edge.to, edge.label.as_str()));
                    }
                    Link::Runs if CALLS.contains(&edge.label.as_str()) => {
                        if seen.insert(edge.to) {
                            todo.push(edge.to);
                        }
                    }
                    Link::Runs => {
                        plays.insert(edge.to);
                    }
                    _ => {}
                }
            }
        }
        Effects {
            writes: (writes.into_iter())
                .map(|(n, label)| Write {
                    state: &self.nodes[n],
                    label,
                })
                .collect(),
            plays: plays.into_iter().map(|n| &self.nodes[n]).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Graph, Kind, Link};

    #[test]
    fn effects_follow_calls_but_not_readers_or_hand_offs() {
        let mut g = Graph::default();
        let mut node = |kind, name: &str| g.node(kind, name, || None);
        let (door, called, scene, reader) = (
            node(Kind::Event, "FakeDoor"),
            node(Kind::Event, "FakeFlow/Called"),
            node(Kind::Event, "Dm_FakeScene"),
            node(Kind::Event, "FakeFlow/Reader"),
        );
        let (set, by_scene, by_reader) = (
            node(Kind::State, "FakeSet"),
            node(Kind::State, "FakeBySceneSet"),
            node(Kind::State, "FakeByReaderSet"),
        );
        let mut edge = |from, to, link, label: &str| {
            g.edge(from, to, link, label.into(), "FakeFlow", None);
        };
        edge(door, called, Link::Runs, "plays");
        edge(called, set, Link::Writes, "SetGameDataBool = true");
        edge(called, scene, Link::Runs, "Transition");
        edge(scene, by_scene, Link::Writes, "SetGameDataBool = true");
        edge(set, reader, Link::Reads, "IsGameDataBool");
        edge(reader, by_reader, Link::Writes, "SetGameDataBool = true");
        let effects = g.effects(door);
        let written: Vec<&str> = effects.writes.iter().map(|w| &*w.state.name).collect();
        assert_eq!(written, ["FakeSet"]);
        let played: Vec<&str> = effects.plays.iter().map(|n| &*n.name).collect();
        assert_eq!(played, ["Dm_FakeScene"]);
    }
}
