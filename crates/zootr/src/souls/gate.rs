//! A boss waits for its soul (boss souls spec, 2026-12-17). Its
//! placements, and the box on the floor that starts its intro, stand only
//! while the soul's owned flag is on: without it the arena is quiet and
//! Link walks in and out. Found with Link inside, the boss comes at once.
//! Barinade and Ganondorf have no box: their door's event asks the soul,
//! and without it the door stays shut.

use anyhow::{Context, Result};
use oot_api::Placement;
use ounce_formats::{Flowchart, Link};
use ounce_romfs::Romfs;

use super::{SOULS, Soul};
use crate::flows::{self, Bools, Rewrites};
use crate::gamedata::got_flag;
use crate::known::ours::name;
use crate::known::{Name, field, flow};
use crate::settings::NewGame;

/// Each soul's placements, in [`SOULS`]' order: the boss, its parts, and
/// the box that starts its intro.
#[rustfmt::skip]
const WAITS: [&[Placement]; SOULS.len()] = [
    &[Placement::Gohma, Placement::GohmaBox],
    &[Placement::KingDodongo, Placement::KingDodongoBox],
    // Barinade: his door asks instead of a box.
    &[Placement::Barinade],
    &[Placement::PhantomGanon, Placement::PhantomGanonBox],
    &[Placement::Volvagia, Placement::VolvagiaBox],
    &[Placement::Morpha, Placement::MorphaBox],
    &[Placement::BongoBongoRightHand, Placement::BongoBongo, Placement::BongoBongoLeftHand, Placement::BongoBongoBox],
    &[Placement::Koume, Placement::Kotake, Placement::Twinrova, Placement::TwinrovaBox],
    // Ganondorf (his door asks), Ganon's two halves, and the box in the
    // final battle's field.
    &[Placement::Ganondorf, Placement::GanonSecondHalf, Placement::GanonFirstHalf, Placement::GanonBox],
];

/// The souls `new_game` shuffles, with their placements. A setting off
/// leaves its bosses as vanilla has them.
fn waiting(
    new_game: &NewGame,
) -> impl Iterator<Item = (&'static Soul, &'static [Placement])> + use<'_> {
    (SOULS.iter().zip(WAITS)).filter(|(s, _)| new_game.on.has(s.setting))
}

/// The placement fields that hold each shuffled soul's boss out until
/// it's found.
pub fn fields(new_game: &NewGame) -> Vec<String> {
    waiting(new_game)
        .flat_map(|(soul, hashes)| {
            let owned = got_flag(soul.name);
            hashes
                .iter()
                .map(move |h| format!("{}.Presence.{}={owned}", h.hash(), field::FLAG_NAME))
        })
        .collect()
}

/// The doors whose event starts a boss's intro: the soul, and the door's
/// flow and entry. Barinade's opens and plays his intro, Ganondorf's
/// unlocks, walks Link in and plays his. Either room bars Link in behind
/// the door, so without the soul the event does none of it: the door stays
/// shut, and Ganondorf's key stays Link's.
const DOORS: [(&Name, &Name, &Name); 2] = [
    (
        name::SOUL_BARINADE,
        flow::GET_STONE_OF_WATER,
        flow::STONE_OF_WATER_BOSS_APPEAR,
    ),
    (
        name::SOUL_GANON,
        flow::COMMON_DUNGEON_OPEN_SHUTTER_MOVE,
        flow::UNLOCK_GANON_BOSS_ROOM_MOVE_TO0,
    ),
];

/// Make each door's event ask its soul first, when it's shuffled.
pub fn doors(romfs: &Romfs, rewrites: &mut Rewrites, new_game: &NewGame) -> Result<()> {
    let shuffled = |soul: &Name| waiting(new_game).any(|(s, _)| s.name == soul);
    let mut on = (DOORS.iter())
        .filter(|(soul, ..)| shuffled(soul))
        .peekable();
    if on.peek().is_none() {
        return Ok(());
    }
    // The shutter's flow asks no Bool: borrow the water flow's question.
    let water = flows::current(romfs, rewrites, flow::GET_STONE_OF_WATER.get())?;
    let bools = Bools::load(&water)?;
    for (soul, name, door) in on {
        flows::edit(romfs, rewrites, name.get(), |f| {
            asks_first(f, &bools, door, &got_flag(soul))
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
    use crate::settings::Setting;

    use oot_api::Placement;
    use ounce_formats::EventKind;

    fn with(on: &[Setting]) -> NewGame {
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
        let bosses = fields(&with(&[Setting::ShuffleBossSouls]));
        let gohma = format!(
            "{}.Presence.{}={}",
            Placement::Gohma.hash(),
            field::FLAG_NAME,
            got_flag(name::SOUL_GOHMA)
        );
        assert!(bosses.contains(&gohma), "{bosses:?}");
        let on_ganon = |f: &String| f.ends_with(name::SOUL_GANON.get());
        assert!(!bosses.iter().any(on_ganon));
        let ganon = fields(&with(&[Setting::ShuffleGanonsSoul]));
        assert_eq!(ganon.len(), 4, "Ganondorf, Ganon's halves and his box");
        assert!(ganon.iter().all(on_ganon));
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
        for (soul, name, door) in DOORS {
            let setting = SOULS.iter().find(|s| s.name == soul).unwrap().setting;
            let mut rewrites = Rewrites::default();
            let before = flows::current(&romfs, &rewrites, name.get()).unwrap();
            doors(&romfs, &mut rewrites, &with(&[setting])).unwrap();
            let after = flows::current(&romfs, &rewrites, name.get()).unwrap();
            let (_, start) = entry(&before, door).unwrap();
            let (_, ask) = entry(&after, door).unwrap();
            let (asked_for, answers) = asked(&after, ask);
            assert_eq!(asked_for, got_flag(soul), "{door}");
            assert_eq!(answers[0], (0, start), "{door}: owned runs as it did");
            let EventKind::Action { next, .. } = after.events[answers[1].1 as usize].kind else {
                panic!("{door}: not owned is no call");
            };
            assert_eq!(next, None, "{door}: not owned ends the event");
        }
    }
}
