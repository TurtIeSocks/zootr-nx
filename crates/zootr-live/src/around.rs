//! What's around Link: the current map's placements, nearest first, each
//! with a clock bearing from his facing. Placements don't move, so a
//! rolling Goron or a dropped item isn't where this says. [`surveyed`]
//! answers from the placements, the navmesh and the live actors at once.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::f32::consts::{PI, TAU};
use std::fmt;
use std::path::Path;
use std::sync::LazyLock;

use anyhow::Result;
use ounce_formats::Romfs;
use serde::Serialize;

use crate::checks::flat;
use crate::dev::Dev;
use crate::dev::timing::timed;
use crate::find::MOST;
use crate::known::{actor, field, flag};
use crate::live::Memory;
use crate::live::actors::Hidden;
use crate::nav::kept;
use crate::nav::scene::{self, Entry};
use crate::warp::{self, Placement};

/// Name prefixes of what Link can see or touch. The rest (terrain, areas,
/// anchors, sound and effect locators) shows with `all`.
static SEEN: LazyLock<[&str; 17]> = LazyLock::new(|| {
    [
        "Animal",
        field::BELT_CONVEYOR,
        "Enemy",
        "FairySpirit",
        "FldObj",
        "Gimmick",
        "Item",
        "MiniGame",
        "MinusObj",
        "Npc",
        "Obj",
        "OcarinaPoint",
        "Scrub",
        "Shop",
        "Tree",
        flag::WALL_CRACK,
        "Weapon",
    ]
});

/// Link, and what's placed near him.
#[derive(Debug, Serialize)]
pub struct Around {
    pub map: String,
    pub link: [f32; 3],
    /// Radians: he faces `(sin, 0, cos)` of it.
    pub yaw: f32,
    pub near: Vec<Near>,
}

/// One placement near Link.
#[derive(Debug, PartialEq, Serialize)]
pub struct Near {
    pub name: String,
    pub hash: Option<u64>,
    /// Measured flat.
    pub distance: f32,
    /// Above Link, or below when negative.
    pub height: f32,
    /// The clock bearing from his facing: 12 ahead, 3 to his right.
    pub hour: u8,
    /// Where it stands, for callers that measure more than the bearing.
    #[serde(skip)]
    pub at: [f32; 3],
}

/// `to`'s angle clockwise of where Link at `from` faces by `yaw`, in
/// radians from -π to π.
pub fn clockwise(yaw: f32, from: [f32; 3], to: [f32; 3]) -> f32 {
    let want = (to[0] - from[0]).atan2(to[2] - from[2]);
    (yaw - want + PI).rem_euclid(TAU) - PI
}

/// The clock hour of an angle clockwise of ahead.
pub fn hour(clockwise: f32) -> u8 {
    match ((clockwise / (TAU / 12.0)).round() as i32).rem_euclid(12) {
        0 => 12,
        h => h as u8,
    }
}

pub(crate) fn seen(name: &str) -> bool {
    SEEN.iter().any(|p| {
        name.strip_prefix(p)
            .is_some_and(|rest| rest.starts_with('_'))
    })
}

/// `at` from Link at `link` facing by `yaw`: how far, measured flat, how
/// high above him, and the clock hour.
fn bearing(link: [f32; 3], yaw: f32, at: [f32; 3]) -> (f32, f32, u8) {
    let hour = hour(clockwise(yaw, link, at));
    (flat(link, at), at[1] - link[1], hour)
}

/// Of `placed`, what's within `radius` of Link at `link` facing by `yaw`,
/// nearest first. Only what he can see or touch, unless `all`.
pub fn near(placed: Vec<Placement>, link: [f32; 3], yaw: f32, radius: f32, all: bool) -> Vec<Near> {
    let mut near: Vec<Near> = placed
        .into_iter()
        .filter(|p| all || seen(&p.name))
        .map(|p| {
            let (distance, height, hour) = bearing(link, yaw, p.pose.at);
            Near {
                distance,
                height,
                hour,
                at: p.pose.at,
                name: p.name,
                hash: p.hash,
            }
        })
        .filter(|n| n.distance <= radius)
        .collect();
    near.sort_by(|a, b| a.distance.total_cmp(&b.distance));
    near
}

/// How far from Link, measured flat, an actor no placement made can stand
/// and be inside his body: his sword, sheath, shield, stick and ocarina
/// stood 0.1 to 0.2 m off him (slot, 2026-12-05).
const BODY_WIDE: f32 = 0.5;
/// How far above his feet such an actor can stand and be inside his body:
/// the same stood 0 to 1.0 m up (slot, 2026-12-05).
const BODY_TALL: f32 = 1.5;

/// Whether `a`, no placement's, goes with Link at `link`: his fairy
/// wherever she flies, and what stands inside his body.
fn carried(a: &crate::dev::Near, link: [f32; 3]) -> bool {
    let inside = flat(link, a.at) <= BODY_WIDE && (0.0..=BODY_TALL).contains(&(a.at[1] - link[1]));
    a.hash.is_none() && (a.name == actor::NPC_NAVI.get() || inside)
}

/// Where a thing around Link is known from.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// The map places it, and no live actor is its.
    Placed,
    /// A loaded actor, where it stands now.
    Live,
}

/// One thing in reach, placed or live.
#[derive(Debug, PartialEq, Serialize)]
pub struct Thing {
    /// Its placement's name, else its live actor's.
    pub name: String,
    /// Its placement's, `None` for a live actor no placement made.
    pub hash: Option<u64>,
    /// Measured flat.
    pub distance: f32,
    /// Above Link, or below when negative.
    pub height: f32,
    pub hour: u8,
    pub from: Source,
    /// A live actor's model hidden: by `dev hide`, or by the game.
    #[serde(skip_serializing_if = "shown")]
    pub hidden: Hidden,
    /// Its check is marked: a pickup taken, though its actor may stay.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub taken: bool,
}

fn shown(hidden: &Hidden) -> bool {
    *hidden == Hidden::Shown
}

/// Things nearest first, at most `most`, how many more were left out, and
/// how many live actors were left out as Link's own ([`carried`]).
#[derive(Debug, PartialEq, Serialize)]
pub struct Things {
    pub things: Vec<Thing>,
    pub left: usize,
    pub carried: usize,
}

impl Things {
    /// The placements' hashes, as listed.
    pub fn hashes(&self) -> Vec<u64> {
        self.things.iter().filter_map(|t| t.hash).collect()
    }

    /// Mark each thing whose hash is `taken`.
    pub fn mark(&mut self, taken: &BTreeSet<u64>) {
        for t in &mut self.things {
            t.taken = t.hash.is_some_and(|h| taken.contains(&h));
        }
    }
}

/// Of `placed` and the `live` actors, what Link can see or touch within
/// `radius` of `link` facing by `yaw`, each once, the `most` nearest. A
/// placement within `radius` is always there: `live` where its actor
/// stands when one is loaded, whatever that actor is called, else
/// `placed`. A live actor no placement of the map made is `live` with no
/// hash, unless it goes with Link ([`carried`]): those are counted.
pub fn things(
    placed: Vec<Placement>,
    live: Vec<crate::dev::Near>,
    link: [f32; 3],
    yaw: f32,
    radius: f32,
    most: usize,
) -> Things {
    let by_hash: HashMap<u64, &crate::dev::Near> =
        (live.iter()).filter_map(|a| Some((a.hash?, a))).collect();
    let hashes: HashSet<u64> = placed.iter().filter_map(|p| p.hash).collect();
    let thing = |name: String, hash, at, actor: Option<&crate::dev::Near>| {
        let (distance, height, hour) = bearing(link, yaw, at);
        Thing {
            name,
            hash,
            distance,
            height,
            hour,
            from: actor.map_or(Source::Placed, |_| Source::Live),
            hidden: actor.map_or(Hidden::Shown, |a| a.hidden),
            taken: false,
        }
    };
    let from_map = (placed.into_iter())
        .filter(|p| seen(&p.name))
        .filter_map(|p| {
            let actor = p.hash.and_then(|h| by_hash.get(&h).copied());
            let at = actor.map_or(p.pose.at, |a| a.at);
            let reach = flat(link, p.pose.at).min(flat(link, at));
            (reach <= radius).then(|| thing(p.name, p.hash, at, actor))
        });
    let (carried, unplaced): (Vec<_>, Vec<_>) = (live.iter())
        .filter(|a| a.hash.is_none_or(|h| !hashes.contains(&h)) && seen(&a.name))
        .partition(|a| carried(a, link));
    let unplaced = (unplaced.into_iter())
        .filter(|a| flat(link, a.at) <= radius)
        .map(|a| thing(a.name.clone(), a.hash, a.at, Some(a)));
    let mut things: Vec<Thing> = from_map.chain(unplaced).collect();
    things.sort_by(|a, b| a.distance.total_cmp(&b.distance));
    let left = things.len().saturating_sub(most);
    things.truncate(most);
    Things {
        things,
        left,
        carried: carried.len(),
    }
}

/// The ground around Link by clock hour and each thing in reach, from the
/// placements, the navmesh and the live actors at once.
#[derive(Debug, Serialize)]
pub struct Surveyed {
    pub map: String,
    pub link: [f32; 3],
    /// Radians: he faces `(sin, 0, cos)` of it.
    pub yaw: f32,
    pub on_mesh: bool,
    /// The navmesh's nearest wall, drop or step at each hour.
    pub ground: Vec<Entry>,
    /// The [`MOST`] nearest things, and how many more are in reach.
    #[serde(flatten)]
    pub things: Things,
}

/// [`Surveyed`] in the running game, within `radius`: the navmesh is the
/// one [`kept`] keeps for the map, and the live actors are
/// [`Dev::nearby`]'s.
pub fn surveyed<M: Memory>(
    dev: &Dev<M>,
    romfs: &Romfs,
    game: &Path,
    radius: f32,
) -> Result<Surveyed> {
    let level = timed("level", || kept::floored(dev, romfs, game))?;
    let (link, yaw) = timed("link", || Ok::<_, anyhow::Error>((dev.link()?, dev.yaw()?)))?;
    let live = timed("live actors", || dev.nearby_from(link, true))?.0;
    let scene = timed("ground", || {
        scene::scene(&level.map, &level.mesh, &level.placed, link, yaw, radius)
    });
    let ground = (scene.entries.into_iter())
        .filter(|e| e.border.is_some())
        .collect();
    let placed = level.placed.clone();
    let things = timed("things", || things(placed, live, link, yaw, radius, MOST));
    Ok(Surveyed {
        map: scene.map,
        link,
        yaw,
        on_mesh: scene.on_mesh,
        ground,
        things,
    })
}

/// What's around Link in the running game.
pub fn read<M: Memory>(dev: &Dev<M>, romfs: &Romfs, radius: f32, all: bool) -> Result<Around> {
    let map = dev.state()?.map;
    let (link, yaw) = (dev.link()?, dev.yaw()?);
    let near = near(warp::placements_in(romfs, &map)?, link, yaw, radius, all);
    Ok(Around {
        map,
        link,
        yaw,
        near,
    })
}

impl fmt::Display for Around {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let [x, y, z] = self.link;
        writeln!(f, "Link in {} at {x:.1},{y:.1},{z:.1}.", self.map)?;
        writeln!(
            f,
            "Hours are from his facing, 12 ahead and 3 to his right. After ZL the camera is behind him, so the hour is also the stick direction."
        )?;
        writeln!(f, "distance height  hour  name hash")?;
        for n in &self.near {
            let hash = n.hash.map(|h| h.to_string()).unwrap_or_default();
            writeln!(
                f,
                "{:>8.1} {:>+6.1} {:>2}:00  {} {hash}",
                n.distance, n.height, n.hour, n.name
            )?;
        }
        write!(f, "{} placements", self.near.len())
    }
}

impl fmt::Display for Thing {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let hash = self.hash.map(|h| format!(" {h}")).unwrap_or_default();
        let from = match self.from {
            Source::Placed => "placed",
            Source::Live => "live",
        };
        write!(
            f,
            "{:>2}:00  {}{hash} {:.1} m",
            self.hour, self.name, self.distance
        )?;
        scene::rise(f, self.height)?;
        write!(f, ", {from}")?;
        if self.taken {
            write!(f, ", taken")?;
        }
        match self.hidden.words() {
            Some(words) => write!(f, ", {words}"),
            None => Ok(()),
        }
    }
}

impl fmt::Display for Surveyed {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        scene::header(f, &self.map, self.link, self.on_mesh)?;
        write!(f, "\nground:")?;
        for e in &self.ground {
            write!(f, "\n{e}")?;
        }
        write!(f, "\nthings:")?;
        for t in &self.things.things {
            write!(f, "\n{t}")?;
        }
        if self.things.left > 0 {
            write!(f, "\nand {} more", self.things.left)?;
        }
        match self.things.carried {
            0 => Ok(()),
            n => write!(f, "\n{n} carried by Link left out"),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::known::{actor, flag};
    use std::f32::consts::FRAC_PI_2;

    use super::*;
    use crate::game::dev_dump;
    use crate::warp::Pose;

    const HERE: [f32; 3] = [0.0, 0.0, 0.0];

    fn placed(name: &str, at: [f32; 3]) -> Placement {
        let pose = Pose {
            at,
            rotate: [0.0; 3],
            scale: [1.0; 3],
        };
        Placement {
            name: name.into(),
            hash: Some(1),
            label: None,
            pose,
            presence: None,
        }
    }

    #[test]
    fn hours_run_clockwise_from_his_facing() {
        let at = |yaw, to| hour(clockwise(yaw, HERE, to));
        assert_eq!(at(0.0, [0.0, 0.0, 5.0]), 12);
        assert_eq!(at(0.0, [-5.0, 0.0, 0.0]), 3);
        assert_eq!(at(0.0, [0.0, 0.0, -5.0]), 6);
        assert_eq!(at(0.0, [5.0, 0.0, 0.0]), 9);
        assert_eq!(at(FRAC_PI_2, [5.0, 0.0, 0.0]), 12);
        assert_eq!(at(FRAC_PI_2, [0.0, 0.0, 5.0]), 3);
        assert_eq!(at(0.0, [-5.0, 0.0, 8.66]), 1);
    }

    #[test]
    fn near_lists_what_he_can_see_nearest_first() {
        let placed = vec![
            placed("Obj_F", [0.0, 0.0, 9.0]),
            placed("FakeLand_Floor", [0.0, 0.0, 1.0]),
            placed("Npc_N", [0.0, 2.0, 3.0]),
            placed("Obj_O", [0.0, 0.0, 20.0]),
        ];
        let near = near(placed, HERE, 0.0, 15.0, false);
        let names: Vec<_> = near.iter().map(|n| n.name.as_str()).collect();
        assert_eq!(names, ["Npc_N", "Obj_F"]);
        assert_eq!(
            (near[0].distance, near[0].height, near[0].hour),
            (3.0, 2.0, 12)
        );
        assert!(!seen("Objective_FakeThing") && seen("Obj_T"));
    }

    fn live(name: &str, hash: Option<u64>, at: [f32; 3]) -> crate::dev::Near {
        crate::dev::Near {
            hash,
            name: name.into(),
            at,
            distance: 0.0,
            hidden: Hidden::Shown,
        }
    }

    fn hashed(name: &str, hash: u64, at: [f32; 3]) -> Placement {
        Placement {
            hash: Some(hash),
            ..placed(name, at)
        }
    }

    fn listed(things: &Things) -> Vec<(&str, Option<u64>, Source)> {
        (things.things.iter())
            .map(|t| (t.name.as_str(), t.hash, t.from))
            .collect()
    }

    #[test]
    fn a_thing_both_placed_and_live_is_listed_once_where_it_stands() {
        let placed = vec![
            hashed("Obj_FakePot", 7, [0.0, 0.0, 4.0]),
            hashed("Obj_FakeChest", 8, [0.0, 0.0, 6.0]),
            hashed("Obj_FakeFar", 9, [0.0, 0.0, 30.0]),
        ];
        let actors = vec![
            // The pot, rolled off its placement.
            live("Obj_FakePot", Some(7), [-2.0, 1.0, 0.0]),
            live("Item_FakeHeart", None, [0.0, 0.0, -3.0]),
            live("FakeEffect", None, [0.0, 0.0, 1.5]),
            live("Enemy_FakeFar", None, [0.0, 0.0, -40.0]),
        ];
        let things = things(placed, actors, HERE, 0.0, 15.0, MOST);
        assert_eq!(
            listed(&things),
            [
                ("Obj_FakePot", Some(7), Source::Live),
                ("Item_FakeHeart", None, Source::Live),
                ("Obj_FakeChest", Some(8), Source::Placed),
            ]
        );
        let pot = &things.things[0];
        assert_eq!((pot.distance, pot.height, pot.hour), (2.0, 1.0, 3));
        assert_eq!(
            pot.to_string(),
            " 3:00  Obj_FakePot 7 2.0 m, 1.0 m up, live"
        );
        assert_eq!(
            things.things[1].to_string(),
            " 6:00  Item_FakeHeart 3.0 m, live"
        );
        let json = serde_json::to_value(&things.things[2]).unwrap();
        assert_eq!(json["from"], "placed");
        assert_eq!(json["hash"], 8);
        assert!(json.get("hidden").is_none());
        assert_eq!((things.left, things.carried), (0, 0));
    }

    /// A silver rupee already taken still listed as live (2026-12-07):
    /// a thing whose check is marked says so, live or placed.
    #[test]
    fn a_thing_whose_check_is_taken_says_so() {
        let placed = vec![
            hashed("Obj_FakeRupeeToken", 7, [0.0, 0.0, 4.0]),
            hashed("Obj_FakeRupeeToken", 8, [0.0, 0.0, 6.0]),
        ];
        let actors = vec![live("Obj_FakeRupeeToken", Some(7), [0.0, 0.0, 4.0])];
        let mut things = things(placed, actors, HERE, 0.0, 15.0, MOST);
        assert_eq!(things.hashes(), [7, 8]);
        things.mark(&[7].into());
        let said: Vec<String> = things.things.iter().map(Thing::to_string).collect();
        assert_eq!(
            said,
            [
                "12:00  Obj_FakeRupeeToken 7 4.0 m, live, taken",
                "12:00  Obj_FakeRupeeToken 8 6.0 m, placed",
            ]
        );
        let json = serde_json::to_value(&things.things[0]).unwrap();
        assert_eq!(json["taken"], true);
        let json = serde_json::to_value(&things.things[1]).unwrap();
        assert!(json.get("taken").is_none());
    }

    /// Link's house: what he carries and his fairy go with him, and a
    /// scrub's actor goes by another name than its placement.
    #[test]
    fn what_link_carries_is_left_out_and_every_placement_is_listed() {
        let placed = vec![
            hashed("Enemy_FakeScrub", 4, [0.0, 0.0, 2.0]),
            hashed("Obj_FakeBox", 5, [0.0, 0.0, 3.0]),
        ];
        let mut hidden = live("Obj_FakeBox", Some(5), [0.0, 0.0, 3.0]);
        hidden.hidden = Hidden::Game;
        let actors = vec![
            live("Weapon_FakeSword", None, [0.1, 0.5, 0.1]),
            live("Item_FakeOcarina", None, [0.0, 0.8, 0.2]),
            live(actor::NPC_NAVI.get(), None, [0.0, 1.5, 2.5]),
            live("FakeScrubRuntime", Some(4), [0.0, 0.0, 2.2]),
            hidden,
        ];
        let things = things(placed, actors, HERE, 0.0, 12.0, MOST);
        assert_eq!(
            listed(&things),
            [
                ("Enemy_FakeScrub", Some(4), Source::Live),
                ("Obj_FakeBox", Some(5), Source::Live),
            ]
        );
        let scrub = &things.things[0];
        assert!((scrub.distance - 2.2).abs() < 1e-4, "{scrub:?}");
        let box_ = &things.things[1];
        assert_eq!(box_.hidden, Hidden::Game);
        assert!(box_.to_string().ends_with(", live, hidden by the game"));
        assert_eq!(serde_json::to_value(box_).unwrap()["hidden"], "game");
        // Without the game's files her name reads as its hash, which no family holds.
        let navi = usize::from(seen(actor::NPC_NAVI.get()));
        assert_eq!(things.carried, 2 + navi);
    }

    /// Only what stands inside Link's body goes with him: a thing above
    /// him is listed, and a placement at his feet always is.
    #[test]
    fn what_stands_above_link_is_listed_and_what_he_carries_is_counted() {
        let placed = vec![hashed("Obj_FakeSwitch", 6, [0.1, 0.0, 0.1])];
        let actors = vec![
            live("Enemy_FakeSkulltula", None, [0.2, 3.0, 0.0]),
            live("Weapon_FakeShield", None, [0.2, 0.8, 0.0]),
        ];
        let things = things(placed, actors, HERE, 0.0, 12.0, MOST);
        assert_eq!(
            listed(&things),
            [
                ("Obj_FakeSwitch", Some(6), Source::Placed),
                ("Enemy_FakeSkulltula", None, Source::Live),
            ]
        );
        assert_eq!(things.carried, 1);
        let surveyed = Surveyed {
            map: "FakeHouse".into(),
            link: HERE,
            yaw: 0.0,
            on_mesh: true,
            ground: vec![],
            things,
        };
        assert!(
            surveyed
                .to_string()
                .ends_with("\n1 carried by Link left out"),
            "{surveyed}"
        );
        assert_eq!(serde_json::to_value(&surveyed).unwrap()["carried"], 1);
    }

    #[test]
    fn a_crowded_room_lists_the_nearest_and_counts_the_rest() {
        let placed: Vec<_> = (1..=5)
            .map(|i| hashed("Obj_FakePot", i, [0.0, 0.0, i as f32]))
            .collect();
        let things = things(placed, vec![], HERE, 0.0, 15.0, 2);
        let hashes: Vec<_> = things.things.iter().map(|t| t.hash).collect();
        assert_eq!((hashes, things.left), (vec![Some(1), Some(2)], 3));
    }

    #[test]
    fn a_map_s_placements_are_read_once_each() {
        let Some(romfs) = dev_dump() else { return };
        let placed = warp::placements_in(&romfs, flag::GORON_CITY_ADULT).unwrap();
        assert!(
            placed
                .iter()
                .any(|p| p.name.starts_with(&**actor::NPC_GORON))
        );
        let hashes: Vec<_> = placed.iter().filter_map(|p| p.hash).collect();
        let unique: std::collections::HashSet<_> = hashes.iter().collect();
        assert_eq!(hashes.len(), unique.len());
        assert!(warp::placements_in(&romfs, "Nowhere").unwrap().is_empty());
    }
}
