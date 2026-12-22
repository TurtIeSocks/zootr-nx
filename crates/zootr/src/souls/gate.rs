//! A boss waits for its soul (boss souls spec, 2026-12-17). Its
//! placements, and the box on the floor that starts its intro, stand only
//! while the soul's owned flag is on: without it the arena is quiet and
//! Link walks in and out. Found with Link inside, the boss comes at once.
//! Barinade and Ganondorf have no box: their door's event asks the soul,
//! and without it the door stays shut.

use anyhow::{Context, Result};
use oot_api::{Placement, placement};
use ounce_formats::{Flowchart, Link, Romfs};

use super::{SOULS, Soul, flag};
use crate::flows::{self, Bools, Rewrites};
use crate::known::{Name, field, flow};
use crate::settings::NewGame;

/// Each soul's placements, in [`SOULS`]' order: the boss, its parts, and
/// the box that starts its intro.
#[rustfmt::skip]
const WAITS: [&[Placement]; SOULS.len()] = [
    // Gohma, her box.
    &[placement!(15302759724049838417), placement!(1077111507546134363)],
    // King Dodongo, his box.
    &[placement!(14111865264241563730), placement!(12000721168715970456)],
    // Barinade: his door asks instead of a box.
    &[placement!(5378347645760126735)],
    // Phantom Ganon, his box.
    &[placement!(576026214364883467), placement!(4341048162824362828)],
    // Volvagia, her box.
    &[placement!(2161486807533192031), placement!(12507043200103143928)],
    // Morpha, its box.
    &[placement!(18432514281933120131), placement!(10288466369365142841)],
    // Bongo Bongo's two hands and body, its box.
    &[placement!(14348441388673023512), placement!(13112551109176772166), placement!(12744954271284998681), placement!(1706625098359353664)],
    // Koume, Kotake, Twinrova fused, their box.
    &[placement!(9701282887062769813), placement!(5726548152459125545), placement!(18108843817355996044), placement!(12872101461929980203)],
    // Ganondorf (his door asks), Ganon's two halves, and the box in the
    // final battle's field.
    &[placement!(15798214583796164285), placement!(17036659268350394533), placement!(6419752995561535374), placement!(4702981707390979947)],
];

/// Where in [`SOULS`] Barinade's and Ganon's are.
const BARINADE: usize = 2;
const GANON: usize = 8;

/// The souls `new_game` shuffles, with their placements. A setting off
/// leaves its bosses as vanilla has them.
fn waiting(
    new_game: &NewGame,
) -> impl Iterator<Item = (&'static Soul, &'static [Placement])> + use<'_> {
    (SOULS.iter().zip(WAITS)).filter(|(s, _)| new_game.on.contains(s.setting))
}

/// The placement fields that hold each shuffled soul's boss out until
/// it's found.
pub fn fields(new_game: &NewGame) -> Vec<String> {
    waiting(new_game)
        .flat_map(|(soul, hashes)| {
            let owned = flag(soul.name);
            hashes
                .iter()
                .map(move |h| format!("{}.Presence.{}={owned}", h.hash, field::FLAG_NAME))
        })
        .collect()
}

/// The doors whose event starts a boss's intro: the soul, and the door's
/// flow and entry. Barinade's opens and plays his intro, Ganondorf's
/// unlocks, walks Link in and plays his. Either room bars Link in behind
/// the door, so without the soul the event does none of it: the door stays
/// shut, and Ganondorf's key stays Link's.
const DOORS: [(usize, &Name, &Name); 2] = [
    (
        BARINADE,
        flow::GET_STONE_OF_WATER,
        flow::STONE_OF_WATER_BOSS_APPEAR,
    ),
    (
        GANON,
        flow::COMMON_DUNGEON_OPEN_SHUTTER_MOVE,
        flow::UNLOCK_GANON_BOSS_ROOM_MOVE_TO0,
    ),
];

/// Make each door's event ask its soul first, when it's shuffled.
pub fn doors(romfs: &Romfs, rewrites: &mut Rewrites, new_game: &NewGame) -> Result<()> {
    let on = DOORS
        .iter()
        .filter(|(at, ..)| new_game.on.contains(SOULS[*at].setting));
    let mut on = on.peekable();
    if on.peek().is_none() {
        return Ok(());
    }
    // The shutter's flow asks no Bool: borrow the water flow's question.
    let water = flows::current(romfs, rewrites, flow::GET_STONE_OF_WATER.get())?;
    let bools = Bools::load(&water)?;
    for (at, name, door) in on {
        let soul = flag(SOULS[*at].name);
        flows::edit(romfs, rewrites, name.get(), |f| {
            asks_first(f, &bools, door, &soul)
        })?;
    }
    Ok(())
}

/// The event `entry` starts at, and the entry's index.
fn entry(f: &Flowchart, entry: &Name) -> Result<(usize, u16)> {
    let at = f.entry_points.iter().position(|e| e.name == **entry);
    let at = at.with_context(|| format!("{} has no {entry}", f.name))?;
    let main = f.entry_points[at].main;
    Ok((at, main.with_context(|| format!("{entry} runs nothing"))?))
}

/// `door` asks `soul` before anything: owned, it runs as it did, else it
/// ends quietly.
fn asks_first(f: &mut Flowchart, bools: &Bools, door: &Name, soul: &str) -> Result<()> {
    let (at, main) = entry(f, door)?;
    let end = flows::ending(f).with_context(|| format!("{} has no quiet end", f.name))?;
    let ask = bools.ask(f, flows::string(soul), main, end)?;
    f.link(Link::Entry(at), Some(ask))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flows::{GAME_DATA, IS_BOOL, param};
    use crate::game::dev_dump;
    use crate::settings::{SHUFFLE_BOSS_SOULS, SHUFFLE_GANONS_SOUL};
    use oot_api::placement;
    use ounce_formats::EventKind;

    fn with(on: &[&str]) -> NewGame {
        let mut new_game = NewGame::default();
        new_game.on.extend(on.iter().map(|s| s.to_string()));
        new_game
    }

    #[test]
    fn a_setting_off_leaves_every_boss_standing() {
        assert!(fields(&with(&[])).is_empty());
    }

    #[test]
    fn each_shuffled_boss_waits_on_its_soul() {
        let bosses = fields(&with(&[SHUFFLE_BOSS_SOULS]));
        let gohma = format!(
            "{}.Presence.{}={}",
            placement!(15302759724049838417).hash,
            field::FLAG_NAME,
            flag(SOULS[0].name)
        );
        assert!(bosses.contains(&gohma), "{bosses:?}");
        assert!(!bosses.iter().any(|f| f.ends_with(SOULS[GANON].name)));
        let ganon = fields(&with(&[SHUFFLE_GANONS_SOUL]));
        assert_eq!(ganon.len(), WAITS[GANON].len());
    }

    /// The question `ask` puts to the game: the Bool it names, and where
    /// each answer goes.
    fn asked(f: &Flowchart, ask: u16) -> (String, Vec<(u32, u16)>) {
        let EventKind::Switch {
            actor,
            query,
            params,
            cases,
        } = &f.events[ask as usize].kind
        else {
            panic!("event {ask} isn't a question");
        };
        let a = f.actor_of(*actor);
        assert_eq!(
            (&a.name[..], &a.queries[*query as usize][..]),
            flows::said(IS_BOOL)
        );
        (param(params, GAME_DATA).unwrap().to_string(), cases.clone())
    }

    #[test]
    fn each_door_asks_its_soul_first() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        for (at, name, door) in DOORS {
            let soul = SOULS[at].setting;
            let mut rewrites = Rewrites::default();
            let before = flows::current(&romfs, &rewrites, name.get()).unwrap();
            doors(&romfs, &mut rewrites, &with(&[soul])).unwrap();
            let after = flows::current(&romfs, &rewrites, name.get()).unwrap();
            let (_, start) = entry(&before, door).unwrap();
            let (_, ask) = entry(&after, door).unwrap();
            let (asked_for, answers) = asked(&after, ask);
            assert_eq!(asked_for, flag(SOULS[at].name), "{door}");
            assert_eq!(answers[0], (0, start), "{door}: owned runs as it did");
            let EventKind::Action { next, .. } = after.events[answers[1].1 as usize].kind else {
                panic!("{door}: not owned is no call");
            };
            assert_eq!(next, None, "{door}: not owned ends the event");
        }
    }
}
