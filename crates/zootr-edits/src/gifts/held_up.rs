//! A scene that holds its gift up shows the vanilla item's own actor: ties
//! it to a hand or a spot, plays the scene's clip on it, and names it to the
//! fanfare and the get's glow. None of that is the grant, so a dealt item was
//! given under the vanilla one's model: Zelda's reveal held up the Light
//! Arrows whatever the check held. The scene shows the dealt item instead, by
//! what a chest dealt it drops, which turns where some items' own actors
//! don't.
//!
//! The clip comes along: a flow names it on the actor's entry, and it moves
//! the root bones every item model has.
//!
//! An item given by level is shown by level, each step an actor of its own.
//! A scene makes every actor it names, beside Link, so the steps he isn't
//! getting go offstage as the one he is gets bound, as the Lost Woods target
//! scene does with its two bags. Zelda's letter is tied to nothing, and its
//! scene opens by sending it offstage, so there every step starts out gone
//! and only the one he's getting comes back. Where the scene itself sends its
//! item offstage, every step goes: by the time it's put away Link owns it, and
//! a pouch question would pick the next.

use ounce_formats::Actor;

use super::levels::Asks;
use super::*;
use crate::copies::chest_drop;
use crate::flows::Model;
use crate::known::ItemName;
use crate::progressive::Lines;

/// The scenes that hold their gift up. Saria's puts it in Link's hand, and
/// the scene before it shows it too (`farewell.rs`). The ocarina in her own
/// is hers: she and Link hold one each.
const SCENES: [&FlowName; 6] = [
    scene::TIME_TEMPLE_0130,
    scene::KOKIRI_0155,
    scene::GORON_0030,
    scene::HRL_CASTLE_0050,
    scene::DEATH_MT_TRAIL_0050,
    scene::LOST_WOOD_0040,
];

/// What ties the shown actor to its spot.
const BIND: &EntryName = entry::EVENT_TRIGGER_MODEL_BIND;
/// What takes an actor out of the scene.
const OFFSTAGE: &EntryName = entry::EVENT_GO_OFFSTAGE_FOR_USER;

/// Whether `gift`'s scene holds it up.
pub(super) fn holds_up(gift: &Gift) -> bool {
    SCENES.contains(&gift.flow)
}

/// What shows an item by level.
pub(super) struct ByLevel {
    asks: Asks,
    /// An actor leaving the scene.
    offstage: Model,
}

impl ByLevel {
    pub fn load(flows: &Flows) -> Result<Self> {
        let bags = scene::LOST_WOOD_0040;
        let chart = (flows.charts.get(bags.get())).with_context(|| format!("no {bags} flow"))?;
        let leaves = (item::BULLET_BAG_MEDIUM.actor(), OFFSTAGE);
        Ok(Self {
            asks: levels::model(flows)?,
            offstage: Model::first(chart, leaves)?,
        })
    }
}

/// Have `flow` show `item` wherever it shows `was`: by its actor, and in
/// each action naming it. With `by`, the level Link is about to get.
pub(super) fn show(
    flow: &mut Flowchart,
    was: &ItemName,
    item: &ItemName,
    by: Option<&ByLevel>,
    lines: Lines,
) -> Result<()> {
    let own = entry_of(flow, was).with_context(|| format!("{} never shows {was}", flow.name))?;
    let named = flow.matching(
        |e| matches!(e, EventKind::Action { params, .. } if param(params, NAME) == Some(was.get())),
    );
    let (leaves, shows): (Vec<u16>, Vec<u16>) = flow
        .matching(|e| matches!(e, EventKind::Action { actor, .. } if *actor == own))
        .into_iter()
        .partition(|&at| does(flow, at) == Some(OFFSTAGE.get()));
    picked_alone(flow, was, own)?;

    // The scene may name the dealt item already (the target's Large bag). It
    // keeps that entry then: two of one name would be one actor.
    let drop = chest_drop(item);
    let first = entry_of(flow, &drop).unwrap_or_else(|| {
        flow.actors[own as usize].name = drop.to_string();
        own
    });
    let mut actors = vec![(*item, first)];
    if by.is_some() {
        let steps: Vec<_> = levels::steps(item, lines).collect();
        ensure!(steps.contains(&item), "{item} isn't one of its own levels");
        for step in steps {
            if actors.iter().all(|(shown, _)| shown != step) {
                let like = Actor {
                    name: chest_drop(step).to_string(),
                    ..flow.actor_of(own).clone()
                };
                actors.push((*step, flow.actor_like(&like) as u16));
            }
        }
    }

    for &at in &leaves {
        let mut next = flow.next(at);
        for &(_, other) in actors.iter().filter(|(_, a)| *a != own) {
            let too = flow.copy(at, next);
            run_on(flow, too, other);
            next = Some(too);
        }
        flow.link(Link::Next(at), next)?;
    }
    for &at in &shows {
        run_on(flow, at, first);
    }
    for &at in &named {
        flows::set(
            params_mut(&mut flow.events[at as usize].kind),
            NAME,
            string(item),
        )?;
    }
    let Some(by) = by else {
        return Ok(());
    };
    for at in shows.into_iter().chain(named) {
        levels::by_level_with(flow, &by.asks, item, at, lines, |flow, at, to| {
            let shown = actors.iter().find(|(step, _)| step == to);
            let &(_, theirs) = shown.with_context(|| format!("no actor shows {to}"))?;
            match &mut flow.events[at as usize].kind {
                EventKind::Action { actor, .. } if actors.iter().any(|(_, a)| a == actor) => {
                    run_on(flow, at, theirs);
                }
                kind => flows::set(params_mut(kind), NAME, string(to))?,
            }
            Ok(())
        })?;
    }
    for &(_, shown) in &actors {
        for at in binds(flow, shown) {
            let mut next = flow.next(at);
            for &(_, other) in actors.iter().filter(|(_, a)| *a != shown) {
                let leaves = Model {
                    actor: flow.actor_of(other).clone(),
                    ..by.offstage.clone()
                };
                next = Some(leaves.push(flow, [], next)?);
            }
            flow.link(Link::Next(at), next)?;
        }
    }
    Ok(())
}

/// `flow`'s entry for the actor `name`.
fn entry_of(flow: &Flowchart, name: &ItemName) -> Option<u16> {
    let at = flow.actors.iter().position(|a| a.name == **name)?;
    Some(at as u16)
}

/// What the action at event `at` of `flow` does.
fn does(flow: &Flowchart, at: u16) -> Option<&str> {
    match &flow.events[at as usize].kind {
        EventKind::Action { actor, action, .. } => {
            Some(&flow.actor_of(*actor).actions[*action as usize])
        }
        _ => None,
    }
}

/// Have the actor at entry `by` do what the action at event `at` does.
fn run_on(flow: &mut Flowchart, at: u16, by: u16) {
    let Some(name) = does(flow, at).map(str::to_owned) else {
        return;
    };
    let run = flow.action(&flow.actor_of(by).clone(), &name);
    if let EventKind::Action { actor, action, .. } = &mut flow.events[at as usize].kind {
        (*actor, *action) = run;
    }
}

/// Where `flow` picks between showing `was`, at entry `own`, and another
/// item by whether Link holds `was`, have it always show `was`'s: the target
/// in the Lost Woods picks a bag, and a moved gift is one item.
fn picked_alone(flow: &mut Flowchart, was: &ItemName, own: u16) -> Result<()> {
    let asks = flow.matching(
        |e| matches!(e, EventKind::Switch { params, .. } if param(params, ACTOR) == Some(was.get())),
    );
    for ask in asks {
        let ours = (flow.events[ask as usize].kind.cases().iter())
            .map(|&(_, to)| to)
            .find(|&to| {
                matches!(flow.events[to as usize].kind, EventKind::Action { actor, .. } if actor == own)
            });
        if let Some(ours) = ours {
            rewrite::relink(flow, ask, flow.links_to(ask), ours)?;
        }
    }
    Ok(())
}

/// The events of `flow` tying `shown` to its spot.
fn binds(flow: &Flowchart, shown: u16) -> Vec<u16> {
    let mut theirs =
        flow.matching(|e| matches!(e, EventKind::Action { actor, .. } if *actor == shown));
    theirs.retain(|&at| does(flow, at) == Some(BIND.get()));
    theirs
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::gifts::tests::*;

    /// Every gift whose scene holds it up.
    fn gifts() -> impl Iterator<Item = &'static Gift> {
        GIFTS.iter().filter(|g| holds_up(g))
    }

    /// `gift`'s scene, as `give_all` writes it with the gift dealt `item`.
    fn dealt_scene(romfs: &Romfs, gift: &Gift, item: &ItemName, lines: Lines) -> Flowchart {
        let drops = HashMap::from([(gift.hash(), Dropped::from(item))]);
        let on = Default::default();
        let rewrites = given_all(Rewrites::new(romfs), &drops, lines, Rules::usual(&on));
        rewrites.flow(gift.flow).unwrap()
    }

    /// What the scene does with the items it shows a Link who owns `owned`.
    #[derive(Default)]
    struct Seen {
        /// Each actor it ties to a spot, then each it turns or draws near.
        bound: Vec<String>,
        acted: BTreeSet<String>,
        /// Each actor it takes offstage.
        gone: BTreeSet<String>,
        /// Each item it names to the fanfare and the glow.
        named: BTreeSet<String>,
        given: BTreeSet<String>,
    }

    fn seen(flow: &Flowchart, items: &BTreeSet<String>, owned: &[&ItemName]) -> Seen {
        let mut seen = Seen::default();
        let mut stack: Vec<u16> = flow.entry_points.iter().filter_map(|e| e.main).collect();
        let mut been = BTreeSet::new();
        while let Some(at) = stack.pop() {
            if !been.insert(at) {
                continue;
            }
            let kind = &flow.events[at as usize].kind;
            match kind {
                EventKind::Switch { params, .. } => {
                    let has = owned.iter().any(|o| param(params, ACTOR) == Some(o.get()));
                    let answer = if has { EventKind::YES } else { EventKind::NO };
                    stack.extend(kind.case(answer));
                    continue;
                }
                EventKind::Action {
                    actor,
                    action,
                    params,
                    ..
                } => {
                    let who = flow.actor_of(*actor);
                    let does = who.actions[*action as usize].as_str();
                    if items.contains(&who.name) {
                        if does == entry::EVENT_GO_OFFSTAGE_FOR_USER.get() {
                            seen.gone.insert(who.name.clone());
                        } else {
                            seen.acted.insert(who.name.clone());
                        }
                        if does == BIND.get() {
                            seen.bound.push(who.name.clone());
                        }
                    }
                    let named = param(params, NAME).filter(|n| items.contains(*n));
                    seen.named.extend(named.map(str::to_owned));
                }
                EventKind::SubFlow { params, .. } => {
                    let given = param(params, NAME).filter(|n| items.contains(*n));
                    seen.given.extend(given.map(str::to_owned));
                }
                _ => {}
            }
            stack.extend(kind.after());
        }
        seen
    }

    fn only(name: &str) -> BTreeSet<String> {
        BTreeSet::from([name.to_owned()])
    }

    /// Whether `gift`'s scene sends its item offstage by itself, as all but
    /// the reveal's do.
    fn puts_away(gift: &Gift) -> bool {
        gift.flow != scene::TIME_TEMPLE_0130
    }

    #[test]
    fn a_scene_shows_what_it_gives() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        assert_eq!(gifts().count(), SCENES.len());
        for gift in gifts() {
            for dealt in [item::MEDAL_FOREST, item::BULLET_BAG_LARGE] {
                let of = format!("{} dealt {dealt}", gift.giver);
                let flow = dealt_scene(&romfs, gift, dealt, Lines::default());
                let drop = chest_drop(dealt);
                let names = [gift.item, dealt, &drop].map(|i| i.to_string());
                let seen = seen(&flow, &names.into(), &[]);
                assert_eq!(seen.acted, only(&drop), "{of}");
                // The letter's clip carries it: nothing ties it to a hand.
                let tied = usize::from(gift.flow != scene::HRL_CASTLE_0050);
                assert_eq!(seen.bound, vec![drop.to_string(); tied], "{of}");
                assert_eq!(seen.gone.contains(drop.get()), puts_away(gift), "{of}");
                let other = only(gift.item);
                assert!(seen.named.is_disjoint(&other), "{of}: {:?}", seen.named);
                assert!(seen.given.is_disjoint(&other), "{of}: {:?}", seen.given);
            }
        }
    }

    /// Whatever Link owns, the one level he's given is shown and named, and
    /// every other the scene makes goes offstage.
    #[test]
    fn a_level_is_shown_by_what_link_owns() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (hook, long) = (item::HOOKSHOT, item::LONGSHOT);
        let items = BTreeSet::from([hook, long].map(|i| i.to_string()));
        for (gift, dealt) in gifts().zip([hook, long].into_iter().cycle()) {
            let flow = dealt_scene(&romfs, gift, dealt, Lines::climbing());
            for (owned, gets, other) in [
                (vec![], hook, long),
                (vec![hook], long, hook),
                (vec![hook, long], long, hook),
            ] {
                let of = format!("{} dealt {dealt} owning {owned:?}", gift.giver);
                let seen = seen(&flow, &items, &owned);
                assert_eq!(seen.acted, only(gets), "{of}");
                // Put away after the get, when a question asked then would
                // pick another: so every one goes.
                match puts_away(gift) {
                    true => assert_eq!(seen.gone, items, "{of}"),
                    false => assert_eq!(seen.gone, only(other), "{of}"),
                }
                assert!(!seen.named.contains(other.get()), "{of}");
                assert!(!seen.given.contains(other.get()), "{of}");
            }
        }
    }

    /// The reveal names its item to the fanfare and the glow, too.
    #[test]
    fn the_reveal_names_what_it_gives() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gift = gifts().find(|g| !puts_away(g)).unwrap();
        for dealt in [item::BOOMERANG, item::MEDAL_FOREST] {
            let flow = dealt_scene(&romfs, gift, dealt, Lines::default());
            let names = [gift.item, dealt].map(|i| i.to_string());
            let seen = seen(&flow, &names.into(), &[]);
            assert_eq!(seen.named, only(dealt));
            assert_eq!(seen.given, only(dealt));
            assert!(!flows::strings(&flow).contains(&gift.item.get()));
        }
    }

    /// The target picks its Medium bag or its Large one to show, and a moved
    /// gift is one item, whichever bag Link holds.
    #[test]
    fn the_target_shows_one_item_whatever_bag_link_holds() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let bags = [item::BULLET_BAG_MEDIUM, item::BULLET_BAG_LARGE];
        let gift = gifts().find(|g| g.item == bags[0]).unwrap();
        let flow = dealt_scene(&romfs, gift, item::BOOMERANG, Lines::default());
        let names = [bags[0], bags[1], item::BOOMERANG].map(|i| i.to_string());
        for owned in [vec![], bags.to_vec()] {
            let seen = seen(&flow, &names.clone().into(), &owned);
            assert_eq!(seen.acted, only(item::BOOMERANG), "{owned:?}");
        }
    }

    /// The scene's clip stays on whatever it shows, each step's too.
    #[test]
    fn a_scene_moves_what_it_shows_as_it_moved_its_own() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for gift in gifts() {
            let vanilla = flows::load(&romfs, gift.flow).unwrap().unwrap();
            let own = entry_of(&vanilla, gift.item).unwrap();
            let clip = &vanilla.actor_of(own).params;
            let flow = dealt_scene(&romfs, gift, item::HOOKSHOT, Lines::climbing());
            for step in [item::HOOKSHOT, item::LONGSHOT] {
                let at = entry_of(&flow, step).unwrap();
                assert_eq!(&flow.actor_of(at).params, clip, "{} {step}", gift.giver);
            }
        }
    }

    /// Every ammo and every level a gift can be dealt: whatever the scene
    /// ties to its spot, all it makes but that goes offstage.
    #[test]
    fn every_item_given_by_level_is_shown_alone() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (flows, lines) = (Flows::shared(&romfs).unwrap(), Lines::widest(true));
        let by = ByLevel::load(&flows).unwrap();
        let reveal = gifts().find(|g| !puts_away(g)).unwrap();
        let ammo = crate::ammo::NEEDS.iter().map(|(i, _)| *i);
        let levels = lines.all().flatten().map(|(drop, _)| *drop);
        let stepped: Vec<_> = (ammo.chain(levels))
            .filter(|i| levels::asks(i, lines))
            .collect();
        assert!(stepped.len() > 20, "{}", stepped.len());
        for dealt in stepped {
            let mut flow = flows::load(&romfs, reveal.flow).unwrap().unwrap();
            show(&mut flow, reveal.item, dealt, Some(&by), lines).unwrap();
            let steps: BTreeSet<String> = levels::steps(dealt, lines)
                .map(|step| chest_drop(step).to_string())
                .collect();
            let seen = seen(&flow, &steps, &[]);
            let [bound] = &seen.bound[..] else {
                panic!("{dealt}: {:?}", seen.bound)
            };
            assert_eq!(seen.acted, only(bound), "{dealt}");
            let mut rest = steps.clone();
            rest.remove(bound);
            assert_eq!(seen.gone, rest, "{dealt}");
        }
    }
}
