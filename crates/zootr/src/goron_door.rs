//! Goron City's doors from Death Mountain Trail and from the crater, made as
//! plain as the city's other doors in every randomizer (#638: a black
//! screen loading the city from the trail). Their leave events and the trail
//! door's first-visit scenes go, and what they did lands elsewhere: the
//! scenes' played flags start set, the trail Goron's talk moves the Stone
//! of Fire quest past the child's arrival, and the opening moves the Sage
//! of Fire quest where the adult's scene left it. The leave events only
//! picked a light on Darunia's son after the quest.

use anyhow::{Context, Result, ensure};
use oot_api::{GetStoneOfFire, Holds, Placement, SageOfFire, Step};
use ounce_formats::{Byml, EventKind};
use ounce_romfs::Romfs;

use crate::arrivals;
use crate::checks::{DYNAMIC, actors_mut, hash_of};
use crate::cutscenes::played_set;
use crate::events::Flows;
use crate::flows::{self, Rewrites};
use crate::known::{Name, field, flag, flow, scene};
use crate::steps;

/// The doors into the city, in each age's trail map, then each age's
/// crater map.
const DOORS: [Placement; 4] = [
    Placement::DMTGoronCityChildDoor,
    Placement::DMTGoronCityAdultDoor,
    Placement::DMCGoronCityChildDoor,
    Placement::DMCGoronCityAdultDoor,
];

/// The fields that boot its first-visit scenes, which the other doors lack.
const SCENES: [&Name; 4] = [
    field::INIT_EVENT_NAME,
    field::INIT_EVENT_FLAG,
    field::ADD_EVENT_NAME,
    field::ADD_EVENT_FLAG,
];

/// The step the trail Goron's talk moved the Stone of Fire quest to, which
/// only the child's arrival read, and the one that arrival moved it on to.
const TALK: [Step; 2] = [
    GetStoneOfFire::GoronCityIn,
    GetStoneOfFire::GoronCityDarniaroomNpcTalk01,
];

/// Where the adult's scene left the Sage of Fire quest.
const SAGE: Step = SageOfFire::StopDaruniaJr;

/// `actor` made plain if it's one of [`DOORS`]: the generic leave, and no
/// first-visit scene. Returns whether it was.
fn plain(actor: &mut Byml) -> Result<bool> {
    if !hash_of(actor).is_some_and(|h| DOORS.holds(h)) {
        return Ok(false);
    }
    let dynamic = (actor.as_mut_map()?)
        .get_mut(DYNAMIC)
        .context("a door with no Dynamic")?
        .as_mut_map()?;
    for key in SCENES {
        let key: &str = key;
        dynamic.remove(key);
    }
    let leave = Byml::String(scene::SY_BANC_CHANGE_GO.get().into());
    dynamic.insert(field::FIRST_EVENT_NAME.get().into(), leave);
    Ok(true)
}

/// Each door in `root`, a map's placements, made plain. Returns whether
/// the map held one.
pub fn place(root: &mut Byml) -> Result<bool> {
    let mut any = false;
    for actor in actors_mut(root)? {
        any |= plain(actor)?;
    }
    Ok(any)
}

/// A plain copy of `actor` if it's one of the doors, so what reads the
/// vanilla maps reads them as the seed writes them.
pub fn plain_copy(actor: &Byml) -> Result<Option<Byml>> {
    if !hash_of(actor).is_some_and(|h| DOORS.holds(h)) {
        return Ok(None);
    }
    let mut copy = actor.clone();
    plain(&mut copy)?;
    Ok(Some(copy))
}

/// The new-game flags: both scenes played, Darunia's son spawned as the
/// adult's scene does, and the city visited, as the child's scene opened
/// its banner.
pub fn flags(all: &Flows) -> Vec<String> {
    let mut flags = vec![
        played_set(scene::GORON_0000),
        played_set(flow::SAGE_OF_FIRE_CITY_IN),
        format!("{}=true", flag::SAGE_OF_FIRE_GENERATE_DARUNIA_JR),
    ];
    flags.extend(arrivals::visits(all, [scene::GORON_0000.get()]));
    flags
}

/// The quest step the opening moves on in the adult's scene's place.
pub fn progress() -> (String, String) {
    steps::named(SAGE)
}

/// The trail Goron's talk moves the Stone of Fire quest to the step the
/// child's arrival did.
pub fn talk(romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
    let [from, to] = TALK;
    flows::edit(romfs, rewrites, flow::GET_STONE_OF_FIRE, |f| {
        let at = steps::moves_to(f, from);
        ensure!(
            at.len() == 1,
            "{} is moved to at {at:?}, not once",
            from.name()
        );
        let EventKind::Action { params, .. } = &mut f.events[at[0] as usize].kind else {
            unreachable!("a progress is an action");
        };
        flows::set(params, field::STEP_NAME, flows::string(to.name()))
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use ounce_formats::Flowchart;

    use super::*;
    use crate::checks::{actors, banc_files, load_banc, str_field};
    use crate::entrances::{Entrances, Table, rewrite};
    use crate::game::dev_dump;
    use crate::known::{flag, map};
    use crate::world::node_of;

    /// Whether `flow`'s trail Goron talk moves the Stone of Fire quest to
    /// the step the child's arrival did, and nothing moves it to the one
    /// before.
    pub(crate) fn talk_skips_the_arrival(flow: &Flowchart) -> bool {
        let [from, to] = TALK;
        let talk = flows::reachable(flow, flow::DEATH_MT_TRAIL_NPC_NPC_GORON_007_CHILD_TALK);
        let talk = talk.unwrap();
        steps::moves_to(flow, from).is_empty()
            && (steps::moves_to(flow, to).iter()).any(|e| talk.contains(e))
    }

    /// Whether `flow`, the opening, moves the Sage of Fire quest where the
    /// adult's scene did.
    pub(crate) fn opening_stops_darunias_son(flow: &Flowchart) -> bool {
        steps::moves_to(flow, SAGE).len() == 1
    }

    /// Whether `flags` hold the new-game flags.
    pub(crate) fn flags_land(flags: &[String]) -> bool {
        let visit = format!("{}.{}=true", field::IS_VISIT_LOCATION, flag::GORON_CITY);
        let son = format!("{}=true", flag::SAGE_OF_FIRE_GENERATE_DARUNIA_JR);
        [scene::GORON_0000, flow::SAGE_OF_FIRE_CITY_IN]
            .iter()
            .map(|s| played_set(s))
            .chain([visit, son])
            .all(|f| flags.contains(&f))
    }

    /// The trail and crater maps holding the doors, by Banc path.
    pub(crate) fn door_maps(romfs: &Romfs) -> Vec<String> {
        let held = [
            map::DEATH_MOUNTAIN_TRAIL_CHILD,
            map::DEATH_MOUNTAIN_TRAIL_ADULT,
            map::DEATH_MOUNTAIN_CRATER_CHILD,
            map::DEATH_MOUNTAIN_CRATER_ADULT,
        ];
        (banc_files(romfs).unwrap().into_iter())
            .filter(|f| held.iter().any(|n| node_of(f).0 == n.get()))
            .filter(|f| doors(&load_banc(romfs, f).unwrap().root).len() == 1)
            .collect()
    }

    /// The doors `root` places.
    fn doors(root: &Byml) -> Vec<&Byml> {
        let ours = |a: &&Byml| hash_of(a).is_some_and(|h| DOORS.holds(h));
        actors(root).unwrap().iter().filter(ours).collect()
    }

    /// Whether the one door `root` places is plain, its way still there.
    pub(crate) fn is_plain(root: &Byml) -> bool {
        let [door] = doors(root)[..] else {
            return false;
        };
        let dynamic = door.as_map().unwrap().get(DYNAMIC).unwrap();
        let read = |k: &Name| str_field(dynamic, k);
        read(field::FIRST_EVENT_NAME) == Some(&**scene::SY_BANC_CHANGE_GO)
            && SCENES.iter().all(|k| read(k).is_none())
            && read(field::NEXT_EVENT_NAME).is_some()
            && read(field::NEXT_START_POS_NAME).is_some()
    }

    #[test]
    fn the_doors_into_the_city_are_plain_in_both_ages() {
        let Some(romfs) = dev_dump() else { return };
        let maps = door_maps(&romfs);
        assert_eq!(maps.len(), DOORS.len());
        for rel in maps {
            let mut root = load_banc(&romfs, &rel).unwrap().root;
            assert!(!is_plain(&root), "{rel} is vanilla");
            assert!(place(&mut root).unwrap());
            assert!(is_plain(&root), "{rel}");
        }
    }

    #[test]
    fn shuffled_doors_keep_it_plain() {
        let Some(romfs) = dev_dump() else { return };
        let table = Table::read(&romfs).unwrap();
        for id in [
            "death-mountain-trail>goron-city",
            "death-mountain-crater>goron-city",
        ] {
            let exit = table.exits().iter().find(|e| e.id == id).unwrap();
            assert_eq!(exit.events()[1], "-", "{id}: its landing boots no scene");
        }
        for rel in door_maps(&romfs) {
            let mut root = load_banc(&romfs, &rel).unwrap().root;
            place(&mut root).unwrap();
            let before = root.clone();
            rewrite(&rel, &mut root, &Entrances::default(), &table).unwrap();
            assert_eq!(root, before, "{rel}: an unmoved door stays as placed");
        }
    }

    #[test]
    fn the_trail_goron_moves_the_stone_past_the_arrival() {
        let Some(romfs) = dev_dump() else { return };
        let vanilla = flows::current(&romfs, &Rewrites::new(), flow::GET_STONE_OF_FIRE).unwrap();
        assert!(!talk_skips_the_arrival(&vanilla));
        let mut rewrites = Rewrites::new();
        talk(&romfs, &mut rewrites).unwrap();
        let ours = flows::current(&romfs, &rewrites, flow::GET_STONE_OF_FIRE).unwrap();
        assert!(talk_skips_the_arrival(&ours));
    }

    #[test]
    fn both_scenes_start_played_and_the_city_visited() {
        let Some(romfs) = dev_dump() else { return };
        let all = Flows::shared(&romfs).unwrap();
        assert!(flags_land(&flags(&all)));
    }
}
