//! The quest step gates in front of a check: walking up from the event or
//! placement that gives it, the nearest nodes on each path that only go on
//! for some steps of a quest. `zootr logic quest-gates` checks them against
//! the logic.
//!
//! A flow branching on a step is a gate only when every path from its entry
//! to what it gives goes through that branch, and some answers don't lead
//! there. Most of a flow's step reads pick lines (Saria's story recap reads
//! nine), and those aren't gates.

use std::collections::{BTreeSet, HashMap};

use ounce_formats::{EventKind, Flowchart};
use serde::Serialize;

use super::quests::{answers, last, state};
use super::sides::{Reach, Term, terms};
use super::{Graph, Kind, Link, Sides};
use crate::flows::{reachable_avoiding, reachable_from};
use crate::gamedata::GameData;
use crate::known::ItemName;
use crate::steps::SAVED;

/// How far up from a giver the walk looks for a gate.
const DEPTH: usize = 6;

/// The links a giver can be started through: a flow running or calling
/// it, a placement playing it, a graph driving or placing it.
const STARTS: [Link; 4] = [Link::Runs, Link::Plays, Link::Drives, Link::Places];

/// One quest step gate.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Gate {
    pub quest: String,
    pub step: String,
    /// The sides of `step` that pass.
    pub side: Sides,
    /// The node that branches on it.
    pub by: String,
    /// The edge that reads it, for `flagmap source`.
    pub edge: usize,
}

impl Gate {
    /// The lowest step index that passes, from the quest's steps in order,
    /// or none when a later step fails it too (a `before` side), which no
    /// logic word can promise.
    pub fn least(&self, steps: &[String]) -> Option<usize> {
        let at = steps.iter().position(|s| *s == self.step)?;
        match self.side {
            side if side.has(Sides::BEFORE) => None,
            Sides::AFTER => Some(at + 1),
            _ => Some(at),
        }
    }

    /// What the gate asks, for intersecting the gates of several paths.
    fn ask(&self) -> (&str, &str, Sides) {
        (&self.quest, &self.step, self.side)
    }
}

/// A quest step compared in a BoolExp, or read by a graph straight from
/// the step enum.
#[derive(Clone, PartialEq)]
pub(super) struct Cmp {
    pub(super) quest: String,
    /// The sides of `step` the BoolExp counts it on. None for the step enum
    /// itself, whose reader names the answers it takes.
    pub(super) asks: Option<Sides>,
    pub(super) step: Option<String>,
    /// Which of the BoolExp's answers say anything of the step: an `||`
    /// may be true without it.
    reach: Reach,
}

impl Cmp {
    /// The sides the BoolExp's `answer` leaves the quest on. None when that
    /// answer says nothing of it.
    fn on(&self, answer: bool) -> Option<Sides> {
        match answer {
            true => self.asks.filter(|_| self.reach.yes),
            false => self.asks.filter(|_| self.reach.no).map(Sides::others),
        }
    }
}

impl Graph {
    /// Quest `quest`'s steps in order.
    pub fn steps_of(&self, quest: &str) -> Vec<String> {
        let gd = self.gamedata.as_ref();
        gd.and_then(|gd| gd.enum_values(&state(quest)))
            .unwrap_or_default()
    }

    /// The gates before the placement `hash`. One the flag map has no node
    /// for is one no graph or flow touches, so nothing gates it.
    pub fn gates_of_placement(&self, hash: u64) -> Vec<Gate> {
        let suffix = format!(" {hash}");
        let node = (self.nodes.iter())
            .position(|n| n.kind == Kind::Placement && n.name.ends_with(&suffix));
        node.map(|n| self.gates(vec![(n, None)]))
            .unwrap_or_default()
    }

    /// The gates before flow `flow` gives `item`: from every entry point
    /// that reaches an event naming it. None when no event names it.
    pub fn gates_of_grant(&self, flow: &str, item: &ItemName) -> Option<Vec<Gate>> {
        let chart = self.flows.as_ref()?.charts.get(flow)?;
        let quoted = format!("{:?}", item.get());
        let grants: Vec<u16> = chart.matching(|e| {
            crate::flows::params_of(e).is_some_and(|p| crate::flows::params(p).contains(&quoted))
        });
        self.gates_of_targets(chart, &grants)
    }

    /// The gates before the event `entry` of `flow` writes quest `quest`'s
    /// step `step`: a door the quest opens.
    pub fn gates_of_write(
        &self,
        (flow, entry): (&str, &str),
        (quest, step): (&str, &str),
    ) -> Option<Vec<Gate>> {
        let chart = self.flows.as_ref()?.charts.get(flow)?;
        let node = *self.ids.get(&format!("event:{flow}/{entry}"))?;
        let (saved, suffix) = (state(quest), format!(" {step}"));
        let targets: Vec<u16> = (self.outs[node].iter())
            .map(|&e| &self.edges[e])
            .filter(|e| e.link == Link::Writes && self.nodes[e.to].name == saved)
            .filter(|e| e.label.ends_with(&suffix))
            .filter_map(|e| e.at)
            .collect();
        self.gates_of_targets(chart, &targets)
    }

    fn gates_of_targets(&self, chart: &Flowchart, targets: &[u16]) -> Option<Vec<Gate>> {
        let mut starts = Vec::new();
        for ep in &chart.entry_points {
            let reached = reachable_from(chart, ep.main);
            let Some(&node) = self.ids.get(&format!("event:{}/{}", chart.name, ep.name)) else {
                continue;
            };
            starts.extend(
                (targets.iter())
                    .filter(|t| reached.contains(t))
                    .map(|&t| (node, Some(t))),
            );
        }
        (!starts.is_empty()).then(|| self.gates(starts))
    }

    /// The gates every one of `starts` (a node, and the event in its flow
    /// that matters) has: any one of them is a way to the check.
    fn gates(&self, starts: Vec<(usize, Option<u16>)>) -> Vec<Gate> {
        let cmps = self.step_reads();
        let ways = starts.into_iter().map(|(node, target)| {
            let mut seen = BTreeSet::from([node]);
            self.nearest(cmps, node, target, DEPTH, &mut seen)
        });
        every(ways).unwrap_or_default()
    }

    /// The nearest gates up from `node` on every path: its own, or the ones
    /// all of whatever starts it have. None when only what the walk came
    /// through starts it, so this is no way to the check of its own.
    fn nearest(
        &self,
        cmps: &HashMap<usize, Vec<Cmp>>,
        node: usize,
        target: Option<u16>,
        depth: usize,
        seen: &mut BTreeSet<usize>,
    ) -> Option<Vec<Gate>> {
        let own = self.own(cmps, node, target);
        if !own.is_empty() || depth == 0 {
            return Some(own);
        }
        let starts: Vec<(usize, Option<u16>)> = (self.ins[node].iter())
            .map(|&e| &self.edges[e])
            .filter(|e| STARTS.contains(&e.link))
            .map(|e| (e.from, e.at))
            .collect();
        if starts.is_empty() {
            return Some(Vec::new());
        }
        let ways: Vec<Option<Vec<Gate>>> = (starts.into_iter())
            .map(|(from, at)| {
                if !seen.insert(from) {
                    return None;
                }
                let gates = self.nearest(cmps, from, at, depth - 1, seen);
                seen.remove(&from);
                gates
            })
            .collect();
        every(ways)
    }

    /// The gates `node` itself puts before event `target` of its flow.
    fn own(&self, cmps: &HashMap<usize, Vec<Cmp>>, node: usize, target: Option<u16>) -> Vec<Gate> {
        let n = &self.nodes[node];
        let flow = match n.kind {
            Kind::Graph => None,
            Kind::Event => match (n.name.split_once('/'), target, &self.flows) {
                (Some((flow, entry)), Some(t), Some(flows)) => {
                    flows.charts.get(flow).map(|c| (c, entry, t))
                }
                _ => return Vec::new(),
            },
            _ => return Vec::new(),
        };
        let mut out = BTreeSet::new();
        for &e in &self.ins[node] {
            let edge = &self.edges[e];
            let Some(found) = (edge.link == Link::Reads)
                .then(|| cmps.get(&edge.from))
                .flatten()
            else {
                continue;
            };
            for cmp in found {
                let side = match flow {
                    None if !self.wired(edge, target) => None,
                    None => graph_side(cmp, &edge.label),
                    Some((chart, entry, t)) => {
                        edge.at.and_then(|q| flow_side(cmp, chart, entry, q, t))
                    }
                };
                let Some(side) = side else {
                    continue;
                };
                let step = cmp
                    .step
                    .clone()
                    .unwrap_or_else(|| last(&edge.label).to_owned());
                // A flow giving something once checks its quest isn't done
                // yet, then moves it on: a guard, met the first time.
                if let Some((chart, ..)) = flow
                    && side.has(Sides::BEFORE)
                    && self.moves_quest(&chart.name, &cmp.quest)
                {
                    continue;
                }
                let (quest, by) = (cmp.quest.clone(), n.id.clone());
                out.insert(Gate {
                    quest,
                    step,
                    side,
                    by,
                    edge: e,
                });
            }
        }
        out.into_iter().collect()
    }

    /// Whether event `event` brings quest `quest` to step index `least` or
    /// past it: something it runs moves the quest there, or a gate before
    /// it waits for that. An `implies` row is checked this way.
    #[cfg(any(test, feature = "fixture"))]
    pub fn promises(&self, event: &str, quest: &str, least: usize) -> bool {
        let Some(&start) = self.ids.get(&format!("event:{event}")) else {
            return false;
        };
        let (steps, saved) = (self.steps_of(quest), state(quest));
        let at = |step: &str| steps.iter().position(|s| s == step);
        let (mut seen, mut todo) = (BTreeSet::from([start]), vec![(start, DEPTH)]);
        while let Some((n, depth)) = todo.pop() {
            for &e in &self.outs[n] {
                let edge = &self.edges[e];
                let written = edge.link == Link::Writes && self.nodes[edge.to].name == saved;
                if written && at(last(&edge.label)).is_some_and(|i| i >= least) {
                    return true;
                }
                if edge.link == Link::Runs && depth > 0 && seen.insert(edge.to) {
                    todo.push((edge.to, depth - 1));
                }
            }
        }
        (self.gates(vec![(start, None)]).iter())
            .any(|g| g.quest == quest && g.least(&steps).is_some_and(|i| i >= least))
    }

    /// The entry points of `flow`, as `FLOW/ENTRY` event names.
    #[cfg(any(test, feature = "fixture"))]
    pub fn entries(&self, flow: &str) -> Vec<String> {
        let chart = self.flows.as_ref().and_then(|f| f.charts.get(flow));
        let entries = chart.into_iter().flat_map(|c| &c.entry_points);
        entries.map(|e| format!("{flow}/{}", e.name)).collect()
    }

    /// Whether a graph's read `edge` feeds its node `target`, the one that
    /// drives or plays what's below: a read that only lights a room isn't
    /// a gate on the room's minigame. True when either end isn't known.
    fn wired(&self, edge: &super::Edge, target: Option<u16>) -> bool {
        let (Some(from), Some(to), Some(ainb)) = (edge.at, target, self.scene.get(&edge.file))
        else {
            return true;
        };
        let (from, to) = (from as usize, to as usize);
        let (mut seen, mut todo) = (BTreeSet::from([to]), vec![to]);
        while let Some(n) = todo.pop() {
            if n == from {
                return true;
            }
            let Some(node) = ainb.nodes.get(n) else {
                continue;
            };
            let sources = node.inputs.iter().flat_map(|i| &i.sources);
            todo.extend(sources.map(|l| l.node).filter(|&s| seen.insert(s)));
        }
        false
    }

    /// Whether an entry point of `flow` moves quest `quest`.
    fn moves_quest(&self, flow: &str, quest: &str) -> bool {
        let (prefix, saved) = (format!("{flow}/"), state(quest));
        (self.nodes.iter().enumerate())
            .filter(|(_, n)| n.kind == Kind::Event && n.name.starts_with(&prefix))
            .flat_map(|(i, _)| &self.outs[i])
            .map(|&e| &self.edges[e])
            .any(|e| e.link == Link::Writes && self.nodes[e.to].name == saved)
    }

    /// Every state that is a quest's step enum or a BoolExp built on one,
    /// with what it compares. Built once, into the graph's own cache.
    pub(super) fn step_reads(&self) -> &HashMap<usize, Vec<Cmp>> {
        self.step_reads.get_or_init(|| self.build_step_reads())
    }

    fn build_step_reads(&self) -> HashMap<usize, Vec<Cmp>> {
        let mut out: HashMap<usize, Vec<Cmp>> = HashMap::new();
        let Some(gd) = &self.gamedata else {
            return out;
        };
        for (node, n) in self.nodes.iter().enumerate() {
            let Some(quest) = (n.kind == Kind::State)
                .then(|| n.name.strip_prefix(SAVED))
                .flatten()
            else {
                continue;
            };
            if gd.enum_values(&n.name).is_none() {
                continue;
            }
            let direct = Cmp {
                quest: quest.to_owned(),
                asks: None,
                step: None,
                reach: Reach::BOTH,
            };
            out.entry(node).or_default().push(direct);
            let mut todo = Vec::new();
            self.exps_on(gd, node, |exp, term| {
                if let Some((side, step)) = term.against {
                    let asks = match term.holds {
                        true => side,
                        false => side.others(),
                    };
                    let cmp = Cmp {
                        quest: quest.to_owned(),
                        asks: Some(asks),
                        step: Some(step.to_owned()),
                        reach: term.reach,
                    };
                    todo.push((exp, cmp));
                }
            });
            while let Some((exp, cmp)) = todo.pop() {
                let known = out.entry(exp).or_default();
                if known.contains(&cmp) {
                    continue;
                }
                known.push(cmp.clone());
                self.exps_on(gd, exp, |outer, term| {
                    let asks = match term.holds {
                        true => cmp.asks,
                        false => cmp.asks.map(Sides::others),
                    };
                    let reach = cmp.reach.through(term);
                    todo.push((
                        outer,
                        Cmp {
                            asks,
                            reach,
                            ..cmp.clone()
                        },
                    ));
                });
            }
        }
        out
    }

    /// Hands `take` each BoolExp that reads the state `node`, and what it
    /// asks of it.
    fn exps_on(&self, gd: &GameData, node: usize, mut take: impl FnMut(usize, &Term)) {
        let name = &self.nodes[node].name;
        let exps: BTreeSet<usize> = (self.outs[node].iter())
            .map(|&e| &self.edges[e])
            .filter(|e| e.link == Link::Reads && self.nodes[e.to].kind == Kind::State)
            .map(|e| e.to)
            .collect();
        for exp in exps {
            let hash = crate::gamedata::hash(&self.nodes[exp].name);
            let Some(expr) = hash.ok().and_then(|h| gd.expr_of(h).ok().flatten()) else {
                continue;
            };
            for term in terms(&expr).iter().filter(|t| t.name == name) {
                take(exp, term);
            }
        }
    }
}

/// The gates every way has: what the check needs whichever way Link takes.
/// None when none of them is a way.
fn every(ways: impl IntoIterator<Item = Option<Vec<Gate>>>) -> Option<Vec<Gate>> {
    ways.into_iter().flatten().reduce(|kept, way| {
        (kept.into_iter())
            .filter(|g| way.iter().any(|w| w.ask() == g.ask()))
            .collect()
    })
}

/// The side a graph's read passes: the answers it takes from a step enum,
/// or what a BoolExp is true with. None when it takes every answer.
fn graph_side(cmp: &Cmp, label: &str) -> Option<Sides> {
    match cmp.asks {
        Some(_) => cmp.on(true),
        None => Some(answers(label)).filter(|a| a.asks()),
    }
}

/// The side a flow's query on a BoolExp passes on the way from `entry` to
/// event `t`: none unless the query `q` is on every path there and only
/// one answer leads on.
fn flow_side(cmp: &Cmp, chart: &Flowchart, entry: &str, q: u16, t: u16) -> Option<Sides> {
    let main = chart.entry(entry)?.main;
    if reachable_avoiding(chart, main, Some(q)).contains(&t)
        || !reachable_from(chart, main).contains(&t)
    {
        return None;
    }
    let cases = chart.events.get(q as usize)?.kind.cases();
    let leads: Vec<u32> = (cases.iter())
        .filter(|(_, to)| *to == t || reachable_from(chart, Some(*to)).contains(&t))
        .map(|&(value, _)| value)
        .collect();
    match leads[..] {
        [EventKind::YES] => cmp.on(true),
        [EventKind::NO] => cmp.on(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Graph, Kind, Link, Sides};
    use super::{Cmp, Gate, Reach, every};

    fn gate(step: &str, side: Sides, by: &str) -> Gate {
        Gate {
            quest: "FakeSage".into(),
            step: step.into(),
            side,
            by: by.into(),
            edge: 0,
        }
    }

    #[test]
    fn a_gate_holds_only_when_every_way_to_the_check_has_it() {
        let ways = [
            Some(vec![
                gate("Step02", Sides::AFTER, "event:FakeA"),
                gate("Step01", Sides::AFTER, "event:FakeA"),
            ]),
            Some(vec![gate("Step02", Sides::AFTER, "graph:FakeB")]),
        ];
        let kept = every(ways).unwrap();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].step, "Step02");
        let ungated = [
            Some(vec![gate("Step02", Sides::AFTER, "event:FakeA")]),
            Some(vec![]),
        ];
        assert!(every(ungated).unwrap().is_empty());
    }

    /// `Step == Ready || FakeFlag` may be true with the quest anywhere, and
    /// is false only off that step. An `&&` is the other way round.
    #[test]
    fn an_answer_gates_only_when_it_settles_the_comparison() {
        let waits = |yes, no| Cmp {
            quest: "FakeSage".into(),
            asks: Some(Sides::EQUAL),
            step: Some("Ready".into()),
            reach: Reach { yes, no },
        };
        let either = waits(false, true);
        assert_eq!(either.on(true), None);
        assert_eq!(either.on(false), Some(Sides::EQUAL.others()));
        let both = waits(true, false);
        assert_eq!(both.on(true), Some(Sides::EQUAL));
        assert_eq!(both.on(false), None);
    }

    /// A talk and its answer start each other. Going round isn't a way in,
    /// so the gate before the talk stands.
    #[test]
    fn a_way_round_in_a_circle_doesnt_drop_the_gate() {
        let mut g = Graph::default();
        let mut node = |kind, name: &str| g.node(kind, name, || None);
        let (talk, answer) = (
            node(Kind::Event, "FakeFlow/Talk"),
            node(Kind::Event, "FakeFlow/Answer"),
        );
        let (level, step) = (
            node(Kind::Graph, "FakeLevel"),
            node(Kind::State, "FakeStep"),
        );
        g.edge(answer, talk, Link::Runs, "calls".into(), "FakeFlow", None);
        g.edge(talk, answer, Link::Runs, "calls".into(), "FakeFlow", None);
        g.edge(level, talk, Link::Runs, String::new(), "FakeLevel", None);
        g.edge(step, level, Link::Reads, String::new(), "FakeLevel", None);
        let waits = Cmp {
            quest: "FakeSage".into(),
            asks: Some(Sides::AFTER),
            step: Some("Step02".into()),
            reach: Reach::BOTH,
        };
        let _ = g.step_reads.set([(step, vec![waits])].into());
        let gates = g.gates(vec![(talk, None)]);
        assert_eq!(gates.len(), 1, "{gates:?}");
        assert_eq!(gates[0].by, "graph:FakeLevel");
    }

    #[test]
    fn a_gate_passes_from_its_least_step_on_and_a_before_side_from_none() {
        let steps: Vec<String> = ["Ready", "Step01", "Step02", "Complete"]
            .map(String::from)
            .into();
        assert_eq!(gate("Step01", Sides::AFTER, "").least(&steps), Some(2));
        assert_eq!(
            gate("Step01", Sides::BEFORE.others(), "").least(&steps),
            Some(1)
        );
        assert_eq!(gate("Step01", Sides::EQUAL, "").least(&steps), Some(1));
        assert_eq!(
            gate("Step01", Sides::AFTER.others(), "").least(&steps),
            None
        );
    }
}
