//! Gifts in a cutscene: the scene is cut down to the grant, its song and its
//! saves, and a cut cutscene leaves Link where he was.

use super::*;
use crate::gamedata::got_flag;
use crate::known::{EntryName, ItemName};
use crate::wrapper::covers;

/// Each moves Link to where a cutscene left him.
const WARPS: [&EntryName; 3] = [
    entry::EVENT_PLAYER_WARP_TO_STARTER_LINK_ANCHOR,
    entry::EVENT_PLAYER_WARP_TO_TARGET_ACTOR,
    entry::EVENT_PLAYER_WARP_TO_TARGET_POS_AND_ROT,
];

/// Start `entry` past a warp it opens with, since a cut cutscene leaves
/// Link where he was. Zelda's would put him back on the drawbridge. The shot
/// of him there goes too: in the moat it holds the camera inside him for two
/// seconds, with the count of what he got over his head, out of the picture.
pub(super) fn stay(flow: &mut Flowchart, entry: &str) -> Result<()> {
    let first = flow.start(entry)?;
    let warps =
        |who: &str, act: &str| who == *actor::PLAYER_EVENT && WARPS.iter().any(|w| act == w.get());
    if !does(flow, first, warps) {
        return Ok(());
    }
    let start = line(flow, flow.next(first)).find(|&e| !staged(flow, e));
    flow.set_start(entry, start)
}

/// The events from `from` on, a fork's branches left out.
fn line(flow: &Flowchart, from: Option<u16>) -> impl Iterator<Item = u16> + '_ {
    std::iter::successors(from, |&e| match flow.events[e as usize].kind {
        EventKind::Fork { join, .. } => Some(join),
        _ => flow.next(e),
    })
}

/// Whether `e` only sets up the picture, each branch of a fork too.
fn staged(flow: &Flowchart, e: u16) -> bool {
    match &flow.events[e as usize].kind {
        EventKind::Fork { branches, .. } => branches
            .iter()
            .all(|&b| line(flow, Some(b)).all(|e| staged(flow, e))),
        EventKind::Join { .. } => true,
        _ => does(flow, e, |who, act| {
            covers(who, act) || act == entry::EVENT_TRIGGER_NAVI_WARP_TO_PLAYER_HOME_POSITION
        }),
    }
}

/// Whether `e` is an action whose actor and name `is` takes.
fn does(flow: &Flowchart, e: u16, is: impl Fn(&str, &str) -> bool) -> bool {
    let EventKind::Action { actor, action, .. } = flow.events[e as usize].kind else {
        return false;
    };
    let a = flow.actor_of(actor);
    is(&a.name, &a.actions[action as usize])
}

/// The events of `flow`'s cutscene to keep when it's cut: whatever changes
/// the save, in flow order, past the grants of `items`, any call that names
/// one, and the song lesson. Bolero's scene also sets its song's `IsGet`
/// flag by hand.
pub(crate) fn kept(flow: &Flowchart, flows: &Flows, items: &[&ItemName]) -> Result<Vec<u16>> {
    let got: Vec<String> = items.iter().map(got_flag).collect();
    let gives = |e: &EventKind| match e {
        EventKind::Action { params, .. } => {
            param(params, ACTOR).is_some_and(|a| items.iter().any(|i| **i == a))
        }
        EventKind::SubFlow { params, .. } => names_item(params, items),
        _ => false,
    };
    let sets_got = |e: &EventKind| match e {
        EventKind::Action { params, .. } => {
            param(params, GAME_DATA).is_some_and(|n| got.iter().any(|g| g == n))
        }
        _ => false,
    };
    let grants = running(flow, GRANT);
    let mut kept = Vec::new();
    for e in flows::reachable(flow, ENTRY)? {
        let kind = &flow.events[e as usize].kind;
        let skip = match kind {
            EventKind::Action { .. } => (grants.contains(&e) && gives(kind)) || sets_got(kind),
            EventKind::SubFlow { flowchart, .. } | EventKind::SubFlowSwitch { flowchart, .. } => {
                is_local(flow, flowchart) || flowchart == LESSON || gives(kind)
            }
            _ => true,
        };
        if !skip && flows.changes_save(flow, e) {
            ensure!(
                matches!(kind, EventKind::Action { .. } | EventKind::SubFlow { .. }),
                "kept event {e} branches"
            );
            kept.push(e);
        }
    }
    Ok(kept)
}

/// Point the entry point at the reward for `item`, then `then` if any,
/// then copies of the cutscene's save changes. Returns the flow and entry
/// point it hands back to, if it ends in a call to another flow, and the
/// reward giving `item`.
pub(super) fn cut(
    flow: &mut Flowchart,
    flows: &Flows,
    gift: &ItemName,
    item: &ItemName,
    then: Option<&ItemName>,
) -> Result<(Option<(String, String)>, u16)> {
    let items: Vec<&ItemName> = [Some(gift), then].into_iter().flatten().collect();
    let kept = kept(flow, flows, &items)?;
    let back = match kept.last().map(|&e| &flow.events[e as usize].kind) {
        Some(EventKind::SubFlow {
            flowchart,
            entry_point,
            ..
        }) if !is_local(flow, flowchart) => Some((flowchart.clone(), entry_point.clone())),
        _ => None,
    };
    let reward = only_call(flow, REWARD, Some(then.unwrap_or(gift)))?;
    let mut given = flow.events[reward as usize].kind.clone();
    flows::set(params_mut(&mut given), NAME, string(item))?;
    let then = then.map(|_| flow.events[reward as usize].kind.clone());
    let chain: Vec<EventKind> = [given]
        .into_iter()
        .chain(then)
        .chain(kept.iter().map(|&e| flow.events[e as usize].kind.clone()))
        .collect();
    let first = crate::cut::chain(flow, chain, None, |_, kind| kind);
    flow.set_start(ENTRY, first)?;
    // Pushed last, so the reward is the first event.
    Ok((back, first.context("nothing given")?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gifts::tests::*;
    use crate::known::{FlowName, ItemName, entry, field, flag, flow, item, scene};
    use crate::settings::{At, Setting, Skip};
    use oot_api::GetStoneOfFire;

    #[test]
    fn a_cut_gives_the_item_the_song_and_the_saves_in_order() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (all, zelda) = (Flows::shared(&romfs).unwrap(), &GIFTS[1]);
        let How::Cut { then } = zelda.how else {
            panic!("Zelda's lesson is cut")
        };
        let mut flow = flows::load(&romfs, zelda.flow).unwrap().unwrap();
        let (back, _) = cut(&mut flow, &all, zelda.item, &ItemName::of("Item_A"), then).unwrap();
        assert_eq!(
            back,
            Some((
                flow::DOOR_OF_TIME.to_string(),
                entry::DEMO_MELODY_GET_TIME_AFTER.to_string()
            ))
        );
        // The song's own gift renames the copied grant.
        let song = GIFTS
            .iter()
            .find(|g| g.flow == zelda.flow && g.item == then.unwrap());
        let How::Calls { call, .. } = song.unwrap().how else {
            panic!("the Song of Time is a call gift")
        };
        rename_calls(&mut flow, call, then.unwrap(), &ItemName::of("Item_B")).unwrap();
        let flow = Flowchart::parse(&flow.to_bytes()).unwrap().unwrap();
        let ran = chain(&flow);
        let ran: Vec<_> = ran.iter().map(|l| strip(l)).collect();
        assert_eq!(
            ran,
            [
                &format!(
                    r#"call {}::{}({}="Item_A")"#,
                    flow::GET_POUCH_CONTENT,
                    entry::GET_POUCH_CONTENT_BY_ACTOR_NAME,
                    field::ACTOR_NAME
                ),
                &format!(
                    r#"call {}::{}({}="Item_B")"#,
                    flow::GET_POUCH_CONTENT,
                    entry::GET_POUCH_CONTENT_BY_ACTOR_NAME,
                    field::ACTOR_NAME
                ),
                &format!(
                    r#"{}.{}({}="{}" Index=-1 Value=true)"#,
                    actor::GAME_DATA_ACTOR,
                    entry::EVENT_TRIGGER_SET_GAME_DATA_BOOL,
                    field::GAME_DATA_NAME,
                    flag::MELODY_GET_TIME_END_CONVERSATION_WITH_ZELDA
                ),
                &format!(
                    "call {}::{}()",
                    flow::DOOR_OF_TIME,
                    entry::DEMO_MELODY_GET_TIME_AFTER
                ),
            ]
        );
    }

    #[test]
    fn after_zeldas_cut_link_and_the_camera_stay_in_the_moat() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut flow = flows::load(&romfs, flow::DOOR_OF_TIME).unwrap().unwrap();
        let after = entry::DEMO_MELODY_GET_TIME_AFTER;
        let first = |f: &Flowchart| f.start(after).unwrap();
        let quest = |who: &str, _: &str| who == *actor::CHALLENGE_SYSTEM_ACTOR;
        assert!(!does(&flow, first(&flow), quest));
        stay(&mut flow, after).unwrap();
        let flow = Flowchart::parse(&flow.to_bytes()).unwrap().unwrap();
        assert!(does(&flow, first(&flow), quest), "{}", flows::render(&flow));
    }

    #[test]
    fn each_song_opens_on_its_new_item_with_no_lesson_or_song() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = Flows::shared(&romfs).unwrap();
        let cut_songs = GIFTS.iter().filter(|g| matches!(g.how, How::Cut { .. }));
        for gift in cut_songs.filter(|g| g.setting == Some(At::On(Setting::Songs))) {
            let mut flow = flows::load(&romfs, gift.flow).unwrap().unwrap();
            cut(&mut flow, &all, gift.item, &ItemName::of("Item_A"), None).unwrap();
            let flow = Flowchart::parse(&flow.to_bytes()).unwrap().unwrap();
            let ran = chain(&flow);
            assert!(
                ran[0].contains(&format!(r#"{}="Item_A""#, field::ACTOR_NAME)),
                "{}: {ran:?}",
                gift.flow
            );
            for line in &ran {
                assert!(!line.contains(gift.item.get()), "{}: {line}", gift.flow);
                assert!(!line.contains(LESSON.get()), "{}: {line}", gift.flow);
            }
        }
    }

    const STONE: &FlowName = flow::GET_STONE_OF_FIRE;

    const BRACELET: &ItemName = item::GAUNTLET_GORON;

    fn darunia_asks_for_the_tune_then_gives_the_bracelet_and_opens_dodongos(
        skips: &crate::settings::Skips,
        item: &ItemName,
        dealt: Option<(&FlowName, &ItemName)>,
    ) {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (rewrites, _) = seed(&romfs, skips, dealt);
        let flow = written(&rewrites, STONE);
        let ran = run(&flow, entry::GET_STONE_OF_FIRE_PLAY_OCARINA);
        let at = |what: &dyn Fn(&str) -> bool| ran.iter().position(|l| what(l));
        // The prompt stays, and so does the wrong tune's scene.
        assert!(
            at(&|l| l.contains(&format!(
                "{}::{}",
                scene::SY_OCARINA,
                entry::PLAY_OCARINA_FREE
            )))
            .is_some(),
            "{ran:?}"
        );
        assert!(
            at(&|l| l.contains(&format!(r#"{}="{}""#, field::EVENT_NAME, scene::GORON_0028)))
                .is_some()
        );
        // The dance and his gift are flags, and no scene plays.
        for scene in [scene::GORON_0025, scene::GORON_0030] {
            assert!(
                !ran.iter()
                    .any(|l| l.contains(&format!(r#"{}="{scene}""#, field::EVENT_NAME)))
            );
            assert!(at(&|l| is_set(l, scene)).is_some(), "{scene}");
        }
        // The bracelet, then the step, right after the gift scene's flag.
        let gift = at(&|l| is_set(l, scene::GORON_0030)).unwrap();
        assert_eq!(ran[gift + 1], FADE, "{ran:?}");
        assert_eq!(ran[gift + 2..gift + 6], granted(item), "{ran:?}");
        let (quest, step) = crate::steps::named(GetStoneOfFire::DodongoCavernOpne);
        for (param, value) in [(field::CHALLENGE_NAME, quest), (field::STEP_NAME, step)] {
            assert!(ran[gift + 6].contains(&format!(r#"{param}="{value}""#)));
        }
        assert_eq!(grants(&flow, item), 1);
        if item != BRACELET {
            assert_eq!(grants(&flow, BRACELET), 0);
        }
        // The dance's flag comes first, after the tune.
        let dance = at(&|l| is_set(l, scene::GORON_0025)).unwrap();
        let tune = at(&|l| {
            l.contains(&format!(
                "{}::{}",
                scene::SY_OCARINA,
                entry::PLAY_OCARINA_FREE
            ))
        })
        .unwrap();
        assert!(tune < dance && dance < gift);
    }

    #[test]
    fn darunias_dance_is_cut_with_every_area_skipped() {
        darunia_asks_for_the_tune_then_gives_the_bracelet_and_opens_dodongos(
            &skip_all(),
            BRACELET,
            None,
        );
    }

    #[test]
    fn darunias_dance_is_cut_with_only_goron_city_skipped_and_his_gift_dealt() {
        let mut skips = crate::settings::Skips::default();
        skips.areas.insert(Skip::Goron);
        darunia_asks_for_the_tune_then_gives_the_bracelet_and_opens_dodongos(
            &skips,
            item::BOTTLE,
            Some((scene::GORON_0030, item::BOTTLE)),
        );
    }

    #[test]
    fn without_the_goron_skip_darunias_dance_plays_and_the_gift_stays_inside_it() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut skips = skip_all();
        skips.areas.remove(&Skip::Goron);
        let (rewrites, _) = seed(&romfs, &skips, None);
        // Other areas' skips write the flow, and it still plays both scenes
        // and grants nothing itself.
        let flow = rewrites.flow(STONE).unwrap();
        for scene in [scene::GORON_0025, scene::GORON_0030] {
            assert_eq!(scene_marks(&flow, scene).0.len(), 1, "{scene}");
            assert!(scene_marks(&flow, scene).1.is_empty(), "{scene}");
        }
        assert_eq!(grants(&flow, BRACELET), 0);
        assert!(!rewrites.contains_key(&flows::rel(scene::GORON_0030)));
    }
}
