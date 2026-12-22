//! The windmill man teaches only while Link holds the Song of Storms, and his
//! check's grant lives in the scene those questions lead to. So a seed that
//! put that song at another check leaves his check ungiven: he never starts
//! his scene again, and Link plays Epona's Song at the windmill for nothing.

use super::*;
use crate::settings::Setting;

/// The man in the windmill, whose own flow starts his song's scene.
const MAN: &Name = actor::NPC_HYLIA_009_ADULT;

/// With the songs shuffled, the windmill man asks his own scene's played flag
/// where he asked for the song he teaches. Left vanilla his check isn't one,
/// and a Link who starts the seed holding the song shouldn't be shown a get
/// for it.
pub(super) fn teach(romfs: &Romfs, rewrites: &mut Rewrites, on: &BTreeSet<String>) -> Result<()> {
    if !on.contains(Setting::Songs.word()) {
        return Ok(());
    }
    flows::edit(romfs, rewrites, MAN, |f| {
        until_taught(f, scene::MELODY_GET_STORM, item::MELODY_STORM_SONG)
    })
}

/// Ask the played flag of the gift's own scene `scene`, where `flow` asked
/// whether Link holds `song`, at every question on the way to that scene's
/// mark: its transition, or the set of its played flag a cutscene skip left in
/// its place. The cases stay where they are, so the scene runs while the flag
/// is unset and never once it's set: the check gives once, with whatever the
/// seed dealt there. His talk keeps asking for the song, which is what it's
/// for.
fn until_taught(flow: &mut Flowchart, scene: &str, song: &str) -> Result<()> {
    let asked = format!("{IS_GET}{song}");
    let (plays, sets) = scene_marks(flow, scene);
    ensure!(
        !plays.is_empty() || !sets.is_empty(),
        "{} never marks {scene}",
        flow.name
    );
    let marks: BTreeSet<u16> = plays.into_iter().chain(sets).collect();
    let gates: Vec<u16> = (0u16..)
        .zip(&flow.events)
        .filter(|(i, e)| {
            matches!(&e.kind, EventKind::Switch { params, .. }
                if param(params, GAME_DATA) == Some(asked.as_str()))
                && decides(flow, &marks, *i)
        })
        .map(|(i, _)| i)
        .collect();
    ensure!(
        gates.len() == 2,
        "{} asks for {song} on the way to {scene} {} times, not twice",
        flow.name,
        gates.len()
    );
    let played = played_flag(scene);
    gates.into_iter().try_for_each(|i| {
        flows::set(
            params_mut(&mut flow.events[i as usize].kind),
            GAME_DATA,
            string(&played),
        )
    })
}

/// Whether the switch at `at` reaches one of `marks` from any of its cases.
fn decides(flow: &Flowchart, marks: &BTreeSet<u16>, at: u16) -> bool {
    let EventKind::Switch { cases, .. } = &flow.events[at as usize].kind else {
        unreachable!("the questions were found as switches");
    };
    cases.iter().any(|(_, to)| {
        flows::reachable_from(flow, Some(*to))
            .iter()
            .any(|e| marks.contains(e))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gifts::tests::skip_all;
    use crate::known::{flow, scene};

    /// The windmill's check holding `item`, after `skips` and the gifts, with
    /// the songs shuffled or not.
    fn seed(romfs: &Romfs, skips: &crate::settings::Skips, item: &str, shuffled: bool) -> Rewrites {
        let all = Flows::shared(romfs).unwrap();
        let (mut rewrites, _) = crate::cutscenes::skip(romfs, &all, skips).unwrap();
        let gift = GIFTS
            .iter()
            .find(|g| g.flow == scene::MELODY_GET_STORM)
            .unwrap();
        let drops = HashMap::from([(gift.hash(), Drop::from(item.to_owned()))]);
        let on: BTreeSet<String> = match shuffled {
            true => [Setting::Songs.word()].map(String::from).into(),
            false => BTreeSet::new(),
        };
        give_all(
            romfs,
            &all,
            &mut rewrites,
            &drops,
            crate::progressive::Lines::default(),
            crate::gifts::Rules::usual(&on),
            crate::prices::Asking::vanilla(),
        )
        .unwrap();
        rewrites
    }

    /// How many Bool questions in `flow` ask for `name`.
    fn asks(flow: &Flowchart, name: &str) -> Vec<u16> {
        (0u16..)
            .zip(&flow.events)
            .filter(|(_, e)| {
                matches!(&e.kind, EventKind::Switch { params, .. }
                    if param(params, GAME_DATA) == Some(name))
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// How many times `flow` names `item`.
    fn names(flow: &Flowchart, item: &str) -> usize {
        flows::render(flow)
            .lines()
            .filter(|l| l.contains(&format!(r#""{item}""#)))
            .count()
    }

    #[test]
    fn the_windmill_man_asks_his_scene_where_he_asked_for_the_song() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut flow = flows::load(&romfs, MAN).unwrap().unwrap();
        let song = format!("{IS_GET}{}", item::MELODY_STORM_SONG);
        assert_eq!(asks(&flow, &song).len(), 4);
        until_taught(&mut flow, scene::MELODY_GET_STORM, item::MELODY_STORM_SONG).unwrap();
        let flow = Flowchart::parse(&flow.to_bytes()).unwrap().unwrap();
        let played = crate::cutscenes::played_flag(scene::MELODY_GET_STORM);
        // His talk keeps asking for the song; only the questions that decide
        // whether his scene plays ask its played flag now.
        let gates = asks(&flow, &played);
        assert_eq!(gates.len(), 2, "{gates:?}");
        assert_eq!(asks(&flow, &song).len(), 2);
        let marks = scene_marks(&flow, scene::MELODY_GET_STORM);
        let marks = (marks.0.into_iter())
            .chain(marks.1)
            .collect::<BTreeSet<_>>();
        for at in gates {
            let EventKind::Switch { cases, .. } = &flow.events[at as usize].kind else {
                unreachable!("asks found a switch");
            };
            // His scene runs while the flag is unset, and never once it's set.
            let unset = flows::reachable_from(&flow, Some(goes_on(cases, 1).unwrap()));
            let set = flows::reachable_from(&flow, Some(goes_on(cases, 0).unwrap()));
            assert!(
                marks.iter().any(|m| unset.contains(m)),
                "#{at} never runs {}",
                scene::MELODY_GET_STORM
            );
            assert!(
                !marks.iter().any(|m| set.contains(m)),
                "#{at} runs it once given"
            );
        }
    }

    #[test]
    fn the_windmill_check_gives_whether_link_holds_the_song() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let played = crate::cutscenes::played_flag(scene::MELODY_GET_STORM);
        let asks_scene = |rewrites: &Rewrites| -> usize {
            let man = flows::current(&romfs, rewrites, MAN).unwrap();
            flows::render(&man)
                .lines()
                .filter(|l| {
                    l.contains(&played) && l.contains(&**flow::EVENT_QUERY_IS_GAME_DATA_BOOL)
                })
                .count()
        };
        for skips in [crate::settings::Skips::default(), skip_all()] {
            let rewrites = seed(&romfs, &skips, "Item_A", true);
            assert_eq!(asks_scene(&rewrites), 2, "{skips:?}");
            // His scene gives the dealt item, or the flow that starts it does,
            // once the scene is cut.
            let man = flows::current(&romfs, &rewrites, MAN).unwrap();
            let storm = flows::current(&romfs, &rewrites, scene::MELODY_GET_STORM).unwrap();
            assert_eq!(
                names(&man, "Item_A") + names(&storm, "Item_A"),
                1,
                "{skips:?}"
            );
        }
        // With the songs left vanilla he keeps asking for the song he teaches.
        for skips in [crate::settings::Skips::default(), skip_all()] {
            let rewrites = seed(&romfs, &skips, "Item_A", false);
            assert_eq!(asks_scene(&rewrites), 0, "{skips:?}");
        }
    }
}
