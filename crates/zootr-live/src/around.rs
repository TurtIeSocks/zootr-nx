//! What's around Link: the current map's placements, nearest first, each
//! with a clock bearing from his facing. Placements don't move, so a
//! rolling Goron or a dropped item isn't where this says. [`surveyed`]
//! answers from the placements, the navmesh and the live actors at once.

use std::collections::HashSet;
use std::f32::consts::{PI, TAU};
use std::fmt;
use std::path::Path;
use std::sync::LazyLock;

use anyhow::Result;
use ounce_formats::Romfs;
use serde::Serialize;

use crate::checks::flat;
use crate::dev::Dev;
use crate::known::{field, flag};
use crate::live::Memory;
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
    pub name: String,
    /// Its placement's, `None` for a live actor no placement made.
    pub hash: Option<u64>,
    /// Measured flat.
    pub distance: f32,
    /// Above Link, or below when negative.
    pub height: f32,
    pub hour: u8,
    pub from: Source,
}

/// Of `placed` and the `live` actors, what Link can see or touch within
/// `radius` of `link` facing by `yaw`, each once, nearest first: a
/// placement whose actor is loaded is that actor, where it stands now.
pub fn things(
    placed: Vec<Placement>,
    live: Vec<crate::dev::Near>,
    link: [f32; 3],
    yaw: f32,
    radius: f32,
) -> Vec<Thing> {
    let loaded: HashSet<u64> = live.iter().filter_map(|a| a.hash).collect();
    let placed = near(placed, link, yaw, radius, false)
        .into_iter()
        .filter(|n| n.hash.is_none_or(|h| !loaded.contains(&h)))
        .map(|n| Thing {
            name: n.name,
            hash: n.hash,
            distance: n.distance,
            height: n.height,
            hour: n.hour,
            from: Source::Placed,
        });
    let live = (live.into_iter())
        .filter(|a| seen(&a.name))
        .map(|a| {
            let (distance, height, hour) = bearing(link, yaw, a.at);
            Thing {
                name: a.name,
                hash: a.hash,
                distance,
                height,
                hour,
                from: Source::Live,
            }
        })
        .filter(|t| t.distance <= radius);
    let mut things: Vec<Thing> = placed.chain(live).collect();
    things.sort_by(|a, b| a.distance.total_cmp(&b.distance));
    things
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
    pub things: Vec<Thing>,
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
    let level = kept::floored(dev, romfs, game)?;
    let live = dev.nearby(true)?.0;
    let (link, yaw) = (dev.link()?, dev.yaw()?);
    let scene = scene::scene(&level.map, &level.mesh, &level.placed, link, yaw, radius);
    let ground = (scene.entries.into_iter())
        .filter(|e| e.border.is_some())
        .collect();
    Ok(Surveyed {
        map: scene.map,
        link,
        yaw,
        on_mesh: scene.on_mesh,
        ground,
        things: things(level.placed.clone(), live, link, yaw, radius),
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
        if self.height.abs() >= 0.5 {
            let way = if self.height > 0.0 { "up" } else { "down" };
            write!(f, ", {:.1} m {way}", self.height.abs())?;
        }
        write!(f, ", {from}")
    }
}

impl fmt::Display for Surveyed {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let [x, y, z] = self.link;
        let mesh = if self.on_mesh { "on" } else { "off" };
        write!(
            f,
            "Link in {} at {x:.1},{y:.1},{z:.1}, {mesh} the mesh, facing 12:00",
            self.map
        )?;
        write!(f, "\nground:")?;
        for e in &self.ground {
            write!(f, "\n{e}")?;
        }
        write!(f, "\nthings:")?;
        for t in &self.things {
            write!(f, "\n{t}")?;
        }
        Ok(())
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
            hidden: crate::live::actors::Hidden::Shown,
        }
    }

    #[test]
    fn a_thing_both_placed_and_live_is_listed_once_where_it_stands() {
        let mut pot = placed("Obj_FakePot", [0.0, 0.0, 4.0]);
        pot.hash = Some(7);
        let mut chest = placed("Obj_FakeChest", [0.0, 0.0, 6.0]);
        chest.hash = Some(8);
        let mut far = placed("Obj_FakeFar", [0.0, 0.0, 30.0]);
        far.hash = Some(9);
        let actors = vec![
            // The pot, rolled off its placement.
            live("Obj_FakePot", Some(7), [-2.0, 1.0, 0.0]),
            live("Item_FakeHeart", None, [0.0, 0.0, -3.0]),
            live("FakeEffect", None, [0.0, 0.0, 1.0]),
            live("Enemy_FakeFar", None, [0.0, 0.0, -40.0]),
        ];
        let things = things(vec![pot, chest, far], actors, HERE, 0.0, 15.0);
        let listed: Vec<_> = (things.iter())
            .map(|t| (t.name.as_str(), t.hash, t.from))
            .collect();
        assert_eq!(
            listed,
            [
                ("Obj_FakePot", Some(7), Source::Live),
                ("Item_FakeHeart", None, Source::Live),
                ("Obj_FakeChest", Some(8), Source::Placed),
            ]
        );
        assert_eq!(
            (things[0].distance, things[0].height, things[0].hour),
            (2.0, 1.0, 3)
        );
        assert_eq!(
            things[0].to_string(),
            " 3:00  Obj_FakePot 7 2.0 m, 1.0 m up, live"
        );
        assert_eq!(things[1].to_string(), " 6:00  Item_FakeHeart 3.0 m, live");
        let json = serde_json::to_value(&things[2]).unwrap();
        assert_eq!(json["from"], "placed");
        assert_eq!(json["hash"], 8);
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
