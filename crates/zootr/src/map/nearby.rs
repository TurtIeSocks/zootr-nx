//! How near each check stands to Link: metres walked in straight lines
//! between the ways out of each map, plus [`LOAD`] a load, the cheapest
//! way over the maps' links. Rough (walls aren't counted), but enough to
//! rank by.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

use serde::Serialize;

use super::links::Link;
use crate::entrances::DUNGEONS;
use crate::generate::DoorKind;

/// What a load costs, in metres walked.
pub const LOAD: f32 = 30.0;

/// How far a check is: the metres to it, loads counted as [`LOAD`] each,
/// and the doors on the way.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Near {
    pub metres: f32,
    pub doors: u32,
}

/// A shuffled door as the tracker shows it: what Link found behind it,
/// once he has been through. Never what the seed put there unseen.
pub struct Way<'a> {
    pub id: &'a str,
    pub kind: DoorKind,
    pub found: Option<&'a str>,
}

/// The links a seed lets the sort use, so it never tells where a door
/// leads before Link knows. Unshuffled, every link. A shuffled dungeon
/// door leads into the dungeon found behind it, and that dungeon's way
/// out back to the door: unfound, neither is a way. With overworld doors
/// shuffled no link between maps is used, since the map can't tell which
/// link each such exit is yet. A boss door is inside one map, so it is no
/// link here.
pub fn known(links: &[Link], ways: &[Way]) -> Vec<Link> {
    if ways.iter().any(|w| w.kind == DoorKind::Overworld) {
        return Vec::new();
    }
    let node = |id: &str| (DUNGEONS.iter()).find(|d| d.id == id).map(|d| d.node.get());
    // Each shuffled door's dungeon in vanilla, and the one found there.
    let doors: Vec<(&str, Option<&str>)> = (ways.iter())
        .filter_map(|w| Some((node(w.id)?, w.found.and_then(node))))
        .collect();
    let shuffled = |map: &str| doors.iter().any(|(vanilla, _)| *vanilla == map);
    // A dungeon a door leads to, or one found behind a door: its way out
    // leads to whichever door it was found behind.
    let behind = |map: &str| shuffled(map) || doors.iter().any(|(_, f)| *f == Some(map));
    // Where each door stands: the map whose link leads into its dungeon.
    let outside = |dungeon: &str| {
        (links.iter())
            .find(|l| l.to == dungeon && l.map != dungeon)
            .map(|l| l.map.clone())
    };
    (links.iter())
        .filter_map(|l| {
            let mut l = l.clone();
            if shuffled(&l.to) && l.map != l.to {
                // In through a door: to what's been found behind it.
                let (_, found) = doors.iter().find(|(v, _)| *v == l.to)?;
                l.to = (*found)?.to_owned();
            } else if behind(&l.map) {
                // Out of a dungeon: back to the door it was found behind.
                let (door, _) = doors.iter().find(|(_, f)| *f == Some(l.map.as_str()))?;
                l.to = outside(door)?;
            }
            Some(l)
        })
        .collect()
}

/// How far each of `spots` (a check, its map, where it stands) is from
/// Link in `map` at `at`, over `links`. A check with no way to it, or no
/// spot, is left out. A hash given more than once keeps its nearest.
pub fn nearby<'s>(
    links: &[Link],
    map: &str,
    at: [f32; 3],
    spots: impl IntoIterator<Item = (u64, &'s str, [f32; 3])>,
) -> HashMap<u64, Near> {
    // Where a way into `to` from `from` lands: by the way back, else by
    // any way out of it. None in a map with no way out.
    let arrival = |from: &str, to: &str| {
        (links.iter())
            .filter(|k| k.map == to)
            .max_by_key(|k| k.to == from)
            .map(|k| k.at)
    };
    // The cheapest way to stand at each link, to take it.
    let mut best: Vec<Option<Near>> = vec![None; links.len()];
    let mut queue = BinaryHeap::new();
    for (i, l) in links.iter().enumerate() {
        if l.map == map {
            let near = Near {
                metres: apart(at, l.at),
                doors: 0,
            };
            offer(i, near, &mut best, &mut queue);
        }
    }
    // Each map's arrivals: the cost on landing, and where.
    let mut lands: HashMap<&str, Vec<Landing>> = HashMap::new();
    while let Some(Reverse((Metres(metres), i))) = queue.pop() {
        let Some(here) = best[i].filter(|b| b.metres == metres) else {
            continue;
        };
        let l = &links[i];
        let landed = Near {
            metres: here.metres + LOAD,
            doors: here.doors + 1,
        };
        let spot = arrival(&l.map, &l.to);
        lands.entry(&l.to).or_default().push((landed, spot));
        for (k, next) in links.iter().enumerate().filter(|(_, k)| k.map == l.to) {
            let walk = spot.map_or(0.0, |s| apart(s, next.at));
            let near = Near {
                metres: landed.metres + walk,
                doors: landed.doors,
            };
            offer(k, near, &mut best, &mut queue);
        }
    }
    // A check pinned in several maps (a child's and an adult's copy of it)
    // is as near as its nearest pin.
    let mut found: HashMap<u64, Near> = HashMap::new();
    let pins = (spots.into_iter())
        .filter(|(_, _, spot)| spot.iter().all(|c| c.is_finite()))
        .filter_map(|(hash, in_map, spot)| {
            let here = (in_map == map).then(|| Near {
                metres: apart(at, spot),
                doors: 0,
            });
            let over = (lands.get(in_map).into_iter().flatten()).map(|(landed, from)| Near {
                metres: landed.metres + from.map_or(0.0, |f| apart(f, spot)),
                doors: landed.doors,
            });
            let near = here
                .into_iter()
                .chain(over)
                .min_by(|a, b| a.metres.total_cmp(&b.metres))?;
            Some((hash, near))
        });
    for (hash, near) in pins {
        let best = found.entry(hash).or_insert(near);
        if near.metres < best.metres {
            *best = near;
        }
    }
    found
}

/// Landing in a map: the cost so far, and where (none in a map with no
/// way out).
type Landing = (Near, Option<[f32; 3]>);

/// The queue of links to stand at, cheapest first.
type Queue = BinaryHeap<Reverse<(Metres, usize)>>;

/// Keeps `near` as the way to stand at link `i` if it beats the best yet.
fn offer(i: usize, near: Near, best: &mut [Option<Near>], queue: &mut Queue) {
    if best[i].is_none_or(|b| near.metres < b.metres) {
        best[i] = Some(near);
        queue.push(Reverse((Metres(near.metres), i)));
    }
}

/// The straight line between two spots, in m.
fn apart(a: [f32; 3], b: [f32; 3]) -> f32 {
    let d: f32 = (0..3).map(|i| (a[i] - b[i]).powi(2)).sum();
    d.sqrt()
}

/// Metres, ordered for the queue.
#[derive(Clone, Copy, PartialEq)]
struct Metres(f32);

impl Eq for Metres {}

impl PartialOrd for Metres {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Metres {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}

#[cfg(test)]
mod tests {
    use oot_api::{Placement, placement};

    use super::*;

    /// A way from `map` at `at` to `to`.
    fn link(map: &str, to: &str, at: [f32; 3]) -> Link {
        Link {
            map: map.into(),
            to: to.into(),
            at,
            floor: None,
            area: None,
            to_area: None,
        }
    }

    /// Fake Hill joins Fake Vale and Fake Cave, and the vale the cave too,
    /// through a long walk.
    fn world() -> Vec<Link> {
        vec![
            link("FakeHill", "FakeVale", [10.0, 0.0, 0.0]),
            link("FakeVale", "FakeHill", [0.0, 0.0, 0.0]),
            link("FakeHill", "FakeCave", [0.0, 0.0, 100.0]),
            link("FakeCave", "FakeHill", [0.0, 0.0, 0.0]),
            link("FakeVale", "FakeCave", [200.0, 0.0, 0.0]),
            link("FakeCave", "FakeVale", [5.0, 0.0, 0.0]),
        ]
    }

    #[test]
    fn a_check_counts_the_walk_and_each_load_the_cheaper_way() {
        let spots = [
            (1, "FakeHill", [3.0, 4.0, 0.0]),
            (2, "FakeVale", [0.0, 0.0, 20.0]),
            (3, "FakeCave", [0.0, 0.0, 10.0]),
            (4, "FakeNowhere", [0.0, 0.0, 0.0]),
            (5, "FakeHill", [f32::NAN, 0.0, 0.0]),
        ];
        let near = nearby(&world(), "FakeHill", [0.0; 3], spots);
        assert_eq!(
            near[&1],
            Near {
                metres: 5.0,
                doors: 0
            }
        );
        // 10 m to the vale's way, a load, 20 m from the way back.
        assert_eq!(
            near[&2],
            Near {
                metres: 60.0,
                doors: 1
            }
        );
        // Straight to the cave (100 + 30 + 10), not round by the vale.
        assert_eq!(
            near[&3],
            Near {
                metres: 140.0,
                doors: 1
            }
        );
        assert!(!near.contains_key(&4), "no way reaches it");
        assert!(!near.contains_key(&5), "no spot to measure");
    }

    #[test]
    fn two_loads_count_two_doors() {
        let links = vec![
            link("FakeHill", "FakeVale", [0.0; 3]),
            link("FakeVale", "FakeHill", [0.0; 3]),
            link("FakeVale", "FakeCave", [10.0, 0.0, 0.0]),
            link("FakeCave", "FakeVale", [0.0; 3]),
        ];
        let near = nearby(
            &links,
            "FakeHill",
            [0.0; 3],
            [(1, "FakeCave", [0.0, 0.0, 1.0])],
        );
        assert_eq!(
            near[&1],
            Near {
                metres: 71.0,
                doors: 2
            }
        );
    }

    #[test]
    fn a_shuffled_dungeon_door_is_a_way_only_once_found() {
        let deku = DUNGEONS[0].node.get();
        let fire = (DUNGEONS.iter())
            .find(|d| d.id == "fire-temple")
            .unwrap()
            .node
            .get();
        let links = vec![
            link("FakeWoods", deku, [0.0; 3]),
            link(deku, "FakeWoods", [0.0; 3]),
            link("FakeCrater", fire, [0.0; 3]),
            link(fire, "FakeCrater", [0.0; 3]),
        ];
        let way = |found| Way {
            id: "deku-tree",
            kind: DoorKind::Dungeon,
            found,
        };
        let unfound = known(&links, &[way(None)]);
        assert!(!unfound.iter().any(|l| l.map == "FakeWoods"));
        // Found: the woods' door leads into the Fire Temple, and its way
        // out back to the woods.
        let found = known(&links, &[way(Some("fire-temple"))]);
        assert!(found.iter().any(|l| l.map == "FakeWoods" && l.to == fire));
        assert!(found.iter().any(|l| l.map == fire && l.to == "FakeWoods"));
        // A door nothing shuffled keeps its way.
        assert!(found.iter().any(|l| l.map == "FakeCrater" && l.to == fire));
    }

    #[test]
    fn shuffled_overworld_doors_leave_only_links_own_map() {
        let way = Way {
            id: "fake-hill>fake-vale",
            kind: DoorKind::Overworld,
            found: None,
        };
        assert!(known(&world(), &[way]).is_empty());
    }

    #[test]
    fn a_check_pinned_twice_keeps_its_nearest_pin_whatever_the_order() {
        let links = world();
        for spots in [
            [
                (1, "FakeVale", [0.0, 0.0, 20.0]),
                (1, "FakeHill", [3.0, 4.0, 0.0]),
            ],
            [
                (1, "FakeHill", [3.0, 4.0, 0.0]),
                (1, "FakeVale", [0.0, 0.0, 20.0]),
            ],
        ] {
            let near = nearby(&links, "FakeHill", [0.0; 3], spots);
            assert_eq!(
                near[&1],
                Near {
                    metres: 5.0,
                    doors: 0
                }
            );
        }
    }

    /// What the app builds for `checks_nearby`: every link, and every
    /// check pinned, as one run's spots would be.
    fn dump_world() -> Option<(Vec<Link>, Vec<super::super::pins::Pin>)> {
        use super::super::pins;
        let romfs = crate::game::dev_dump()?;
        if crate::game::no_names() {
            return None;
        }
        let game = std::path::Path::new(crate::game::DEV_DUMP);
        let floors = pins::dungeon_floors(&romfs, game).unwrap();
        let regions = super::super::regions::Regions::all(&romfs).unwrap();
        let links = super::super::links::links(&romfs, &floors, &regions).unwrap();
        let spots = pins::every_check(&romfs).unwrap();
        Some((links, pins::pins_on(&romfs, &floors, &spots).unwrap()))
    }

    /// Link at the first way out of `map`, and how near each check is, as
    /// `checks_nearby` asks.
    fn from_map(
        (links, pins): &(Vec<Link>, Vec<super::super::pins::Pin>),
        map: &str,
    ) -> HashMap<u64, Near> {
        let at = links.iter().find(|l| l.map == map).unwrap().at;
        let spots = (pins.iter())
            .flat_map(|p| {
                std::iter::once(p.hash)
                    .chain(p.also.iter().copied())
                    .map(move |h| (h, p))
            })
            .map(|(hash, p)| (hash, p.map.as_str(), p.at));
        nearby(links, map, at, spots)
    }

    /// The Pool Blue Rupee 1 and 2, both ages' maps pin them.
    const POOL_RUPEES: [Placement; 2] = [
        placement!(6454478348589065391),
        placement!(10666689264325218801),
    ];
    /// The Gold Skulltula behind the frozen waterfall (adult map only), and
    /// the torches chest (child map only).
    const FROZEN_WATERFALL: u64 = placement!(9600417828645642589).hash;
    const TORCHES_CHEST: u64 = placement!(3130048366421939233).hash;
    /// The river's Open Grotto Chest and the heart piece near the domain,
    /// both ages' maps pin them.
    const RIVER_BOTH: [Placement; 2] = [
        placement!(8838426083116998768),
        placement!(4189391771527808272),
    ];

    #[test]
    fn adult_link_reads_the_adult_pin_of_a_check_both_ages_pin() {
        use crate::known::map;
        let Some(world) = dump_world() else { return };
        let near = from_map(&world, map::ZORA_DOMAIN_ADULT.get());
        for h in POOL_RUPEES.map(|p| p.hash) {
            let n = near[&h];
            assert!(n.doors == 0 && n.metres < 60.0, "{h}: {n:?}");
        }
        let river = from_map(&world, map::ZORA_RIVER_ADULT.get());
        for h in RIVER_BOTH.map(|p| p.hash) {
            let n = river[&h];
            assert!(n.doors == 0 && n.metres < 300.0, "{h}: {n:?}");
        }
    }

    #[test]
    fn child_link_reads_the_child_pin() {
        use crate::known::map;
        let Some(world) = dump_world() else { return };
        let near = from_map(&world, map::ZORA_DOMAIN_CHILD.get());
        for h in POOL_RUPEES.map(|p| p.hash) {
            let n = near[&h];
            assert!(n.doors == 0 && n.metres < 60.0, "{h}: {n:?}");
        }
    }

    #[test]
    fn a_check_with_one_pin_keeps_its_distance() {
        use crate::known::map;
        let Some(world) = dump_world() else { return };
        let near = from_map(&world, map::ZORA_DOMAIN_ADULT.get());
        let close = near[&FROZEN_WATERFALL];
        assert_eq!(close.doors, 0);
        assert!((close.metres - 21.973139).abs() < 0.01, "{close:?}");
        let far = near[&TORCHES_CHEST];
        assert_eq!(far.doors, 4);
        assert!((far.metres - 290.3797).abs() < 0.01, "{far:?}");
    }
}
