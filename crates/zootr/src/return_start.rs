//! Return to Start, shown to players as Warp (N64): from the System page,
//! Link goes back to his age's start, or to the entrance of the dungeon he's
//! in. The hook picks where from the table's starts ([`starts`]), then starts
//! the event that asks first ([`crate::return_prompt`]). Each age's start is the
//! seed's ([`Spawns`]): Link's house and the Temple of Time unless spawns
//! shuffle. A seed has it while its setting is on
//! ([`crate::settings::Setting::ReturnToStart`]), as every randomizer does.

use std::sync::LazyLock;

use zootr_hook::starts::{self, Arrival, Doorway, From, StartSpec};

use crate::dungeon::Dungeon;
use crate::entrances::{Spawns, boss};
use crate::known::{MapName, Name, map, scene};
use crate::logic::rooms_past_boss_door;
use crate::ocarina::TEXT;
use crate::world::Era;

/// Each age as the spoiler names it, in [`Era::BOTH`]'s order.
const AGES: [&str; 2] = ["Child", "Adult"];
/// Where the warp songs boot Link in, which a warp to a start does too.
#[cfg(test)]
const WARP_ARRIVE: &Name = scene::OCARINA_WARP_ARRIVE;
/// Where an exit boots Link in, as the dev teleport does.
const EXIT_ARRIVE: &Name = scene::SY_BANC_CHANGE_ARRIVE;
/// The maps with no arrival of their own: the tower's collapse and the
/// final battle. The warp is refused there.
const REFUSED: [&MapName; 2] = [map::CRUMBLING_GANON_CASTLE, map::FINAL_BATTLE_FIELD];

/// The prompt's line and choices in the warp songs' message file.
const PROMPT: &str = "Rando_ReturnToStart";
/// Each start's prompt, naming where it goes, in [`starts`]' order: its
/// line's label, its message ID and what it says with vanilla spawns. The
/// ages' lines say the seed's starts ([`crate::return_prompt::captions`]).
pub(crate) static PROMPTS: LazyLock<Vec<(String, String, String)>> = LazyLock::new(|| {
    let dungeon = |label: &str| {
        let the = if label.contains("'s ") { "" } else { "the " };
        format!("the entrance of {the}{label}")
    };
    let vanilla = Spawns::default();
    let ages = Era::BOTH.map(|era| vanilla.of(era).name.clone());
    let places = ages
        .into_iter()
        .chain(Dungeon::ALL.iter().map(|d| dungeon(d.label())));
    let prompt = |(i, place): (usize, String)| {
        let label = format!("{PROMPT}_{i:02}");
        let id = format!("{}:{label}", *TEXT);
        (label, id, says(&place))
    };
    places.enumerate().map(prompt).collect()
});

/// A prompt asking to go to `place`.
pub(crate) fn says(place: &str) -> String {
    format!("Return to {place}?")
}

/// Every start: each age's (`spawns`'), then each dungeon's entrance
/// inside, and the maps that refuse.
pub fn starts(spawns: &Spawns) -> Vec<StartSpec<'_>> {
    [seed_starts(spawns), fixed_starts()].concat()
}

/// The starts each seed writes in its table: each age's, which shuffled
/// spawns change.
pub fn seed_starts(spawns: &Spawns) -> Vec<StartSpec<'_>> {
    let from = [From::Child, From::Adult];
    (from.into_iter().zip(Era::BOTH).enumerate())
        .map(|(i, (from, era))| {
            let start = spawns.of(era);
            let to = Arrival {
                map: start.map.as_str(),
                spot: start.spot.as_str(),
                boot: start.boot().get(),
                ask: PROMPTS[i].1.as_str(),
                warp: start.warp,
            };
            StartSpec { from, to: Some(to) }
        })
        .collect()
}

/// The starts a seed's table holds, as the hook reads them: each age's,
/// and which dungeon's boss door leads to each boss's room
/// ([`crate::entrances::boss::led_from`]).
pub fn seed_bytes(spawns: &Spawns, doors: &[u8]) -> Vec<u8> {
    starts::bytes(&seed_starts(spawns), doors)
}

/// The starts the patch writes once, after the third far room's code: each
/// dungeon's way back and the maps that refuse, the same in every seed. The
/// dungeons come first, in [`Dungeon`]'s order: the seed's doors count on it.
/// The table's room has none to spare for them.
pub fn fixed_starts() -> Vec<StartSpec<'static>> {
    let ages = AGES.len();
    let dungeons = Dungeon::ALL.iter().map(|&d| {
        let to = Arrival {
            map: d.name().get(),
            spot: d.inside().get(),
            boot: EXIT_ARRIVE.get(),
            ask: PROMPTS[ages + d as usize].1.as_str(),
            warp: false,
        };
        let door = Doorway {
            rooms: rooms_past_boss_door(d.name()),
            line: boss::line(d).unwrap_or_default(),
        };
        (From::Map(d.name().get(), door), Some(to))
    });
    let refused = REFUSED.map(|m| (From::Map(m.get(), Doorway::default()), None));
    (dungeons.chain(refused))
        .map(|(from, to)| StartSpec { from, to })
        .collect()
}

/// Where each age's Return to Start lands, for the spoiler.
pub fn spoiler(spawns: &Spawns) -> Vec<(String, String)> {
    (AGES.into_iter().zip(Era::BOTH))
        .map(|(age, era)| (age.into(), spawns.of(era).name.clone()))
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::entrances::Role;
    use crate::game::dev_dump;
    use crate::known::field;
    use zootr_hook::starts::{bytes, find};

    /// Where Return to Start sends Link from `map` at an age, as the game
    /// reads it: the patch's fixed starts, then the seed's for `spawns`.
    fn lookup_in(
        spawns: &Spawns,
        map: &[u8],
        child: bool,
    ) -> Option<(&'static [u8], Arrival<'static, [u8]>)> {
        lookup_from(spawns, map, None, &[], child)
    }

    /// [`lookup_in`] with Link in a dungeon room, and the seed's `doors`.
    fn lookup_from(
        spawns: &Spawns,
        map: &[u8],
        link: Option<(u8, [f32; 3])>,
        doors: &[u8],
        child: bool,
    ) -> Option<(&'static [u8], Arrival<'static, [u8]>)> {
        let fixed = bytes(&fixed_starts(), &[]).leak();
        let seed = seed_bytes(spawns, doors).leak();
        find(fixed, seed, map, link, child)
    }

    /// [`lookup_in`] with vanilla spawns.
    fn lookup(map: &[u8], child: bool) -> Option<(&'static [u8], Arrival<'static, [u8]>)> {
        lookup_in(&Spawns::default(), map, child)
    }

    #[test]
    fn the_seed_writes_only_the_ages_starts() {
        let spawns = Spawns::default();
        assert_eq!(seed_starts(&spawns).len(), 2);
        let all = seed_starts(&spawns).len() + fixed_starts().len();
        assert_eq!(all, starts(&spawns).len());
    }

    #[test]
    fn each_age_warps_to_its_vanilla_start() {
        let (_, child) = lookup(map::HYRULE_FIELD_CHILD.get().as_bytes(), true).unwrap();
        assert_eq!(child.map, map::KOKIRI_FOREST_CHILD.get().as_bytes());
        assert_eq!(child.spot, field::RETURN_FROM_DREAM_WORLD.get().as_bytes());
        assert!(child.warp);
        let (_, adult) = lookup(map::HYRULE_FIELD_ADULT.get().as_bytes(), false).unwrap();
        let vanilla = Spawns::default().adult;
        assert_eq!(adult.map, vanilla.map.as_bytes());
        assert_eq!(adult.spot, vanilla.spot.as_bytes());
        assert_eq!(adult.boot, WARP_ARRIVE.get().as_bytes());
    }

    /// Made-up rolled starts: the child's an exit's arrival, the adult's a
    /// warp's.
    pub(crate) fn rolled() -> Spawns {
        let start = |map: &str, spot: &str, warp, name: &str| crate::entrances::Start {
            map: map.into(),
            spot: spot.into(),
            warp,
            name: name.into(),
        };
        Spawns {
            child: start("FakeLake_Child", "FakeShore", false, "Fake Lake"),
            adult: start("FakeHill_Adult", "FakePad", true, "Fake Hill"),
        }
    }

    #[test]
    fn each_age_warps_to_its_rolled_start_as_its_arrival_lands() {
        let spawns = rolled();
        let field = map::HYRULE_FIELD_CHILD.get().as_bytes();
        let (_, child) = lookup_in(&spawns, field, true).unwrap();
        assert_eq!(
            (child.map, child.spot),
            (&b"FakeLake_Child"[..], &b"FakeShore"[..])
        );
        assert_eq!(child.boot, EXIT_ARRIVE.get().as_bytes());
        assert!(!child.warp);
        let field = map::HYRULE_FIELD_ADULT.get().as_bytes();
        let (_, adult) = lookup_in(&spawns, field, false).unwrap();
        assert_eq!(
            (adult.map, adult.spot),
            (&b"FakeHill_Adult"[..], &b"FakePad"[..])
        );
        assert_eq!(adult.boot, WARP_ARRIVE.get().as_bytes());
        assert!(adult.warp);
        // A dungeon still goes to its own entrance.
        let deku = Dungeon::DekuTree.name().get().as_bytes();
        let (_, to) = lookup_in(&spawns, deku, true).unwrap();
        assert_eq!(to.map, deku);
    }

    #[test]
    fn every_dungeon_goes_to_its_own_entrance_at_either_age() {
        for d in Dungeon::ALL {
            let map = d.name().get().as_bytes();
            for child in [true, false] {
                let (_, to) = lookup(map, child).unwrap();
                assert_eq!((to.map, to.spot), (map, d.inside().get().as_bytes()), "{d}");
                assert_eq!(to.boot, EXIT_ARRIVE.get().as_bytes());
                assert!(!to.warp);
            }
        }
    }

    /// The Deku Tree's boss door leads to King Dodongo, and his to Gohma.
    #[test]
    fn a_boss_room_goes_to_the_entrance_of_the_dungeon_link_came_from() {
        if dev_dump().is_none() {
            return;
        }
        let doors = [1, 0, 2, 3, 4, 5, 6, 7];
        for (&d, &door) in Dungeon::ALL.iter().zip(&doors) {
            let map = d.name().get().as_bytes();
            let from = |room, at| {
                let link = Some((room, at));
                let (asks, to) = lookup_from(&Spawns::default(), map, link, &doors, true).unwrap();
                (to.map, [asks, to.ask].concat())
            };
            // Where he lands on each side of the door.
            let [hall, inside] = [Role::Into(d), Role::OutOf(d)].map(boss::lands);
            let past = rooms_past_boss_door(d.name());
            assert_eq!(from(0, hall).0, map, "{d}");
            assert_eq!(from(past[0], hall).0, map, "{d}'s hallway");
            for &room in past {
                let door = Dungeon::ALL[usize::from(door)];
                let prompt = PROMPTS[AGES.len() + door as usize].1.as_bytes().to_vec();
                let there = door.name().get().as_bytes();
                assert_eq!(from(room, inside), (there, prompt), "{d}");
            }
        }
    }

    #[test]
    fn each_prompt_names_where_it_goes_and_fits_a_request() {
        let says = |map: &MapName, child| {
            let (asks, to) = lookup(map.get().as_bytes(), child).unwrap();
            let ask = [asks, to.ask].concat();
            let p = PROMPTS.iter().find(|p| p.1.as_bytes() == ask).unwrap();
            p.2.as_str()
        };
        assert_eq!(
            says(map::HYRULE_FIELD_CHILD, true),
            "Return to Link's house?"
        );
        assert_eq!(
            says(map::HYRULE_FIELD_ADULT, false),
            "Return to the Temple of Time?"
        );
        let [deku, dodongo] =
            [Dungeon::DekuTree, Dungeon::DodongosCavern].map(|d| says(d.name(), true));
        assert_eq!(deku, "Return to the entrance of the Deku Tree?");
        assert_eq!(dodongo, "Return to the entrance of Dodongo's Cavern?");
        for (_, id, _) in PROMPTS.iter() {
            assert!(id.len() < zootr_hook::NAME, "{id} fits the request's text");
        }
    }

    #[test]
    fn the_collapse_and_the_final_battle_refuse() {
        for m in REFUSED {
            assert_eq!(lookup(m.get().as_bytes(), false), None, "{m}");
        }
    }
}
