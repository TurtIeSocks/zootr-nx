//! A song's scene with Learning Songs not skipped: it plays. Its lesson
//! teaches the song by melody type on top of the scene's own grant, so
//! where the song moved the lesson goes and the scene around it stays.
//! Where it didn't, a randomizer's Link may meet the teacher with no
//! ocarina, and the scene then asks for one before each step of the lesson.

use super::*;
use crate::flows::Model;
use crate::gamedata::got_flag;
use crate::settings::{At, Setting};

/// Either ocarina will do for a lesson.
const OCARINAS: [&Name; 2] = [item::OCARINA_FAIRY, item::OCARINA_TIME];

/// Fit each song scene's lesson to what `drops` put there.
pub(super) fn settle(
    romfs: &Romfs,
    rewrites: &mut Rewrites,
    drops: &HashMap<u64, Drop>,
    randomized: bool,
) -> Result<()> {
    let held = match randomized {
        true => Some(pedestal::held(romfs)?),
        false => None,
    };
    for song in GIFTS
        .iter()
        .filter(|g| g.setting == Some(At::On(Setting::Songs)))
    {
        let scene = (TAUGHT.iter())
            .find(|t| t.0 == song.flow)
            .map_or(song.flow, |t| t.1);
        let moved = item_at(drops, song.hash(), song.item) != song.item;
        match (&held, moved) {
            (_, true) => flows::edit(romfs, rewrites, scene, |f| untaught(f, song.item))?,
            (Some(held), false) => flows::edit(romfs, rewrites, scene, |f| with_ocarina(f, held))?,
            (None, false) => {}
        }
    }
    Ok(())
}

/// The events of `flow` that run a step of the lesson, at least one.
fn steps(flow: &Flowchart) -> Result<Vec<u16>> {
    let steps: Vec<u16> = (0u16..)
        .zip(&flow.events)
        .filter(
            |(_, e)| matches!(&e.kind, EventKind::SubFlow { flowchart, .. } if flowchart == LESSON),
        )
        .map(|(i, _)| i)
        .collect();
    ensure!(!steps.is_empty(), "{} teaches nothing", flow.name);
    Ok(steps)
}

/// What stands in for event `at`: nothing, then what followed it.
fn without(flow: &Flowchart, at: u16) -> Result<EventKind> {
    let (EventKind::SubFlow { next: after, .. } | EventKind::Action { next: after, .. }) =
        flow.events[at as usize].kind
    else {
        bail!("{} #{at} branches", flow.name);
    };
    let mut nothing = later::nothing(flow)?;
    if let EventKind::Action { next, .. } = &mut nothing {
        *next = after;
    }
    Ok(nothing)
}

/// The scene with no lesson in it, and nothing marking `song` as got:
/// Bolero's scene sets its flag by hand.
fn untaught(flow: &mut Flowchart, song: &Name) -> Result<()> {
    for at in steps(flow)? {
        flow.events[at as usize].kind = without(flow, at)?;
    }
    let got = got_flag(song);
    let marks: Vec<u16> = (flows::events(flow, SET_BOOL).into_iter())
        .filter(|(_, p)| param(p, GAME_DATA) == Some(got.as_str()))
        .map(|(at, _)| at)
        .collect();
    for at in marks {
        flow.events[at as usize].kind = without(flow, at)?;
    }
    Ok(())
}

/// The scene with each step of its lesson run only while Link holds an
/// ocarina, asking as `held` asks the pouch.
fn with_ocarina(flow: &mut Flowchart, held: &Model) -> Result<()> {
    for at in steps(flow)? {
        let skip = without(flow, at)?;
        let skip = flow.push(skip);
        let step = flow.push(flow.events[at as usize].kind.clone());
        let [last, first] = OCARINAS;
        let ask = |flow: &mut Flowchart, ocarina: &Name, no: u16| -> Result<EventKind> {
            let mut params = held.params.clone();
            flows::set(&mut params, ACTOR, string(ocarina.get()))?;
            let (actor, query) = flow.query(&held.actor, held.name);
            // Case 0 is held.
            Ok(EventKind::Switch {
                actor,
                query,
                params,
                cases: vec![(0, step), (1, no)],
            })
        };
        let other = ask(flow, last, skip)?;
        let other = flow.push(other);
        // The step's own place asks first, so whatever led to it still does.
        flow.events[at as usize].kind = ask(flow, first, other)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gifts::tests::written;
    use crate::settings::Words;

    fn scenes() -> Vec<&'static Name> {
        (GIFTS
            .iter()
            .filter(|g| g.setting == Some(At::On(Setting::Songs))))
        .map(|g| {
            (TAUGHT.iter())
                .find(|t| t.0 == g.flow)
                .map_or(g.flow, |t| t.1)
        })
        .collect()
    }

    /// The flows of a game with the songs shuffled, each song's check
    /// holding a bottle when `moved` (Zelda's ocarina too), and Learning Songs not skipped.
    fn played(romfs: &Romfs, moved: bool, randomized: bool) -> Rewrites {
        let all = Flows::shared(romfs).unwrap();
        let drops = (GIFTS.iter())
            .filter(|g| {
                moved
                    && (g.setting == Some(At::On(Setting::Songs))
                        || matches!(g.how, How::Cut { .. }))
            })
            .map(|g| (g.hash(), Drop::from(item::BOTTLE.to_string())))
            .collect();
        let on = match randomized {
            true => Words::of([Setting::Songs]),
            false => Words::default(),
        };
        let rules = Rules {
            on: &on,
            randomized,
            skip_lessons: false,
        };
        let mut rewrites = Rewrites::default();
        let lines = crate::progressive::Lines::default();
        let asking = crate::prices::Asking::vanilla();
        give_all(romfs, &all, &mut rewrites, &drops, lines, rules, asking).unwrap();
        rewrites
    }

    #[test]
    fn a_moved_songs_scene_plays_with_no_lesson_and_gives_the_item() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let rewrites = played(&romfs, true, true);
        for scene in scenes() {
            let before = flows::load(&romfs, scene).unwrap().unwrap();
            let after = written(&rewrites, scene);
            assert!(steps(&after).is_err(), "{scene}");
            assert_eq!(before.events.len(), after.events.len(), "{scene}");
            // Every entry point still opens on the event it did.
            let opens =
                |f: &Flowchart| -> Vec<_> { f.entry_points.iter().map(|e| e.main).collect() };
            assert_eq!(opens(&before), opens(&after), "{scene}");
        }
        // Zelda's ocarina too, in the scene that teaches the Song of Time.
        let given = GIFTS.iter().filter(|g| {
            g.setting == Some(At::On(Setting::Songs)) || matches!(g.how, How::Cut { .. })
        });
        for song in given {
            let text = flows::render(&written(&rewrites, song.flow));
            assert!(text.contains(item::BOTTLE.get()), "{}", song.flow);
            // Props and effects keep its name: nothing hands it over, shows
            // it as got or marks it so.
            let gives = (text.lines())
                .filter(|l| l.contains(&format!("\"{}\"", song.item)) || l.contains("IsGet."))
                .find(|l| {
                    ["PouchContent", "SetGameDataBool"]
                        .iter()
                        .any(|g| l.contains(g))
                });
            assert_eq!(gives, None, "{}", song.flow);
        }
    }

    #[test]
    fn a_randomizers_lesson_asks_for_an_ocarina_first() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let rewrites = played(&romfs, false, true);
        for scene in scenes() {
            let flow = written(&rewrites, scene);
            let calls = steps(&flow).unwrap();
            for step in calls {
                let asked = flow.links_to(step);
                assert_eq!(asked.len(), OCARINAS.len(), "{scene} #{step}");
                assert!(
                    asked.iter().all(|l| matches!(l, Link::Branch(_, 0))),
                    "{scene} #{step}: {asked:?}"
                );
            }
        }
    }

    #[test]
    fn a_vanilla_games_songs_are_the_games_own() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let rewrites = played(&romfs, false, false);
        for scene in scenes() {
            assert!(!rewrites.contains_key(&flows::rel(scene)), "{scene}");
        }
    }
}
