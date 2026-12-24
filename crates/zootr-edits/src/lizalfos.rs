//! Both Lizalfos fights in Dodongo's Cavern start from either door. Each
//! room bars its two doors from the inside until the Lizalfos fall, but
//! only the way in made them: a Link who came by the other door (a boss
//! door's way out, a teleport) was shut in with nothing to fight.
//!
//! ```text
//! Lizalfos made:  Link comes in by the entrance, or the room's flag is on
//!                 (now: or by the exit)
//! flag set:       Link comes in by the entrance (now: Lizalfos made)
//! Lizalfos shown: the entrance's event, played as it opens on a barred room
//!                 (now: the exit plays it too)
//! ```
//!
//! They're made hidden, and only that event shows them. It finds them, and
//! the marks its camera looks at, by name among what its door links to, so
//! the exit gains the entrance's.

use anyhow::{Context, Result, ensure};
use oot_api::Placement;
use ounce_formats::Byml;
use ounce_formats::ainb::File;
use ounce_romfs::{ModBuilder, Romfs};

use crate::checks::{self, DYNAMIC, actors, actors_mut, hash_of, str_field};
use crate::graphs::logic;
use crate::known::{ModuleName, field, module};

/// Each fight's doors, the lower room's first: its entrance and its exit.
const DOORS: [(Placement, Placement); 2] = [
    (
        Placement::DodongosCavernLowerLizalfosEntrance,
        Placement::DodongosCavernLowerLizalfosExit,
    ),
    (
        Placement::DodongosCavernUpperLizalfosEntrance,
        Placement::DodongosCavernUpperLizalfosExit,
    ),
];

const LINKS: &str = "Links";
const NAME: &str = "Name";

/// The two fights' modules, the lower room's first.
const ROOMS: [&ModuleName; 2] = [
    module::GIMMICK_DODONGO_CAVERN_MIDDLE_BOSS01_2807,
    module::GIMMICK_DODONGO_CAVERN_MIDDLE_BOSS02_6DEE,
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
    let mut f = File::parse(room)?;
    let g = f.graph()?;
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

    let made = (f.find(field::OPERATE_OR_FIX_INPUT_TRUE.get())).context("nothing makes them")?;
    f.add_source(made, field::BOOL_MULTI.get(), exit, passed)?;
    let (was, now) = ((entrance, passed), (made, field::TRUE.get()));
    f.swap_source(flag, field::IS_DRIVE.get(), was, now)?;
    f.to_bytes()
}

/// Each fight's exit in `root`, a map's placements, playing its entrance's
/// event. Whether the map held one.
pub fn place(root: &mut Byml) -> Result<bool> {
    let mut any = false;
    for (entrance, exit) in DOORS {
        let door = |hash| actors(root).map(|a| a.iter().find(|a| hash_of(a) == Some(hash)));
        let Some(entrance) = door(entrance.hash())? else {
            continue;
        };
        let event = (entrance.as_map()?.get(DYNAMIC))
            .and_then(|d| str_field(d, field::SHUTTER_EVENT))
            .context("the entrance plays no event")?
            .to_owned();
        // Each door has shutters and camera marks of its own, by the same
        // names.
        let theirs = linked(root, door(exit.hash())?.context("no exit")?)?;
        let mut gained = Vec::new();
        for (link, name) in linked(root, entrance)? {
            if name.is_none() || theirs.iter().any(|(_, theirs)| *theirs == name) {
                continue;
            }
            let mut link = link.clone();
            link.as_mut_map()?
                .insert("Src".into(), Byml::U64(exit.hash()));
            gained.push(link);
        }

        let exit = (actors_mut(root)?.iter_mut()).find(|a| hash_of(a) == Some(exit.hash()));
        let exit = exit.context("no exit")?.as_mut_map()?;
        let dynamic = exit.get_mut(DYNAMIC).context("an exit with no Dynamic")?;
        let key = field::SHUTTER_EVENT.get().into();
        (dynamic.as_mut_map()?).insert(key, Byml::String(event.into()));
        let links = exit.get_mut(LINKS).context("an exit with no links")?;
        links.as_mut_array()?.extend(gained);
        any = true;
    }
    Ok(any)
}

/// Each of `door`'s links in `root`, with the name of what it leads to.
fn linked<'a>(root: &'a Byml, door: &'a Byml) -> Result<Vec<(&'a Byml, Option<&'a str>)>> {
    let links = door.as_map()?.get(LINKS).context("a door with no links")?;
    let all = actors(root)?;
    let named = |link: &'a Byml| {
        let to = checks::dst(link)?;
        str_field(all.iter().find(|a| hash_of(a) == Some(to))?, NAME)
    };
    Ok((links.as_array()?.iter()).map(|l| (l, named(l))).collect())
}

#[cfg(test)]
mod tests {
    use ounce_formats::ainb::Graph;
    use ounce_formats::ainb::check;

    use super::*;
    use crate::checks::{banc_files, load_banc};
    use crate::known::{Name, map};

    /// Each exit plays its entrance's event, with everything the entrance
    /// links by name under the same names, and keeps its own links.
    #[test]
    fn the_exits_show_the_lizalfos_too() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut placed = 0;
        for rel in banc_files(&romfs).unwrap() {
            if !rel.contains(map::DODONGO_CAVERN.get()) {
                continue;
            }
            let before = load_banc(&romfs, &rel).unwrap().root;
            let mut root = before.clone();
            if !place(&mut root).unwrap() {
                assert_eq!(before, root, "{rel}");
                continue;
            }
            placed += 1;
            for (entrance, exit) in DOORS {
                let door = |root: &Byml, hash| {
                    let all = actors(root).unwrap();
                    let found = all.iter().find(|a| hash_of(a) == Some(hash));
                    found.unwrap().clone()
                };
                let event = |door: &Byml| {
                    let dynamic = &door.as_map().unwrap()[DYNAMIC];
                    str_field(dynamic, field::SHUTTER_EVENT).map(str::to_owned)
                };
                let names = |hash| -> Vec<String> {
                    let door = door(&root, hash);
                    let mut names: Vec<String> = (linked(&root, &door).unwrap().iter())
                        .filter_map(|(_, name)| Some((*name)?.to_owned()))
                        .collect();
                    names.sort();
                    names
                };
                let (was, now) = (door(&before, exit.hash()), door(&root, exit.hash()));
                assert_eq!(event(&was), None);
                assert!(event(&now).is_some());
                assert_eq!(event(&now), event(&door(&root, entrance.hash())));
                assert_eq!(names(exit.hash()), names(entrance.hash()));
                let links =
                    |door: &Byml| door.as_map().unwrap()[LINKS].as_array().unwrap().to_vec();
                let (was, now) = (links(&was), links(&now));
                assert_eq!(now[..was.len()], was);
                let src = |l: &Byml| l.as_map().unwrap()["Src"].as_int::<u64>().unwrap();
                assert!(now.iter().all(|l| src(l) == exit));
            }
        }
        assert_eq!(placed, 1);
    }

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
