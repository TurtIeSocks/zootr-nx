//! The windmill man teaches only while Link holds the Song of Storms, and his
//! check's grant lives in the scene those questions lead to. So a seed that
//! put that song at another check leaves his check ungiven: he never starts
//! his scene again, and Link plays Epona's Song at the windmill for nothing.

use super::*;
use crate::gamedata::got_flag;
use crate::known::ActorName;
use crate::settings::{Setting, Words};

/// The man in the windmill, whose own flow starts his song's scene.
const MAN: &ActorName = actor::NPC_HYLIA_009_ADULT;

/// With the songs shuffled, the windmill man asks his own scene's played flag
/// where he asked for the song he teaches. Left vanilla his check isn't one,
/// and a Link who starts the seed holding the song shouldn't be shown a get
/// for it.
pub(super) fn teach(rewrites: &mut Rewrites, on: &Words) -> Result<()> {
    if !on.has(Setting::Songs) {
        return Ok(());
    }
    rewrites.edit(MAN, |f| {
        until_taught(f, scene::MELODY_GET_STORM, item::MELODY_STORM_SONG)
    })
}

/// The questions in `flow` on the Bool `name`.
fn asks(flow: &Flowchart, name: &str) -> Vec<u16> {
    flows::running_on(flow, IS_BOOL, GAME_DATA, name)
}

/// Ask the played flag of the gift's own scene `scene`, where `flow` asked
/// whether Link holds `song`, at every question on the way to that scene's
/// mark: its transition, or the set of its played flag a cutscene skip left in
/// its place. The cases stay where they are, so the scene runs while the flag
/// is unset and never once it's set: the check gives once, with whatever the
/// seed dealt there. His talk keeps asking for the song, which is what it's
/// for.
fn until_taught(flow: &mut Flowchart, scene: &str, song: &ItemName) -> Result<()> {
    let asked = got_flag(song);
    let (plays, sets) = scene_marks(flow, scene);
    ensure!(
        !plays.is_empty() || !sets.is_empty(),
        "{} never marks {scene}",
        flow.name
    );
    let marks: BTreeSet<u16> = plays.into_iter().chain(sets).collect();
    let mut gates = asks(flow, &asked);
    gates.retain(|&i| decides(flow, &marks, i));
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
    let mut after = flow.events[at as usize].kind.after();
    after.any(|to| !flows::reachable_from(flow, Some(to)).is_disjoint(marks))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::scene;

    /// Whether his scene plays, or a skip left its played flag in its place.
    #[test]
    fn the_windmill_man_asks_his_scene_where_he_asked_for_the_song() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let whole = flows::load(&romfs, MAN).unwrap().unwrap();
        let mut cut = flows::load(&romfs, MAN).unwrap().unwrap();
        crate::cut::swap(&mut cut, scene::MELODY_GET_STORM, &[]).unwrap();
        assert!(scene_marks(&cut, scene::MELODY_GET_STORM).0.is_empty());
        for flow in [whole, cut] {
            asks_his_scene(flow);
        }
    }

    fn asks_his_scene(mut flow: Flowchart) {
        let song = got_flag(item::MELODY_STORM_SONG);
        assert_eq!(asks(&flow, &song).len(), 4);
        until_taught(&mut flow, scene::MELODY_GET_STORM, item::MELODY_STORM_SONG).unwrap();
        let flow = Flowchart::parse(&flow.to_bytes()).unwrap().unwrap();
        let played = played_flag(scene::MELODY_GET_STORM);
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
            let runs = |answer| flows::reachable_from(&flow, flow.case(at, answer).ok());
            // His scene runs while the flag is unset, and never once it's set.
            let unset = runs(EventKind::NO);
            let set = runs(EventKind::YES);
            assert!(
                !marks.is_disjoint(&unset),
                "#{at} never runs {}",
                scene::MELODY_GET_STORM
            );
            assert!(marks.is_disjoint(&set), "#{at} runs it once given");
        }
    }

    /// Left vanilla he keeps asking for the song he teaches.
    #[test]
    fn his_questions_change_only_with_the_songs_shuffled() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let played = played_flag(scene::MELODY_GET_STORM);
        let asked = |on: Words| {
            let mut rewrites = Rewrites::new(&romfs);
            teach(&mut rewrites, &on).unwrap();
            asks(&rewrites.flow(MAN).unwrap(), &played).len()
        };
        assert_eq!(asked(Words::of([Setting::Songs])), 2);
        assert_eq!(asked(Words::default()), 0);
    }
}
