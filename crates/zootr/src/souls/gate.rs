//! A boss waits for its soul (boss souls spec, 2026-12-17). Its
//! placements, and the box on the floor that starts its intro, stand only
//! while the soul's owned flag is on: without it the arena is quiet and
//! Link walks in and out. Found with Link inside, the boss comes at once.
//! Barinade and Ganondorf have no box: their door's event asks the soul.

use anyhow::{Context, Result, bail};
use ounce_formats::{EventKind, Flowchart, Link, Romfs};

use super::{SOULS, Soul, flag};
use crate::flows::{self, Bools, Rewrites};
use crate::known::{Name, field, flow};
use crate::settings::NewGame;

/// Each soul's placements, in [`SOULS`]' order: the boss, its parts, and
/// the box that starts its intro.
#[rustfmt::skip]
const WAITS: [&[u64]; SOULS.len()] = [
    // Gohma, her box.
    &[15302759724049838417, 1077111507546134363],
    // King Dodongo, his box.
    &[14111865264241563730, 12000721168715970456],
    // Barinade: his door asks instead of a box.
    &[5378347645760126735],
    // Phantom Ganon, his box.
    &[576026214364883467, 4341048162824362828],
    // Volvagia, her box.
    &[2161486807533192031, 12507043200103143928],
    // Morpha, its box.
    &[18432514281933120131, 10288466369365142841],
    // Bongo Bongo's two hands and body, its box.
    &[14348441388673023512, 13112551109176772166, 12744954271284998681, 1706625098359353664],
    // Koume, Kotake, Twinrova fused, their box.
    &[9701282887062769813, 5726548152459125545, 18108843817355996044, 12872101461929980203],
    // Ganondorf (his door asks), Ganon's two halves, and the box in the
    // final battle's field.
    &[15798214583796164285, 17036659268350394533, 6419752995561535374, 4702981707390979947],
];

/// Where in [`SOULS`] Barinade's and Ganon's are.
const BARINADE: usize = 2;
const GANON: usize = 8;

/// The souls `new_game` shuffles, with their placements. A setting off
/// leaves its bosses as vanilla has them.
fn waiting(new_game: &NewGame) -> impl Iterator<Item = (&'static Soul, &'static [u64])> + use<'_> {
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
                .map(move |h| format!("{h}.Presence.{}={owned}", field::FLAG_NAME))
        })
        .collect()
}

/// Make Barinade's and Ganondorf's door events ask their soul, when it's
/// shuffled.
pub fn doors(romfs: &Romfs, rewrites: &mut Rewrites, new_game: &NewGame) -> Result<()> {
    let on = |at: usize| new_game.on.contains(SOULS[at].setting);
    if !on(BARINADE) && !on(GANON) {
        return Ok(());
    }
    let water = flows::current(romfs, rewrites, flow::GET_STONE_OF_WATER.get())?;
    let bools = Bools::load(&water)?;
    if on(BARINADE) {
        let soul = flag(SOULS[BARINADE].name);
        flows::edit(romfs, rewrites, flow::GET_STONE_OF_WATER.get(), |f| {
            barinade(f, &bools, &soul)
        })?;
    }
    if on(GANON) {
        let soul = flag(SOULS[GANON].name);
        flows::edit(
            romfs,
            rewrites,
            flow::COMMON_DUNGEON_OPEN_SHUTTER_MOVE.get(),
            |f| ganondorf(f, &bools, &soul),
        )?;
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

/// Barinade's door first asks whether he's beaten: if so it only opens,
/// else it plays his intro. Without his soul it goes the beaten way, into
/// a quiet room.
fn barinade(f: &mut Flowchart, bools: &Bools, soul: &str) -> Result<()> {
    let (_, mut at) = entry(f, flow::STONE_OF_WATER_BOSS_APPEAR)?;
    let (plain, intro) = loop {
        match &f.events[at as usize].kind {
            EventKind::Action { next: Some(n), .. } => at = *n,
            EventKind::Switch { cases, .. } => match cases[..] {
                [(0, plain), (1, intro)] => break (plain, intro),
                _ => bail!("{} asks something else first", f.name),
            },
            _ => bail!("{} asks nothing before the intro", f.name),
        }
    };
    let ask = bools.ask(f, flows::string(soul), intro, plain)?;
    f.link(Link::Branch(at, 1), Some(ask))
}

/// Ganondorf's door unlocks, walks Link in, shuts behind him and plays the
/// intro. Without his soul it does none of it: the door stays locked and
/// Link keeps the key.
fn ganondorf(f: &mut Flowchart, bools: &Bools, soul: &str) -> Result<()> {
    let (at, main) = entry(f, flow::UNLOCK_GANON_BOSS_ROOM_MOVE_TO0)?;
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
            "15302759724049838417.Presence.{}={}",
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
    fn barinades_door_asks_his_soul_before_the_intro() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let mut rewrites = Rewrites::default();
        let before = flows::current(&romfs, &rewrites, flow::GET_STONE_OF_WATER.get()).unwrap();
        doors(&romfs, &mut rewrites, &with(&[SHUFFLE_BOSS_SOULS])).unwrap();
        let after = flows::current(&romfs, &rewrites, flow::GET_STONE_OF_WATER.get()).unwrap();
        let (_, mut at) = entry(&after, flow::STONE_OF_WATER_BOSS_APPEAR).unwrap();
        while let EventKind::Action { next: Some(n), .. } = after.events[at as usize].kind {
            at = n;
        }
        let EventKind::Switch { cases, .. } = &before.events[at as usize].kind else {
            panic!("no first question");
        };
        let [(0, plain), (1, intro)] = cases[..] else {
            panic!("{cases:?}")
        };
        let EventKind::Switch { cases, .. } = &after.events[at as usize].kind else {
            panic!("no first question");
        };
        let (name, answers) = asked(&after, cases[1].1);
        assert_eq!(name, flag(SOULS[BARINADE].name));
        assert_eq!(answers, vec![(0, intro), (1, plain)]);
        // Ganon's soul is off: his door is untouched.
        let shutter = flow::COMMON_DUNGEON_OPEN_SHUTTER_MOVE.get();
        assert!(!rewrites.contains_key(&flows::rel(shutter)));
    }

    #[test]
    fn ganondorfs_door_asks_his_soul_first() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let mut rewrites = Rewrites::default();
        let shutter = flow::COMMON_DUNGEON_OPEN_SHUTTER_MOVE.get();
        let before = flows::current(&romfs, &rewrites, shutter).unwrap();
        doors(&romfs, &mut rewrites, &with(&[SHUFFLE_GANONS_SOUL])).unwrap();
        let after = flows::current(&romfs, &rewrites, shutter).unwrap();
        let (_, unlock) = entry(&before, flow::UNLOCK_GANON_BOSS_ROOM_MOVE_TO0).unwrap();
        let (_, ask) = entry(&after, flow::UNLOCK_GANON_BOSS_ROOM_MOVE_TO0).unwrap();
        let (name, answers) = asked(&after, ask);
        assert_eq!(name, flag(SOULS[GANON].name));
        assert_eq!(answers[0], (0, unlock));
        let EventKind::Action { next, .. } = after.events[answers[1].1 as usize].kind else {
            panic!("no is a call");
        };
        assert_eq!(next, None, "no ends the event");
    }
}
