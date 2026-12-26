//! Cutting story scenes. A scene whose effects can all be copied out is never
//! played: its caller's transition to it becomes the set of its played flag,
//! then the scene's own lasting effects, in the scene's order. A grant isn't
//! copied, `gifts` grants it right after the flag. See
//! `docs/research/cutscenes.md`.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use ounce_formats::{Actor, EventKind, Flowchart, Link, Params, Value};

use crate::cutscenes::{self, Cutscene, TRANSITION};
use crate::events::Flows;
use crate::events::{PLAYER_WARP, lasting, scene_rest};
use crate::flows::{self, ACTOR, GRANT, param};
use crate::gamedata::got_item;
use crate::known::{EntryName, FlowName, ItemName, entry, field, scene};
use crate::{arrivals, fountain, gifts};

/// A scene's entry point, which every call into its sub-flows comes from.
const ENTRY: &EntryName = entry::ENTRY_POINT0;
/// Actions copied into a caller as they are. Putting away an item Link
/// holds up is one: the caller held it up before the scene (Talon's wake
/// takes the cucco), and without it the item stays over him.
const COPIED: [&EntryName; 8] = [
    entry::EVENT_DELETE_SHOW_ITEM,
    entry::EVENT_TRIGGER_SET_GAME_DATA_BOOL,
    entry::EVENT_TRIGGER_SET_GAME_DATA_STRING64,
    entry::EVENT_TRIGGER_COPY_GAME_DATA_STRING64,
    entry::EVENT_TRIGGER_SET_GAME_DATA_INT,
    entry::EVENT_TRIGGER_ADD_OR_SUB_GAME_DATA_INT,
    entry::EVENT_EXECUTE_PROGRESS_CHALLENGE_STEP,
    entry::EVENT_TRIGGER_SET_TIME,
];
fn is_copied(action: &str) -> bool {
    COPIED.iter().any(|c| **c == *action)
}
/// Lowers the music or other sounds until [`RELEASE`] names the same group.
const DUCK: &EntryName = entry::EVENT_SOUND_REQUEST_DUCKING;
const RELEASE: &EntryName = entry::EVENT_SOUND_RELEASE_DUCKING;
/// Parts of an action's name that make or end an actor, which only the scene
/// itself reaches.
const ACTOR_STATE: [&str; 5] = ["Death", "Appear", "Spawn", "Generate", "Pause"];
/// Sets up a "You got" window, which a cut has no use for.
const WINDOW: &EntryName = entry::EVENT_TRIGGER_SET_FOR_GET_WINDOW;
/// The song lesson, which a grant in the scene's place makes pointless.
const LESSON: &FlowName = scene::SY_OCARINA;
/// What a switch on Link's pick from a menu asks. The others read the game's
/// state, and the effects past them are copied whichever way they went.
pub(crate) const CHOICE: &str = "Choice";

const EXIT: &str =
    "an exit whose warp may be what puts Link where the banc change after it sends him";
const MOVIE: &str = "in a chain with a pre-rendered movie, which has to be swapped whole";
const LINK: &str = "Link started it, with a talk or a tune";
const HORSE: &str = "Epona's rides and jumps, which the timeline performs";
const MINIGAME: &str = "a minigame, which Link starts";
const BOSS: &str = "a boss fight's own scene, which carries its spawn";
const LISTENED: &str = "an actor or the map listens to it from inside";
const CLOCK: &str = "its timeline sets the clock, which a flag can't";
const CARRIES: &str = "its warps carry Link across, which no cut copies";
const FINALE: &str = "the final battle and the ending play whole";

/// Scenes the rule would cut that stay, and why. These need a judgement the
/// flows can't give: Link started them, the actor or the map listens from
/// inside, a movie covers them, or Link is carried to another map or across
/// this one.
pub(crate) const KEPT: &[(&FlowName, &str)] = &[
    (scene::DEKU_0010, EXIT),
    (scene::DESERT_COLOSSUS_0040, EXIT),
    (scene::DODONGO_CAVE_0030, EXIT),
    (scene::FIRE_TEMPLE_0030, EXIT),
    (scene::FOREST_TEMPLE_0020, EXIT),
    (scene::GRAVEYARD_0030, EXIT),
    (scene::INSIDE_JABU_JABU_0060, EXIT),
    (scene::LAKE_HRL_0020, EXIT),
    (scene::SHADOW_TEMPLE_0020, EXIT),
    (scene::SPIRIT_TEMPLE_0040, EXIT),
    (scene::WATER_TEMPLE_0040, EXIT),
    (scene::INSIDE_GANON_CASTLE_0170, MOVIE),
    (scene::KAKARIKO_0025, MOVIE),
    (scene::KOKIRI_0162, MOVIE),
    (scene::LOST_WOOD_0025, MOVIE),
    (scene::MELODY_GET_SUN_03, MOVIE),
    (scene::TIME_TEMPLE_0090, MOVIE),
    (scene::DEATH_MT_TRAIL_0040, LINK),
    (scene::GORON_0028, LINK),
    (scene::WATER_TEMPLE_0020, LINK),
    (scene::WATER_TEMPLE_0021, LINK),
    (scene::WATER_TEMPLE_0022, LINK),
    (scene::GERUDO_VALLEY_0010, HORSE),
    (scene::GERUDO_VALLEY_0020, HORSE),
    (scene::HRL_FIELD_0070, HORSE),
    (scene::HRL_FIELD_0071, HORSE),
    (scene::HRL_FIELD_0072, HORSE),
    (scene::HRL_FIELD_0073, HORSE),
    (scene::LON_LON_0020, MINIGAME),
    (scene::LON_LON_0040, MINIGAME),
    (scene::ZORA_0020, MINIGAME),
    (scene::DODONGO_CAVE_BOSS_OUT, BOSS),
    (scene::FINAL_BATTLE_0030, BOSS),
    (scene::FINAL_BATTLE_BOSS_IN, BOSS),
    (scene::GERUDO_0010, LISTENED),
    (scene::GERUDO_0023, LISTENED),
    (scene::GRAVEYARD_0010, LISTENED),
    (scene::SACRED_FOREST_0000, LISTENED),
    (scene::SHADOW_TEMPLE_0010, LISTENED),
    (scene::TIME_TEMPLE_0065, LISTENED),
    (scene::KAKARIKO_0030, CLOCK),
    (scene::KAKARIKO_0040, CLOCK),
    // The tower escape's Longshot target: the scene, not the Longshot, takes
    // Link and Zelda over the gap. Cut, Link voided out there for ever (#1389).
    (scene::INSIDE_GANON_CASTLE_0150, CARRIES),
];

/// One lasting effect of a scene, as it runs in a caller.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    Action {
        actor: Actor,
        action: String,
        params: Params,
    },
    Call {
        flowchart: String,
        entry_point: String,
        params: Params,
    },
}

impl Effect {
    /// The event of `flow` that runs it, going nowhere.
    pub(crate) fn event(&self, flow: &mut Flowchart) -> EventKind {
        match self {
            Effect::Action {
                actor,
                action,
                params,
            } => {
                let (actor, action) = flow.action(actor, action);
                EventKind::Action {
                    next: None,
                    actor,
                    action,
                    params: params.clone(),
                }
            }
            Effect::Call {
                flowchart,
                entry_point,
                params,
            } => EventKind::SubFlow {
                next: None,
                params: params.clone(),
                flowchart: flowchart.clone(),
                entry_point: entry_point.clone(),
            },
        }
    }
}

/// What cutting a scene takes: its effects, in order.
#[derive(Debug, PartialEq)]
pub struct Plan {
    pub copies: Vec<Effect>,
}

pub enum Verdict {
    Cut(Plan),
    Kept(String),
    /// Played still, with a pass of its own taking out what only shows it.
    Trimmed(&'static str),
}

/// What one event of a scene does that a cut has to deal with.
enum Fx {
    Nothing,
    Copy(Effect),
    /// A grant of a gift's item, which `gifts` makes in the caller.
    Grant,
    Block(String),
}

fn has_argument(params: &Params) -> bool {
    params.iter().any(|(_, v)| matches!(v, Value::Argument(_)))
}

/// Whether an `action` with `params` brings back sound that `flow` never
/// lowered. The caller lowered it for the scene to release, as the last
/// carpenter's cell door does, so with the scene cut it would stay low.
fn releases_callers(flow: &Flowchart, action: &str, params: &Params) -> bool {
    let group = param(params, field::DUCKING_NAME);
    let asked = |e: &EventKind| match e {
        EventKind::Action {
            actor,
            action,
            params,
            ..
        } => {
            flow.actor_of(*actor).actions[*action as usize] == *DUCK
                && param(params, field::DUCKING_NAME) == group
        }
        _ => false,
    };
    action == RELEASE && !flow.events.iter().any(|e| asked(&e.kind))
}

/// An effect no cut can copy: a lasting one past `COPIED`, an actor made
/// or ended, another scene. An actor made for the scene comes and goes with
/// it, as the Poes who take the Forest Temple's flames do, and doesn't count.
fn blocks(actor: &str, action: &str) -> bool {
    action == TRANSITION
        || (scene_rest(actor).is_none() && ACTOR_STATE.iter().any(|s| action.contains(s)))
        || (lasting(actor, action) && !is_copied(action) && action != WINDOW)
}

/// What a call into another flow does that a cut has to deal with.
fn lasts(actor: &str, action: &str) -> bool {
    blocks(actor, action) || (lasting(actor, action) && action != WINDOW) || is_copied(action)
}

/// What event `e` of `flow` does, given the `items` the scene's gifts grant.
fn effect(flow: &Flowchart, flows: &Flows, items: &[&ItemName], e: u16) -> Fx {
    match &flow.events[e as usize].kind {
        EventKind::Action {
            actor,
            action,
            params,
            ..
        } => {
            let actor = flow.actor_of(*actor);
            let action = actor.actions[*action as usize].as_str();
            let copy = || Effect::Action {
                actor: actor.clone(),
                action: action.to_owned(),
                params: params.clone(),
            };
            let name = param(params, ACTOR);
            if action.starts_with(PLAYER_WARP) {
                Fx::Nothing
            } else if actor.name == GRANT.0 && action == GRANT.1 {
                let num = flows::int(params, flows::NUM);
                match name {
                    Some(n) if items.iter().any(|i| **i == n) => Fx::Grant,
                    Some(n) if num.is_none_or(|n| n > 0) => Fx::Block(format!("grants {n}")),
                    _ if has_argument(params) => Fx::Block("takes an argument".into()),
                    _ => Fx::Copy(copy()),
                }
            } else if is_copied(action) {
                // The grant sets its own `IsGet` flag.
                let got = param(params, flows::GAME_DATA)
                    .and_then(got_item)
                    .is_some_and(|got| items.iter().any(|i| **i == got));
                if got {
                    Fx::Nothing
                } else if has_argument(params) {
                    Fx::Block(format!("{action} takes an argument"))
                } else {
                    Fx::Copy(copy())
                }
            } else if releases_callers(flow, action, params) {
                Fx::Copy(copy())
            } else if blocks(&actor.name, action) {
                Fx::Block(format!("{}.{action}", actor.name))
            } else {
                Fx::Nothing
            }
        }
        EventKind::SubFlow {
            flowchart,
            entry_point,
            params,
            ..
        } if !flows::is_local(flow, flowchart) => {
            let names = |k: &str| param(params, k).is_some_and(|n| items.iter().any(|i| **i == n));
            if [
                field::ACTOR_NAME,
                field::REVEIVE_ITEM,
                field::TAKEN_REWARD_ACTOR,
            ]
            .iter()
            .any(|k| names(k))
            {
                return Fx::Grant;
            }
            if flowchart == LESSON {
                return if items.is_empty() {
                    Fx::Block("teaches a song it doesn't grant".into())
                } else {
                    Fx::Nothing
                };
            }
            let fx = flows.effects_of_call(flowchart, entry_point, lasts);
            match fx.iter().find(|f| !is_copied(&f.action)) {
                Some(f) => Fx::Block(format!("calls {flowchart}::{entry_point}: {}", f.action)),
                None if fx.is_empty() => Fx::Nothing,
                None if has_argument(params) => Fx::Block("a call takes an argument".into()),
                None => Fx::Copy(Effect::Call {
                    flowchart: flowchart.clone(),
                    entry_point: entry_point.clone(),
                    params: params.clone(),
                }),
            }
        }
        EventKind::SubFlowSwitch {
            flowchart,
            entry_point,
            ..
        } if !flows::is_local(flow, flowchart) => {
            let fx = flows.effects_of_call(flowchart, entry_point, lasts);
            if fx.is_empty() {
                Fx::Nothing
            } else {
                Fx::Block(format!("calls {flowchart}::{entry_point}, which branches"))
            }
        }
        _ => Fx::Nothing,
    }
}

/// What a copy is, as text, for telling two apart.
fn sig(copy: &Effect) -> String {
    match copy {
        Effect::Action {
            actor,
            action,
            params,
        } => format!(
            "{}.{}.{action}({})",
            actor.name,
            actor.secondary_name,
            flows::params(params)
        ),
        Effect::Call {
            flowchart,
            entry_point,
            params,
        } => format!("{flowchart}::{entry_point}({})", flows::params(params)),
    }
}

/// The events `starts` run, each before all it goes on to: a fork's branches
/// before its join, and what a call into the flow runs before what follows it.
fn run_order(flow: &Flowchart, starts: &[Option<u16>]) -> Vec<u16> {
    fn visit(flow: &Flowchart, e: u16, seen: &mut BTreeSet<u16>, done: &mut Vec<u16>) {
        if !seen.insert(e) {
            return;
        }
        let kind = &flow.events[e as usize].kind;
        let called = match kind {
            EventKind::SubFlow {
                flowchart,
                entry_point,
                ..
            }
            | EventKind::SubFlowSwitch {
                flowchart,
                entry_point,
                ..
            } if flows::is_local(flow, flowchart) => flow.entry(entry_point).and_then(|e| e.main),
            _ => None,
        };
        let next: Vec<u16> = called.into_iter().chain(kind.after()).collect();
        // Last first, as the list is turned around at the end.
        for n in next.into_iter().rev() {
            visit(flow, n, seen, done);
        }
        done.push(e);
    }
    let (mut seen, mut done) = (BTreeSet::new(), Vec::new());
    for &start in starts.iter().rev().flatten() {
        visit(flow, start, &mut seen, &mut done);
    }
    done.reverse();
    done
}

/// Whether `e` runs after `d` on one path, what follows a call into the flow
/// included.
fn then_runs(flow: &Flowchart, d: u16, e: u16) -> bool {
    let reaches = |from, to| flows::reachable_from(flow, from).contains(&to);
    reaches(Some(d), e)
        || flow.entry_points.iter().any(|ep| {
            reaches(ep.main, d)
                && (flows::calls(flow, &ep.name).into_iter()).any(|c| reaches(flow.next(c), e))
        })
}

/// The effects the scene copies, in the order it runs them, or why it can't. The
/// scene runs `flow` from `entry`, or from its main entry point when it
/// runs a flow of its own, whose other entry points are its variants.
pub(crate) fn plan(
    flow: &Flowchart,
    entry: Option<&str>,
    flows: &Flows,
    items: &[&ItemName],
) -> std::result::Result<Plan, String> {
    let main = flow.entry(entry.unwrap_or(ENTRY));
    let starts: Vec<Option<u16>> = match main {
        Some(m) => vec![m.main],
        None => flow.entry_points.iter().map(|e| e.main).collect(),
    };
    // An entry point picks one scene from a flow several share, like the
    // Fire Temple Gorons' rescues in `scene::FIRE_TEMPLE_0020`: its other entry
    // points are the others' scenes, not variants.
    let has_variants = main.is_some() && entry.is_none();
    let reach: BTreeSet<u16> = starts
        .iter()
        .flat_map(|s| flows::reachable_from(flow, *s))
        .collect();
    // What running from `start` copies, to compare the sides of a choice.
    let sigs = |start: u16| -> BTreeSet<String> {
        flows::reachable_from(flow, Some(start))
            .into_iter()
            .filter_map(|e| match effect(flow, flows, items, e) {
                Fx::Copy(c) => Some(sig(&c)),
                Fx::Grant => Some("grant".into()),
                _ => None,
            })
            .collect()
    };
    // Entry points the main one never runs are variants of the scene.
    if has_variants {
        for ep in &flow.entry_points {
            let others = flows::reachable_from(flow, ep.main);
            let acts = |e: &u16| !matches!(effect(flow, flows, items, *e), Fx::Nothing);
            if others.difference(&reach).any(acts) {
                return Err(format!(
                    "its entry point {} has effects of its own",
                    ep.name
                ));
            }
        }
    }
    let mut found = BTreeMap::new();
    for &e in &reach {
        if let EventKind::Switch {
            actor,
            query,
            cases,
            ..
        } = &flow.events[e as usize].kind
            && flow.actor_of(*actor).queries[*query as usize].contains(CHOICE)
        {
            let mut sides = cases.iter().map(|c| sigs(c.1));
            let first = sides.next();
            if sides.any(|s| Some(&s) != first.as_ref()) {
                return Err(format!(
                    "a choice at event {e} has different effects on each side"
                ));
            }
        }
        match effect(flow, flows, items, e) {
            Fx::Block(why) => return Err(why),
            Fx::Copy(c) => {
                found.insert(e, c);
            }
            _ => {}
        }
    }
    // A repeat on one path runs again, and an equal copy on another side or
    // branch stands for it. So each effect is copied as often as the path
    // running it most does: `ran` counts that for each event. Two cases come
    // out wrong, and no scene is known to have one: sides that write one
    // value in different orders, and an entry with an effect that one path
    // calls twice.
    let mut copies: Vec<Effect> = Vec::new();
    let mut ran: Vec<(u16, Effect, usize)> = Vec::new();
    for e in run_order(flow, &starts) {
        let Some(copy) = found.remove(&e) else {
            continue;
        };
        let before = (ran.iter()).filter(|(d, c, _)| *c == copy && then_runs(flow, *d, e));
        let times = 1 + before.map(|r| r.2).max().unwrap_or(0);
        if copies.iter().filter(|c| **c == copy).count() < times {
            copies.push(copy.clone());
        }
        ran.push((e, copy, times));
    }
    Ok(Plan { copies })
}

/// What cutting scene `name` copies into its caller, `items` being the
/// grants `gifts` hands over in its place, or why it can't be cut.
pub(crate) fn copies(
    all: &Flows,
    name: &str,
    items: &[&ItemName],
) -> std::result::Result<Vec<Effect>, String> {
    match all.resolve(name).as_slice() {
        [] => Ok(Vec::new()),
        // A scene running another's flow runs it from the main entry point.
        [(flow, entry)] => plan(
            &all.charts[*flow],
            entry.or((*flow != name).then_some(ENTRY)),
            all,
            items,
        )
        .map(|p| p.copies),
        _ => Err("names an entry point in several flows".into()),
    }
}

/// What the rule does with `c`, needing `all` to read its flow and its
/// callers. The area's setting isn't asked.
pub fn judge(all: &Flows, c: &Cutscene) -> Verdict {
    let kept = |why: &str| Verdict::Kept(why.to_owned());
    if let Some((_, why)) = KEPT.iter().find(|k| c.name == *k.0) {
        return kept(why);
    }
    if cutscenes::whole(&c.name) {
        return kept(FINALE);
    }
    if cutscenes::owned(&c.name) {
        return kept("has a skip of its own");
    }
    if fountain::FOUNTAINS.iter().any(|n| c.name == **n) {
        return Verdict::Trimmed("the offering stays");
    }
    if c.area.is_none() {
        return kept("is a system scene");
    }
    if !c.flag {
        return kept("has no played flag");
    }
    let gifts = gifts::of_scene(&c.name);
    if gifts.len() > 1 {
        return kept("hands over more than one check");
    }
    let items: Vec<&ItemName> = gifts.iter().flat_map(|g| g.items()).collect();
    let copies = match copies(all, &c.name, &items) {
        Ok(copies) => copies,
        Err(why) => return Verdict::Kept(why),
    };
    // A copied call runs under its caller's event, which binds only its own
    // flow and the ones its `SubFlowList` names. The Ice Cavern chest's event
    // binds no others, so a copied `AllSage` call stopped it starting.
    let foreign = copies.iter().find_map(|copy| match copy {
        Effect::Call { flowchart, .. } if c.flows.iter().any(|f| f != flowchart) => Some(flowchart),
        _ => None,
    });
    if let Some(flowchart) = foreign {
        return Verdict::Kept(format!(
            "calls {flowchart}, which its caller's event doesn't bind"
        ));
    }
    if c.flows.is_empty() {
        if !copies.is_empty() || !gifts.is_empty() {
            return kept("nothing starts it that its effects can be copied into");
        }
    } else {
        if c.map {
            return kept("the map starts it as well");
        }
        for f in &c.flows {
            let plays = all
                .charts
                .get(f)
                .map(|f| gifts::scene_marks(f, &c.name).0.len());
            if plays.is_none_or(|n| n == 0) {
                return Verdict::Kept(format!("{f} has no transition to it"));
            }
        }
    }
    Verdict::Cut(Plan { copies })
}

/// Push the event `kind` makes of each of `all`, last first, each going on
/// to the one after it and the last to `next`. Returns the first.
pub(crate) fn chain<T>(
    flow: &mut Flowchart,
    all: impl IntoIterator<Item = T, IntoIter: DoubleEndedIterator>,
    next: Option<u16>,
    kind: impl Fn(&mut Flowchart, T) -> EventKind,
) -> Option<u16> {
    all.into_iter().rev().fold(next, |next, one| {
        let mut kind = kind(flow, one);
        kind.set_next(next);
        Some(flow.push(kind))
    })
}

/// Swap each of `flow`'s transitions to `scene` for its played flag, then the
/// scene's `copies` after it, before whatever followed the transition.
pub(crate) fn swap(flow: &mut Flowchart, scene: &str, copies: &[Effect]) -> Result<()> {
    arrivals::swap(flow, scene, &crate::flags::played_flag(scene))?;
    for at in gifts::scene_marks(flow, scene).1 {
        let next = flow.next(at);
        let first = chain(flow, copies, next, |f, copy| copy.event(f));
        flow.link(Link::Next(at), first)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use ounce_formats::EntryPoint;

    use super::*;
    use crate::flows::{Model, SET_BOOL, ask_bool, string};
    use crate::known::flow;

    /// A real flow to add made-up events to, and its event setting a Bool.
    fn made(romfs: &ounce_romfs::Romfs) -> (Flowchart, Model) {
        let chart = flows::timeline(romfs, flow::DISPLAY_SHOP).unwrap();
        let set = Model::first(&chart, SET_BOOL).unwrap();
        (chart, set)
    }

    fn set(chart: &mut Flowchart, model: &Model, value: bool, next: Option<u16>) -> u16 {
        let params = [
            (flows::GAME_DATA, string("FakeBool")),
            (field::VALUE, Value::Bool(vec![value])),
        ];
        model.push(chart, params, next).unwrap()
    }

    /// The actor and value of each set the plan from `start` copies.
    fn copied(
        romfs: &ounce_romfs::Romfs,
        mut chart: Flowchart,
        start: u16,
    ) -> Vec<(String, Value)> {
        chart.entry_points.push(EntryPoint {
            name: "FakeEntry".into(),
            main: Some(start),
            vars: Vec::new(),
        });
        let all = Flows::shared(romfs).unwrap();
        let plan = plan(&chart, Some("FakeEntry"), &all, &[]).unwrap();
        (plan.copies.iter())
            .map(|c| match c {
                Effect::Action { actor, params, .. } => {
                    let value = params.iter().find(|p| p.0 == field::VALUE.get());
                    (actor.secondary_name.clone(), value.unwrap().1.clone())
                }
                Effect::Call { flowchart, .. } => panic!("copied a call to {flowchart}"),
            })
            .collect()
    }

    fn plain(values: &[bool]) -> Vec<(String, Value)> {
        (values.iter())
            .map(|v| (String::new(), Value::Bool(vec![*v])))
            .collect()
    }

    /// The candles and the lift go by the scene's played flag, so its step
    /// and the lift's flag are all a cut copies (#1814).
    #[test]
    fn the_poes_taking_the_forest_temples_flames_leave_two_effects() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = Flows::shared(&romfs).unwrap();
        let copies = copies(&all, scene::FOREST_TEMPLE_0010, &[]).unwrap();
        let actions: Vec<&str> = (copies.iter())
            .map(|c| match c {
                Effect::Action { action, .. } => action.as_str(),
                Effect::Call { flowchart, .. } => flowchart,
            })
            .collect();
        let expected = [
            entry::EVENT_TRIGGER_SET_GAME_DATA_BOOL,
            entry::EVENT_EXECUTE_PROGRESS_CHALLENGE_STEP,
        ];
        assert_eq!(actions, expected.map(|e| e.get()));
    }

    #[test]
    fn copies_come_in_the_order_the_scene_runs_them() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        // Stored last first: the clear, then the set that runs before it.
        let (mut chart, model) = made(&romfs);
        let off = set(&mut chart, &model, false, None);
        let on = set(&mut chart, &model, true, Some(off));
        assert_eq!(copied(&romfs, chart, on), plain(&[true, false]));
        // Two sides meet again: what follows them runs after both.
        let (mut chart, model) = made(&romfs);
        let other = [
            (flows::GAME_DATA, string("FakeOther")),
            (field::VALUE, Value::Bool(vec![true])),
        ];
        let last = model.push(&mut chart, other, None).unwrap();
        let yes = set(&mut chart, &model, true, Some(last));
        let no = set(&mut chart, &model, false, Some(last));
        let ask = ask_bool(&mut chart, "FakeAsked", yes, no).unwrap();
        assert_eq!(copied(&romfs, chart, ask), plain(&[true, false, true]));
    }

    #[test]
    fn a_repeat_on_one_path_is_copied_and_one_on_another_side_is_not() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (mut chart, model) = made(&romfs);
        let third = set(&mut chart, &model, true, None);
        let second = set(&mut chart, &model, false, Some(third));
        let first = set(&mut chart, &model, true, Some(second));
        assert_eq!(copied(&romfs, chart, first), plain(&[true, false, true]));
        // The first of the two runs inside a call into the flow.
        let (mut chart, model) = made(&romfs);
        let again = set(&mut chart, &model, true, None);
        let off = set(&mut chart, &model, false, Some(again));
        let inside = set(&mut chart, &model, true, None);
        chart.entry_points.push(EntryPoint {
            name: "FakeCalled".into(),
            main: Some(inside),
            vars: Vec::new(),
        });
        let call = chart.push(EventKind::SubFlow {
            next: Some(off),
            params: Vec::new(),
            flowchart: String::new(),
            entry_point: "FakeCalled".into(),
        });
        assert_eq!(copied(&romfs, chart, call), plain(&[true, false, true]));
        // Each side of a question sets the same: it runs once.
        let (mut chart, model) = made(&romfs);
        let yes = set(&mut chart, &model, true, None);
        let no = set(&mut chart, &model, true, None);
        let ask = ask_bool(&mut chart, "FakeAsked", yes, no).unwrap();
        assert_eq!(copied(&romfs, chart, ask), plain(&[true]));
        // Two actors of one name, told apart by their second.
        let (mut chart, model) = made(&romfs);
        let mut second = model.clone();
        second.actor.secondary_name = "FakeSecond".into();
        let after = set(&mut chart, &second, true, None);
        let before = set(&mut chart, &model, true, Some(after));
        let actors: Vec<String> = (copied(&romfs, chart, before).into_iter())
            .map(|c| c.0)
            .collect();
        assert_eq!(actors, ["", "FakeSecond"]);
    }
}
