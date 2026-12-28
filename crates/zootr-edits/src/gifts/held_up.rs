//! A scene that holds its gift up binds the vanilla item's own actor to a
//! spot, turns it there, and names it to the fanfare and the get's glow.
//! None of that is the grant, so a dealt item was given under the vanilla
//! one's model: Zelda's reveal held up the Light Arrows whatever the check
//! held. The scene shows the dealt item instead, by what a chest dealt it
//! drops, which turns where some items' own actors don't.
//!
//! An item given by level is shown by level, each step an actor of its own.
//! A scene makes every actor it names, beside Link, so the steps he isn't
//! getting go offstage as the one he is gets bound, as the Lost Woods target
//! scene does with its two bags.

use ounce_formats::Actor;

use super::levels::Asks;
use super::*;
use crate::copies::chest_drop;
use crate::flows::Model;
use crate::known::ItemName;
use crate::progressive::Lines;

/// The scenes that hold their gift up by its vanilla actor alone, with the
/// turn every item has.
const SCENES: [&FlowName; 1] = [scene::TIME_TEMPLE_0130];

/// What ties the shown actor to its spot.
const BIND: &EntryName = entry::EVENT_TRIGGER_MODEL_BIND;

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
        let leaves = (
            item::BULLET_BAG_MEDIUM.actor(),
            entry::EVENT_GO_OFFSTAGE_FOR_USER,
        );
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
    let own = flow.actors.iter().position(|a| a.name == **was);
    let own = own.with_context(|| format!("{} never shows {was}", flow.name))?;
    let acts = flow
        .matching(|e| matches!(e, EventKind::Action { actor, .. } if usize::from(*actor) == own));
    let named = flow.matching(
        |e| matches!(e, EventKind::Action { params, .. } if param(params, NAME) == Some(was.get())),
    );

    flow.actors[own].name = chest_drop(item).to_string();
    let mut actors = vec![(*item, own as u16)];
    if by.is_some() {
        let steps: Vec<_> = levels::steps(item, lines).collect();
        ensure!(steps.contains(&item), "{item} isn't one of its own levels");
        for step in steps {
            if actors.iter().all(|(shown, _)| shown != step) {
                actors.push((*step, flow.actors.len() as u16));
                flow.actors.push(Actor {
                    name: chest_drop(step).to_string(),
                    ..flow.actors[own].clone()
                });
            }
        }
    }

    // The vanilla actor's events already run on the item's, its own place.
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
    for at in acts.into_iter().chain(named) {
        levels::by_level_with(flow, &by.asks, item, at, lines, |flow, at, to| {
            let shown = actors.iter().find(|(step, _)| step == to);
            let &(_, theirs) = shown.with_context(|| format!("no actor shows {to}"))?;
            if let EventKind::Action { actor, params, .. } = &mut flow.events[at as usize].kind {
                if actors.iter().any(|(_, a)| a == actor) {
                    *actor = theirs;
                } else {
                    flows::set(params, NAME, string(to))?;
                }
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

/// The events of `flow` tying `shown` to its spot.
fn binds(flow: &Flowchart, shown: u16) -> Vec<u16> {
    flow.matching(|e| match e {
        EventKind::Action { actor, action, .. } => {
            *actor == shown && flow.actor_of(shown).actions[*action as usize] == BIND.get()
        }
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::gifts::tests::*;

    /// The reveal's scene, as `give_all` writes it with its gift dealt `item`.
    fn reveal(romfs: &Romfs, item: &ItemName, lines: Lines) -> Flowchart {
        let gift = GIFTS.iter().find(|g| holds_up(g)).unwrap();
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

    #[test]
    fn the_reveal_shows_what_it_gives() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let vanilla = item::ARROW_LIGHT;
        for dealt in [item::BOOMERANG, item::MEDAL_FOREST] {
            let flow = reveal(&romfs, dealt, Lines::default());
            let drop = chest_drop(dealt);
            let names = [vanilla, dealt, &drop].map(|i| i.to_string());
            let seen = seen(&flow, &names.into(), &[]);
            assert_eq!(seen.bound, [drop.to_string()]);
            assert_eq!(seen.acted, only(&drop));
            assert_eq!(seen.named, only(dealt));
            assert_eq!(seen.given, only(dealt));
            assert!(seen.gone.is_empty(), "{:?}", seen.gone);
            assert!(!flows::strings(&flow).contains(&vanilla.get()));
            assert!(flow.actors.iter().all(|a| a.name != **vanilla));
        }
    }

    /// Whatever Link owns, the one level he's given is bound, turned and
    /// named, and every other the scene makes goes offstage.
    #[test]
    fn a_level_is_shown_by_what_link_owns() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (hook, long) = (item::HOOKSHOT, item::LONGSHOT);
        for dealt in [hook, long] {
            let flow = reveal(&romfs, dealt, Lines::climbing());
            let items = BTreeSet::from([hook, long].map(|i| i.to_string()));
            for (owned, gets, other) in [
                (vec![], hook, long),
                (vec![hook], long, hook),
                (vec![hook, long], long, hook),
            ] {
                let seen = seen(&flow, &items, &owned);
                assert_eq!(seen.bound, [gets.to_string()], "{dealt} {owned:?}");
                assert_eq!(seen.acted, only(gets), "{dealt} {owned:?}");
                assert_eq!(seen.named, only(gets), "{dealt} {owned:?}");
                assert_eq!(seen.given, only(gets), "{dealt} {owned:?}");
                assert_eq!(seen.gone, only(other), "{dealt} {owned:?}");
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
        let ammo = crate::ammo::NEEDS.iter().map(|(i, _)| *i);
        let levels = lines.all().flatten().map(|(drop, _)| *drop);
        let stepped: Vec<_> = (ammo.chain(levels))
            .filter(|i| levels::asks(i, lines))
            .collect();
        assert!(stepped.len() > 20, "{}", stepped.len());
        for dealt in stepped {
            let mut flow = flows::load(&romfs, SCENES[0]).unwrap().unwrap();
            show(&mut flow, item::ARROW_LIGHT, dealt, Some(&by), lines).unwrap();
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
