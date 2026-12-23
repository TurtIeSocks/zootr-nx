//! Finding and changing a flow's events, entry points and links.

use anyhow::{Context, Result, bail, ensure};

use super::{Actor, EntryPoint, Event, EventKind, Flowchart, Link, Params};

impl Flowchart {
    /// The calls into other entry points that running from `main` reaches,
    /// without stepping into what they run. The file lists them beside each
    /// entry point, so `to_bytes` writes them from the events: a call left
    /// off the list hangs the event when it's reached.
    pub fn calls_from(&self, main: Option<u16>) -> Vec<u16> {
        let (mut seen, mut calls) = (vec![false; self.events.len()], Vec::new());
        let mut todo = Vec::from_iter(main);
        while let Some(e) = todo.pop() {
            let Some(seen) = seen.get_mut(e as usize) else {
                continue;
            };
            if std::mem::replace(seen, true) {
                continue;
            }
            let kind = &self.events[e as usize].kind;
            if matches!(
                kind,
                EventKind::SubFlow { .. } | EventKind::SubFlowSwitch { .. }
            ) {
                calls.push(e);
            }
            // Pushed in reverse, so the first target runs next.
            let at = todo.len();
            todo.extend(kind.after());
            todo[at..].reverse();
        }
        calls
    }

    /// `to` must be one of the flow's events.
    pub(super) fn check_target(&self, to: u16) -> Result<()> {
        ensure!(
            (to as usize) < self.events.len(),
            "event index {to} out of range"
        );
        Ok(())
    }

    /// The events that `is` picks, the first in the file first.
    pub fn matching(&self, is: impl Fn(&EventKind) -> bool) -> Vec<u16> {
        (0u16..)
            .zip(&self.events)
            .filter(|(_, e)| is(&e.kind))
            .map(|(i, _)| i)
            .collect()
    }

    /// The entry point `name`.
    pub fn entry(&self, name: &str) -> Option<&EntryPoint> {
        self.entry_points.iter().find(|e| e.name == name)
    }

    /// The first event the entry point `name` runs.
    pub fn start(&self, name: &str) -> Result<u16> {
        let entry = self.entry(name);
        let entry = entry.with_context(|| format!("{} has no entry {name}", self.name))?;
        let main = entry.main;
        main.with_context(|| format!("{}'s entry {name} runs nothing", self.name))
    }

    /// Have the entry point `name` run `to` first.
    pub fn set_start(&mut self, name: &str, to: Option<u16>) -> Result<()> {
        let at = self.entry_points.iter().position(|e| e.name == name);
        let at = at.with_context(|| format!("{} has no entry {name}", self.name))?;
        self.link(Link::Entry(at), to)
    }

    /// Add the entry point `name`, which runs `main` first.
    pub fn add_entry(&mut self, name: impl Into<String>, main: u16) -> Result<()> {
        let name = name.into();
        ensure!(
            self.entry(&name).is_none(),
            "{} already has an entry {name}",
            self.name
        );
        self.check_target(main)?;
        self.entry_points.push(EntryPoint {
            name,
            main: Some(main),
            vars: Vec::new(),
        });
        Ok(())
    }

    pub fn actor_of(&self, actor: u16) -> &Actor {
        &self.actors[actor as usize]
    }

    /// The index of `template`'s actor, added with `template`'s names and
    /// params if the flow lacks it.
    pub fn actor_like(&mut self, template: &Actor) -> usize {
        let same =
            |a: &Actor| a.name == template.name && a.secondary_name == template.secondary_name;
        match self.actors.iter().position(same) {
            Some(i) => i,
            None => {
                self.actors.push(Actor {
                    argument: String::new(),
                    argument_entry: None,
                    actions: Vec::new(),
                    queries: Vec::new(),
                    ..template.clone()
                });
                self.actors.len() - 1
            }
        }
    }

    /// The indexes of `template`'s actor and its `action`, adding whichever
    /// the flow lacks. A new actor copies `template`'s names and params.
    pub fn action(&mut self, template: &Actor, action: &str) -> (u16, u16) {
        let actor = self.actor_like(template);
        (
            actor as u16,
            index_of(&mut self.actors[actor].actions, action),
        )
    }

    /// Push `actor`'s `action` with `params`, going on to `next`, as
    /// [`Self::action`] finds or adds the two. Returns the event.
    pub fn act(&mut self, actor: &Actor, action: &str, params: Params, next: Option<u16>) -> u16 {
        let (actor, action) = self.action(actor, action);
        self.push(EventKind::Action {
            next,
            actor,
            action,
            params,
        })
    }

    /// [`Self::action`] for a query.
    pub fn query(&mut self, template: &Actor, query: &str) -> (u16, u16) {
        let actor = self.actor_like(template);
        (
            actor as u16,
            index_of(&mut self.actors[actor].queries, query),
        )
    }

    /// Push `actor`'s yes-or-no `query` with `params`, as [`Self::query`]
    /// finds or adds the two. Returns the event.
    pub fn ask(&mut self, actor: &Actor, query: &str, params: Params, yes: u16, no: u16) -> u16 {
        let (actor, query) = self.query(actor, query);
        self.push(EventKind::Switch {
            actor,
            query,
            params,
            cases: vec![(EventKind::YES, yes), (EventKind::NO, no)],
        })
    }

    /// Where the question `event` goes on `answer`.
    pub fn case(&self, event: u16, answer: u32) -> Result<u16> {
        let to = self.events[event as usize].kind.case(answer);
        to.with_context(|| format!("{} event {event} has no case {answer}", self.name))
    }

    /// The link the question `event` follows on `answer`.
    pub fn case_link(&self, event: u16, answer: u32) -> Result<Link> {
        let cases = self.events[event as usize].kind.cases();
        let n = cases.iter().position(|c| c.0 == answer);
        n.map(|n| Link::Branch(event, n))
            .with_context(|| format!("{} event {event} has no case {answer}", self.name))
    }

    /// Send the question `event` to `to` on `answer`.
    pub fn reroute(&mut self, event: u16, answer: u32, to: u16) -> Result<()> {
        self.link(self.case_link(event, answer)?, Some(to))
    }

    /// Skip the question `event`, as if it always answered `answer`.
    pub fn settle(&mut self, event: u16, answer: u32) -> Result<()> {
        let to = self.case(event, answer)?;
        self.link_all(self.links_to(event), Some(to))
    }

    fn kind_mut(&mut self, e: u16) -> Result<&mut EventKind> {
        let event = self.events.get_mut(e as usize).context("no such event")?;
        Ok(&mut event.kind)
    }

    /// Point `link` at event `to`, as `relink` does in a file's bytes.
    pub fn link(&mut self, link: Link, to: Option<u16>) -> Result<()> {
        to.map_or(Ok(()), |to| self.check_target(to))?;
        match link {
            Link::Entry(i) => {
                self.entry_points
                    .get_mut(i)
                    .context("no such entry point")?
                    .main = to;
            }
            Link::Next(e) => {
                let next = self.kind_mut(e)?.next_mut();
                *next.with_context(|| format!("event {e} has no next"))? = to;
            }
            Link::Branch(e, n) => {
                let to = to.context("a branch can't end the flow")?;
                let slot = match self.kind_mut(e)? {
                    EventKind::Switch { cases, .. } | EventKind::SubFlowSwitch { cases, .. } => {
                        cases.get_mut(n).map(|c| &mut c.1)
                    }
                    EventKind::Fork { branches, .. } => branches.get_mut(n),
                    _ => bail!("event {e} has no branches"),
                };
                *slot.with_context(|| format!("event {e} has no branch {n}"))? = to;
            }
            Link::Join(e) => bail!("event {e} runs it as a fork's join"),
        }
        Ok(())
    }

    /// Adds an event under the first free `EventN` name, and returns its
    /// index. Nothing runs it until something links to it.
    pub fn push(&mut self, kind: EventKind) -> u16 {
        let name = (self.events.len()..)
            .map(|n| format!("Event{n}"))
            .find(|n| self.events.iter().all(|e| &e.name != n))
            .unwrap();
        self.events.push(Event { name, kind });
        self.events.len() as u16 - 1
    }

    /// Push a copy of `event` that goes on to `next`, as
    /// [`EventKind::set_next`] sets it. Returns the copy.
    pub fn copy(&mut self, event: u16, next: Option<u16>) -> u16 {
        let mut kind = self.events[event as usize].kind.clone();
        kind.set_next(next);
        self.push(kind)
    }

    /// What `event` goes on to, `None` for one that ends or branches.
    pub fn next(&self, event: u16) -> Option<u16> {
        match self.events[event as usize].kind {
            EventKind::Action { next, .. }
            | EventKind::SubFlow { next, .. }
            | EventKind::Join { next } => next,
            _ => None,
        }
    }

    /// [`Self::link`] for each of `links`.
    pub fn link_all(
        &mut self,
        links: impl IntoIterator<Item = Link>,
        to: Option<u16>,
    ) -> Result<()> {
        links.into_iter().try_for_each(|link| self.link(link, to))
    }

    /// Everything that runs `event`.
    pub fn links_to(&self, event: u16) -> Vec<Link> {
        let entries = self.entry_points.iter().enumerate();
        let entries = entries
            .filter(|(_, ep)| ep.main == Some(event))
            .map(|(i, _)| Link::Entry(i));
        let events = (0u16..)
            .zip(&self.events)
            .flat_map(|(i, e)| e.kind.targets(i))
            .filter(|&(_, to)| to == event)
            .map(|(link, _)| link);
        entries.chain(events).collect()
    }
}

/// The index of `name` in `list`, appended if it's missing.
fn index_of(list: &mut Vec<String>, name: &str) -> u16 {
    let i = match list.iter().position(|n| n == name) {
        Some(i) => i,
        None => {
            list.push(name.to_owned());
            list.len() - 1
        }
    };
    i as u16
}

#[cfg(test)]
mod tests {
    use super::super::Value;
    use super::super::tests::{actor, reparse, sample};
    use super::*;

    #[test]
    fn events_are_picked_by_what_they_are() {
        let flow = sample();
        let calls = flow.matching(|e| matches!(e, EventKind::SubFlow { .. }));
        assert_eq!(calls, [4]);
        let ends = flow.matching(|e| e.after().next().is_none());
        assert_eq!(ends, [3, 6]);
        assert!(flow.matching(|_| false).is_empty());
    }

    #[test]
    fn an_added_action_reads_back_with_its_actor_params_and_links() {
        let mut flow = reparse(&sample());
        let params = vec![("Num".into(), Value::Int(vec![1]))];
        let pouch = actor("Pouch", &[], params.clone());
        assert_eq!(flow.action(&flow.actors[0].clone(), "Talk"), (0, 1));
        assert_eq!(flow.action(&pouch, "Give"), (2, 0));
        assert_eq!(flow.action(&pouch, "Give"), (2, 0));
        let given = flow.push(EventKind::Action {
            next: Some(0),
            actor: 2,
            action: 0,
            params: params.clone(),
        });
        flow.link(Link::Entry(0), Some(given)).unwrap();
        flow.link(Link::Branch(1, 1), Some(given)).unwrap();

        let back = reparse(&flow);
        assert_eq!(back.events[given as usize].name, "Event7");
        assert_eq!(back.actors[2].name, "Pouch");
        assert_eq!(back.actors[2].params, params);
        assert_eq!(back.actors[2].actions, ["Give"]);
        assert_eq!(
            back.events[given as usize].kind,
            flow.events[given as usize].kind
        );
        assert_eq!(back.links_to(given), [Link::Entry(0), Link::Branch(1, 1)]);
    }

    /// Event 1 of the sample goes to 2 on yes and 5 on no, and 5 is a call
    /// that goes to 6 when it returns 1.
    #[test]
    fn a_question_goes_where_its_answer_says() {
        let mut flow = sample();
        assert_eq!(flow.case(1, EventKind::YES).unwrap(), 2);
        assert_eq!(flow.case(1, EventKind::NO).unwrap(), 5);
        assert_eq!(flow.case(5, 1).unwrap(), 6);
        assert!(flow.case(5, 0).is_err(), "no such answer");
        assert!(flow.case(0, 0).is_err(), "an action asks nothing");
        assert_eq!(
            flow.case_link(1, EventKind::NO).unwrap(),
            Link::Branch(1, 1)
        );
        assert_eq!(flow.case_link(5, 1).unwrap(), Link::Branch(5, 0));
        assert!(flow.case_link(5, 0).is_err());
        assert_eq!(EventKind::answer(true), EventKind::YES);
        assert_eq!(EventKind::answer(false), EventKind::NO);

        let door = flow.actors[1].clone();
        let asked = flow.ask(&door, "IsOpen", Vec::new(), 4, 3);
        assert_eq!(flow.actors[1].queries.last().unwrap(), "IsOpen");
        assert_eq!(flow.events[asked as usize].kind.cases(), [(0, 4), (1, 3)]);
        flow.reroute(asked, EventKind::NO, 6).unwrap();
        assert_eq!(flow.events[asked as usize].kind.cases(), [(0, 4), (1, 6)]);
        assert!(flow.reroute(asked, 2, 6).is_err(), "no such answer");
    }

    #[test]
    fn an_entry_point_is_found_by_its_name() {
        let mut flow = sample();
        let name = flow.entry_points[0].name.clone();
        assert_eq!(flow.entry(&name), Some(&flow.entry_points[0]));
        assert_eq!(flow.start(&name).unwrap(), 0);
        flow.set_start(&name, Some(2)).unwrap();
        assert_eq!(flow.start(&name).unwrap(), 2);
        flow.set_start(&name, None).unwrap();
        let runs_nothing = flow.start(&name).unwrap_err().to_string();
        assert!(runs_nothing.contains("runs nothing"), "{runs_nothing}");

        assert_eq!(flow.entry("FakeEntry"), None);
        assert!(flow.start("FakeEntry").is_err());
        assert!(flow.set_start("FakeEntry", Some(2)).is_err());
        flow.add_entry("FakeEntry", 3).unwrap();
        assert_eq!(flow.start("FakeEntry").unwrap(), 3);
        assert!(flow.add_entry("FakeEntry", 4).is_err(), "it has one");
        assert_eq!(flow.start("FakeEntry").unwrap(), 3);
    }

    #[test]
    fn a_settled_question_is_never_asked() {
        let mut flow = sample();
        flow.settle(1, EventKind::NO).unwrap();
        assert_eq!(flow.next(0), Some(5));
        assert!(flow.links_to(1).is_empty());
        assert!(flow.settle(5, 0).is_err(), "no such answer");
    }

    /// Event 0 of the sample goes on to 1, which asks and branches.
    #[test]
    fn only_an_event_that_goes_on_has_a_next() {
        let mut flow = sample();
        assert_eq!(flow.next(0), Some(1));
        assert_eq!(flow.next(1), None);
        flow.events[0].kind.set_next(None);
        assert_eq!(flow.next(0), None);
        let asks = flow.events[1].kind.clone();
        flow.events[1].kind.set_next(Some(0));
        assert_eq!(flow.events[1].kind, asks);
        let copy = flow.copy(0, Some(1));
        assert_eq!(flow.next(copy), Some(1));
        assert_eq!(flow.next(0), None, "the copied event stays as it is");
    }

    #[test]
    fn link_all_moves_every_caller() {
        let mut flow = sample();
        let end = flow.push(EventKind::Join { next: None });
        let callers = flow.links_to(1);
        assert!(!callers.is_empty());
        flow.link_all(callers.clone(), Some(end)).unwrap();
        assert_eq!(flow.links_to(end), callers);
        assert!(flow.links_to(1).is_empty());
    }

    #[test]
    fn link_refuses_a_link_its_event_lacks() {
        let mut flow = sample();
        assert!(flow.link(Link::Next(1), Some(0)).is_err());
        assert!(flow.link(Link::Branch(1, 2), Some(0)).is_err());
        assert!(flow.link(Link::Branch(1, 0), None).is_err());
        assert!(flow.link(Link::Join(2), Some(0)).is_err());
        flow.link(Link::Next(0), None).unwrap();
        assert!(flow.links_to(1).is_empty());
    }

    #[test]
    fn link_refuses_a_missing_event() {
        let mut flow = sample();
        assert!(flow.link(Link::Entry(0), Some(99)).is_err());
        assert!(flow.link(Link::Next(0), Some(7)).is_err());
        assert!(flow.link(Link::Branch(1, 0), Some(7)).is_err());
        assert_eq!(flow, sample());
    }
}
