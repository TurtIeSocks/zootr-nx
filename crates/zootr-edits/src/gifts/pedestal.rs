//! Master Sword shuffle: the pedestal's first pull is a check, as Ship's.
//! The Door of Time's first pull names the sword in one scene and grants it
//! behind the next. A sword left there is given as the game does. Anything
//! else is given as Link wakes in the future, where its window and its count
//! show, and the pull says nothing.
//!
//! With the door open that pull is the plain swap, which grants
//! nothing, so the swap gives it once. An adult start waits for that swap
//! too, as a child start does: he starts with the Master Sword only through
//! the start inventory.
//!
//! In a randomizer, the swap back to child equips the Kokiri Sword only
//! while Link holds it (#643).

use super::*;
use crate::flows::{Model, SET_STRING};
use crate::grant;
use crate::holders::gifts::givers::pedestal::*;
use crate::known::{ActorName, EntryName, FlowName, ItemName, entry};
use crate::opening::GEAR;
use crate::settings::{Setting, Words};
use later::models;

const SWORD: &ItemName = item::WEAPON_SWORD_MASTER;
const KOKIRI: &ItemName = item::WEAPON_SWORD_KOKIRI;
/// The wake-up scene after a pull to adult.
const WAKE: &FlowName = scene::TIME_TEMPLE_0085;
/// The scene of the first pull with the door closed.
pub(super) const RAISED: &FlowName = scene::TIME_TEMPLE_0030;
/// Where Link wakes after that pull, his gauges back on the screen.
pub(super) const WOKEN: &FlowName = flow::ALL_SAGE;
/// Set once he's there.
const WOKE: &FlagName = flag::MARKET_CHILD_FIRSTTIME_GOTO_ADULT;
const POSE: (&ActorName, &EntryName) = (
    actor::PLAYER_EVENT,
    entry::EVENT_TRIGGER_PLAYER_REQUEST_CREATE_DYNAMIC_EQUIPMENT_NO_RELATION_POUCH,
);

/// `GOT`, when a new game with `on` writes the pedestal's gift: dealt, or
/// moved to the swap in a game that starts past Rauru.
pub(super) fn flag(on: &Words) -> Option<String> {
    let gift = GIFTS.iter().find(|g| g.is_pedestal())?;
    (gift.dealt(on) || past_rauru(on)).then(|| GOT.into())
}

/// Grant `item` with its window, set `GOT`, then go on to `next`. Returns
/// the grant.
fn granting(
    flow: &mut Flowchart,
    flows: &Flows,
    setter: &Model,
    item: &ItemName,
    next: Option<u16>,
) -> Result<u16> {
    let set = setter.mark(flow, string(GOT), next)?;
    models(flows)?.push(flow, string(item), Some(set))
}

/// The first pull with the door closed: its sword grant sets [`GOT`] when the
/// pedestal holds the sword, and is taken out when it holds another `item`,
/// which [`in_wake`] gives. The equipment swap behind it asks the pouch for
/// the sword, which isn't there until a frame after its grant: asked at once,
/// adult Link woke owning it with nothing on his back. Returns the grant left.
pub(super) fn in_draw(romfs: &Romfs, flow: &mut Flowchart, item: &ItemName) -> Result<Option<u16>> {
    let at = flows::running_on(flow, GRANT, ACTOR, SWORD);
    let at = flows::one(flow, at, format_args!("grants of {SWORD}"))?;
    if item != SWORD {
        return flows::step_over(flow, at).map(|()| None);
    }
    let next = flow.next(at);
    let settled = grant::frame(&flows::timeline(romfs, POUCH)?)?.push(flow, [], next)?;
    let set = crate::chest_levels::setter(romfs)?.mark(flow, string(GOT), Some(settled))?;
    flow.link(Link::Next(at), Some(set))?;
    Ok(Some(at))
}

/// The event that marks Link awake, and the one after it.
fn waking(flow: &Flowchart) -> Result<(u16, Option<u16>)> {
    let woke = flows::running_on(flow, SET_BOOL, GAME_DATA, WOKE);
    let at = flows::one(flow, woke, format_args!("sets of {WOKE}"))?;
    Ok((at, flow.next(at)))
}

/// Give `item` as Link wakes after the first pull.
pub(super) fn in_wake(
    romfs: &Romfs,
    flow: &mut Flowchart,
    flows: &Flows,
    item: &ItemName,
) -> Result<()> {
    let (at, next) = waking(flow)?;
    let grant = granting(
        flow,
        flows,
        &crate::chest_levels::setter(romfs)?,
        item,
        next,
    )?;
    flow.link(Link::Next(at), Some(grant))
}

/// With [`RAISED`] skipped, nothing names a sword left in the pedestal: its
/// grant runs inside the map change, where no window opens. So its window
/// shows where another item's does, as Link wakes.
pub(super) fn shown(rewrites: &mut Rewrites, flows: &Flows) -> Result<()> {
    if !scene_marks(&rewrites.flow(FLOW)?, RAISED).0.is_empty() {
        return Ok(());
    }
    rewrites.edit(WOKEN, |f| {
        let (at, next) = waking(f)?;
        let window = models(flows)?.show(f, string(SWORD), next)?;
        f.link(Link::Next(at), Some(window))
    })
}

/// The plain swap: before the equipment swap, give `item` once.
pub(super) fn in_swap(
    romfs: &Romfs,
    flow: &mut Flowchart,
    flows: &Flows,
    item: &ItemName,
) -> Result<()> {
    let gear = calls_to(flow, &[call(GEAR, GEAR.entry())]);
    let gear = flows::one(flow, gear, format_args!("calls to {GEAR}"))?;
    let callers = flow.links_to(gear);
    let grant = granting(
        flow,
        flows,
        &crate::chest_levels::setter(romfs)?,
        item,
        Some(gear),
    )?;
    let ask = ask_bool(flow, GOT, gear, grant)?;
    relink(flow, gear, callers, ask)
}

/// Run event `at` only while Link holds `sword`, asking as `held` asks the
/// pouch. Otherwise go on past it.
fn while_held(flow: &mut Flowchart, at: u16, held: &Model, sword: &ItemName) -> Result<()> {
    let EventKind::Action { next, .. } = flow.events[at as usize].kind else {
        bail!("{} event {at} isn't an action", flow.name);
    };
    let next = next.with_context(|| format!("{} ends at event {at}", flow.name))?;
    let callers = flow.links_to(at);
    let ask = held.ask(flow, [(field::ACTOR, string(sword.get()))], at, next)?;
    relink(flow, at, callers, ask)
}

/// The equipment swap fills an empty sword slot with `sword` (the adult's
/// Master Sword, the child's Kokiri Sword) only while Link holds it, as it
/// does for the shields.
fn swordless(flow: &mut Flowchart, held: &Model, sword: &ItemName) -> Result<()> {
    let set = flows::running_on(flow, SET_STRING, field::VALUE, sword);
    let set = flows::one(flow, set, format_args!("slots set to {sword}"))?;
    while_held(flow, set, held, sword)
}

/// The wake-up scene puts a Master Sword in adult Link's hand for its pose,
/// pouch or not, and only the pose re-equips him from the pouch after. With
/// the pose skipped, a swordless adult kept swinging it until a reload
/// (spike). So the scene hands it over only while he holds it.
fn posed(flow: &mut Flowchart, held: &Model) -> Result<()> {
    let poses = flows::running_on(flow, POSE, field::EQUIPMENT_ACTOR_NAME, SWORD);
    ensure!(!poses.is_empty(), "{} never hands Link {SWORD}", flow.name);
    poses
        .into_iter()
        .try_for_each(|at| while_held(flow, at, held, SWORD))
}

/// The first pull's scene opens the sword's get window, apart from its
/// grant: take it out.
pub(super) fn untold(flow: &mut Flowchart) -> Result<()> {
    let told = calls_to(flow, &[call(POUCH, WINDOW)]);
    let at = flows::one(flow, told, format_args!("windows of {SWORD}"))?;
    flows::step_over(flow, at)
}

/// The equipment swap's own pouch question, as a model.
pub(super) fn held(romfs: &Romfs) -> Result<Model> {
    let f = flows::timeline(romfs, GEAR)?;
    Model::first(&f, IN_POUCH)
}

/// The edits to every pull in a randomizer: the Kokiri Sword's, since an
/// open forest or a moved sword can send Link through time without it, and
/// the Master Sword's with its shuffle. A Vanilla+ Link always holds both.
pub(super) fn swords(rewrites: &mut Rewrites, rules: Rules) -> Result<()> {
    if !rules.randomized {
        return Ok(());
    }
    let master = rules.on.has(Setting::MasterSwordShuffle);
    let held = held(rewrites.romfs())?;
    rewrites.edit(GEAR, |f| {
        swordless(f, &held, KOKIRI)?;
        if master {
            swordless(f, &held, SWORD)?;
        }
        Ok(())
    })?;
    if !master {
        return Ok(());
    }
    rewrites.edit(WAKE, |f| posed(f, &held))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cutscenes;
    use crate::gifts::tests::{given_all, written};
    use crate::known::item;
    use crate::settings::{At, DoorOfTime, Skip, Skips};
    use zootr_content::notice::POPUP;

    fn on(ids: &[At]) -> Words {
        Words::of(ids.iter().copied())
    }

    fn pedestal() -> &'static Gift {
        GIFTS.iter().find(|g| g.is_pedestal()).unwrap()
    }

    /// The seed's flows, the pedestal dealt `dealt`.
    fn given<'a>(romfs: &'a Romfs, ids: &[At], dealt: Option<&ItemName>) -> Rewrites<'a> {
        ruled(romfs, Rules::usual(&on(ids)), dealt)
    }

    fn ruled<'a>(romfs: &'a Romfs, rules: Rules, dealt: Option<&ItemName>) -> Rewrites<'a> {
        let drops = (dealt.into_iter())
            .map(|i| (pedestal().hash(), Dropped::from(i)))
            .collect();
        given_all(Rewrites::new(romfs), &drops, Default::default(), rules)
    }

    fn has(rewrites: &Rewrites, flow: &FlowName, text: &str) -> bool {
        rewrites.contains_key(&flows::rel(flow))
            && flows::render(&written(rewrites, flow)).contains(text)
    }

    #[test]
    fn the_pedestal_is_dealt_with_the_setting_and_marks_itself() {
        assert!(pedestal().dealt(&on(&[At::On(Setting::MasterSwordShuffle)])));
        assert!(!pedestal().dealt(&on(&[DoorOfTime::Open.at()])));
        assert_eq!(pedestal().found().as_deref(), Some(GOT));
        assert_eq!(flag(&on(&[])), None);
        assert_eq!(
            flag(&on(&[At::On(Setting::MasterSwordShuffle)])).as_deref(),
            Some(GOT)
        );
        assert_eq!(flag(&on(&[DoorOfTime::Open.at()])).as_deref(), Some(GOT));
    }

    /// The Master Sword's grants in `flow` that something leads to.
    fn drawn(flow: &Flowchart) -> Vec<u16> {
        let mut at = flows::running_on(flow, GRANT, ACTOR, SWORD);
        at.retain(|&at| !flow.links_to(at).is_empty());
        at
    }

    // The scene named the Master Sword whatever the pedestal held, and the
    // grant behind the next one showed no count.
    #[test]
    fn the_door_closed_pull_gives_the_dealt_item_as_link_wakes() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let shuffled = [At::On(Setting::MasterSwordShuffle)];
        for held in [item::HOOKSHOT, item::OBJ_HEART_PIECE] {
            let rewrites = given(&romfs, &shuffled, Some(held));
            let draw = written(&rewrites, FLOW);
            assert!(drawn(&draw).is_empty());
            assert!(!flows::render(&draw).contains(GOT));
            let raise = written(&rewrites, RAISED);
            let told = calls_to(&raise, &[call(POUCH, WINDOW)]);
            assert!(told.iter().all(|&at| raise.links_to(at).is_empty()));

            let woken = written(&rewrites, WOKEN);
            let runs = flows::reachable(&woken, flow::MARKET_ADULT_ALL_SAGE_START).unwrap();
            let once = |what, key, value: &str| {
                let at = flows::running_on(&woken, what, key, value);
                assert_eq!(at.len(), 1, "{value}");
                assert!(runs.contains(&at[0]), "{value}");
            };
            once(GRANT, ACTOR, held.get());
            once(POPUP, field::ACTOR_NAME, held.get());
            once(SET_BOOL, GAME_DATA, GOT);
            assert!(!has(&rewrites, SWAP, GOT));
        }
    }

    // Left there, the sword marked its check with nothing.
    #[test]
    fn a_sword_left_in_the_pedestal_is_drawn_as_ever_and_marked() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let shuffled = [At::On(Setting::MasterSwordShuffle)];
        let rewrites = given(&romfs, &shuffled, Some(SWORD));
        let draw = written(&rewrites, FLOW);
        let next = draw.next(drawn(&draw)[0]).unwrap();
        assert!(flows::running_on(&draw, SET_BOOL, GAME_DATA, GOT).contains(&next));
        // The equipment swap finds it in the pouch only a frame later.
        let wait = draw.next(next).unwrap();
        let pouch = flows::timeline(&romfs, POUCH).unwrap();
        let frame = grant::frame(&pouch).unwrap();
        assert!(flows::running(&draw, (&frame.actor.name, frame.name)).contains(&wait));
        let gear = calls_to(&draw, &[call(GEAR, GEAR.entry())]);
        assert!(gear.contains(&draw.next(wait).unwrap()));
        assert!(!rewrites.contains_key(&flows::rel(RAISED)));
        assert!(!has(&rewrites, WOKEN, GOT));
    }

    // The raise scene alone named the sword, and the grant behind it runs
    // while the map changes: skipped, he got it with no word.
    #[test]
    fn a_skipped_raise_names_the_sword_as_link_wakes() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = Flows::shared(&romfs).unwrap();
        let time = Skips {
            areas: BTreeSet::from([Skip::Time]),
            ..Default::default()
        };
        let named = (
            actor::POUCH_SYSTEM_ACTOR,
            entry::EVENT_TRIGGER_SET_FOR_GET_WINDOW,
        );
        let shuffled = on(&[At::On(Setting::MasterSwordShuffle)]);
        let plain = on(&[]);
        for (ids, dealt, skips, windows) in [
            (&plain, None, &time, 1),
            (&shuffled, Some(SWORD), &time, 1),
            (&shuffled, Some(item::HOOKSHOT), &time, 0),
            (&plain, None, &Skips::default(), 0),
        ] {
            let (skipped, _) = cutscenes::skip(&romfs, &all, skips).unwrap();
            let drops = (dealt.into_iter())
                .map(|i| (pedestal().hash(), Dropped::from(i)))
                .collect();
            let rewrites = given_all(skipped, &drops, Default::default(), Rules::usual(ids));
            let woken = rewrites.flow(WOKEN).unwrap();
            let at = flows::running_on(&woken, named, ACTOR, SWORD);
            assert_eq!(at.len(), windows, "{dealt:?}");
            let Some(&at) = at.first() else { continue };
            let (woke, next) = waking(&woken).unwrap();
            assert_eq!(next, Some(at), "after event {woke}");
            let line = woken.next(at).unwrap();
            let said = flows::params_of(&woken.events[line as usize].kind).unwrap();
            assert_eq!(param(said, field::MESSAGE_ID), Some(&*grant::GET_LINES[0]));
        }
    }

    #[test]
    fn the_open_door_swap_gives_it_once_and_never_the_opening() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let child = given(
            &romfs,
            &[At::On(Setting::MasterSwordShuffle), DoorOfTime::Open.at()],
            Some(item::HOOKSHOT),
        );
        let swap = flows::render(&written(&child, SWAP));
        assert!(swap.contains(item::HOOKSHOT.get()));
        let asks = |l: &str| l.contains(IS_BOOL.1.get()) && l.contains(GOT);
        assert!(swap.lines().any(asks));
        // Nor for an adult start: he waits for the swap too.
        assert!(!has(&child, crate::opening::OPENING, item::HOOKSHOT.get()));
        assert!(!has(&child, crate::opening::OPENING, GOT));
        // Undealt, the swap gives the sword itself.
        let off = given(&romfs, &[DoorOfTime::Open.at()], None);
        assert!(has(&off, SWAP, SWORD.get()));
    }

    #[test]
    fn only_the_shuffle_asks_the_pouch_before_equipping_the_sword() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let on = given(
            &romfs,
            &[At::On(Setting::MasterSwordShuffle), DoorOfTime::Open.at()],
            None,
        );
        let gear = flows::render(&written(&on, GEAR));
        let asks = |l: &str| l.contains(IN_POUCH.1.get()) && l.contains(SWORD.get());
        assert!(gear.lines().any(asks));
        // The wake-up scene asks before handing him the sword.
        let wake = flows::render(&written(&on, WAKE));
        assert!(wake.lines().any(asks));
        let off = given(&romfs, &[DoorOfTime::Open.at()], None);
        let gear = flows::render(&written(&off, GEAR));
        assert!(!gear.lines().any(asks));
        assert!(!has(&off, WAKE, IN_POUCH.1.get()));
    }

    // #643: a swordless child came back from adult swinging a Kokiri Sword
    // his menu didn't list. A Vanilla+ child always holds it.
    #[test]
    fn the_child_gets_his_sword_back_only_while_he_holds_it() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let randomizer = given(&romfs, &[], None);
        let none = on(&[]);
        let vanilla = Rules {
            randomized: false,
            ..Rules::usual(&none)
        };
        let vanilla = ruled(&romfs, vanilla, None);
        assert!(!vanilla.contains_key(&flows::rel(GEAR)));
        let gear = flows::render(&written(&randomizer, GEAR));
        let asks = |l: &str| l.contains(IN_POUCH.1.get()) && l.contains(KOKIRI.get());
        assert!(gear.lines().any(asks));
    }
}
