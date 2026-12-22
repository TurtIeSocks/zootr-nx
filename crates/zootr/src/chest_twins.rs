//! A chest that changes size keeps its get event, and some get events open
//! one size of chest whatever the chest is. Mido's chests' event runs the
//! small chest flow (it sets a Navi flag first), and scenes (Dampe's race,
//! the Ice Arrow and Silver Gauntlets chests) go to the big or small
//! chest's event by their own reckoning. A chest of the other size stood
//! shut through the get and opened after it. Each such event gets a twin
//! for every size it opens wrong, and a resized chest names its size's:
//!
//! - Mido's lives in the other chest flow: the same setters, then that
//!   flow's own get.
//! - A scene's is a copy of its entry with every chest event and chest
//!   flow it runs swapped for the size's. Calls into the flow's other
//!   entries stay calls, and aren't swapped.
//!   An event it transitions to that has twins of its own (Jabu's compass
//!   chat, which Ruto's scene hands to) is pointed at its twin for the size.
//!
//! A twin first sets its base's played flag, which the game sets only for
//! the event that ran, and Dampe's race reads.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{Byml, EventKind, Flowchart, Link, Params, Value};
use ounce_romfs::Romfs;

use crate::checks::{self, DYNAMIC, GYAML, Size, str_field};
use crate::chest_levels;
use crate::cutscenes::played_flag;
use crate::flows::{self, Model, Rewrites};
use crate::known::{field, flow};
use crate::rsdb::{self, Events, Runs};

/// What a chest of one size runs when its placement names no event.
#[derive(Clone, Debug, PartialEq)]
struct Opening {
    event: String,
    flow: String,
    entry: String,
    /// How a scene opens it when not by a transition to `event`: the call
    /// `entry` makes into its get, by entry and params.
    call: Option<(String, Params)>,
}

/// The call `entry` of chest flow `f` makes into its get, `Success_`.
fn get_call(f: &Flowchart, entry: &str) -> Result<(String, Params)> {
    let call = (runs_of(f, entry)?.into_iter()).find_map(|e| match &f.events[e as usize].kind {
        EventKind::SubFlow {
            entry_point,
            params,
            ..
        } if *entry_point == **flow::SUCCESS_ => Some((entry_point.clone(), params.clone())),
        _ => None,
    });
    call.with_context(|| format!("{entry} never calls {}", flow::SUCCESS_.get()))
}

/// Each size's [`Opening`], in [`Size::ALL`] order.
type Openings = [Opening; 3];

fn openings(romfs: &Romfs, runs: &BTreeMap<String, Runs>) -> Result<Openings> {
    let mut defaults = HashMap::new();
    let mut opening = |size: Size| -> Result<Opening> {
        let chest = checks::plain(size);
        let event = chest_levels::default(romfs, chest, &mut defaults)?;
        let event = event.with_context(|| format!("{} names no get event", chest.get()))?;
        let Some((flow, Some(entry))) = runs.get(&event) else {
            bail!("{event} runs no entry");
        };
        // No scene transitions to the small chest's event: it's an in-game
        // event, and one started from a scene ends at once. Scenes call
        // into its flow instead (the Hyrule Field note chest).
        let call = match size {
            Size::Small => Some(get_call(&flows::timeline(romfs, flow)?, entry)?),
            Size::Big | Size::Boss => None,
        };
        let (flow, entry) = (flow.clone(), entry.clone());
        Ok(Opening {
            event,
            flow,
            entry,
            call,
        })
    };
    Ok([
        opening(Size::Small)?,
        opening(Size::Big)?,
        opening(Size::Boss)?,
    ])
}

/// What a twin for `size` adds to its base's entry, and to each entry it
/// calls that a twin copies too.
fn suffix(size: Size) -> String {
    format!("_Zootr_{size:?}")
}

/// How a twin is built.
#[derive(Clone, Debug)]
enum Kind {
    /// In its size's chest flow: these setters, then that flow's get.
    Moved(Vec<Model>),
    /// A copy of its base's entry, every chest event and flow swapped.
    Pointed,
}

#[derive(Debug)]
struct Twin {
    /// The event it stands in for, and the flow and entry that event runs.
    base: String,
    base_flow: String,
    base_entry: String,
    /// The sizes that run it, the first naming it.
    sizes: Vec<Size>,
    /// What those sizes open with.
    opening: Opening,
    kind: Kind,
    /// The twins of the scenes it goes to, the events it lists as children.
    scenes: Vec<String>,
}

impl Twin {
    /// Its event, and the entry it runs.
    fn name(&self) -> String {
        format!("{}{}", self.base_entry, suffix(self.sizes[0]))
    }

    /// The flow it lives in.
    fn flow(&self) -> &str {
        match self.kind {
            Kind::Moved(_) => &self.opening.flow,
            Kind::Pointed => &self.base_flow,
        }
    }
}

/// The twins of every chest get event that opens one size of chest.
pub struct Twins {
    openings: Openings,
    twins: Vec<Twin>,
}

impl Twins {
    pub fn load(romfs: &Romfs) -> Result<Self> {
        let runs = rsdb::events(romfs)?;
        let openings = openings(romfs, &runs)?;
        let named: BTreeSet<String> = (checks::scan(romfs)?.into_iter())
            .filter(|c| checks::size_of(&c.holder).is_some())
            .filter_map(|c| c.get_event)
            .collect();
        let mut twins = Self {
            openings,
            twins: Vec::new(),
        };
        let mut seen = BTreeSet::new();
        for base in named {
            twins.add(romfs, &runs, &base, &mut seen)?;
        }
        Ok(twins)
    }

    /// The twins `base` needs, after those of the scenes it goes to, which
    /// say which sizes they open.
    fn add(
        &mut self,
        romfs: &Romfs,
        runs: &BTreeMap<String, Runs>,
        base: &str,
        seen: &mut BTreeSet<String>,
    ) -> Result<()> {
        let Some((flow, Some(entry))) = runs.get(base) else {
            return Ok(());
        };
        // A chest's own get event, named outright: a chest of another size
        // names its own instead.
        if !seen.insert(base.to_owned())
            || (self.openings.iter()).any(|o| o.flow == *flow && o.entry == *entry)
        {
            return Ok(());
        }
        let Some(f) = flows::load(romfs, flow)? else {
            return Ok(());
        };
        // An event in a chest flow opens that flow's chest.
        let in_chest_flow = self.openings.iter().any(|o| o.flow == *flow);
        if !in_chest_flow {
            for to in transitions(&f, &walk(&f, entry)?) {
                self.add(romfs, runs, &to, seen)?;
            }
        }
        let twins = twins_of(&f, self, in_chest_flow, base, flow, entry)?;
        self.twins.extend(twins);
        Ok(())
    }

    /// What each twin runs, as [`rsdb::events`] lists it.
    pub fn runs(&self) -> impl Iterator<Item = (String, Runs)> + '_ {
        self.twins.iter().map(|t| {
            let name = t.name();
            (name.clone(), (t.flow().to_owned(), Some(name)))
        })
    }

    /// Add each twin that lives in a chest flow. Before the chest levels,
    /// which copy these too.
    pub fn write_moved(&self, romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
        self.write(romfs, rewrites, |k| matches!(k, Kind::Moved(_)))
    }

    /// Add each twin that copies a scene. Last, so it copies every other
    /// rewrite of its scene.
    pub fn write_pointed(&self, romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
        self.write(romfs, rewrites, |k| matches!(k, Kind::Pointed))
    }

    fn write(&self, romfs: &Romfs, rewrites: &mut Rewrites, of: fn(&Kind) -> bool) -> Result<()> {
        let mut setter = None;
        for twin in self.twins.iter().filter(|t| of(&t.kind)) {
            let model = match &setter {
                Some(m) => m,
                None => setter.insert(chest_levels::setter(romfs)?),
            };
            let played = played(model, &twin.base)?;
            let opening = &twin.opening;
            if matches!(twin.kind, Kind::Pointed) {
                let flows = (self.openings.iter()).map(|o| o.flow.as_str());
                for to in BTreeSet::from_iter(flows) {
                    let entries = flows::timeline(romfs, to)?.entry_points;
                    ensure!(
                        entries.iter().any(|e| e.name == opening.entry),
                        "{to} lacks {}",
                        opening.entry
                    );
                }
            }
            flows::edit(romfs, rewrites, twin.flow(), |f| {
                let mut setters = vec![played];
                match &twin.kind {
                    Kind::Moved(own) => {
                        flows::copy_entry(f, &opening.entry, &twin.name())?;
                        setters.extend(own.iter().cloned());
                    }
                    Kind::Pointed => {
                        let copied = flows::copy_entry(f, &twin.base_entry, &twin.name())?;
                        let copies = copied.into_values().collect();
                        point(f, self, &copies, opening, &suffix(twin.sizes[0]))?;
                    }
                }
                prepend(f, &twin.name(), &setters)
            })
            .with_context(|| format!("{}'s twin", twin.base))?;
        }
        Ok(())
    }

    /// Add each twin's event rows: like its size's own get event's when it
    /// lives in a chest flow, else like its base's, binding what its
    /// opening needs: the chest flow it calls and that flow's own, or the
    /// chest event it goes to.
    pub fn events(&self, events: &mut Events) -> Result<()> {
        for twin in &self.twins {
            let o = &twin.opening;
            match (&twin.kind, &o.call) {
                (Kind::Moved(_), _) => events.copy(&twin.name(), &o.event)?,
                (Kind::Pointed, Some(_)) => {
                    let mut flows = events.sub_flows(&o.event)?;
                    flows.push(o.flow.clone());
                    events.copy_binding(&twin.name(), &twin.base, &flows, &twin.scenes)?;
                }
                (Kind::Pointed, None) => {
                    let mut children = vec![o.event.clone()];
                    children.extend(twin.scenes.iter().cloned());
                    events.copy_binding(&twin.name(), &twin.base, &[], &children)?;
                }
            }
        }
        Ok(())
    }

    /// Name, as the get event of each chest in `root`, what its size runs
    /// in place of the event it names: that event's twin for its size, or
    /// its size's own get event for another size's. Run after resizing.
    /// Returns how many were named.
    pub fn name(&self, root: &mut Byml) -> Result<usize> {
        let mut named = 0;
        for actor in checks::actors_mut(root)? {
            let Some(size) = str_field(actor, GYAML).and_then(checks::size_of) else {
                continue;
            };
            let Some(dynamic) = actor.as_mut_map()?.get_mut(DYNAMIC) else {
                continue;
            };
            let Some(event) = str_field(dynamic, field::GET_EVENT_NAME) else {
                continue;
            };
            let own = &self.openings[size as usize].event;
            let twin = (self.twins.iter()).find(|t| t.base == event && t.sizes.contains(&size));
            let runs = match twin {
                Some(t) => t.name(),
                None if event != own && self.openings.iter().any(|o| o.event == event) => {
                    own.clone()
                }
                None => continue,
            };
            let runs = Byml::String(runs.into());
            (dynamic.as_mut_map()?).insert(field::GET_EVENT_NAME.get().into(), runs);
            named += 1;
        }
        Ok(named)
    }
}

/// The twins `base`, running `entry` of flow `f` (named `flow`), needs.
/// `in_chest_flow` when `flow` is a chest's own.
fn twins_of(
    f: &Flowchart,
    known: &Twins,
    in_chest_flow: bool,
    base: &str,
    flow: &str,
    entry: &str,
) -> Result<Vec<Twin>> {
    let (kind, refs) = match in_chest_flow {
        true => (
            Kind::Moved(setters(f, entry)?),
            vec![Ref::Flow(flow.to_owned())],
        ),
        false => (Kind::Pointed, refs(f, known, entry)?),
    };
    let mut twins: Vec<Twin> = Vec::new();
    for size in Size::ALL {
        let opening = &known.openings[size as usize];
        if refs.iter().all(|r| r.opens(opening, &known.twins)) {
            continue;
        }
        match twins.iter_mut().find(|t| t.opening == *opening) {
            Some(t) => t.sizes.push(size),
            None => {
                let mut scenes: Vec<String> = (refs.iter())
                    .filter_map(|r| known.scene_twin(r, opening))
                    .map(Twin::name)
                    .collect();
                scenes.sort();
                scenes.dedup();
                twins.push(Twin {
                    base: base.to_owned(),
                    base_flow: flow.to_owned(),
                    base_entry: entry.to_owned(),
                    sizes: vec![size],
                    opening: opening.clone(),
                    kind: kind.clone(),
                    scenes,
                })
            }
        }
    }
    Ok(twins)
}

/// A chest event, chest flow or scene an event runs.
#[derive(Debug, PartialEq)]
enum Ref {
    Event(String),
    Flow(String),
    /// An event with twins of its own, which says which sizes it opens, or
    /// one of those twins.
    Scene(String),
}

impl Ref {
    /// Whether it opens a chest the way `opening` does, given every twin
    /// built so far.
    fn opens(&self, opening: &Opening, twins: &[Twin]) -> bool {
        match self {
            Ref::Event(e) => opening.call.is_none() && *e == opening.event,
            Ref::Flow(f) => *f == opening.flow,
            Ref::Scene(to) => match twins.iter().find(|t| t.name() == *to) {
                Some(twin) => twin.opening == *opening,
                None => !twins.iter().any(|t| t.base == *to && t.opening == *opening),
            },
        }
    }
}

impl Twins {
    /// The twin of the scene `r` goes to that opens `opening`, if it does.
    fn scene_twin(&self, r: &Ref, opening: &Opening) -> Option<&Twin> {
        let Ref::Scene(to) = r else { return None };
        (self.twins.iter()).find(|t| t.base == *to && t.opening == *opening)
    }
}

/// The event `kind` transitions to, when it does.
fn transition<'a>(f: &Flowchart, kind: &'a EventKind) -> Option<&'a str> {
    match kind {
        EventKind::Action {
            actor,
            action,
            params,
            ..
        } if f.actor_of(*actor).actions[*action as usize] == **flow::EVENT_TRANSITION => {
            flows::param(params, flow::EVENT_NAME)
        }
        _ => None,
    }
}

/// Each chest event, chest flow and scene `events` of `f` run, by event.
fn refs_in(f: &Flowchart, known: &Twins, events: &BTreeSet<u16>) -> Vec<(u16, Ref)> {
    let chest_event = |e: &str| known.openings.iter().any(|o| o.event == e);
    let chest_flow = |n: &str| known.openings.iter().any(|o| o.flow == n);
    let scene = |e: &str| known.twins.iter().any(|t| t.base == e || t.name() == e);
    let mut out = Vec::new();
    for &e in events {
        let kind = &f.events[e as usize].kind;
        match (transition(f, kind), kind) {
            (Some(to), _) if chest_event(to) => out.push((e, Ref::Event(to.to_owned()))),
            (Some(to), _) if scene(to) => out.push((e, Ref::Scene(to.to_owned()))),
            (
                _,
                EventKind::SubFlow { flowchart, .. } | EventKind::SubFlowSwitch { flowchart, .. },
            ) if chest_flow(flowchart) => out.push((e, Ref::Flow(flowchart.clone()))),
            _ => {}
        }
    }
    out
}

/// The events `entry` of `f` runs itself.
fn runs_of(f: &Flowchart, entry: &str) -> Result<BTreeSet<u16>> {
    let at = f.entry_points.iter().find(|e| e.name == entry);
    let main = at.with_context(|| format!("no entry {entry}"))?.main;
    Ok(flows::runs_itself(f, main))
}

/// Each of `f`'s own entries `events` call, by event.
fn calls_in(f: &Flowchart, events: &BTreeSet<u16>) -> Vec<(u16, String)> {
    let call = |e: &u16| match &f.events[*e as usize].kind {
        EventKind::SubFlow {
            flowchart,
            entry_point,
            ..
        }
        | EventKind::SubFlowSwitch {
            flowchart,
            entry_point,
            ..
        } if flowchart.is_empty() => Some((*e, entry_point.clone())),
        _ => None,
    };
    events.iter().filter_map(call).collect()
}

/// Every event `entry` of `f` runs, the flow's own entries it calls
/// included.
fn walk(f: &Flowchart, entry: &str) -> Result<BTreeSet<u16>> {
    let (mut seen, mut todo, mut out) = (BTreeSet::new(), vec![entry.to_owned()], BTreeSet::new());
    while let Some(entry) = todo.pop() {
        if !seen.insert(entry.clone()) {
            continue;
        }
        let events = runs_of(f, &entry)?;
        todo.extend(calls_in(f, &events).into_iter().map(|(_, c)| c));
        out.extend(events);
    }
    Ok(out)
}

/// What [`refs_in`] finds in what `entry` of `f` runs.
fn refs(f: &Flowchart, known: &Twins, entry: &str) -> Result<Vec<Ref>> {
    let events = walk(f, entry)?;
    Ok(refs_in(f, known, &events)
        .into_iter()
        .map(|(_, r)| r)
        .collect())
}

/// The events `events` of `f` transition to.
fn transitions(f: &Flowchart, events: &BTreeSet<u16>) -> BTreeSet<String> {
    let to = |e: &u16| transition(f, &f.events[*e as usize].kind).map(str::to_owned);
    events.iter().filter_map(to).collect()
}

/// Swap each chest event and chest flow `events` of `f` run for
/// `opening`'s, and point each call into an entry that opens another size
/// at that entry's twin (named with `suffix`), made the same way.
fn point(
    f: &mut Flowchart,
    known: &Twins,
    events: &BTreeSet<u16>,
    opening: &Opening,
    suffix: &str,
) -> Result<()> {
    for (e, r) in refs_in(f, known, events) {
        match (&mut f.events[e as usize].kind, r) {
            (kind @ EventKind::Action { .. }, Ref::Event(_)) if opening.call.is_some() => {
                let EventKind::Action { next, .. } = *kind else {
                    unreachable!()
                };
                let (entry_point, params) = opening.call.clone().unwrap();
                *kind = EventKind::SubFlow {
                    next,
                    params,
                    flowchart: opening.flow.clone(),
                    entry_point,
                };
            }
            (EventKind::Action { params, .. }, Ref::Event(_)) => {
                flows::set(params, flow::EVENT_NAME, flows::string(&opening.event))?;
            }
            // A scene that opens this size already keeps its own event.
            (EventKind::Action { params, .. }, r @ Ref::Scene(_)) => {
                if let Some(twin) = known.scene_twin(&r, opening) {
                    flows::set(params, flow::EVENT_NAME, flows::string(&twin.name()))?;
                }
            }
            (
                EventKind::SubFlow { flowchart, .. } | EventKind::SubFlowSwitch { flowchart, .. },
                Ref::Flow(_),
            ) => *flowchart = opening.flow.clone(),
            _ => unreachable!("refs_in pairs each ref with its kind"),
        }
    }
    for (e, callee) in calls_in(f, events) {
        if (refs(f, known, &callee)?.iter()).all(|r| r.opens(opening, &known.twins)) {
            continue;
        }
        let twin = format!("{callee}{suffix}");
        if !f.entry_points.iter().any(|ep| ep.name == twin) {
            let copied = flows::copy_entry(f, &callee, &twin)?;
            point(f, known, &copied.into_values().collect(), opening, suffix)?;
        }
        match &mut f.events[e as usize].kind {
            EventKind::SubFlow { entry_point, .. }
            | EventKind::SubFlowSwitch { entry_point, .. } => *entry_point = twin,
            _ => unreachable!("calls_in finds calls"),
        }
    }
    Ok(())
}

/// `setter` setting `base`'s played flag.
fn played(setter: &Model, base: &str) -> Result<Model> {
    let mut played = setter.clone();
    flows::set(
        &mut played.params,
        flows::GAME_DATA,
        flows::string(&played_flag(base)),
    )?;
    flows::set(&mut played.params, field::VALUE, Value::Bool(vec![true]))?;
    Ok(played)
}

/// The setters chest flow `f`'s `entry` runs before its call to
/// `Success_`.
fn setters(f: &Flowchart, entry: &str) -> Result<Vec<Model>> {
    let at = f.entry_points.iter().find(|e| e.name == entry);
    let mut next = at.with_context(|| format!("no entry {entry}"))?.main;
    let mut setters = Vec::new();
    while let Some(e) = next {
        match &f.events[e as usize].kind {
            EventKind::Action { next: n, .. } => {
                setters.push(flows::model(f, flows::SET_BOOL, e)?);
                next = *n;
            }
            EventKind::SubFlow { entry_point, .. } if *entry_point == **flow::SUCCESS_ => {
                return Ok(setters);
            }
            _ => bail!("{entry} runs event {e} before its get, not a setter"),
        }
    }
    bail!("{entry} never calls {}", flow::SUCCESS_.get())
}

/// Run `setters` first in `f`'s entry `name`.
fn prepend(f: &mut Flowchart, name: &str, setters: &[Model]) -> Result<()> {
    let at = f.entry_points.iter().position(|e| e.name == name);
    let at = at.with_context(|| format!("no entry {name}"))?;
    for setter in setters.iter().rev() {
        let (actor, action) = f.action(&setter.actor, setter.name);
        let next = f.entry_points[at].main;
        let set = f.push(EventKind::Action {
            next,
            actor,
            action,
            params: setter.params.clone(),
        });
        f.link(Link::Entry(at), Some(set))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::{actor, flag, item};

    fn twins(romfs: &Romfs) -> Twins {
        Twins::load(romfs).unwrap()
    }

    fn of<'a>(twins: &'a Twins, base: &str) -> Vec<&'a Twin> {
        twins.twins.iter().filter(|t| t.base == base).collect()
    }

    /// Mido's event, the one a chest flow runs besides its own get.
    fn mido(twins: &Twins) -> &Twin {
        let moved = twins
            .twins
            .iter()
            .filter(|t| matches!(t.kind, Kind::Moved(_)));
        let moved: Vec<&Twin> = moved.collect();
        assert_eq!(moved.len(), 1, "{moved:?}");
        moved[0]
    }

    #[test]
    fn small_and_big_chests_open_by_their_own_flows() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let twins = twins(&romfs);
        let [small, big, _] = &twins.openings;
        assert_eq!(small.flow, flow::SY_TREASUREBOX_SMALL.get());
        assert_eq!(big.flow, flow::SY_TREASUREBOX.get());
        assert_eq!(small.entry, flow::SUCCESS.get());
        assert_eq!(big.entry, flow::SUCCESS.get());
    }

    #[test]
    fn mido_s_event_has_a_twin_in_the_big_chest_flow() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let twins = twins(&romfs);
        let mido = mido(&twins);
        assert_eq!(mido.base_flow, flow::SY_TREASUREBOX_SMALL.get());
        assert!(mido.sizes.contains(&Size::Big), "{mido:?}");
        assert_eq!(mido.flow(), flow::SY_TREASUREBOX.get());
        assert!(mido.name().starts_with(flow::SUCCESS_.get()));
    }

    #[test]
    fn dampe_s_race_has_a_twin_for_each_size() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let twins = twins(&romfs);
        let dampe = of(&twins, flag::MINI_GAME_DAMPE_RACE_OPEN_GOAL_T_BOX);
        let sizes: Vec<Size> = dampe.iter().flat_map(|t| t.sizes.clone()).collect();
        assert!(
            sizes.contains(&Size::Small) && sizes.contains(&Size::Big),
            "{dampe:?}"
        );
        assert!(dampe.iter().all(|t| matches!(t.kind, Kind::Pointed)));
    }

    /// The setters `entry` of `f` runs first, by what they set.
    fn sets(f: &Flowchart, entry: &str) -> Vec<String> {
        let at = f.entry_points.iter().find(|e| e.name == entry).unwrap();
        let (mut next, mut out) = (at.main, Vec::new());
        while let Some(e) = next {
            let EventKind::Action {
                next: n, params, ..
            } = &f.events[e as usize].kind
            else {
                break;
            };
            match flows::param(params, flows::GAME_DATA) {
                Some(name) => out.push(name.to_owned()),
                None => break,
            }
            next = *n;
        }
        out
    }

    #[test]
    fn a_twin_sets_its_base_s_flags_then_opens_its_size() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let twins = twins(&romfs);
        let mut rewrites = Rewrites::default();
        twins.write_moved(&romfs, &mut rewrites).unwrap();
        twins.write_pointed(&romfs, &mut rewrites).unwrap();
        for twin in &twins.twins {
            let f = flows::current(&romfs, &rewrites, twin.flow()).unwrap();
            let name = twin.name();
            let set = sets(&f, &name);
            assert_eq!(set.first(), Some(&played_flag(&twin.base)), "{name}");
            match &twin.kind {
                Kind::Moved(own) => {
                    assert_eq!(set.len(), 1 + own.len(), "{name}");
                    let ran = flows::reachable(&f, &name).unwrap();
                    let gets = ran.iter().any(|&e| {
                        matches!(&f.events[e as usize].kind,
                            EventKind::SubFlow { entry_point, .. } if *entry_point == **flow::SUCCESS_)
                    });
                    assert!(gets, "{name} never gets");
                }
                Kind::Pointed => {
                    let refs = refs(&f, &twins, &name).unwrap();
                    assert!(!refs.is_empty(), "{name}");
                    assert!(
                        refs.iter().all(|r| r.opens(&twin.opening, &twins.twins)),
                        "{name}: {refs:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn each_twin_has_its_event_rows() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let twins = twins(&romfs);
        let mut events = Events::load(&romfs).unwrap();
        twins.events(&mut events).unwrap();
        let rows = events.runs();
        for (name, runs) in twins.runs() {
            assert_eq!(rows.get(&name), Some(&runs), "{name}");
        }
        // A twin calling a chest flow binds it, and what that flow calls.
        for twin in twins.twins.iter().filter(|t| t.opening.call.is_some()) {
            let bound = events.sub_flows(&twin.name()).unwrap();
            let needs = events.sub_flows(&twin.opening.event).unwrap();
            assert!(bound.contains(&twin.opening.flow), "{}", twin.name());
            assert!(needs.iter().all(|f| bound.contains(f)), "{}", twin.name());
        }
        // Each base's played flag, which its twin sets, is a GameData Bool.
        let gd = crate::gamedata::GameData::load(&romfs).unwrap();
        for twin in &twins.twins {
            let flag = played_flag(&twin.base);
            assert_eq!(gd.table(&flag), Some("Bool"), "{flag}");
        }
    }

    /// A placed chest of `gyaml` running `event`.
    fn chest(gyaml: &str, event: &str) -> Byml {
        let dynamic = Byml::from_iter([
            (checks::DROP_ACTOR.get(), Byml::from(item::HOOKSHOT.get())),
            (field::GET_EVENT_NAME.get(), Byml::from(event)),
        ]);
        Byml::from_iter([(GYAML, gyaml.into()), (DYNAMIC, dynamic)])
    }

    #[test]
    fn a_resized_chest_names_its_size_s_twin_or_own_event() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let twins = twins(&romfs);
        let mido = mido(&twins);
        let dampe = flag::MINI_GAME_DAMPE_RACE_OPEN_GOAL_T_BOX.get();
        let small_dampe = (of(&twins, dampe).into_iter())
            .find(|t| t.sizes.contains(&Size::Small))
            .unwrap();
        let [small, big, _] = &twins.openings;
        let mut root = Byml::from_iter([(
            "Actors",
            Byml::from(vec![
                chest(actor::OBJ_T_BOX_A_01, &mido.base),
                chest(actor::OBJ_T_BOX_A_02, &mido.base),
                chest(actor::OBJ_T_BOX_A_01_NO_BAKE, dampe),
                chest(actor::OBJ_T_BOX_A_02, &small.event),
                chest(actor::OBJ_T_BOX_A_02, "FakeScene_Open"),
            ]),
        )]);
        assert_eq!(twins.name(&mut root).unwrap(), 3);
        let actors = checks::actors_mut(&mut root).unwrap();
        let named: Vec<&str> = (actors.iter())
            .map(|a| str_field(&a.as_map().unwrap()[DYNAMIC], field::GET_EVENT_NAME).unwrap())
            .collect();
        let (grown, shrunk) = (mido.name(), small_dampe.name());
        let expected = [
            mido.base.as_str(),
            &grown,
            &shrunk,
            &big.event,
            "FakeScene_Open",
        ];
        assert_eq!(named, expected);
    }

    /// Each opening `event` ends up at, following the events it
    /// transitions to through `rows` and the flows as `rewrites` has them.
    fn opened(
        romfs: &Romfs,
        rewrites: &Rewrites,
        rows: &BTreeMap<String, Runs>,
        openings: &Openings,
        event: &str,
        seen: &mut BTreeSet<String>,
    ) -> Vec<Opening> {
        let at = |pick: &dyn Fn(&Opening) -> bool| openings.iter().find(|o| pick(o)).cloned();
        let mut out = Vec::new();
        if !seen.insert(event.to_owned()) {
            return out;
        }
        let Some((flow, Some(entry))) = rows.get(event) else {
            return out;
        };
        // A chest flow's own entry opens its chest.
        if let Some(o) = at(&|o| o.flow == *flow) {
            return vec![o];
        }
        let Ok(Some(_)) = flows::load(romfs, flow) else {
            return out;
        };
        let f = flows::current(romfs, rewrites, flow).unwrap();
        for e in flows::reachable(&f, entry).unwrap() {
            let kind = &f.events[e as usize].kind;
            if let Some(to) = transition(&f, kind) {
                match at(&|o| o.call.is_none() && o.event == to) {
                    Some(o) => out.push(o),
                    None => out.extend(opened(romfs, rewrites, rows, openings, to, seen)),
                }
            }
            if let EventKind::SubFlow { flowchart, .. }
            | EventKind::SubFlowSwitch { flowchart, .. } = kind
            {
                out.extend(at(&|o| o.flow == *flowchart));
            }
        }
        out
    }

    /// Every get event a chest names, on each size of chest: its chain of
    /// events, through scenes and chats, ends at that size's chest only.
    #[test]
    fn a_chest_of_any_size_ends_its_get_event_at_its_own_opening() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let twins = twins(&romfs);
        let mut rewrites = Rewrites::default();
        twins.write_moved(&romfs, &mut rewrites).unwrap();
        twins.write_pointed(&romfs, &mut rewrites).unwrap();
        let mut events = Events::load(&romfs).unwrap();
        twins.events(&mut events).unwrap();
        let rows = events.runs();
        let named: BTreeSet<String> = (checks::scan(&romfs).unwrap().into_iter())
            .filter(|c| checks::size_of(&c.holder).is_some())
            .filter_map(|c| c.get_event)
            .collect();
        assert!(!named.is_empty());
        for base in named {
            for size in Size::ALL {
                let mut root = Byml::from_iter([(
                    "Actors",
                    Byml::from(vec![chest(checks::plain(size).get(), &base)]),
                )]);
                twins.name(&mut root).unwrap();
                let actors = checks::actors_mut(&mut root).unwrap();
                let runs = str_field(&actors[0].as_map().unwrap()[DYNAMIC], field::GET_EVENT_NAME)
                    .unwrap()
                    .to_owned();
                let ends = opened(
                    &romfs,
                    &rewrites,
                    &rows,
                    &twins.openings,
                    &runs,
                    &mut BTreeSet::new(),
                );
                let own = &twins.openings[size as usize];
                assert!(
                    ends.iter().all(|o| o == own),
                    "{base} on a {size:?} chest runs {runs}, which opens {ends:?}, not {own:?}"
                );
            }
        }
    }

    #[test]
    fn jabu_s_compass_scene_has_twins_that_go_to_its_chat_s_twin() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let twins = twins(&romfs);
        let ruto = of(
            &twins,
            flag::INSIDE_JABU_JABU_BELLY_TREASURE_BOX_WITH_RUTO12.get(),
        );
        let chat = of(&twins, flag::INSIDE_JABU_JABU_BELLY_GET_COMPASS.get());
        assert!(!ruto.is_empty() && !chat.is_empty(), "{ruto:?} {chat:?}");
        let small = (ruto.iter())
            .find(|t| t.sizes.contains(&Size::Small))
            .unwrap();
        let chat_small = (chat.iter())
            .find(|t| t.sizes.contains(&Size::Small))
            .unwrap();
        assert_eq!(small.scenes, [chat_small.name()]);
    }
}
