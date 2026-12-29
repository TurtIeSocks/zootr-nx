//! Outlining a zone (hand-owned places spec, C4): its outline and floor
//! go on its `[[part]]`, then its room's checks, switches and exits are
//! sorted by where the map's data says they stand.

use std::path::Path;

use anyhow::{Context, Result, ensure};

use super::heights::{Known, by_height, carried, either, settled};
use super::{Batch, Edits, Origin, drawn, place, zone_at};
use crate::rules::Book;
use crate::rules::rooms::{Ends, Key, MAIN, Part, Point, RoomFile, part_of};
use crate::rules::set::quote;
use crate::shape::{Corners, Heights, Rings, a_point_in, encloses, fits, nearest};

/// One of a room's entries an outline sorts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Thing {
    Check(u64),
    /// A switch, with where its file says it's set.
    Switch(u32, Option<[f32; 3]>),
    Exit(u32),
}

/// Where an entry stands, in the map's metres, and its floor's label (none
/// on a map with one floor, where every floor matches).
pub struct Stands {
    pub at: [f32; 3],
    pub floor: Option<String>,
}

/// What the map says of its ground and of what stands on it.
pub trait OnMap {
    /// Whether a save sorts the entries of `part`. The rest stay in theirs.
    fn sorts(&self, _part: Key) -> bool {
        true
    }
    /// Where an entry stands: none for one with no position.
    fn stands(&self, thing: Thing) -> Option<Stands>;
    /// How high each floor at (x, z) is, the highest first.
    fn floors(&self, at: [f32; 2]) -> Vec<f32>;
    /// The label of the floor at a height: none on a map with one.
    fn label(&self, y: f32) -> Option<String>;
}

/// A zone's outline as drawn.
#[derive(Clone)]
pub struct Outline {
    /// A ring round each stretch of it and each hole, by corners, x and z.
    pub rings: Rings,
    /// The label of the floor it's drawn on (`B1`).
    pub floor: String,
    /// About how high each corner is, where what drew it knows, or empty.
    /// One it doesn't know is as high as it was, and a new one is on the
    /// highest floor.
    pub heights: Known,
    /// A corner the zone has keeps to its floor, whatever `heights` says:
    /// the other age's map has floors of its own.
    pub keeps: bool,
}

impl Outline {
    /// Zone `part`'s own.
    pub(super) fn of(part: &Part) -> Result<Self> {
        let floor = part.floor.clone();
        Ok(Self {
            rings: part.outline.clone(),
            floor: floor.with_context(|| format!("zone {} has no outline yet", part.key))?,
            heights: (part.corner_heights().into_iter())
                .map(|r| r.into_iter().map(Some).collect())
                .collect(),
            keeps: false,
        })
    }
}

/// What a save of an outline moved.
#[derive(Default)]
pub struct Sorted {
    /// The entries that joined the zone.
    pub joined: Vec<Thing>,
    /// The zone's that went back to the room.
    pub left: Vec<Thing>,
    /// The entries with no position, left where they were.
    pub unplaced: Vec<String>,
    /// Those that moved by the outline alone, with no floor where they are.
    pub floorless: Vec<String>,
}

/// How far under a floor what stands on it may be, in m.
const SUNK: f32 = 0.5;

/// How far off a floor a zone's spot may be, in m, to say which it means.
const NEAR_FLOOR: f32 = 1.5;

/// The outline's zone, as it takes an entry or leaves it.
struct Taker<'a, M> {
    map: &'a M,
    rings: &'a Rings,
    /// None where no floor is known at all.
    corners: Option<Corners>,
    floor: &'a str,
}

impl<'a, M: OnMap> Taker<'a, M> {
    /// Zone `p` as it's saved.
    fn saved(map: &'a M, p: &'a Part) -> Self {
        Self {
            map,
            rings: &p.outline,
            corners: Corners::of(&p.outline, &p.heights),
            floor: p.floor.as_deref().unwrap_or_default(),
        }
    }

    /// The zone's floor at (x, z), among the map's `floors` there.
    fn floor(&self, at: [f32; 2], floors: &[f32]) -> Option<f32> {
        let floor = self.corners.as_ref()?.floor(at, &by_height(floors))?;
        Some(floor.0)
    }

    /// Whether it takes what stands at `s`, which is on the nearest floor
    /// under it: inside the outline and on the zone's floor. Then whether
    /// it's by the outline alone, with no floor there.
    fn takes(&self, s: &Stands) -> (bool, bool) {
        let [x, y, z] = s.at;
        if !encloses(self.rings, [x, z]) {
            return (false, false);
        }
        let floors = self.map.floors([x, z]);
        let under = floors.iter().find(|f| **f <= y + SUNK).or(floors.last());
        match (under, self.floor([x, z], &floors)) {
            (Some(own), Some(floor)) => (*own == floor, false),
            _ => (s.floor.as_ref().is_none_or(|f| f == self.floor), true),
        }
    }
}

/// Whether an entry standing at `s` is in zone `part` of `file` by hand and
/// not by an outline: in a grotto, whose place on the map is only its hole,
/// or in a zone that as saved doesn't take it, like the water under a
/// bridge that's a zone of its own.
fn placed_by_hand(map: &impl OnMap, file: &RoomFile, part: Key, s: &Stands) -> bool {
    let zone = file.part.iter().find(|p| p.key == part);
    let outside = zone.is_some_and(|p| !p.outline.is_empty() && !Taker::saved(map, p).takes(s).0);
    outside || file.grotto.iter().any(|g| g.parts.contains(&part))
}

/// Stores `outline` on zone `key` of the room at `leaf`, with each corner's
/// height, then sorts the room's entries by where `map` says they stand:
/// each inside it and on its floor joins the zone, each of the zone's that
/// isn't goes back to the room. One that wasn't put in its zone by an
/// outline ([`placed_by_hand`]) stays there, and so does what a zone with
/// no heights yet has inside. The zone's spot moves inside and onto its
/// floor when it isn't there.
pub fn outline_zone(
    dir: &Path,
    leaf: &str,
    key: Key,
    outline: &Outline,
    map: &impl OnMap,
) -> Result<Sorted> {
    let mut batch = Batch::load(dir)?;
    let sorted = batch.outline(leaf, key, outline, map)?;
    batch.write(dir)?;
    Ok(sorted)
}

/// What outlining a zone changes.
pub(super) struct Outlined {
    pub edits: Edits,
    pub sorted: Sorted,
    /// The zone with its outline.
    pub part: Part,
    /// The entries that change zones, and the zone each goes to.
    pub moved: Vec<(Origin, Key)>,
    /// The checks no longer fetched from it: they lie in it.
    pub gone: Vec<Origin>,
    /// The links whose arrows follow it.
    pub ends: Vec<(Origin, Ends)>,
}

/// What [`outline_zone`] changes of `book`.
pub(super) fn outlined(
    book: &Book,
    leaf: &str,
    key: Key,
    outline: &Outline,
    map: &impl OnMap,
) -> Result<Outlined> {
    let room = drawn(book, leaf)?;
    ensure!(key != MAIN, "the room itself isn't a zone");
    let part = (room.file.part.iter())
        .find(|p| p.key == key)
        .with_context(|| format!("{leaf} has no zone {key}"))?;
    let rings: Rings = (outline.rings.iter())
        .map(|r| r.iter().map(|p| p.map(near)).collect())
        .collect();
    let closed = !rings.is_empty() && rings.iter().all(|r| r.len() >= 3);
    ensure!(closed, "an outline has three corners at least");
    let [x, y, z] = part.at.0;
    let first = part.heights.is_empty();
    let said = &outline.heights;
    ensure!(
        said.is_empty() || fits(&rings, said),
        "an outline has a height for each corner"
    );
    // Its spot says its floor only where it stands on one.
    let own = match first && !on_a_floor(map, part.at) {
        true => rings.iter().map(|r| vec![None; r.len()]).collect(),
        false => carried(&part.outline, &part.corner_heights(), &rings),
    };
    let had = match outline.keeps {
        true => either(&own, said),
        false => either(said, &own),
    };
    let heights = settled(map, &rings, &had, &outline.floor, y);
    let zone = Taker {
        map,
        rings: &rings,
        corners: Corners::of(&rings, &heights),
        floor: &outline.floor,
    };
    let inside = encloses(&rings, [x, z]);
    let [x, z] = match inside {
        true => [x, z],
        false => a_point_in(&rings).context("no point inside the outline")?,
    };
    let floors = map.floors([x, z]);
    let own = nearest(&by_height(&floors), y).map(|f| f.0);
    let floor = zone.floor([x, z], &floors);
    let there = match (inside, floor) {
        (true, None) => y,
        (true, Some(f)) if own == Some(f) => y,
        (_, Some(f)) => f,
        (false, None) => zone.corners.as_ref().map_or(y, |c| c.at([x, z])),
    };
    let at = (!inside || there != y).then_some(Point([x, there, z]));
    let mut edits = Edits::default();
    let label = label(map, &heights, &outline.floor);
    let mut fields = vec![
        ("outline", written(&rings, corner)),
        ("heights", written(&heights, |y| format!("{y:?}"))),
        ("floor", quote(&label)),
    ];
    fields.extend(at.map(|at| ("at", quote(&at.to_string()))));
    edits.change(&part.origin, "[[part]]", fields, vec![]);
    let ends = place::follow(book, room, key, (&part.outline, &rings));
    for (o, to) in &ends {
        edits.change(o, "[[link]]", vec![("ends", place::written(*to))], vec![]);
    }
    let f = &room.file;
    let entries = (f.check.iter())
        .filter(|c| !c.fetched)
        .map(|c| {
            (
                Thing::Check(c.hash),
                c.part,
                &c.origin,
                "[[check]]",
                &c.name,
            )
        })
        .chain((f.flag.iter()).map(|s| {
            (
                Thing::Switch(s.hash, s.at.map(|a| a.0)),
                s.part,
                &s.origin,
                "[[flag]]",
                &s.name,
            )
        }))
        .chain(
            (f.exit.iter()).map(|e| (Thing::Exit(e.hash), e.part, &e.origin, "[[exit]]", &e.name)),
        );
    let (mut joined, mut left) = (vec![], vec![]);
    let (mut unplaced, mut floorless) = (vec![], vec![]);
    let (mut moved, mut gone) = (vec![], vec![]);
    let mut put = |o: &Origin, table: &'static str, to: Key| -> Result<()> {
        let (fields, drop) = zone_at(book, room, o, to, at)?;
        edits.change(o, table, fields, drop);
        moved.push((o.clone(), to));
        Ok(())
    };
    for (thing, part, origin, table, name) in entries.filter(|e| map.sorts(part_of(e.1))) {
        let Some(s) = map.stands(thing) else {
            unplaced.push(name.clone());
            continue;
        };
        if placed_by_hand(map, &room.file, part_of(part), &s) {
            continue;
        }
        let (takes, alone) = zone.takes(&s);
        // Its first heights are a guess, so they cost it nothing it has.
        let held = first && part_of(part) == key && encloses(&rings, [s.at[0], s.at[2]]);
        if held || takes == (part_of(part) == key) {
            continue;
        }
        put(origin, table, if takes { key } else { MAIN })?;
        // It lies in the zone now, so it isn't fetched from there.
        if let Thing::Check(hash) = thing
            && takes
            && let Some(c) = f.check(hash, Some(key)).filter(|c| c.fetched)
        {
            gone.push(c.origin.clone());
        }
        if takes { &mut joined } else { &mut left }.push(thing);
        if alone {
            floorless.push(name.clone());
        }
    }
    for o in &gone {
        edits.remove(o, "[[check]]")?;
    }
    Ok(Outlined {
        edits,
        gone,
        sorted: Sorted {
            joined,
            left,
            unplaced,
            floorless,
        },
        part: Part {
            at: at.unwrap_or(part.at),
            outline: rings,
            heights,
            floor: Some(label),
            ..part.clone()
        },
        moved,
        ends,
    })
}

/// Whether `at` is on one of the floors there, or near it.
fn on_a_floor(map: &impl OnMap, Point([x, y, z]): Point) -> bool {
    map.floors([x, z])
        .iter()
        .any(|f| (f - y).abs() <= NEAR_FLOOR)
}

/// `n` as a file keeps it, to a hundredth.
pub(super) fn near(n: f32) -> f32 {
    (n * 100.0).round() / 100.0
}

/// The label of the floor most corners are on, `drawn` where the map has
/// one floor or as many are on it.
fn label(map: &impl OnMap, heights: &Heights, drawn: &str) -> String {
    let all: Vec<String> = (heights.iter().flatten())
        .filter_map(|y| map.label(*y))
        .collect();
    let on = |l: &String| all.iter().filter(|o| *o == l).count();
    (all.iter())
        .max_by_key(|l| (on(l), *l == drawn))
        .map_or(drawn.to_owned(), Clone::clone)
}

/// An outline's corners, or what goes with each, as a file writes them.
fn written<T: Copy>(rings: &[Vec<T>], one: impl Fn(T) -> String) -> String {
    let list = |each: Vec<String>| format!("[{}]", each.join(", "));
    let ring = |r: &Vec<T>| list(r.iter().map(|c| one(*c)).collect());
    list(rings.iter().map(ring).collect())
}

fn corner([x, z]: [f32; 2]) -> String {
    format!("[{x:?}, {z:?}]")
}

#[cfg(test)]
pub(in crate::rules::rooms::draw) mod tests {
    use scratch::Scratch;

    use super::super::tests::deku;
    use super::super::{load, save};
    use super::*;
    use crate::rules::Book;
    use crate::rules::rooms::Check;
    use crate::rules::rooms::draw::{Rule, add_zone, set_check};
    use crate::rules::rooms::edit::room_at;
    use crate::rules::rooms::write::deku_scratch;
    use oot_api::Area;

    /// A made-up map: `floors` within 20 m of 0,0, the highest first, and
    /// `stands` on it.
    #[derive(Default)]
    pub struct Fake {
        floors: Vec<f32>,
        pub stands: Vec<(Thing, [f32; 3])>,
        /// An area's map, which has no floors by name.
        area: bool,
    }

    impl Fake {
        /// A bridge at 110 m, floor 2F, over a bed at 100 m, floor 1F.
        pub fn bridge() -> Self {
            Self {
                floors: vec![110.0, 100.0],
                ..Self::default()
            }
        }

        /// The same, with `stands` on it.
        pub fn with(stands: Vec<(Thing, [f32; 3])>) -> Self {
            Self {
                stands,
                ..Self::bridge()
            }
        }
    }

    impl OnMap for Fake {
        fn stands(&self, thing: Thing) -> Option<Stands> {
            let (_, at) = *self.stands.iter().find(|s| s.0 == thing)?;
            let floor = self.label(at[1]);
            Some(Stands { at, floor })
        }
        fn floors(&self, at: [f32; 2]) -> Vec<f32> {
            match at.iter().all(|n| n.abs() < 20.0) {
                true => self.floors.clone(),
                false => vec![],
            }
        }
        fn label(&self, y: f32) -> Option<String> {
            (!self.area).then(|| if y < 105.0 { "1F" } else { "2F" }.into())
        }
    }

    /// A square two metres wide on 1F, from `far` on both axes.
    pub fn square(far: f32, heights: Option<f32>) -> Outline {
        let end = far + 2.0;
        Outline {
            rings: vec![vec![[far, far], [end, far], [end, end], [far, end]]],
            floor: "1F".into(),
            heights: heights.map_or(vec![], |y| vec![vec![Some(y); 4]]),
            keeps: false,
        }
    }

    /// The Deku Tree's lobby in a scratch folder, with a zone and two of
    /// its checks in none.
    struct Lobby {
        dir: Scratch,
        leaf: String,
        key: Key,
        checks: [u64; 2],
    }

    impl Lobby {
        fn new(tag: &str) -> Self {
            let dir = deku_scratch(tag, &[]);
            let book = Book::load_from(&dir).unwrap();
            let leaf = deku(&book, 0);
            let room = room_at(&book, &leaf).unwrap();
            let mut loose = (room.file.check.iter()).filter(|c| c.part.is_none());
            let checks = [(); 2].map(|()| loose.next().unwrap().hash);
            let spot = Point([50.0, 3.0, 50.0]);
            let key = add_zone(&dir, &leaf, "Fake Ledge", spot).unwrap();
            Self {
                dir,
                leaf,
                key,
                checks,
            }
        }

        /// Outlines the zone: [`square`].
        fn outline(&self, far: f32, heights: Option<f32>, map: &Fake) -> Sorted {
            outline_zone(&self.dir, &self.leaf, self.key, &square(far, heights), map).unwrap()
        }

        fn part(&self) -> Part {
            let book = Book::load_from(&self.dir).unwrap();
            let parts = &room_at(&book, &self.leaf).unwrap().file.part;
            parts.iter().find(|p| p.key == self.key).unwrap().clone()
        }

        /// The zone each of the two checks is in.
        fn zones(&self) -> [Option<Key>; 2] {
            let book = Book::load_from(&self.dir).unwrap();
            let room = room_at(&book, &self.leaf).unwrap();
            self.checks
                .map(|h| room.file.check.iter().find(|c| c.hash == h).unwrap().part)
        }
    }

    /// One check stands on the bridge and one under it: each is in the zone
    /// only while the zone is on its floor. An entry with no position is
    /// named and left alone.
    #[test]
    fn an_outline_takes_what_stands_on_its_own_floor() {
        needs_names!();
        let l = Lobby::new("draw-outline");
        let [on, under] = l.checks.map(Thing::Check);
        // A little sunk in its floor, and high over it on the wall.
        let stands = vec![(on, [1.0, 109.8, 1.0]), (under, [1.0, 103.0, 1.0])];
        let map = Fake {
            stands,
            ..Fake::bridge()
        };
        let sorted = l.outline(0.0, None, &map);
        assert_eq!((sorted.joined, sorted.left), (vec![under], vec![]));
        assert!(!sorted.unplaced.is_empty(), "its switches and exits");
        assert!(sorted.floorless.is_empty());
        assert_eq!(l.zones(), [None, Some(l.key)]);
        let p = l.part();
        assert_eq!(
            (p.floor.as_deref(), &p.heights),
            (Some("1F"), &vec![vec![100.0; 4]])
        );
        assert_eq!(p.at.0, [1.0, 100.0, 1.0], "its spot moved inside");
        // Its corners put up on the bridge.
        let sorted = l.outline(0.0, Some(109.0), &map);
        assert_eq!((sorted.joined, sorted.left), (vec![on], vec![under]));
        let p = l.part();
        assert_eq!(
            (p.floor.as_deref(), &p.heights),
            (Some("2F"), &vec![vec![110.0; 4]])
        );
        assert_eq!(p.at.0, [1.0, 110.0, 1.0], "its spot went up with it");
        // Moved away, still up there.
        let sorted = l.outline(10.0, None, &map);
        assert_eq!((sorted.joined, sorted.left), (vec![], vec![on]));
        assert_eq!(l.part().heights, [[110.0; 4]]);
        assert_eq!(l.zones(), [None, None]);
    }

    /// A check put by hand in a zone that doesn't take it, like a rupee in
    /// the water under a bridge, stays there when the zone over it is
    /// outlined and when its own is outlined again.
    #[test]
    fn an_outline_leaves_what_was_put_in_a_zone_by_hand() {
        needs_names!();
        let l = Lobby::new("draw-outline-hand");
        let check = l.checks[0];
        let map = Fake {
            stands: vec![(Thing::Check(check), [1.0, 100.0, 1.0])],
            ..Fake::bridge()
        };
        let spot = Point([50.0, 3.0, 50.0]);
        let over = add_zone(&l.dir, &l.leaf, "Fake Bridge", spot).unwrap();
        l.outline(10.0, None, &map);
        set_check(&l.dir, &l.leaf, check, MAIN, &Rule::Kind, l.key).unwrap();
        for (key, far) in [(over, 0.0), (l.key, 13.0)] {
            let sorted = outline_zone(&l.dir, &l.leaf, key, &square(far, None), &map).unwrap();
            assert!(sorted.joined.is_empty() && sorted.left.is_empty());
            assert_eq!(l.zones()[0], Some(l.key));
        }
    }

    /// A check in a grotto stays there: its spot on the map is the hole's.
    #[test]
    fn an_outline_leaves_a_grottos_checks() {
        needs_names!();
        let dir = deku_scratch("draw-outline-grotto", &[Area::DeathMountainTrail]);
        let book = Book::load_from(&dir).unwrap();
        let (room, c) = (book.rooms.iter())
            .filter(|r| r.drawn)
            .find_map(|r| {
                let inside = |c: &&Check| {
                    let part = part_of(c.part);
                    r.file.grotto.iter().any(|g| g.parts.contains(&part))
                };
                Some((r, r.file.check.iter().find(inside)?))
            })
            .unwrap();
        let key = add_zone(&dir, &room.leaf, "Fake Ledge", Point([1.0, 3.0, 1.0])).unwrap();
        let check = Thing::Check(c.hash);
        let map = Fake {
            stands: vec![(check, [1.0, 100.0, 1.0])],
            ..Fake::bridge()
        };
        let sorted = outline_zone(&dir, &room.leaf, key, &square(0.0, None), &map).unwrap();
        assert!(!sorted.joined.contains(&check));
        let book = Book::load_from(&dir).unwrap();
        let room = room_at(&book, &room.leaf).unwrap();
        assert_eq!(room.file.check(c.hash, None).unwrap().part, c.part);
    }

    /// Off every floor, what's in the outline joins by its floor's label
    /// and is named.
    #[test]
    fn with_no_floor_there_the_outline_alone_sorts() {
        needs_names!();
        let l = Lobby::new("draw-outline-floorless");
        let [a, b] = l.checks.map(Thing::Check);
        let map = Fake {
            floors: vec![],
            area: false,
            stands: vec![(a, [1.0, 100.0, 1.0]), (b, [1.0, 110.0, 1.0])],
        };
        let sorted = l.outline(0.0, None, &map);
        assert_eq!((sorted.joined, sorted.floorless.len()), (vec![a], 1));
        assert_eq!(l.part().at.0, [1.0, 3.0, 1.0], "as high as it was");
    }

    /// A corner put on the bridge goes up alone. On the other age's map it
    /// keeps to the floor it has there.
    #[test]
    fn a_corner_told_its_height_goes_up_alone() {
        needs_names!();
        let l = Lobby::new("draw-outline-corner");
        let map = Fake::bridge();
        l.outline(0.0, Some(100.0), &map);
        let mut up = square(0.0, None);
        up.heights = vec![vec![None, Some(109.0), None, None]];
        up.keeps = true;
        let saved = |up: &Outline| {
            outline_zone(&l.dir, &l.leaf, l.key, up, &map).unwrap();
            l.part().heights
        };
        assert_eq!(saved(&up), [[100.0; 4]]);
        up.keeps = false;
        assert_eq!(saved(&up), [[100.0, 110.0, 100.0, 100.0]]);
        up.heights = vec![vec![None; 3]];
        assert!(outline_zone(&l.dir, &l.leaf, l.key, &up, &map).is_err());
    }

    /// A zone drawn before corners had heights, whose spot is on no floor,
    /// goes on the highest and keeps the check it had. Undoing that save
    /// leaves the file as it was.
    #[test]
    fn an_old_zone_gets_its_heights_at_its_next_save() {
        needs_names!();
        let l = Lobby::new("draw-outline-old");
        let under = Thing::Check(l.checks[0]);
        let map = Fake {
            stands: vec![(under, [1.0, 100.0, 1.0])],
            area: true,
            ..Fake::bridge()
        };
        l.outline(0.0, Some(100.0), &map);
        let files = load(&l.dir).unwrap().0;
        let [on, off] = [100.0, 60.0].map(|y| Point([1.0, y, 1.0]).to_string());
        let old: super::super::Files = (files.iter().cloned())
            .map(|(path, text)| {
                let text = text.replace(&on, &off);
                let kept = text.lines().filter(|t| !t.starts_with("heights = "));
                (path, kept.map(|t| format!("{t}\n")).collect())
            })
            .collect();
        save(&l.dir, &files, &old).unwrap();
        let p = l.part();
        assert!(p.heights.is_empty() && p.at.0[1] == 60.0);
        let (_, undo) = super::super::recorded(&l.dir, |_| Ok(l.outline(0.0, None, &map))).unwrap();
        assert_eq!(l.part().heights, [[110.0; 4]]);
        assert_eq!(l.zones()[0], Some(l.key), "what it had under the bridge");
        undo.put_back(&l.dir).unwrap();
        assert!(load(&l.dir).unwrap().0 == old, "the files as they were");
    }
}
