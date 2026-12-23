//! The five songs the Zora's River frogs pay for, each a check of its own.

use super::*;
use crate::known::entry;

/// Grants `item` once for `song`, between the frog's "Here, take this!" and
/// its rupees. Every song shares that line, so `song` gets a copy of it.
/// Returns the grant.
pub(super) fn thank(
    flow: &mut Flowchart,
    flows: &Flows,
    song: Song,
    item: &str,
    given: &str,
) -> Result<u16> {
    let which = which_song(flow)?;
    let mut line = flow.events[flow.case(which, song as u32)? as usize]
        .kind
        .clone();
    let EventKind::Action { next, .. } = &mut line else {
        bail!("{} doesn't thank Link for {song:?}", flow.name);
    };
    let pay = next.with_context(|| format!("{} pays nothing for {song:?}", flow.name))?;
    let (first, grant) = rewards::once(flow, flows, pay, item, given)?;
    *next = Some(first);
    let line = flow.push(line);
    flow.reroute(which, song as u32, line)?;
    Ok(grant)
}

/// The question which song Link played, whose answers thank him: the frogs
/// ask it the first time they hear one.
fn which_song(flow: &Flowchart) -> Result<u16> {
    let known = flow.start(entry::TEACH_NEW_MUSIC)?;
    flow.case(known, EventKind::NO)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gifts::levels::tests::giving;
    use crate::gifts::tests::{grants, written};
    use crate::known::{FlagName, ItemName};
    use crate::settings::{Frogs, Words};

    const SONGS: [(Song, &FlagName, &ItemName); 5] = [
        (
            Song::Lullaby,
            flag::MINI_GAME_FROG_TENORS_ZELDA_LULLABY,
            item::HOOKSHOT,
        ),
        (
            Song::Epona,
            flag::MINI_GAME_FROG_TENORS_EPONA_SONG,
            item::ARROW_FIRE,
        ),
        (
            Song::Saria,
            flag::MINI_GAME_FROG_TENORS_SARIA_SONG,
            item::HAMMER,
        ),
        (
            Song::Sun,
            flag::MINI_GAME_FROG_TENORS_SUN_SONG,
            item::ARROW_ICE,
        ),
        (
            Song::Time,
            flag::MINI_GAME_FROG_TENORS_TIME_SONG,
            item::ARROW_LIGHT,
        ),
    ];

    /// The frogs tell the melodies apart by number, each number here the one
    /// that asks after its own song's Bool.
    #[test]
    fn each_song_is_numbered_as_the_frogs_number_it() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let flow = flows::load(&romfs, flow::MINI_GAME_FROG_TENORS)
            .unwrap()
            .unwrap();
        for (song, heard, _) in SONGS {
            let asks = |at: u16| match &flow.events[at as usize].kind {
                EventKind::Switch { params, .. } => param(params, GAME_DATA) == Some(heard.get()),
                _ => false,
            };
            let told = (0..flow.events.len() as u16)
                .filter_map(|at| flow.case(at, song as u32).ok())
                .any(asks);
            assert!(told, "{song:?}");
        }
    }

    /// The first time they hear a song, the frogs say their own line, then
    /// give that song's item once and no other's, then pay as they did.
    #[test]
    fn a_new_song_gives_its_item_between_the_frogs_line_and_their_pay() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let name = flow::MINI_GAME_FROG_TENORS;
        let before = flows::load(&romfs, name).unwrap().unwrap();
        let gift = |song: Song| {
            (GIFTS.iter())
                .find(|g| matches!(g.how, How::Frogs { song: s } if s == song))
                .unwrap()
        };
        let drops = (SONGS.iter())
            .map(|&(song, _, item)| (gift(song).hash(), Drop::from(item.to_string())))
            .collect();
        let mut rewrites = Rewrites::default();
        give_all(
            &romfs,
            &Flows::shared(&romfs).unwrap(),
            &mut rewrites,
            &drops,
            crate::progressive::Lines::default(),
            Rules::usual(&Words::of([Frogs::All])),
            crate::prices::Asking::vanilla(),
        )
        .unwrap();
        let after = written(&rewrites, name);
        let thanks = |flow: &Flowchart, song: Song| {
            let which = which_song(flow).unwrap();
            flow.case(which, song as u32).unwrap()
        };
        for (song, _, item) in SONGS {
            let line = thanks(&before, song);
            let pay = before.next(line).unwrap();
            let own = thanks(&after, song);
            let said = |flow: &Flowchart, at: u16| match &flow.events[at as usize].kind {
                EventKind::Action { params, .. } => params.clone(),
                _ => panic!("{song:?} says nothing"),
            };
            assert_eq!(said(&after, own), said(&before, line), "{song:?}");
            let asks = after.next(own).unwrap();
            let EventKind::Switch { params, .. } = &after.events[asks as usize].kind else {
                panic!("{song:?} gives without asking");
            };
            let given = gift(song).found().unwrap();
            assert_eq!(param(params, GAME_DATA), Some(given.as_str()));
            let twice = after.case(asks, EventKind::YES).unwrap();
            assert_eq!(twice, pay, "{song:?} twice");
            // From the mark on: this song's grant, then their pay.
            let mut at = after.case(asks, EventKind::NO).unwrap();
            let mut held = Vec::new();
            while at != pay {
                held.push(at);
                at = after.next(at).unwrap();
            }
            let names = |at: &u16| {
                matches!(&after.events[*at as usize].kind, EventKind::Action { params, .. }
                    if params.iter().any(|(_, v)| *v == string(item.get())))
            };
            assert_eq!(held.iter().filter(|at| names(at)).count(), 1, "{song:?}");
            assert_eq!(grants(&after, item.get()), 1, "{song:?}");
        }
    }

    /// A song and a heart piece of the frogs, both dealt ammo, each give it
    /// by what Link owns: the song's added grant is its own, so the heart's
    /// chain still finds the heart's (seed 7 of the scrub drops test).
    #[test]
    fn a_song_and_a_heart_dealt_one_ammo_each_give_it_by_level() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let item = item::OBJ_MAGIC_JAR_SMALL.get();
        let ours = GIFTS
            .iter()
            .filter(|g| g.flow == flow::MINI_GAME_FROG_TENORS);
        let heart = ours.clone().find(|g| g.item == HEART).unwrap();
        let song = ours
            .clone()
            .find(|g| matches!(g.how, How::Frogs { .. }))
            .unwrap();
        let drops = [heart, song]
            .map(|g| (g.hash(), Drop::from(item.to_string())))
            .into();
        let mut rewrites = Rewrites::default();
        give_all(
            &romfs,
            &Flows::shared(&romfs).unwrap(),
            &mut rewrites,
            &drops,
            crate::progressive::Lines::default(),
            Rules::usual(&Words::of([Frogs::All])),
            crate::prices::Asking::vanilla(),
        )
        .unwrap();
        let after = written(&rewrites, heart.flow);
        let lines = crate::progressive::Lines::default();
        let steps: Vec<_> = levels::steps(item, lines).collect();
        for step in &steps {
            let each = steps.iter().filter(|s| *s == step).count();
            assert_eq!(giving(&after, step), 2 * each, "{step}");
        }
    }
}
