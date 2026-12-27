//! Gifts whose scene can't hold the grant: the scene's calls are silenced
//! and the flow that starts it grants the item right after.

use super::*;
use crate::known::{ActorName, EntryName, FlowName, ItemName, entry};
use crate::settings::Words;

/// An event that does nothing and ends a branch, which the game's cues
/// already run beside their real work.
const NOTHING: (&ActorName, &EntryName) = (
    actor::DEVELOP_EVENT_SYSTEM_ACTOR,
    entry::EVENT_DEMO_PRODUCT_SUPPORT_COMMENT,
);

/// Empty every call to `call` naming `item`, at least one, so the scene
/// holding them grants nothing. Each becomes the flow's `NOTHING`, since a
/// fork branch can't be unlinked.
pub(super) fn silence_calls(flow: &mut Flowchart, call: &[Call], item: &ItemName) -> Result<()> {
    let named = |kind: &EventKind| match kind {
        EventKind::SubFlow { params, .. } => names_item(params, &[item]),
        _ => false,
    };
    let silenced: Vec<u16> = calls_to(flow, call)
        .into_iter()
        .filter(|&i| named(&flow.events[i as usize].kind))
        .collect();
    ensure!(
        !silenced.is_empty(),
        "{} never calls {} with {item}",
        flow.name,
        said(call)
    );
    let nothing = nothing(flow)?;
    for i in silenced {
        flow.events[i as usize].kind = nothing.clone();
    }
    Ok(())
}

/// The flow's own [`NOTHING`], to stand in for another event.
pub(super) fn nothing(flow: &Flowchart) -> Result<EventKind> {
    let nothing = flow.events.iter().find(|e| match &e.kind {
        EventKind::Action {
            actor,
            action,
            next: None,
            ..
        } => {
            let a = flow.actor_of(*actor);
            a.name.as_str() == NOTHING.0 && a.actions[*action as usize].as_str() == NOTHING.1
        }
        _ => false,
    });
    let nothing =
        nothing.with_context(|| format!("{} has no {} to stand in", flow.name, NOTHING.1))?;
    Ok(nothing.kind.clone())
}

/// The events in `flow` where the cutscene `scene` plays: its transitions,
/// and the sets of its played flag a cutscene skip swapped them for.
pub fn scene_marks(flow: &Flowchart, scene: &str) -> (Vec<u16>, Vec<u16>) {
    let flag = played_flag(scene);
    let plays = flow.matching(|e| transition(flow, e) == Some(scene));
    (plays, flows::running_on(flow, SET_BOOL, GAME_DATA, &flag))
}

/// Scenes with no fade before them once skipped, so the screen is up when
/// the played flag is set and a fade-in only flashes it. The Saria skip cuts
/// the whole farewell on the bridge, and the last carpenter's cell door runs
/// into the membership card's scene with no fade.
pub(super) const UNFADED: [&FlowName; 2] = [scene::KOKIRI_0155, scene::GERUDO_0025];

/// Grant `item` right after each of `flow`'s transitions to the cutscene
/// `scene`, or the sets of its played flag a skip swapped them for, before
/// whatever follows. The grant is inline: a caller's event never binds
/// `GetPouchContent`. A set gets a fade-in first: the scenes faded back in
/// as they ended, and the caller may have faded out before them. An
/// `UNFADED` scene's set gets none.
pub(super) fn grant_after(
    flow: &mut Flowchart,
    flows: &Flows,
    scene: &str,
    item: &ItemName,
) -> Result<()> {
    grant_after_unless(flow, flows, scene, item, None)
}

/// [`grant_after`], passed over once Bool `given` is set, which the grant
/// then sets: a check another holder may have given already.
pub(super) fn grant_after_unless(
    flow: &mut Flowchart,
    flows: &Flows,
    scene: &str,
    item: &ItemName,
    given: Option<&str>,
) -> Result<()> {
    let (plays, swapped) = scene_marks(flow, scene);
    ensure!(
        !plays.is_empty() || !swapped.is_empty(),
        "{} never marks {scene}",
        flow.name
    );
    let inline = models(flows)?;
    let fades = !UNFADED.iter().any(|n| **n == *scene);
    for (at, fade) in plays
        .into_iter()
        .map(|at| (at, false))
        .chain(swapped.into_iter().map(|at| (at, fades)))
    {
        let next = flow.next(at);
        let set = given.map(|name| set_true(flow, name, next)).transpose()?;
        let mut first = inline.push(flow, string(item), set.or(next))?;
        if fade {
            first = flows::fade_in(flow, Some(first));
        }
        if let (Some(name), Some(set)) = (given, set) {
            first = ask_bool(flow, name, set, first)?;
        }
        flow.link(Link::Next(at), Some(first))?;
    }
    Ok(())
}

/// Whether `gift`'s own grant can't run: the pedestal's in a game past Rauru,
/// or a scene a cutscene skip cut.
pub(super) fn lost(gift: &Gift, on: &Words, rewrites: &Rewrites) -> Result<bool> {
    match gift.how {
        How::Pedestal => Ok(past_rauru(on)),
        _ => skipped(gift, rewrites),
    }
}

/// Whether a cutscene skip already swapped `gift`'s transition in
/// `rewrites`, so the scene never plays and its own grant is lost.
pub(super) fn skipped(gift: &Gift, rewrites: &Rewrites) -> Result<bool> {
    let Some(caller) = gift.caller() else {
        return Ok(false);
    };
    let Some(data) = rewrites.get(&flows::rel(caller)) else {
        return Ok(false);
    };
    let flow = flows::parse(caller, data)?;
    Ok(scene_marks(&flow, gift.flow).0.is_empty())
}

/// The inline grant's models, from `flows`.
pub(super) fn models(flows: &Flows) -> Result<crate::grant::Models<'_>> {
    let chart = |name: &FlowName| {
        flows
            .charts
            .get(name.get())
            .with_context(|| format!("no {name} flow"))
    };
    let [template, pouch, get] = crate::grant::Models::FROM.map(chart);
    crate::grant::Models::of([template?, pouch?, get?])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cutscenes::played_set;
    use crate::gifts::tests::*;
    use crate::holders::gifts::SKIPPED_IN;
    use crate::known::{ItemName, actor, field, flow, item, scene};
    use crate::settings::Skip;
    use oot_api::{DoorOfTime, GotoHyruleCastle};

    /// `gift` giving `item`, its scene played.
    fn in_scene<'a>(romfs: &'a Romfs, all: &Flows, gift: &Gift, item: &ItemName) -> Rewrites<'a> {
        let mut rewrites = Rewrites::new(romfs);
        give(
            Cx {
                flows: all,
                rewrites: &mut rewrites,
            },
            gift,
            item,
            &BTreeSet::new(),
            GrantAt::Scene,
            Rules::usual(&Default::default()),
            crate::prices::Asking::vanilla(),
        )
        .unwrap();
        rewrites
    }

    /// Each event's line in a rendered flow.
    fn events(rendered: &str) -> Vec<&str> {
        (rendered.lines()).filter(|l| l.starts_with('#')).collect()
    }

    #[test]
    fn zeldas_letter_is_granted_after_her_scene_and_never_inside_it() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = Flows::shared(&romfs).unwrap();
        let zelda = first_of(scene::HRL_CASTLE_0050).unwrap();
        let How::Later { caller, .. } = zelda.how else {
            panic!("Zelda's letter is granted by its caller")
        };
        let rewrites = in_scene(&romfs, &all, zelda, item::MEDAL_FIRE);
        let parse = |name: &str| {
            let bytes = &rewrites[&flows::rel(name)];
            Flowchart::parse(bytes).unwrap().unwrap()
        };
        let scene = flows::render(&parse(zelda.flow));
        // The letter prop still acts in the cue, but nothing grants.
        for gone in [
            "Zeldaletter",
            &format!("{}=\"{}\"", field::ACTOR_NAME, item::ZELDA_LETTER),
            item::MEDAL_FIRE,
        ] {
            assert!(!scene.contains(gone), "the scene still has {gone}");
        }
        // The scene's other cue events are untouched but for that one.
        let before = flows::render(&flows::load(&romfs, zelda.flow).unwrap().unwrap());
        let (before, after) = (events(&before), events(&scene));
        let changed = before.iter().zip(&after).filter(|(a, b)| a != b);
        assert_eq!(changed.count(), 1);

        let flow = parse(caller);
        let rendered = flows::render(&flow);
        let grant = &granting(item::MEDAL_FIRE);
        assert_eq!(rendered.matches(grant).count(), 1, "granted once");
        let lines: Vec<&str> = rendered.lines().collect();
        let at = lines.iter().position(|l| l.contains(grant)).unwrap();
        let before_it = lines.iter().find(|l| {
            l.contains(&format!(
                r#"{}="{}""#,
                field::EVENT_NAME,
                scene::HRL_CASTLE_0050
            ))
        });
        let (hop, to) = lines[at].split_once(" -> ").unwrap();
        assert!(hop.contains(item::MEDAL_FIRE.get()));
        let hop = before_it.unwrap().rsplit_once(" -> ").unwrap().1;
        assert!(
            lines[at].starts_with(&format!("{} ", hop)),
            "{hop}: {}",
            lines[at]
        );
        let window = flows::render(&flow);
        let next = window.lines().find(|l| l.starts_with(&format!("{to} ")));
        assert!(
            next.unwrap().contains(crate::grant::GET_LINES[0].as_str()),
            "the get window follows: {to}"
        );
    }

    #[test]
    fn darunias_bracelet_is_granted_after_his_dance_and_never_inside_it() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = Flows::shared(&romfs).unwrap();
        let darunia = first_of(scene::GORON_0030).unwrap();
        let How::Later { caller, .. } = darunia.how else {
            panic!("Darunia's gift is granted by its caller")
        };
        assert_eq!(*caller, *flow::GET_STONE_OF_FIRE);
        let rewrites = in_scene(&romfs, &all, darunia, item::BOTTLE);
        let parse = |name: &str| {
            let bytes = &rewrites[&flows::rel(name)];
            Flowchart::parse(bytes).unwrap().unwrap()
        };
        let scene = flows::render(&parse(darunia.flow));
        let vanilla = flows::render(&flows::load(&romfs, darunia.flow).unwrap().unwrap());
        // The dance keeps its cue: his bracelet prop still acts in it, and
        // only the scene's own get went quiet.
        let prop = |r: &str| {
            r.lines()
                .filter(|l| l.starts_with('#') && l.contains(darunia.item.get()))
                .count()
        };
        assert!(prop(&scene) > 0, "the bracelet prop went missing");
        assert_eq!(prop(&vanilla) - prop(&scene), 1, "only the get went quiet");
        assert!(
            !scene.contains(entry::GET_IN_EVENT_GORON.get()),
            "the scene still grants"
        );
        assert!(
            !scene.contains(&format!("{}=\"{}\"", field::ACTOR_NAME, item::BOTTLE)),
            "the dealt item reached the scene"
        );
        let (before, after) = (events(&vanilla), events(&scene));
        assert_eq!(before.iter().zip(&after).filter(|(a, b)| a != b).count(), 1);
        // The quest flow that starts his scene grants the dealt item once,
        // right after the transition to it.
        let rendered = flows::render(&parse(caller));
        let lines: Vec<&str> = rendered.lines().collect();
        let grant = granting(item::BOTTLE);
        let at = lines
            .iter()
            .position(|l| l.contains(&grant))
            .expect("no grant in the caller");
        assert_eq!(
            lines.iter().filter(|l| l.contains(&grant)).count(),
            1,
            "granted once"
        );
        let hop = lines
            .iter()
            .find(|l| l.contains(&format!("{}=\"{}\"", field::EVENT_NAME, darunia.flow)))
            .expect("the caller never reaches his scene")
            .rsplit_once(" -> ")
            .unwrap()
            .1;
        let (from, to) = lines[at]
            .split_once(" -> ")
            .expect("the grant names its next edge");
        assert!(from.starts_with(&format!("{hop} ")), "{hop}: {}", lines[at]);
        let window = lines
            .iter()
            .find(|l| l.starts_with(&format!("{to} ")))
            .expect("no edge after the grant");
        assert!(
            window.contains(crate::grant::GET_LINES[0].as_str()),
            "the get window follows: {window}"
        );
    }

    #[test]
    fn only_the_castle_flow_starts_zeldas_scene_and_no_generic_skip_takes_it() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let catalogue = crate::cutscenes::Catalogue::load(&romfs).unwrap();
        let scene = catalogue
            .0
            .iter()
            .find(|c| c.name == scene::HRL_CASTLE_0050);
        let scene = scene.unwrap();
        assert_eq!(
            scene.flows,
            BTreeSet::from([flow::GOTO_HYRULE_CASTLE.to_string()])
        );
        assert!(!scene.tier.skippable());
    }

    const MEET: &EntryName = entry::GOTO_HYRULE_CASTLE_MEET_ZELDA;

    const LETTER: &ItemName = item::ZELDA_LETTER;

    fn zeldas_chain_is_flags_and_one_grant(item: &ItemName, dealt: Option<(&FlowName, &ItemName)>) {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (rewrites, flags) = seed(&romfs, &skip_all(), dealt);
        let flow = written(&rewrites, flow::GOTO_HYRULE_CASTLE);
        let ran = run(&flow, MEET);
        for z in crate::cutscenes::ZELDA {
            assert!(
                !ran.iter()
                    .any(|l| l.contains(&format!(r#"{}="{z}""#, field::EVENT_NAME)))
            );
            assert!(!flags.contains(&played_set(z)), "{z} at new game");
        }
        // The five flags, in the order the scenes played, with the fade-in and
        // then the grant right after the fourth, and nothing else granting.
        let at: Vec<usize> = crate::cutscenes::ZELDA
            .iter()
            .map(|z| ran.iter().position(|l| is_set(l, z)).unwrap())
            .collect();
        assert!(at.windows(2).all(|w| w[0] < w[1]), "{at:?}");
        let grant = granting(item);
        assert_eq!(ran.iter().filter(|l| **l == grant).count(), 1, "{item}");
        assert_eq!(ran[at[3] + 1], FADE);
        assert_eq!(ran[at[3] + 2..at[3] + 6], granted(item));
        assert_eq!(flows::render(&flow).matches(&grant).count(), 1);
        // The rest of the scene stays: her talk flag, her warp, both quest
        // steps and the fades.
        let has = |needles: &[&str]| ran.iter().any(|l| needles.iter().all(|n| l.contains(n)));
        assert!(has(&[&format!(
            "{}.{}",
            actor::NPC_HYLIA_ZELDA_CHILD,
            entry::EVENT_TRIGGER_SET_HAVE_TALKED
        )]));
        assert!(has(&[&format!(
            "{}.{}",
            actor::NPC_HYLIA_ZELDA_CHILD,
            entry::EVENT_AI_SCHEDULE_WARP_TO_ANCHOR
        )]));
        for step in [GotoHyruleCastle::Complete, DoorOfTime::Step01] {
            let (quest, step) = crate::steps::named(step);
            assert!(has(&[
                &format!(r#"{}="{quest}""#, field::CHALLENGE_NAME),
                &format!(r#"{}="{step}""#, field::STEP_NAME)
            ]));
        }
        assert!(has(&[entry::EVENT_EVENT_FADE_OUT]) && has(&[entry::EVENT_EVENT_FADE_IN]));
        // 0050's own scene is never reached, so it is left alone.
        assert!(!rewrites.contains_key(&flows::rel(scene::HRL_CASTLE_0050)));
    }

    #[test]
    fn skipped_zelda_is_five_flags_and_the_shuffled_letter_once() {
        zeldas_chain_is_flags_and_one_grant(
            item::MEDAL_FIRE,
            Some((scene::HRL_CASTLE_0050, item::MEDAL_FIRE)),
        );
    }

    #[test]
    fn skipped_zelda_without_npc_gifts_still_grants_the_letter_once() {
        zeldas_chain_is_flags_and_one_grant(LETTER, None);
    }

    #[test]
    fn without_the_castle_skip_zeldas_chain_is_vanilla_but_for_the_gift() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut skips = skip_all();
        skips.areas.remove(&Skip::Castle);
        let dealt = Some((scene::HRL_CASTLE_0050, item::MEDAL_FIRE));
        let (rewrites, _) = seed(&romfs, &skips, dealt);
        let flow = written(&rewrites, flow::GOTO_HYRULE_CASTLE);
        let ran = run(&flow, MEET);
        let vanilla = flows::load(&romfs, flow::GOTO_HYRULE_CASTLE)
            .unwrap()
            .unwrap();
        let before = run(&vanilla, MEET);
        for z in crate::cutscenes::ZELDA {
            let scene = format!(r#"{}="{z}""#, field::EVENT_NAME);
            assert!(ran.iter().any(|l| l.contains(&scene)), "{z}");
            assert!(!ran.iter().any(|l| is_set(l, z)), "{z}");
        }
        // Only the one grant and its window, after 0050, differ.
        let at = ran
            .iter()
            .position(|l| {
                l.contains(&format!(
                    r#"{}="{}""#,
                    field::EVENT_NAME,
                    scene::HRL_CASTLE_0050
                ))
            })
            .unwrap();
        assert_eq!(ran[at + 1..at + 5], granted(item::MEDAL_FIRE));
        let without = [&ran[..at + 1], &ran[at + 5..]].concat();
        assert_eq!(without, before);
        // Nothing dealt and no skip at all: the flow isn't written.
        let (plain, _) = seed(&romfs, &Default::default(), None);
        assert!(!plain.contains_key(&flows::rel(flow::GOTO_HYRULE_CASTLE)));
    }

    const IMPA: &EntryName = entry::STEP01_NPC_HYLIA_IMPA_CHILD_TALK;

    const SEND_OFF: &EntryName = entry::DOOR_OF_TIME_SEND_OFF;

    const LULLABY: &ItemName = item::MELODY_ZELDA_LULLABY;

    fn impa_is_a_flag_a_grant_and_the_banc_change(
        item: &ItemName,
        dealt: Option<(&FlowName, &ItemName)>,
    ) {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (rewrites, flags) = seed(&romfs, &skip_all(), dealt);
        let flow = written(&rewrites, flow::DOOR_OF_TIME);
        let vanilla = flows::load(&romfs, flow::DOOR_OF_TIME).unwrap().unwrap();
        let banc = run(
            &vanilla,
            entry::DEMO_MELODY_GET_ZELDA_AFTER_NPC_HYLIA_IMPA_CHILD_TALK,
        )
        .into_iter()
        .find(|l| l.contains(entry::EVENT_RESERVE_BANC_CHANGE.get()))
        .unwrap();
        let ran = run(&flow, IMPA);
        assert!(
            !ran.iter()
                .any(|l| l.contains(entry::EVENT_TRANSITION.get())),
            "{ran:?}"
        );
        let grant = granting(item);
        let tail = &ran[ran.len() - 7..];
        assert!(is_set(&tail[0], scene::MELODY_GET_ZELDA), "{tail:?}");
        assert_eq!(tail[1], FADE);
        assert_eq!(tail[2..6], granted(item));
        assert_eq!(tail[6], banc);
        assert_eq!(
            flows::render(&flow).matches(&grant).count(),
            1,
            "granted once"
        );
        for scene in crate::cutscenes::IMPA {
            assert!(!flags.contains(&played_set(scene)), "{scene}");
        }
        // The escort's transition is its flag, and the steps after it run.
        let escort = run(&flow, SEND_OFF);
        assert!(
            !escort
                .iter()
                .any(|l| l.contains(entry::EVENT_TRANSITION.get())),
            "{escort:?}"
        );
        let at = escort
            .iter()
            .position(|l| is_set(l, scene::HRL_FIELD_0020))
            .unwrap();
        let next = format!(r#"{}="{}""#, field::STEP_NAME, DoorOfTime::Step02.name());
        assert!(escort[at..].iter().any(|l| l.contains(&next)));
        assert!(escort.iter().any(|l| l.contains(&format!(
            r#"{}="{}""#,
            field::CHALLENGE_NAME,
            flow::GET_STONE_OF_FIRE
        ))));
        // The scene itself never plays, so nothing in it grants.
        if let Some(scene) = rewrites.get(&flows::rel(scene::MELODY_GET_ZELDA)) {
            let scene = flows::render(&Flowchart::parse(scene).unwrap().unwrap());
            assert!(!scene.contains(entry::GET_POUCH_CONTENT_BY_ACTOR_NAME.get()));
        }
    }

    #[test]
    fn skipped_impa_sets_her_flag_grants_the_shuffled_song_once_and_leaves() {
        impa_is_a_flag_a_grant_and_the_banc_change(
            item::MEDAL_WATER,
            Some((scene::MELODY_GET_ZELDA, item::MEDAL_WATER)),
        );
    }

    #[test]
    fn skipped_impa_without_shuffled_songs_grants_the_lullaby_once() {
        impa_is_a_flag_a_grant_and_the_banc_change(LULLABY, None);
    }

    #[test]
    fn without_the_songs_skip_impa_still_plays_her_scene() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut skips = skip_all();
        skips.areas.remove(&Skip::Songs);
        let (rewrites, _) = seed(&romfs, &skips, None);
        let flow = written(&rewrites, flow::DOOR_OF_TIME);
        let ran = run(&flow, IMPA);
        assert!(ran.iter().any(|l| l.contains(&format!(
            r#"{}="{}""#,
            field::EVENT_NAME,
            scene::MELODY_GET_ZELDA
        ))));
        assert!(!ran.iter().any(|l| is_set(l, scene::MELODY_GET_ZELDA)));
        // Its escort is the hyrule-field setting's, which still plays it.
        let escort = run(&flow, SEND_OFF);
        assert!(escort.iter().any(|l| l.contains(&format!(
            r#"{}="{}""#,
            field::EVENT_NAME,
            scene::HRL_FIELD_0020
        ))));
        assert!(rewrites.contains_key(&flows::rel(scene::MELODY_GET_ZELDA)));
    }

    /// What the event the fourth freed carpenter starts runs with only
    /// `areas` skipped and `item` dealt at the membership card's check, and
    /// what it runs in the game.
    fn clear_event(areas: &[Skip], item: &ItemName) -> Option<(Vec<String>, Vec<String>)> {
        let romfs = crate::game::dev_dump()?;
        let skips = crate::settings::Skips {
            areas: areas.iter().copied().collect(),
            ..Default::default()
        };
        let (rewrites, _) = seed(&romfs, &skips, Some((scene::GERUDO_0025, item)));
        let entry = flow::MEET_FOUR_CARPENTER_CLEAR_EVENT;
        let vanilla = flows::load(&romfs, flow::SAGE_OF_SPIRIT).unwrap().unwrap();
        let flow = rewrites.flow(flow::SAGE_OF_SPIRIT).unwrap();
        Some((run(&flow, entry), run(&vanilla, entry)))
    }

    /// Where `ran` plays the guard's talk.
    fn guards_talk(ran: &[String]) -> Option<usize> {
        let plays = format!(r#"{}="{}""#, field::EVENT_NAME, scene::GERUDO_0025);
        ran.iter().position(|l| l.contains(&plays))
    }

    /// With the card in hand before the last rescue, the guard also stands
    /// outside, and the talk's shots of her cut there and back (#1821).
    #[test]
    fn the_last_carpenters_rescue_gives_its_item_with_no_talk_and_the_rest_as_it_was() {
        let Some((ran, was)) = clear_event(&[Skip::Gerudo], item::MEDAL_WATER) else {
            return;
        };
        let at = guards_talk(&was).unwrap();
        assert_eq!(guards_talk(&ran), None, "{ran:#?}");
        assert_eq!(ran[..at], was[..at]);
        assert!(is_set(&ran[at], scene::GERUDO_0025), "{}", ran[at]);
        // Nothing faded out before it, so a fade-in would flash.
        assert_eq!(ran[at + 1..at + 5], granted(item::MEDAL_WATER));
        // The cell door lowered the music for the talk to bring back.
        let release = entry::EVENT_SOUND_RELEASE_DUCKING.get();
        assert!(ran[at + 5].contains(release), "{}", ran[at + 5]);
        // The quest's step and the guard's flag among them.
        assert_eq!(ran[at + 6..], was[at + 1..]);
    }

    #[test]
    fn without_the_gerudo_skip_the_guard_talks_after_the_last_rescue() {
        let others: Vec<Skip> = (skip_all().areas.into_iter())
            .filter(|a| *a != Skip::Gerudo)
            .collect();
        let Some((ran, was)) = clear_event(&others, item::MEDAL_WATER) else {
            return;
        };
        assert!(guards_talk(&was).is_some());
        assert_eq!(ran, was);
    }

    fn every_cut_scene_with_a_grant_grants_once_where_it_played(dealt: bool) {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        // Each scene with its caller, its gift and what it gives, an item no
        // other scene has.
        let swapped: Vec<(&FlowName, &FlowName, &Gift, ItemName)> = (SKIPPED_IN.iter())
            .filter(|(scene, _)| !UNBOUND.contains(scene))
            .zip('A'..)
            .map(|(&(scene, caller), letter)| {
                let gift = first_of(scene).unwrap();
                let item = match dealt {
                    true => ItemName::of(&format!("Item_Fake{letter}")),
                    false => *gift.item,
                };
                (scene, caller, gift, item)
            })
            .collect();
        let drops = (swapped.iter().filter(|_| dealt)).map(|(scene, _, _, item)| (*scene, item));
        let (rewrites, _) = seed(&romfs, &skip_all(), drops);
        for (scene, caller, gift, item) in &swapped {
            let (scene, caller) = (*scene, *caller);
            let vanilla = flows::load(&romfs, caller).unwrap().unwrap();
            let sites = scene_marks(&vanilla, scene).0.len();
            assert!(sites > 0, "{caller} never played {scene}");
            let flow = written(&rewrites, caller);
            // Once at each place the scene played, and not the vanilla item
            // as well when another was dealt.
            assert_eq!(grants(&flow, item), sites, "{scene} in {caller}");
            if dealt {
                assert_eq!(grants(&flow, gift.item), 0, "{scene} in {caller}");
            }
            let (plays, sets) = scene_marks(&flow, scene);
            assert!(plays.is_empty());
            assert_eq!(sets.len(), sites);
            // Each set is followed by a fade-in (none for an `UNFADED`
            // scene), its grant and the get window, before anything the
            // caller does next.
            let fades = !UNFADED.contains(&scene);
            let after = |at: u16| {
                let next = flow.next(at);
                next.unwrap()
            };
            for at in sets {
                let mut shown = Vec::new();
                let mut e = at;
                for _ in 0..granted(item).len() + fades as usize {
                    e = after(e);
                    shown.push(event(&flow, e));
                }
                if fades {
                    assert_eq!(shown.remove(0), FADE, "{scene} in {caller}");
                }
                assert_eq!(shown, granted(item), "{scene} in {caller}");
            }
            // The scene's own flow is never written to grant it again.
            if let Some(bytes) = rewrites.get(&flows::rel(scene)) {
                let own = Flowchart::parse(bytes).unwrap().unwrap();
                assert_eq!(grants(&own, item), 0, "{scene}");
            }
        }
    }

    /// A grant a skip moves into a caller opens its window on a screen the
    /// caller may have faded out, so each is run straight after a fade-in,
    /// but for an `UNFADED` scene's, run straight after its played flag.
    #[test]
    fn every_moved_grant_in_a_skip_all_seed_follows_a_fade_in() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (rewrites, _) = seed(&romfs, &skip_all(), None);
        let mut moved = 0;
        for rel in rewrites.keys() {
            let Some(flow) = Flowchart::parse(&rewrites[rel]).unwrap() else {
                continue;
            };
            let Some(vanilla) = flows::load(&romfs, &flow.name).unwrap() else {
                continue;
            };
            // A moved grant is one added to the flow that opens the get
            // window: a cut scene's copied grants and starting items don't.
            let shown = shown(&flow);
            let unfaded: Vec<u16> = (UNFADED.iter())
                .flat_map(|scene| scene_marks(&flow, scene).1)
                .collect();
            let opens = |e: usize| match flow.events[e].kind {
                EventKind::Action { next: Some(n), .. } => {
                    shown[n as usize].contains(crate::grant::GET_LINES[0].as_str())
                }
                _ => false,
            };
            for e in vanilla.events.len()..flow.events.len() {
                if !shown[e].starts_with(GRANT_PREFIX) || !opens(e) {
                    continue;
                }
                moved += 1;
                for link in flow.links_to(e as u16) {
                    let Link::Next(p) = link else {
                        panic!("{} grants at #{e} off a {link:?}", flow.name);
                    };
                    if !unfaded.contains(&p) {
                        assert_eq!(shown[p as usize], FADE, "{} grants at #{e}", flow.name);
                    }
                }
            }
        }
        // Every swapped scene with a gift, Zelda's and Impa's included.
        assert!(moved >= SKIPPED_IN.len() - UNBOUND.len(), "{moved}");
    }

    #[test]
    fn every_cut_scene_with_a_grant_grants_the_vanilla_item_once_without_its_setting() {
        every_cut_scene_with_a_grant_grants_once_where_it_played(false);
    }

    #[test]
    fn every_cut_scene_with_a_grant_grants_the_dealt_item_once_with_its_setting() {
        every_cut_scene_with_a_grant_grants_once_where_it_played(true);
    }
}
