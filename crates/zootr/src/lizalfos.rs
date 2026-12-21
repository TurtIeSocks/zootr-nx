//! Both Lizalfos fights in Dodongo's Cavern start from either door. Each
//! room bars its two doors from the inside until the Lizalfos fall, but
//! only the way in made them: a Link who came by the other door (a boss
//! door's way out, a teleport) was shut in with nothing to fight.
//!
//! ```text
//! Lizalfos made: Link comes in by the entrance, or the room's flag is on
//!                (now: or by the exit)
//! flag set:      Link comes in by the entrance (now: Lizalfos made)
//! ```

use anyhow::{Context, Result, ensure};
use ounce_formats::ainb::{File, Graph};
use ounce_formats::{ModBuilder, Romfs};

use crate::graphs::logic;
use crate::known::{Name, field, map};

/// The two fights' modules, the lower room's first.
const ROOMS: [&Name; 2] = [
    map::GIMMICK_DODONGO_CAVERN_MIDDLE_BOSS01_2807,
    map::GIMMICK_DODONGO_CAVERN_MIDDLE_BOSS02_6DEE,
];

pub fn write(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    for room in ROOMS {
        let module = logic(room);
        builder.write(&module, &from_either_door(&romfs.read(&module)?)?)?;
    }
    Ok(())
}

/// `room` with its exit's passage beside its entrance's in what makes the
/// Lizalfos, and its flag set by that.
fn from_either_door(room: &[u8]) -> Result<Vec<u8>> {
    let g = Graph::parse(room)?;
    let passed = field::IS_PLAYING_EVENT.get();
    let (flag, entrance) = (g.nodes.iter().enumerate())
        .filter(|(_, n)| n.name == field::TRIGGER_GAME_DATA_SET_BOOL_TRUE.get())
        .find_map(|(i, n)| {
            let sources = &n.input(field::IS_DRIVE.get())?.sources;
            let door = sources.iter().find(|s| s.output == passed)?.node;
            Some((i, door))
        })
        .context("no flag set by the entrance")?;
    let door = &g.nodes[entrance].name;
    let mut others = (0..g.nodes.len()).filter(|&i| i != entrance && g.nodes[i].name == *door);
    let exit = others.next().context("no exit")?;
    ensure!(others.next().is_none(), "more than two doors");

    let mut f = File::parse(room)?;
    let made = (f.find(field::OPERATE_OR_FIX_INPUT_TRUE.get())).context("nothing makes them")?;
    f.add_source(made, field::BOOL_MULTI.get(), exit, passed)?;
    let (was, now) = ((entrance, passed), (made, field::TRUE.get()));
    f.swap_source(flag, field::IS_DRIVE.get(), was, now)?;
    f.to_bytes()
}

#[cfg(test)]
mod tests {
    use ounce_formats::ainb::check;

    use super::*;

    /// Every door that bars Link in also makes the Lizalfos, and the flag
    /// that keeps them made is set whichever door he took.
    #[test]
    fn the_fight_starts_from_either_door() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for room in ROOMS {
            let bytes = from_either_door(&romfs.read(&logic(room)).unwrap()).unwrap();
            check(&bytes).unwrap();
            let g = Graph::parse(&bytes).unwrap();
            let from = |n: usize, input: &Name| -> Vec<(usize, &str)> {
                let input = g.nodes[n].input(input.get()).unwrap();
                (input.sources.iter())
                    .map(|s| (s.node, &*s.output))
                    .collect()
            };
            let passed = field::IS_PLAYING_EVENT.get();
            let lizalfos: Vec<usize> = (0..g.nodes.len())
                .filter(|&n| g.nodes[n].name == field::ACTOR_LOGIC_SIMPLE_ACTOR.get())
                .collect();
            assert_eq!(lizalfos.len(), 2, "{room}");
            let made = from(lizalfos[0], field::LOGIC_CREATE);
            let [(cue, "True")] = made[..] else {
                panic!("{room}: made by {made:?}")
            };
            assert_eq!(from(lizalfos[1], field::LOGIC_CREATE), made, "{room}");

            let cues = from(cue, field::BOOL_MULTI);
            let by_door: Vec<usize> = (cues.iter())
                .filter(|(_, output)| *output == passed)
                .map(|(n, _)| *n)
                .collect();
            let shutter = &g.nodes[by_door[0]].name;
            let doors: Vec<usize> = (0..g.nodes.len())
                .filter(|&n| g.nodes[n].name == *shutter)
                .collect();
            assert_eq!(doors.len(), 2, "{room}");
            assert!(
                doors.iter().all(|d| by_door.contains(d)),
                "{room}: {cues:?}"
            );
            assert_eq!(cues.len(), 3, "{room}: the flag still counts, {cues:?}");
            let sets = (0..g.nodes.len())
                .filter(|&n| g.nodes[n].name == field::TRIGGER_GAME_DATA_SET_BOOL_TRUE.get())
                .filter(|&n| from(n, field::IS_DRIVE) == [(cue, "True")])
                .count();
            assert_eq!(sets, 1, "{room}");
        }
    }
}
