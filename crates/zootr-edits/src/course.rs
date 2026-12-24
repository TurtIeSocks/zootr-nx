//! A test course for measuring Link's limits: a deck of stone blocks one
//! block high over the Iron Knuckle's arena floor, and a step up. On it, a
//! ladder of rungs lifted out of the deck (`shuffle --course`), or lanes
//! that each end in a gap and a block past it (`shuffle --gaps`), running
//! east, or north for a gap wider than the arena (the Hover Boots carried
//! the adult over its widest, 7.45 m, 2026-12-18). The
//! arena's fight and its Dream World timer go. Off, the arena plays
//! vanilla.
//!
//! The block is the Song of Time block, the one actor of five tried whose
//! new copy stops Link (2026-12-17): a new copy of a `Land_` piece draws but
//! never collides, since every `Land_` piece's collision is baked into its
//! map's tiles, and a new placement isn't in them. Nothing is sunk: the
//! deck stands on the floor, and a rung is a deck block lifted out of its
//! hole by its height (the maintainer's call, 2026-12-17), with a second
//! block resting on it for a rung over a block's height (2026-12-18).

use std::str::FromStr;

use anyhow::{Context, Error, Result, ensure};
use ounce_formats::Byml;

use crate::checks::{GYAML, actor_list, actors_mut, placement, str_field, take_out, triple};
use crate::known::{ActorName, actor, map};

/// The arena's stone floor, off the carpets.
const FLOOR: f32 = 132.1016;

/// The block: a stone cube with its origin at its foot, its collision one
/// box of the same size.
const BLOCK: &ActorName = actor::OBJ_SONG_OF_TIME_BLOCK_A_01;

/// The block's side, so the deck's top stands this over the floor.
const SIDE: f32 = 2.5;

/// The deck's top, where Link runs.
pub const DECK: f32 = FLOOR + SIDE;

/// The tallest rung over the deck: two blocks.
const TALLEST: f32 = 2.0 * SIDE;

/// A lane's run-up: the deck's west columns, 5 m, past the 3 m the child
/// takes to reach his full speed (`dev leap`).
const RUN: usize = 2;

/// The widest gap a lane running east holds: its landing block's far side
/// still on the arena's stone.
const WIDEST: f32 = 7.5;

/// The widest gap a lane running north holds, the deck's length: its
/// landing block's far side short of the north door.
const LONGEST: f32 = 12.5;

/// From one block's middle to the next: a centimetre between them, so no
/// two overlap.
const PITCH: f32 = SIDE + 0.01;

/// The deck's columns, west to east around the arena's middle line.
const COLUMNS: usize = 6;
const MIDDLE: f32 = -55.8;

/// Its rows, south to north: the first row's middle, its south edge 2 m
/// north of where Link starts (z 11.5), the last short of the north door.
const ROWS: usize = 8;
const SOUTH: f32 = 14.85;

/// The step up from the floor: a block sunk to stand 1.5 m, under what
/// either age climbs (the child 2.08 m, played 2026-12-18), its middle
/// still over the floor. It stands south of the deck's second column, off Link's start.
const STEP: f32 = 1.5;

/// The most rungs a course holds: one a row in each outer column.
pub const SLOTS: usize = 2 * ROWS;

/// What goes with a course on: the Iron Knuckle, his seat, the pillars he
/// breaks (they stand where Link walks up to the blocks), the Dream World
/// timer and the trigger that stops it.
const FIGHT: [&ActorName; 5] = [
    actor::ENEMY_IRON_KNUCKLE_SILVER,
    actor::OBJ_IRON_KNUCKLE_CHAIR_A_02,
    actor::OBJ_IRON_KNUCKLE_PILLAR_A_01,
    actor::OBJ_DREAM_WORLD_TIMER_MANAGER,
    actor::EVENT_REQUEST_ACTOR,
];

/// Whether `a` is one of the [`FIGHT`].
fn in_fight(a: &Byml) -> bool {
    str_field(a, GYAML).is_some_and(|g| FIGHT.iter().any(|f| f.get() == g))
}

/// The first block's hash, which no placement of the game's has.
const BASE: u64 = 0x5a6f_6f74_436f_0000;

/// What a course measures: rungs to climb, or gaps to jump.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// Rungs whose tops stand their heights over the deck.
    Ladder,
    /// Lanes, each a run-up, a gap of its width and a block past it, level
    /// with the deck.
    Gaps,
}

impl Kind {
    /// What one of its steps is called, the most one measures, in m, and
    /// how many the arena holds, for a course up `to` m: gaps past the
    /// arena's width run north, one a column.
    fn bounds(self, to: f32) -> (&'static str, f32, usize) {
        match self {
            Self::Ladder => ("rung", TALLEST, SLOTS),
            Self::Gaps if to > WIDEST => ("gap", LONGEST, lines(COLUMNS).count()),
            Self::Gaps => ("gap", WIDEST, lines(ROWS).count()),
        }
    }
}

/// A course: its rungs' heights over the deck, or its gaps' widths, in
/// metres, `FROM:TO:STEP`, and how far the gaps' landings stand over the
/// deck (under it when less than 0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Course {
    kind: Kind,
    from: f32,
    to: f32,
    step: f32,
    rise: f32,
}

impl FromStr for Course {
    type Err = Error;

    /// A ladder.
    fn from_str(s: &str) -> Result<Self> {
        Self::parse(Kind::Ladder, s)
    }
}

impl Course {
    /// A seed's course: its ladder (`--course`) or its gaps (`--gaps`),
    /// which share the deck, so never both, and the gaps' landings' rise
    /// (`--rise`).
    pub fn of(
        ladder: Option<&str>,
        gaps: Option<&str>,
        rise: Option<&str>,
    ) -> Result<Option<Self>> {
        let course = match (ladder, gaps) {
            (Some(_), Some(_)) => anyhow::bail!("a course is a ladder or gaps, not both"),
            (Some(s), None) => Self::parse(Kind::Ladder, s)?,
            (None, Some(s)) => Self::parse(Kind::Gaps, s)?,
            (None, None) if rise.is_some() => anyhow::bail!("a rise lifts the landings of gaps"),
            (None, None) => return Ok(None),
        };
        let Some(rise) = rise else {
            return Ok(Some(course));
        };
        ensure!(
            course.kind == Kind::Gaps,
            "a rise lifts the landings of gaps, and a ladder has none"
        );
        let rise: f32 = (rise.trim().parse()).with_context(|| {
            format!("a rise is metres over the deck, like 1.0 or -0.5, not {rise}")
        })?;
        // Sunk, a landing keeps its middle over the floor, as the step does.
        ensure!(
            -SIDE / 2.0 < rise && rise <= TALLEST,
            "{rise}: a landing stands from {} m under the deck to {TALLEST} m over it",
            SIDE / 2.0
        );
        Ok(Some(Self { rise, ..course }))
    }

    /// A course of `kind` from `FROM:TO:STEP`.
    pub fn parse(kind: Kind, s: &str) -> Result<Self> {
        let form = || format!("a course is FROM:TO:STEP in metres, like 0.90:1.50:0.05, not {s}");
        let parts: Vec<f32> = (s.split(':').map(|p| p.trim().parse::<f32>()))
            .collect::<Result<_, _>>()
            .with_context(form)?;
        let [from, to, step] = parts[..] else {
            anyhow::bail!(form());
        };
        let (noun, most, slots) = kind.bounds(to);
        ensure!(step > 0.0, "{s}: its step adds nothing");
        ensure!(0.0 < from && from <= to, "{s}: it runs from FROM up to TO");
        ensure!(to <= most, "{s}: a {noun} is at most {most} m");
        let n = count(from, to, step);
        ensure!(
            n <= slots as f32,
            "{s}: {n} {noun}s, and the arena holds {slots}"
        );
        Ok(Self {
            kind,
            from,
            to,
            step,
            rise: 0.0,
        })
    }
}

/// How many blocks a ladder holds, counted before any is built: a tiny
/// step counts too many to build.
fn count(from: f32, to: f32, step: f32) -> f32 {
    ((to - from) / step + 1e-3).floor() + 1.0
}

impl Course {
    /// Each rung's height over the deck or gap's width, least first, to the
    /// millimetre.
    pub fn sizes(&self) -> Vec<f32> {
        (0..count(self.from, self.to, self.step) as usize)
            .map(|i| ((self.from + i as f32 * self.step) * 1000.0).round() / 1000.0)
            .collect()
    }

    /// The blocks: the deck's, row by row, then the step.
    fn blocks(&self) -> Vec<Byml> {
        let sizes = self.sizes();
        let deck = match self.kind {
            Kind::Ladder => ladder(&sizes),
            Kind::Gaps => lanes(&sizes, self.rise),
        };
        let step = [column(1), FLOOR + STEP - SIDE, row(0) - PITCH];
        (deck.into_iter().chain([step]).enumerate())
            .map(|(i, at)| {
                let hash = BASE + i as u64;
                placement(BLOCK.get(), hash, triple(at), triple([0.0; 3]), vec![])
            })
            .collect()
    }
}

/// The full deck, each rung lifted out of its hole so its top stands its
/// height over the deck.
fn ladder(heights: &[f32]) -> Vec<[f32; 3]> {
    let lift = |c, r| rung(c, r).and_then(|n| heights.get(n)).map_or(0.0, |h| *h);
    let deck = (0..ROWS).flat_map(|r| (0..COLUMNS).map(move |c| (c, r)));
    let deck = deck.flat_map(|(c, r)| feet(lift(c, r)).map(move |y| [column(c), y, row(r)]));
    deck.collect()
}

/// Each row a lane running east: the run-up's blocks, then for each gap,
/// south to north, a block its width past them, `rise` m over the deck.
/// Past the arena's width, each column is a lane running north instead,
/// its gaps west to east. Every third line holds a step past its run-up
/// instead, so a child who falls short climbs back a line over, not at the
/// deck's far end.
fn lanes(widths: &[f32], rise: f32) -> Vec<[f32; 3]> {
    let north = widths.last().is_some_and(|w| *w > WIDEST);
    let (along, across, count): (Line, Line, _) = match north {
        true => (row, column, COLUMNS),
        false => (column, row, ROWS),
    };
    let cell = move |a: f32, y: f32, l: usize| match north {
        true => [across(l), y, a],
        false => [a, y, across(l)],
    };
    let run = (0..count).flat_map(|l| (0..RUN).map(move |k| cell(along(k), FLOOR, l)));
    let steps = (0..count)
        .filter(|l| !lane(l))
        .map(|l| cell(along(RUN), FLOOR + STEP - SIDE, l));
    let past = (lines(count).zip(widths))
        .flat_map(|(l, w)| feet(rise).map(move |y| cell(along(RUN - 1) + SIDE + w, y, l)));
    run.chain(steps).chain(past).collect()
}

/// Whether a line is a lane: all but every third, whose step is never
/// more than a line from a lane.
fn lane(l: &usize) -> bool {
    l % 3 != 2
}

/// The lanes of `count` lines, in order.
fn lines(count: usize) -> impl Iterator<Item = usize> {
    (0..count).filter(lane)
}

/// The feet of the blocks a deck cell or a landing holds, its top `lift` m
/// over the deck: one block lifted (sunk, under 0), or past a block's
/// height, the lower lifted by the rest and the upper resting on it, so
/// Link meets one wall from the deck to the top.
fn feet(lift: f32) -> impl Iterator<Item = f32> {
    let top = FLOOR + lift;
    let lower = (lift > SIDE).then_some(top - SIDE);
    lower.into_iter().chain([top])
}

/// A deck line's middle by its index: [`column`] or [`row`].
type Line = fn(usize) -> f32;

/// The middle of the deck's column `c`, west to east.
fn column(c: usize) -> f32 {
    MIDDLE + (c as f32 - (COLUMNS - 1) as f32 / 2.0) * PITCH
}

/// The middle of the deck's row `r`, south to north.
fn row(r: usize) -> f32 {
    SOUTH + r as f32 * PITCH
}

/// Which rung the deck's cell holds: the west column's, south to north,
/// then the east column's. Link runs up to each over the two columns
/// inside it.
fn rung(c: usize, r: usize) -> Option<usize> {
    match c {
        0 => Some(r),
        _ if c == COLUMNS - 1 => Some(ROWS + r),
        _ => None,
    }
}

/// With a course on, the arena in Banc `rel`'s `root` loses its fight, and
/// its Dynamic file takes the blocks. Returns whether `root` changed.
pub fn place(rel: &str, root: &mut Byml, course: Option<&Course>) -> Result<bool> {
    let Some(course) = course else {
        return Ok(false);
    };
    if crate::placed::map_of(rel) != map::IRON_KNUCKLE_WHITE_STAGE.get() {
        return Ok(false);
    }
    let mut changed = false;
    for a in actors_mut(root)?.iter_mut().filter(|a| in_fight(a)) {
        take_out(a)?;
        changed = true;
    }
    if crate::placed::is_dynamic(rel) {
        let actors = actor_list(root)?.context("the arena's Dynamic file has no Actors")?;
        actors.extend(course.blocks());
        changed = true;
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::checks::{TRANSLATE, actors, hash_of, load_banc};
    use crate::game::dev_dump;
    use crate::known::{AreaName, MapName, area};
    use crate::placed::{dynamic_file, static_file};

    const LADDER: &str = "0.90:1.50:0.05";

    /// A full ladder of rungs over a block's height.
    const TALL: &str = "2.60:5.0:0.16";

    /// A gap in every lane, up to the widest.
    const GAPS: &str = "0.50:7.50:1.4";

    fn gaps(s: &str) -> Course {
        Course::parse(Kind::Gaps, s).unwrap()
    }

    fn arena(half: fn(&AreaName, &MapName) -> String) -> String {
        half(area::DREAM_WORLD, map::IRON_KNUCKLE_WHITE_STAGE)
    }

    #[test]
    fn a_ladder_reads_its_heights() {
        let course: Course = LADDER.parse().unwrap();
        let heights = course.sizes();
        assert_eq!(heights.len(), 13);
        assert_eq!((heights[0], heights[1], heights[12]), (0.9, 0.95, 1.5));
        let tall = TALL.parse::<Course>().unwrap().sizes();
        assert_eq!((tall.len(), tall[0], tall[15]), (SLOTS, 2.6, 5.0));
    }

    #[test]
    fn a_ladder_it_cant_build_is_refused() {
        let too_many = format!("0.10:{}:0.10", 0.1 * (SLOTS + 1) as f32);
        for bad in [
            "1.5:0.9:0.05",
            "0.9:1.5:0",
            "0:1:0.1",
            "a:b:c",
            "0.9:1.5",
            "18:18:1",
            "0.1:2:1e-30",
            "4.9:5.1:0.1",
        ] {
            assert!(bad.parse::<Course>().is_err(), "{bad}");
        }
        assert!(too_many.parse::<Course>().is_err(), "{too_many}");
        let full = format!("0.10:{}:0.10", 0.1 * SLOTS as f32);
        assert_eq!(full.parse::<Course>().unwrap().sizes().len(), SLOTS);
    }

    #[test]
    fn gaps_read_their_widths() {
        let widths = gaps(GAPS).sizes();
        assert_eq!((widths.len(), widths[0], widths[5]), (6, 0.5, 7.5));
        for bad in [
            "1:8:1",
            "1:1.9:0.1",
            "0:1:0.5",
            "8:13:1",
            "8:12:1",
            "1:1.6:0.1",
        ] {
            assert!(Course::parse(Kind::Gaps, bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_seed_builds_a_ladder_or_gaps_not_both() {
        assert!(Course::of(Some(LADDER), Some(GAPS), None).is_err());
        assert_eq!(Course::of(None, None, None).unwrap(), None);
        assert_eq!(
            Course::of(Some(LADDER), None, None).unwrap(),
            Some(LADDER.parse().unwrap())
        );
        assert_eq!(
            Course::of(None, Some(GAPS), None).unwrap(),
            Some(gaps(GAPS))
        );
    }

    /// A rise lifts the gaps' landings, from under half a block below the
    /// deck to two blocks over it, and nothing else.
    #[test]
    fn a_rise_lifts_gaps_alone() {
        let risen = |r: &str| Course::of(None, Some(GAPS), Some(r));
        assert_eq!(
            risen("1.2").unwrap(),
            Some(Course {
                rise: 1.2,
                ..gaps(GAPS)
            })
        );
        assert_eq!(risen("-1.2").unwrap().unwrap().rise, -1.2);
        assert_eq!(risen("5").unwrap().unwrap().rise, TALLEST);
        for bad in ["-1.25", "5.1", "up"] {
            assert!(risen(bad).is_err(), "{bad}");
        }
        assert!(Course::of(Some(LADDER), None, Some("1")).is_err());
        assert!(Course::of(None, None, Some("1")).is_err());
    }

    /// Each lane with a gap holds its run-up and a landing the gap's width
    /// past it, its top the rise over the deck. A lane past the last gap is
    /// run-up alone, and every third line holds a step past its run-up
    /// instead. Lanes run east, or north past the arena's width.
    #[test]
    fn each_lane_ends_in_its_gap() {
        let courses = [
            ("2.50:3.00:0.10", 0.0, false),
            ("1.00:3.00:0.50", 1.2, false),
            ("1.00:2.00:0.50", -1.0, false),
            ("1.00:2.00:0.50", 3.0, false),
            ("7.60:10.60:1.0", 0.0, true),
        ];
        for (lanes, rise, north) in courses {
            let course = Course {
                rise,
                ..gaps(lanes)
            };
            let widths = course.sizes();
            let blocks = built(&course);
            // Where a block stands along its lane, and which lane.
            let (along, across, count): (usize, Line, _) = match north {
                true => (2, column, COLUMNS),
                false => (0, row, ROWS),
            };
            let first = if north { row } else { column };
            let (stack, steps) = (feet(rise).count(), count - lines(count).count());
            let all = count * RUN + steps + widths.len() * stack + 1;
            assert_eq!(blocks.len(), all, "{lanes}");
            let near = first(RUN - 1) + SIDE / 2.0;
            let mut widths = widths.iter();
            // The step up from the floor, last, stands south of a north
            // lane: not part of it.
            let deck = &blocks[..blocks.len() - 1];
            for l in 0..count {
                let mut line: Vec<[f32; 3]> = (deck.iter().map(|b| b.1))
                    .filter(|at| at[2 - along] == across(l))
                    .collect();
                line.sort_by(|a, b| a[along].total_cmp(&b[along]).then(a[1].total_cmp(&b[1])));
                let run: Vec<f32> = (0..RUN).map(first).collect();
                assert_eq!(
                    line[..RUN].iter().map(|at| at[along]).collect::<Vec<_>>(),
                    run
                );
                assert!(
                    line[..RUN].iter().all(|at| at[1] == FLOOR),
                    "line {l}: {line:?}"
                );
                let past = &line[RUN..];
                if !lane(&l) {
                    let step = [first(RUN), FLOOR + STEP - SIDE];
                    assert_eq!(past.len(), 1, "{lanes} line {l}");
                    assert_eq!([past[0][along], past[0][1]], step, "{lanes} line {l}");
                    continue;
                }
                let Some(w) = widths.next() else {
                    assert!(past.is_empty(), "{lanes} lane {l}: {past:?}");
                    continue;
                };
                assert_eq!(past.len(), stack, "{lanes} lane {l}");
                let gap = past[0][along] - SIDE / 2.0 - near;
                assert!((gap - w).abs() < 1e-4, "lane {l}: {gap} for {w}");
                let top = past[stack - 1][1] + SIDE;
                assert!(
                    (top - DECK - rise).abs() < 1e-4,
                    "lane {l}: {top} for {rise}"
                );
            }
            assert_eq!(widths.next(), None, "{lanes}: a gap left over");
        }
    }

    /// Where each block of the course `course` stands, with its hash.
    fn built(course: &Course) -> Vec<(u64, [f32; 3])> {
        (course.blocks().iter())
            .map(|b| {
                assert_eq!(str_field(b, GYAML), Some(BLOCK.get()));
                let at = b.as_map().unwrap()[TRANSLATE].as_array().unwrap();
                let at = at.iter().map(|v| match v {
                    Byml::Float(f) => *f,
                    v => panic!("{v:?}"),
                });
                (
                    hash_of(b).unwrap(),
                    at.collect::<Vec<_>>().try_into().unwrap(),
                )
            })
            .collect()
    }

    #[test]
    fn a_course_adds_its_blocks_at_their_heights() {
        let Some(romfs) = dev_dump() else { return };
        let rel = arena(dynamic_file);
        let mut root = load_banc(&romfs, &rel).unwrap().root;
        let vanilla = actors(&root).unwrap();
        let (count, before): (usize, HashSet<u64>) =
            (vanilla.len(), vanilla.iter().filter_map(hash_of).collect());
        let course: Course = LADDER.parse().unwrap();
        assert!(place(&rel, &mut root, Some(&course)).unwrap());
        let added: HashSet<u64> = actors(&root).unwrap()[count..]
            .iter()
            .filter_map(hash_of)
            .collect();
        let blocks = built(&course);
        assert_eq!(blocks.len(), ROWS * COLUMNS + 1, "the deck and the step");
        for (hash, _) in &blocks {
            assert!(!before.contains(hash) && added.contains(hash), "{hash}");
        }
        assert_eq!(added.len(), blocks.len(), "a hash is taken twice");
        assert_rungs(&course, &blocks);
        let lifted = (blocks.iter()).filter(|(_, at)| (at[1] - FLOOR).abs() > 1e-3);
        let rungs = course.sizes().len();
        assert_eq!(lifted.count(), rungs + 1, "the rungs and the step");
    }

    /// The feet of the blocks in rung `n`'s cell, lowest first.
    fn cell(blocks: &[(u64, [f32; 3])], n: usize) -> Vec<f32> {
        let (c, r) = if n < ROWS {
            (0, n)
        } else {
            (COLUMNS - 1, n - ROWS)
        };
        let at = |b: &&(u64, [f32; 3])| b.1[0] == column(c) && b.1[2] == row(r);
        let mut feet: Vec<f32> = blocks.iter().filter(at).map(|b| b.1[1]).collect();
        feet.sort_by(f32::total_cmp);
        feet
    }

    /// Each rung's top stands its height over the deck, and its blocks
    /// make one wall from the deck up: the lowest reaches the deck, and
    /// each rests on the one under it.
    fn assert_rungs(course: &Course, blocks: &[(u64, [f32; 3])]) {
        for (n, h) in course.sizes().iter().enumerate() {
            let feet = cell(blocks, n);
            let top = feet
                .last()
                .unwrap_or_else(|| panic!("no block holds rung {n}"));
            assert!(
                (top + SIDE - DECK - h).abs() < 1e-3,
                "rung {n}: {h} has {feet:?}"
            );
            assert!(
                feet[0] <= DECK,
                "rung {n}: {feet:?} leaves a gap over the deck"
            );
            for pair in feet.windows(2) {
                let rests = (pair[0] + SIDE - pair[1]).abs() < 1e-4;
                assert!(rests, "rung {n}: {feet:?} isn't one stack");
            }
        }
    }

    #[test]
    fn a_tall_rung_is_two_blocks_one_on_the_other() {
        let course: Course = TALL.parse().unwrap();
        let blocks = built(&course);
        assert_rungs(&course, &blocks);
        for n in 0..SLOTS {
            assert_eq!(cell(&blocks, n).len(), 2, "rung {n}");
        }
        assert_eq!(blocks.len(), ROWS * COLUMNS + SLOTS + 1);
    }

    /// No block overlaps another, the floor holds every one's middle, and
    /// all stand on the arena's free stone, off where Link starts.
    #[test]
    fn a_course_overlaps_nothing() {
        for ladder in [format!("0.10:{SIDE}:0.16"), TALL.into()] {
            let course: Course = ladder.parse().unwrap();
            assert_eq!(course.sizes().len(), SLOTS, "{ladder}");
            clear_of_each_other(&built(&course));
        }
        let lanes = [
            (GAPS, 0.0),
            ("0.01:0.06:0.01", 0.0),
            ("7.60:12.50:1.6", 0.0),
            (GAPS, -1.2),
            (GAPS, 2.5),
            (GAPS, 3.0),
        ];
        for (lanes, rise) in lanes {
            clear_of_each_other(&built(&Course {
                rise,
                ..gaps(lanes)
            }));
        }
    }

    fn clear_of_each_other(blocks: &[(u64, [f32; 3])]) {
        let half = SIDE / 2.0;
        for (i, (_, a)) in blocks.iter().enumerate() {
            assert!(a[1] + half > FLOOR, "{a:?} is sunk past its middle");
            assert!(-63.9 < a[0] - half && a[0] + half < -47.7, "{a:?}");
            assert!(9.3 < a[2] - half && a[2] + half < 34.2, "{a:?}");
            let start = [-55.7, 11.5];
            let off = (a[0] - start[0]).abs().max((a[2] - start[1]).abs());
            assert!(off > half + 0.5, "{a:?} stands where Link starts");
            for (_, b) in &blocks[i + 1..] {
                let apart = |k: usize, size: f32| (a[k] - b[k]).abs() >= size;
                let tall = |y: f32| y..y + SIDE;
                let (ya, yb) = (tall(a[1]), tall(b[1]));
                let clear_y = ya.end <= yb.start + 1e-4 || yb.end <= ya.start + 1e-4;
                assert!(
                    apart(0, SIDE) || apart(2, SIDE) || clear_y,
                    "{a:?} and {b:?}"
                );
            }
        }
    }

    #[test]
    fn a_course_takes_the_fight_out() {
        let Some(romfs) = dev_dump() else { return };
        let course: Course = LADDER.parse().unwrap();
        let rel = arena(static_file);
        let mut root = load_banc(&romfs, &rel).unwrap().root;
        let vanilla = root.clone();
        assert!(place(&rel, &mut root, Some(&course)).unwrap());
        let fight = actors(&root)
            .unwrap()
            .iter()
            .filter(|a| in_fight(a))
            .count();
        assert_eq!(
            fight, 10,
            "the knight, his seat, six pillars, the timer, its trigger"
        );
        let mut taken = vanilla;
        for a in actors_mut(&mut taken)
            .unwrap()
            .iter_mut()
            .filter(|a| in_fight(a))
        {
            take_out(a).unwrap();
        }
        assert_eq!(root, taken, "the fight goes, and nothing else changes");
    }

    #[test]
    fn no_course_changes_nothing() {
        let Some(romfs) = dev_dump() else { return };
        let course: Course = LADDER.parse().unwrap();
        for rel in [arena(static_file), arena(dynamic_file)] {
            let mut root = load_banc(&romfs, &rel).unwrap().root;
            let vanilla = root.clone();
            assert!(!place(&rel, &mut root, None).unwrap());
            assert_eq!(root, vanilla, "{rel}");
        }
        let other = "Banc/DreamWorld/FakeStage_Dynamic.bcett.byml.zs";
        let mut root = load_banc(&romfs, &arena(dynamic_file)).unwrap().root;
        assert!(
            !place(other, &mut root, Some(&course)).unwrap(),
            "another map"
        );
    }
}
