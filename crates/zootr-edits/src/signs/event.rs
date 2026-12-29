//! Each dealt sign's read: if its Bool is set, as before. Else set it, and
//! Link holds up the seed's item.
//!
//! A sign's row runs an entry that reaches its read through calls, often
//! into `SignboardWood`, the read shared by most signs. So each sign gets
//! its own copy of every entry on the way, its calls pointed at the next
//! copy, and the grant goes right after the read in the last. A read from
//! the back side runs Navi's line instead, and grants nothing. The copies
//! are planned on the flows as rewritten so far first ([`plan`]), as a copy
//! in one flow names one in another, then made flow by flow ([`give`]).
//!
//! An item whose get says nothing isn't worth a pose: Link takes it as he
//! presses A, from either side, and the sign's text waits for the next read
//! ([`take_at_once`]).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use anyhow::{Context, Result};
use ounce_formats::{BymlDoc, EventKind, Flowchart, Link};
use ounce_romfs::Romfs;

use super::Sign;
use crate::checks::Dropped;
use crate::flows::{self, Bools, Rewrites, string};
use crate::get_window;
use crate::gifts::levels::{self, Level};
use crate::grant;
use crate::known::{ActorName, EntryName, FlowName, ItemName, actor, entry, flow};
use crate::rsdb;

/// A sign's reads: its talk naming its placement's own text, and the one
/// naming a text itself, as the Temple of Time's altar does and Goron City's
/// sign while its hole is open.
const READS: [(&ActorName, &EntryName); 2] = [
    (
        actor::SIGN_BOARD_EVENT_STARTER,
        entry::EVENT_TALK_WITH_INSTANCE_NAME_LABEL,
    ),
    (actor::SIGN_BOARD_EVENT_STARTER, entry::EVENT_TALK),
];
/// The flow most signs read through, whose Bools a flow without its own
/// borrows.
const WOOD: &FlowName = flow::SIGNBOARD_WOOD;

/// An entry point: its flow and its name.
type Entry = (String, String);

/// The reads an entry makes itself, and the calls it makes, each with its
/// event.
type Run = (Vec<u16>, Vec<(u16, Entry)>);

/// The entry event `kind` of `flow` calls, if it's a call.
fn callee(flow: &Flowchart, kind: &EventKind) -> Option<Entry> {
    let EventKind::SubFlow {
        flowchart,
        entry_point,
        ..
    } = kind
    else {
        return None;
    };
    let of = flows::callee(&flow.name, flowchart).to_owned();
    Some((of, entry_point.clone()))
}

/// The flows as rewritten so far, read as asked, and what each entry asked
/// about runs.
struct Charts<'a> {
    rewrites: &'a Rewrites<'a>,
    charts: HashMap<String, Flowchart>,
    runs: HashMap<Entry, Run>,
}

impl Charts<'_> {
    fn chart(&mut self, name: &str) -> Result<&Flowchart> {
        if !self.charts.contains_key(name) {
            let chart = self.rewrites.flow(name)?;
            self.charts.insert(name.to_owned(), chart);
        }
        Ok(&self.charts[name])
    }

    /// What `entry` runs, walked once an entry.
    fn run(&mut self, entry: &Entry) -> Result<Run> {
        if !self.runs.contains_key(entry) {
            let run = self.walk(entry)?;
            self.runs.insert(entry.clone(), run);
        }
        Ok(self.runs[entry].clone())
    }

    /// The events `entry` runs itself, the reads among them, and the
    /// entries they call, each with the call.
    fn walk(&mut self, (of, name): &Entry) -> Result<Run> {
        let chart = self.chart(of)?;
        let main = chart.entry(name);
        let main = main
            .with_context(|| format!("{of} has no entry {name}"))?
            .main;
        let run = flows::runs_itself(chart, main);
        let reads = READS.map(|read| flows::running(chart, read)).concat();
        let calls = (run.iter())
            .filter_map(|&e| Some((e, callee(chart, &chart.events[e as usize].kind)?)))
            .collect();
        Ok((
            run.into_iter().filter(|e| reads.contains(e)).collect(),
            calls,
        ))
    }

    /// Whether running `entry` reaches a read, through calls too.
    fn reads(&mut self, entry: &Entry) -> Result<bool> {
        let (mut seen, mut todo) = (BTreeSet::new(), vec![entry.clone()]);
        while let Some(entry) = todo.pop() {
            if !seen.insert(entry.clone()) {
                continue;
            }
            let (reads, calls) = self.run(&entry)?;
            if !reads.is_empty() {
                return Ok(true);
            }
            todo.extend(calls.into_iter().map(|(_, called)| called));
        }
        Ok(false)
    }
}

/// One copy of an entry for one sign: the reads it grants after and the
/// calls it points at the sign's next copy, by their vanilla events.
#[derive(Debug)]
struct Copy {
    entry: String,
    name: String,
    sign: usize,
    reads: Vec<u16>,
    calls: Vec<(u16, String)>,
}

/// The name of `sign`'s copy of `entry`: its row's own for the first.
fn copy_name(sign: &Sign, entry: &str, first: bool) -> String {
    match first {
        true => sign.event(),
        false => format!("{entry}_Rando_{}", sign.hash),
    }
}

/// Every copy each of `signs` needs, by flow.
fn plan(
    rewrites: &Rewrites,
    events: &BymlDoc,
    signs: &[&Sign],
) -> Result<BTreeMap<String, Vec<Copy>>> {
    let mut charts = Charts {
        rewrites,
        charts: HashMap::new(),
        runs: HashMap::new(),
    };
    let mut by_flow: BTreeMap<String, Vec<Copy>> = BTreeMap::new();
    for (i, sign) in signs.iter().enumerate() {
        let top = crate::actors::target(events, &sign.row)?;
        let mut todo = vec![(top.clone(), true)];
        let mut seen = BTreeSet::new();
        while let Some((entry, first)) = todo.pop() {
            if !seen.insert(entry.clone()) {
                continue;
            }
            let (reads, calls) = charts.run(&entry)?;
            let mut onward = Vec::new();
            for (at, called) in calls {
                if charts.reads(&called)? {
                    // A call back to the row's entry goes to its one copy.
                    onward.push((at, copy_name(sign, &called.1, called == top)));
                    todo.push((called, false));
                }
            }
            anyhow::ensure!(
                !first || !reads.is_empty() || !onward.is_empty(),
                "sign {}'s row {} never reads",
                sign.hash,
                sign.row
            );
            by_flow.entry(entry.0.clone()).or_default().push(Copy {
                name: copy_name(sign, &entry.1, first),
                entry: entry.1,
                sign: i,
                reads,
                calls: onward,
            });
        }
    }
    Ok(by_flow)
}

/// Make each of `signs`' copies, granting the item `drops` gives it. Ammo,
/// and a line's item with progressive items on, give the step Link needs.
/// One of `silent`'s is his at once.
pub fn give(
    rewrites: &mut Rewrites,
    signs: &[Sign],
    drops: &HashMap<u64, Dropped>,
    level: Level,
    silent: &[ItemName],
) -> Result<()> {
    let romfs = rewrites.romfs();
    if signs.is_empty() {
        return Ok(());
    }
    let events = BymlDoc::parse(&romfs.read(&rsdb::path(rsdb::EVENTS))?)?;
    let item = |sign: u64| crate::checks::item_at(drops, sign, super::VANILLA);
    // Ammo can give a lower step, which has to be silent too.
    let says_nothing = |sign: &&Sign| {
        let item = item(sign.hash);
        let mut lower = levels::steps(item, level.lines);
        silent.contains(item) && lower.all(|i| silent.contains(i))
    };
    let (at_once, signs): (Vec<&Sign>, Vec<&Sign>) = signs.iter().partition(says_nothing);
    let by_flow = plan(rewrites, &events, &signs)?;
    let held = grant::turned(romfs)?;
    let wood = Bools::load(&rewrites.flow(WOOD)?)?;
    let mut takes: BTreeMap<String, Vec<(&Sign, String)>> = BTreeMap::new();
    for sign in at_once {
        let (flow, reads) = crate::actors::target(&events, &sign.row)?;
        takes.entry(flow).or_default().push((sign, reads));
    }
    for (name, takes) in takes {
        rewrites.edit(&name, |flow| {
            let bools = Bools::load(flow);
            let bools = bools.as_ref().unwrap_or(&wood);
            (takes.iter()).try_for_each(|(sign, reads)| {
                take_at_once(flow, bools, sign, reads, item(sign.hash), level)
            })
        })?;
    }
    for (name, copies) in by_flow {
        rewrites.edit(&name, |flow| {
            let bools = Bools::load(flow);
            let bools = bools.as_ref().unwrap_or(&wood);
            for c in &copies {
                let sign = signs[c.sign];
                let item = item(sign.hash);
                let to = flows::copy_entry(flow, &c.entry, &c.name)?;
                for (at, onward) in &c.calls {
                    if let EventKind::SubFlow { entry_point, .. } =
                        &mut flow.events[to[at] as usize].kind
                    {
                        *entry_point = onward.clone();
                    }
                }
                for at in &c.reads {
                    after(flow, bools, &held, to[at], &sign.flag(), item, level)?;
                }
            }
            Ok(())
        })?;
    }
    Ok(())
}

/// `sign`'s own way into `reads`, its row's entry: the first time, Link
/// takes `item` and walks on, with nothing read. After that, `reads`.
fn take_at_once(
    flow: &mut Flowchart,
    bools: &Bools,
    sign: &Sign,
    reads: &str,
    item: &ItemName,
    level: Level,
) -> Result<()> {
    let reads = flow.start(reads)?;
    let take = flow.push(get_window::taking(item));
    let first = bools.once(flow, string(&sign.flag()), reads, take)?;
    flow.add_entry(sign.event(), first)?;
    level.chain(flow, item, take)
}

/// After the read `at`: if Bool `flag` is set, on as before. Else set it,
/// and Link holds up `item`, then on.
fn after(
    flow: &mut Flowchart,
    bools: &Bools,
    held: &EventKind,
    at: u16,
    flag: &str,
    item: &ItemName,
    level: Level,
) -> Result<()> {
    let EventKind::Action { next, .. } = flow.events[at as usize].kind else {
        anyhow::bail!("{} event {at} isn't a read", flow.name);
    };
    let get = flow.push(grant::holding(held, item, next)?);
    // A read that ends the event ends it after setting the Bool again.
    let done = match next {
        Some(next) => next,
        None => bools.set(flow, string(flag), None)?,
    };
    let head = bools.once(flow, string(flag), done, get)?;
    flow.link(Link::Next(at), Some(head))?;
    level.chain(flow, item, get)
}

/// Each dealt sign's row: its vanilla row's, running its own copy and
/// binding the getting flows.
pub fn rows(romfs: &Romfs, events: &mut rsdb::Events, signs: &[Sign]) -> Result<()> {
    if signs.is_empty() {
        return Ok(());
    }
    let binds = grant::turned_binds(romfs)?;
    signs
        .iter()
        .try_for_each(|s| events.copy_binding(&s.event(), &s.row, &binds, &[]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;

    /// Two entries that call each other, one of them reading through a
    /// third: the other reaches that read too, whichever is asked first.
    #[test]
    fn an_entry_that_only_calls_back_into_a_reading_one_reads_too() {
        let Some(romfs) = dev_dump() else { return };
        let rewrites = Rewrites::new(&romfs);
        let mut chart = rewrites.flow(WOOD).unwrap();
        let call = |name: &str| EventKind::SubFlow {
            next: None,
            params: Default::default(),
            flowchart: String::new(),
            entry_point: name.into(),
        };
        let back = chart.push(call("FakeFirst"));
        chart.add_entry("FakeBack", back).unwrap();
        let read = chart.events[flows::running(&chart, READS[0])[0] as usize]
            .kind
            .clone();
        let read = chart.push(read);
        chart.link(Link::Next(read), None).unwrap();
        chart.add_entry("FakeRead", read).unwrap();
        // The way back is asked before the way on.
        let first = chart.push(call("FakeBack"));
        let then = chart.push(call("FakeRead"));
        chart.link(Link::Next(first), Some(then)).unwrap();
        chart.add_entry("FakeFirst", first).unwrap();
        let mut charts = Charts {
            rewrites: &rewrites,
            charts: HashMap::from([(WOOD.to_string(), chart)]),
            runs: HashMap::new(),
        };
        let entry = |name: &str| (WOOD.to_string(), name.to_owned());
        assert!(charts.reads(&entry("FakeFirst")).unwrap());
        assert!(charts.reads(&entry("FakeBack")).unwrap());
    }

    /// A sign's row whose entry another calls back: every call the plan
    /// points at a copy finds one.
    #[test]
    fn a_call_back_to_the_row_s_own_entry_finds_its_copy() {
        let Some(romfs) = dev_dump() else { return };
        let mut events = BymlDoc::parse(&romfs.read(&rsdb::path(rsdb::EVENTS)).unwrap()).unwrap();
        let signs = super::super::find(&romfs).unwrap();
        let mut row = crate::actors::row(&events, &signs[0].row).unwrap().clone();
        let text = |s: &str| ounce_formats::Byml::String(s.into());
        let field = crate::known::field::ENTRY_POINT_NAME;
        row.insert(field.get().into(), text("FakeTop"));
        let field = crate::known::field::FLOWCHART_FILE_NAME;
        row.insert(field.get().into(), text(WOOD.get()));
        crate::actors::insert(&mut events, "FakeRow", row).unwrap();
        let mut rewrites = Rewrites::new(&romfs);
        rewrites
            .edit(WOOD, |chart| {
                let call = |name: &str| EventKind::SubFlow {
                    next: None,
                    params: Default::default(),
                    flowchart: String::new(),
                    entry_point: name.into(),
                };
                let read = flows::running(chart, READS[0])[0] as usize;
                let read = chart.push(chart.events[read].kind.clone());
                chart.link(Link::Next(read), None)?;
                let top = chart.push(call("FakeBack"));
                chart.link(Link::Next(top), Some(read))?;
                chart.add_entry("FakeTop", top)?;
                let back = chart.push(call("FakeTop"));
                chart.add_entry("FakeBack", back)?;
                Ok(())
            })
            .unwrap();
        let sign = Sign {
            row: "FakeRow".into(),
            ..signs[0].clone()
        };
        let plan = plan(&rewrites, &events, &[&sign]).unwrap();
        let copies = &plan[WOOD.get()];
        assert_eq!(copies.len(), 2);
        for (_, onward) in copies.iter().flat_map(|c| &c.calls) {
            assert!(copies.iter().any(|c| c.name == *onward), "no {onward}");
        }
    }
}
