//! What derive saw crossing from one room to another, and the link a
//! room file writes for it.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;

use crate::nav::limits::{CLIMB_HIGH, JUMP_FAR, limits};
use crate::rules::kinds::Kind;
use crate::rules::rooms;

use super::Segment;
use super::all_of;
use super::locks::Lock;
use super::render::Traced;
use super::ride::Landing;
use crate::derive::ALWAYS;
use crate::door_keys::doors::{self as lockable, NEVER};

/// The ability word a bomb flower stands in for.
const EXPLOSIVES: &str = "explosives";

/// What a crossing from one room to another was seen as.
#[derive(Default)]
pub(super) struct Seen<'k> {
    pub count: usize,
    /// Drop or step heights, gap widths.
    pub least: f32,
    pub most: f32,
    /// The placements it goes by (a ladder, a door, water).
    pub by: BTreeSet<u64>,
    /// The obstacle kinds standing on it, by placement.
    pub on: BTreeMap<u64, &'k Kind>,
    /// The obstacles on each edge it was seen on: each a way across.
    pub ways: BTreeSet<BTreeSet<u64>>,
    /// The blocks Link moves aside among `on`.
    pub blocks: BTreeSet<u64>,
    /// Whether it was seen once with no block on it: Link goes round them.
    pub unblocked: bool,
    /// Where it was seen with the least metric: the place to test it.
    pub at: Segment,
    /// The furthest a jump on it falls, in m: 0 for a level gap.
    pub fall: f32,
    /// Whether it was seen once with neither end on terrain floor.
    pub firm: bool,
    /// How many sightings crossed a gap with no collision under it.
    pub floorless: usize,
    /// Whether a jump was seen once over collision floor level with it:
    /// floor the navmesh leaves out, not a pit.
    pub floored: bool,
    /// How many drops landed in water deep enough to swim.
    pub wet: usize,
    /// How many level jumps crossed a fake wall: the navmesh stops short
    /// of one as of a real wall, and Link walks through it.
    pub faked: usize,
    /// How many sightings only the adult crosses ([`grown`]).
    pub grown: usize,
    /// The confirmed link that stands in for every derived arc here.
    pub puzzle: Option<&'k rooms::SpotLink>,
    /// The parts of its room it leaves from.
    pub parts: BTreeSet<usize>,
    /// What stands between where Link enters its room and the part it
    /// leaves from: obstacles, a crawl or a pull, confirmed links' needs.
    pub inside: Inside<'k>,
    /// The easiest way off a bean leaf at a stop, when it rides one.
    pub landed: Option<Landing>,
}

/// The way across a room to the part a link leaves from.
#[derive(Default)]
pub(super) struct Inside<'k> {
    pub on: Vec<(u64, &'k Kind)>,
    /// The ways on it that take a tool (a crawl, a pull), each with the
    /// ways that do as well in its place.
    pub by: Vec<Vec<super::hand::Way>>,
    pub needs: Vec<String>,
    pub guess: bool,
}

impl<'k> Seen<'k> {
    pub fn add(&mut self, metric: f32, by: Option<u64>, at: Segment, terrain: bool) {
        self.firm |= !terrain;
        if self.count == 0 || metric < self.least {
            self.at = at;
        }
        if self.count == 0 {
            (self.least, self.most) = (metric, metric);
        }
        self.count += 1;
        self.least = self.least.min(metric);
        self.most = self.most.max(metric);
        self.by.extend(by);
    }

    /// A ride's way off at `landing`, kept when it's the easiest yet.
    pub fn land(&mut self, landing: Option<Landing>) {
        let Some(l) = landing else { return };
        if self.landed.is_none_or(|k| l.off.easier(k.off)) {
            self.landed = Some(l);
        }
    }

    /// The obstacles on one edge it was seen on.
    pub fn cross(&mut self, on: impl IntoIterator<Item = (u64, &'k Kind)>) {
        let on: Vec<(u64, &Kind)> = on.into_iter().collect();
        self.ways.insert(on.iter().map(|(h, _)| *h).collect());
        self.on.extend(on);
    }

    /// The blocks on one sighting: none, and Link goes round every one.
    pub fn blocked_by(&mut self, blocks: impl IntoIterator<Item = u64>) {
        let mut none = true;
        for b in blocks {
            none = false;
            self.blocks.insert(b);
        }
        self.unblocked |= none;
    }

    /// The obstacles that stand on it: none of its blocks if it was seen
    /// once with none.
    fn stands(&self, h: u64) -> bool {
        !(self.unblocked && self.blocks.contains(&h))
    }

    /// The ways across that ask no more than another does, each past what
    /// [`stands`](Self::stands). A way past nothing counts only if every
    /// way is: an edge beside a thin door misses its footprint.
    fn least_ways(&self) -> Vec<BTreeSet<u64>> {
        let ways: BTreeSet<BTreeSet<u64>> = (self.ways.iter())
            .map(|w| w.iter().copied().filter(|&h| self.stands(h)).collect())
            .collect();
        let past: Vec<&BTreeSet<u64>> = ways.iter().filter(|w| !w.is_empty()).collect();
        if past.is_empty() {
            return ways.into_iter().collect();
        }
        (past.iter().copied())
            .filter(|w| !past.iter().any(|o| o != w && o.is_subset(w)))
            .cloned()
            .collect()
    }
}

/// The word a link going `via` is written with: a jump each of whose
/// sightings crossed a fake wall is a walk.
pub(super) fn word(via: rooms::Via, s: &Seen) -> &'static str {
    match via == rooms::Via::Jump && s.count > 0 && s.faked == s.count {
        true => rooms::Via::Walk.word(),
        false => via.word(),
    }
}

/// The ability word going `via` takes. A jump over a seam takes none:
/// see [`seam`]. One only the adult crosses, `grown`, takes his word.
pub(super) fn tool(via: rooms::Via, seam: bool, grown: bool) -> Option<&'static str> {
    match via {
        rooms::Via::Jump if seam => None,
        rooms::Via::Jump if grown => Some(JUMP_FAR),
        rooms::Via::Step if grown => Some(CLIMB_HIGH),
        _ => via.tool(),
    }
}

/// Whether only the adult crosses a sighting going `via`, `metric` high
/// or wide and falling `fall`: a step over the child's climb, a level gap
/// past his jump. A leap falls along the child's arc.
pub(super) fn grown(via: rooms::Via, metric: f32, fall: f32) -> bool {
    let l = limits();
    match via {
        rooms::Via::Step => metric > l.step_up(true),
        rooms::Via::Jump => fall == 0.0 && metric > l.level_jump(true),
        _ => false,
    }
}

/// Whether every sighting of `s` is one only the adult crosses.
fn all_grown(s: &Seen) -> bool {
    s.count > 0 && s.grown == s.count
}

/// Whether a gap is the seam the navmesh leaves under an obstacle (a
/// door, a shutter, a wall crack, a rock), which Link walks once the
/// obstacle lets him: one an obstacle stands on, over collision floor
/// level with it (`floored`). A gap with no floor under it is a pit,
/// whatever stands at its edge, and takes a jump.
pub(super) fn seam(obstructed: bool, floored: bool) -> bool {
    obstructed && floored
}

/// A link's needs, why and whether it's a guess, from what was seen
/// crossing from `from`.
pub(super) fn link(
    via: rooms::Via,
    (from, to): (u32, u32),
    s: &Seen,
    traced: &Traced,
) -> (String, String, bool) {
    let locks = &traced.locks;
    if let Some(p) = s.puzzle {
        return (p.needs.clone(), format!("confirmed: {}", p.why), p.guess);
    }
    let span = |unit: &str| {
        if (s.most - s.least).abs() < 0.05 {
            format!("{:.1} {unit}", s.least)
        } else {
            format!("{:.1} to {:.1} {unit}", s.least, s.most)
        }
    };
    let by = || {
        s.by.iter()
            .map(u64::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    };
    let blind = s.count > 0 && s.floorless == s.count;
    // A drop whose every sighting lands in deep water swims: only water
    // breaks a fall past the safe drop, and a short one into it swims too.
    let into_water = via == rooms::Via::Drop && s.count > 0 && s.wet == s.count;
    let mut why = match via {
        rooms::Via::Walk if blind => format!(
            "walk across a gap {} the navmesh leaves out, with no collision under it to read",
            span("m")
        ),
        rooms::Via::Walk => format!("walk, {} edges", s.count),
        rooms::Via::Sink => format!(
            "walk floor under deep water in the Iron Boots, {} edges",
            s.count
        ),
        rooms::Via::Drop if into_water => format!("drop {} into water", span("m")),
        rooms::Via::Drop => format!("drop {}", span("m")),
        rooms::Via::Step if all_grown(s) => format!(
            "step up {}: over the child's climb ({:.2} m)",
            span("m"),
            limits().step_up(true)
        ),
        rooms::Via::Step => format!("step up {}", span("m")),
        rooms::Via::Jump if all_grown(s) => format!(
            "level gap {}: past the child's running jump ({:.1} m), within the adult's ({:.1} m)",
            span("m"),
            limits().level_jump(true),
            limits().level_jump(false)
        ),
        rooms::Via::Jump if s.fall > 0.0 => format!(
            "gap {}, falling up to {:.1} m: within a running jump off the edge ({:.1} m for that fall)",
            span("m"),
            s.fall,
            limits().leap(s.fall)
        ),
        rooms::Via::Jump => format!(
            "level gap {}: within a running jump ({:.1} m)",
            span("m"),
            limits().level_jump(true)
        ),
        rooms::Via::Hover => format!(
            "level gap {}: past a running jump, within the Hover Boots' float ({:.1} m)",
            span("m"),
            limits().hover()
        ),
        rooms::Via::Hookshot | rooms::Via::Longshot => format!(
            "{} to target {} from {}, within its reach ({:.1} m)",
            via.word(),
            by(),
            span("m"),
            limits().hook(via == rooms::Via::Longshot)
        ),
        rooms::Via::Ride => match s.landed {
            Some(l) => format!(
                "the leaf (moving floor {}) slows to {} m/s at its stop near {:.1}, {:.1}, {:.1}; {}",
                by(),
                l.speed,
                l.stop[0],
                l.stop[1],
                l.stop[2],
                l.off.words()
            ),
            None => format!(
                "ride moving floor {} along its rail: a guess until a playtest",
                by()
            ),
        },
        _ if s.by.is_empty() => via.word().to_owned(),
        _ => format!("{} {}", via.word(), by()),
    };
    let mut guess = blind || (via == rooms::Via::Ride && s.landed.is_none());
    let mut needs: Vec<String> = vec![];
    let seam = seam(!s.on.is_empty(), s.floored);
    if via == rooms::Via::Jump && seam {
        let under: Vec<String> = (s.on.iter())
            .map(|(h, k)| format!("{} {h}", k.name))
            .collect();
        // Worded so the bypass audit cites no gate from it.
        let under = under.join(", ");
        write!(
            why,
            "; no jump: over the seam the navmesh leaves under {under}"
        )
        .unwrap();
    }
    let own = tool(via, seam, all_grown(s));
    needs.extend(own.map(str::to_owned));
    needs.extend(s.landed.and_then(|l| l.off.tool()).map(str::to_owned));
    needs.extend(
        into_water
            .then(|| rooms::Via::Swim.tool())
            .flatten()
            .map(str::to_owned),
    );
    // A building's door asks its key from outside. Any of its doors will do.
    if via == rooms::Via::Door {
        let keyed = |h: &u64| traced.outside.get(h) == Some(&from);
        let words: Vec<String> = match s.by.iter().all(keyed) {
            true => s.by.iter().filter_map(|&h| lockable::need(h)).collect(),
            false => vec![],
        };
        let open: Vec<String> = words.iter().filter(|w| *w != NEVER).cloned().collect();
        if !words.is_empty() {
            needs.push(match open.is_empty() {
                true => NEVER.to_owned(),
                false => any_of(&open),
            });
        }
    }
    // An obstacle's needs: its kind's, or the flags its locks wait on.
    let mut pay = |h: &u64, k: &Kind, across: &str, needs: &mut Vec<String>| {
        let flower = (traced.flowers.get(h)).is_some_and(|r| r.contains(&from));
        if flower && crate::damage::breaks::names(&k.needs, EXPLOSIVES) {
            let uses = match k.needs.contains(" and ") {
                true => format!("({}) or goron-bracelet", k.needs),
                false => format!("{} or goron-bracelet", k.needs),
            };
            write!(
                why,
                "; {} {h}{across}: {uses}, a bomb flower in reach",
                k.name
            )
            .unwrap();
            guess = true;
            needs.push(uses);
            return;
        }
        // A quest step that brings it never holds the way before: logic
        // keeps the state before. One that takes it away opens the way.
        let gate = traced.gates.get(h);
        if let Some(g) = gate.filter(|g| !g.negated) {
            write!(why, "; {} {h}{across} stands only once {}", k.name, g.word).unwrap();
            return;
        }
        let before = needs.len();
        if k.needs != ALWAYS {
            write!(why, "; {} {h}{across}: {}", k.name, k.needs).unwrap();
            guess |= k.guess;
            needs.push(k.needs.clone());
        } else {
            let what = format!("{} {h}{across} shut", k.name);
            wait_on(locks, *h, &what, (from, to), (&mut why, needs, &mut guess));
        }
        if let Some(g) = gate.filter(|_| needs.len() > before) {
            let paid = needs.split_off(before);
            let paid: Vec<&str> = paid.iter().map(String::as_str).collect();
            write!(why, ", or gone once {}", g.word).unwrap();
            needs.push(format!("({}) or {}", all_of(&paid), g.word));
        }
    };
    // Each edge is a way across: any one of them, past all it holds.
    let mut paid: HashMap<u64, Vec<String>> = HashMap::new();
    for (h, k) in s.on.iter().filter(|(h, _)| s.stands(**h)) {
        pay(h, k, "", paid.entry(*h).or_default());
    }
    let ways = s.least_ways();
    let all = |w: &BTreeSet<u64>| -> Vec<String> {
        (w.iter())
            .flat_map(|h| paid.get(h).into_iter().flatten().cloned())
            .collect()
    };
    match &ways[..] {
        [] => needs.extend((s.on.keys()).flat_map(|h| paid.get(h).into_iter().flatten().cloned())),
        [one] => needs.extend(all(one)),
        many => {
            let each: Vec<String> = (many.iter())
                .map(|w| all_of(&all(w).iter().map(String::as_str).collect::<Vec<_>>()))
                .collect();
            needs.push(any_of(&each));
        }
    }
    let inside = &s.inside;
    for (h, k) in inside.on.iter().filter(|(h, _)| !s.on.contains_key(h)) {
        pay(h, k, " on the way across the room", &mut needs);
    }
    // A bean plant grows once the child plants its soil.
    if via == rooms::Via::Ride {
        for (h, soil) in s.by.iter().filter_map(|h| Some((h, traced.plants.get(h)?))) {
            write!(why, "; bean plant {h} grows from soil {soil}").unwrap();
            needs.push(format!("{}{soil}", rooms::BEAN));
        }
    }
    // A moving floor waits on what starts it, as a shutter on what opens it.
    if via == rooms::Via::Ride {
        for h in &s.by {
            let what = format!("moving floor {h} still");
            wait_on(
                locks,
                *h,
                &what,
                (from, to),
                (&mut why, &mut needs, &mut guess),
            );
        }
    }
    let mut by = inside.by.clone();
    by.sort_unstable();
    by.dedup();
    // Any way the link's own tool goes is paid already, but for one only
    // the adult goes when the link isn't his.
    let paid = |w: &super::hand::Way| {
        w.0 == via && (Some(w.1) == own || ![CLIMB_HIGH, JUMP_FAR].contains(&w.1))
    };
    for either in by.into_iter().filter(|e| !e.iter().any(paid)) {
        let tools: Vec<String> = either.iter().map(|w| w.1.to_owned()).collect();
        let ways: Vec<String> = either
            .iter()
            .map(|w| super::hand::Crossing::by(w.0))
            .collect();
        write!(
            why,
            "; {} across the room: {}",
            ways.join(" or "),
            tools.join(" or ")
        )
        .unwrap();
        needs.push(any_of(&tools));
    }
    needs.extend(inside.needs.iter().cloned());
    guess |= inside.guess;
    // Terrain's heightmap stands in for floor the navmesh leaves out, and
    // one such link (the Deku Tree's scrub room) led out of bounds.
    if !s.firm {
        why += "; on terrain floor no live run has walked";
        guess = true;
    }
    let needs: Vec<&str> = needs.iter().map(String::as_str).collect();
    (all_of(&needs), why, guess)
}

/// The flags placement `h`'s locks wait on, crossing from room `from` to
/// `to`: each named in `why` after `what`, and added to `needs`.
fn wait_on(
    locks: &HashMap<u64, Vec<Lock>>,
    h: u64,
    what: &str,
    (from, to): (u32, u32),
    (why, needs, guess): (&mut String, &mut Vec<String>, &mut bool),
) {
    // A shutter may carry one flag in two locks: name it once.
    let mut flags: Vec<(u32, bool)> = (locks.get(&h).into_iter().flatten())
        .filter(|l| l.holds(from, to))
        .map(|l| (l.hash(), l.room.is_none()))
        .collect();
    flags.sort_unstable();
    flags.dedup_by_key(|f| f.0);
    for (flag, roomless) in flags {
        write!(why, "; {what} until flag #{flag:08x}").unwrap();
        *guess |= roomless;
        needs.push(format!("flag:#{flag:08x}"));
    }
}

/// `ways` as one rule: any of them, each kept once, `always` if one is.
fn any_of(ways: &[String]) -> String {
    let mut kept: Vec<&str> = vec![];
    for w in ways {
        if w == ALWAYS {
            return ALWAYS.to_owned();
        }
        if !kept.contains(&w.as_str()) {
            kept.push(w);
        }
    }
    match &kept[..] {
        [one] => (*one).to_owned(),
        many => (many.iter())
            .map(|w| format!("({w})"))
            .collect::<Vec<_>>()
            .join(" or "),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::derive::rooms::ride::Off;

    /// A jump is written a walk only when every sighting of it crossed a
    /// fake wall: one real gap among them keeps it a jump.
    #[test]
    fn a_jump_through_fake_walls_alone_is_written_a_walk() {
        let s = |count, faked| Seen {
            count,
            faked,
            ..Seen::default()
        };
        assert_eq!(word(rooms::Via::Jump, &s(2, 2)), "walk");
        assert_eq!(word(rooms::Via::Jump, &s(2, 1)), "jump");
        assert_eq!(word(rooms::Via::Jump, &s(0, 0)), "jump");
        assert_eq!(word(rooms::Via::Drop, &s(1, 1)), "drop");
    }

    /// A cracked wall takes the Goron Bracelet too from a room with a bomb
    /// flower in reach of it, and only from there.
    #[test]
    fn a_bomb_flower_on_the_near_side_blasts_a_crack() {
        let kind: Kind = toml::from_str(
            "hash = 1\nname = \"Fake Crack\"\nneeds = \"smash\"\nsets = \"opens\"\nwhy = \"fake\"",
        )
        .unwrap();
        let mut s = Seen::default();
        s.add(0.0, None, ([0.0; 3], [1.0, 0.0, 0.0]), false);
        s.on.insert(7, &kind);
        let traced = Traced {
            flowers: HashMap::from([(7, BTreeSet::from([1]))]),
            ..Traced::default()
        };
        let (near, why, guess) = link(rooms::Via::Walk, (1, 2), &s, &traced);
        assert_eq!(near, "smash or goron-bracelet");
        assert!(guess && why.contains("bomb flower"), "{why}");
        let (far, ..) = link(rooms::Via::Walk, (2, 1), &s, &traced);
        assert_eq!(far, "smash");
    }

    /// A rock a quest step takes away is paid for, or the step's word; one
    /// it brings never stands in the way before it (overworld reach spec,
    /// decision 13).
    #[test]
    fn a_quest_gated_obstacle_pays_its_step() {
        use super::super::quests::Gate;
        let kind: Kind = toml::from_str(
            "hash = 1\nname = \"Fake Rock\"\nneeds = \"smash\"\nsets = \"opens\"\nwhy = \"fake\"",
        )
        .unwrap();
        let mut s = Seen::default();
        s.add(0.0, None, ([0.0; 3], [1.0, 0.0, 0.0]), false);
        s.on.insert(7, &kind);
        let gated = |negated| Traced {
            gates: HashMap::from([(
                7,
                Gate {
                    word: "beat:fake-boss",
                    negated,
                },
            )]),
            ..Traced::default()
        };
        let (until, why, _) = link(rooms::Via::Walk, (1, 2), &s, &gated(true));
        assert_eq!(until, "(smash) or beat:fake-boss");
        assert!(why.contains("gone once beat:fake-boss"), "{why}");
        let (once, why, _) = link(rooms::Via::Walk, (1, 2), &s, &gated(false));
        assert_eq!(once, "always");
        assert!(why.contains("stands only once"), "{why}");
    }

    /// Two edges are two ways across: one past a hammer rock, one past a
    /// bomb rock, so explosives alone get across. A way past both rocks
    /// asks more than either, so it adds nothing.
    #[test]
    fn each_edge_is_its_own_way_across() {
        let rock = |uses: &str| -> Kind {
            toml::from_str(&format!(
                "hash = 1\nname = \"Fake Rock\"\nneeds = \"{uses}\"\nsets = \"opens\"\nwhy = \"fake\""
            ))
            .unwrap()
        };
        let (red, brown) = (rock("hammer"), rock("explosives or hammer"));
        let mut s = Seen::default();
        for way in [
            vec![(7, &red)],
            vec![(8, &brown)],
            vec![(7, &red), (8, &brown)],
        ] {
            s.add(0.0, None, ([0.0; 3], [1.0, 0.0, 0.0]), false);
            s.cross(way);
        }
        let (needs, why, _) = link(rooms::Via::Walk, (1, 2), &s, &Traced::default());
        assert_eq!(needs, "(hammer) or (explosives or hammer)");
        assert!(
            why.contains("Fake Rock 7") && why.contains("Fake Rock 8"),
            "{why}"
        );
        let mut one = Seen::default();
        one.add(0.0, None, ([0.0; 3], [1.0, 0.0, 0.0]), false);
        one.cross([(7, &red), (8, &brown)]);
        let (needs, ..) = link(rooms::Via::Walk, (1, 2), &one, &Traced::default());
        assert_eq!(needs, "(hammer) and (explosives or hammer)");
        // An edge beside a thin door misses its footprint: no way round it.
        let mut door = Seen::default();
        for way in [vec![], vec![(7, &red)]] {
            door.add(0.0, None, ([0.0; 3], [1.0, 0.0, 0.0]), false);
            door.cross(way);
        }
        let (needs, ..) = link(rooms::Via::Walk, (1, 2), &door, &Traced::default());
        assert_eq!(needs, "hammer");
    }

    /// A block on one sighting of a way stands on it only if every
    /// sighting meets a block: Link walks round one beside a clear way.
    #[test]
    fn a_block_beside_a_clear_way_asks_nothing() {
        let block: Kind = toml::from_str(
            "hash = 1\nname = \"Fake Block\"\nneeds = \"push\"\nsets = \"opens\"\nwhy = \"fake\"",
        )
        .unwrap();
        let mut s = Seen::default();
        s.add(0.0, None, ([0.0; 3], [1.0, 0.0, 0.0]), false);
        s.on.insert(7, &block);
        s.blocked_by([7]);
        let (needs, ..) = link(rooms::Via::Longshot, (1, 2), &s, &Traced::default());
        assert_eq!(needs, "(longshot) and (push)");
        s.add(0.0, None, ([0.0; 3], [1.0, 0.0, 1.0]), false);
        s.blocked_by([]);
        let (needs, why, _) = link(rooms::Via::Longshot, (1, 2), &s, &Traced::default());
        assert_eq!(needs, "longshot");
        assert!(!why.contains("Fake Block"), "{why}");
    }

    #[test]
    fn a_walk_seen_only_over_unknown_floor_is_a_guess() {
        let at = ([0.0; 3], [3.5, 0.0, 0.0]);
        let mut s = Seen::default();
        s.add(3.5, None, at, false);
        s.floorless = 1;
        let (_, why, guess) = link(rooms::Via::Walk, (1, 2), &s, &Traced::default());
        assert!(guess && why.contains("no collision"), "{why}");
        s.add(0.0, None, at, false);
        let (_, why, guess) = link(rooms::Via::Walk, (1, 2), &s, &Traced::default());
        assert!(!guess && why.starts_with("walk, 2 edges"), "{why}");
    }

    /// A drop into deep water, past the safe height or short of it, lands
    /// Link swimming. One way down onto dry floor takes no swim.
    #[test]
    fn a_drop_into_water_swims() {
        for height in [limits().drop() + 5.0, 1.0] {
            let mut s = Seen::default();
            s.add(height, None, ([0.0; 3], [0.0, -height, 0.0]), false);
            s.wet = 1;
            let (needs, why, _) = link(rooms::Via::Drop, (1, 2), &s, &Traced::default());
            assert_eq!(needs, "swim");
            assert!(why.ends_with("into water"), "{why}");
            s.add(1.0, None, ([0.0; 3], [0.0, -1.0, 0.0]), false);
            let (needs, ..) = link(rooms::Via::Drop, (1, 2), &s, &Traced::default());
            assert_eq!(needs, "always");
        }
    }

    /// A pool Link swims or hovers over on the way across the room takes
    /// either tool, and neither when the link's own way is one of them.
    #[test]
    fn a_way_across_the_room_takes_any_tool_that_crosses_it() {
        let mut s = Seen::default();
        s.add(0.0, None, ([0.0; 3], [1.0, 0.0, 0.0]), false);
        s.inside.by.push(vec![
            (rooms::Via::Hover, "hover-boots"),
            (rooms::Via::Swim, "swim"),
        ]);
        let (needs, why, _) = link(rooms::Via::Walk, (1, 2), &s, &Traced::default());
        assert_eq!(needs, "(hover-boots) or (swim)");
        assert!(why.contains("by hover or by swim across the room"), "{why}");
        let (needs, ..) = link(rooms::Via::Swim, (1, 2), &s, &Traced::default());
        assert_eq!(needs, "swim");
    }

    /// A shutter free by kind but locked by a flag, standing on the way
    /// across the room to where a link leaves, holds that link shut.
    #[test]
    fn a_locked_shutter_across_the_room_holds_the_link() {
        let kind: Kind = toml::from_str(
            "hash = 1\nname = \"Fake Shutter\"\nneeds = \"always\"\nsets = \"opens\"\nwhy = \"fake\"",
        )
        .unwrap();
        let lock = Lock {
            name: "FakeTemple_Switch".into(),
            setters: [9].into(),
            room: Some(1),
            ..Lock::default()
        };
        let mut s = Seen::default();
        s.add(0.0, None, ([0.0; 3], [1.0, 0.0, 0.0]), false);
        s.inside.on.push((7, &kind));
        let traced = Traced {
            locks: HashMap::from([(7, vec![lock.clone()])]),
            ..Traced::default()
        };
        let (needs, why, _) = link(rooms::Via::Walk, (1, 2), &s, &traced);
        assert_eq!(needs, format!("flag:#{:08x}", lock.hash()));
        assert!(
            why.contains("on the way across the room shut until flag"),
            "{why}"
        );
        let (needs, ..) = link(rooms::Via::Walk, (1, 2), &s, &Traced::default());
        assert_eq!(needs, "always");
    }

    /// A ride waits on the flags that start its moving floor, and stays a
    /// guess until a playtest.
    #[test]
    fn a_ride_waits_on_what_starts_its_moving_floor() {
        let lock = Lock {
            name: "FakeTemple_LiftDown".into(),
            setters: [9].into(),
            room: Some(1),
            ..Lock::default()
        };
        let mut s = Seen::default();
        s.add(5.0, Some(7), ([0.0; 3], [0.0, -5.0, 0.0]), false);
        let traced = Traced {
            locks: HashMap::from([(7, vec![lock.clone()])]),
            ..Traced::default()
        };
        let (needs, why, guess) = link(rooms::Via::Ride, (1, 2), &s, &traced);
        assert_eq!(needs, format!("flag:#{:08x}", lock.hash()));
        assert!(
            guess && why.contains("moving floor 7 still until flag"),
            "{why}"
        );
        let (free, ..) = link(rooms::Via::Ride, (1, 2), &s, &Traced::default());
        assert_eq!(free, "always");
    }

    /// A ride off a bean leaf at one of its stops is no guess: its why
    /// names the stop and the way off, and its needs the bean and the
    /// way's word. A lift, with no stops, stays a guess.
    #[test]
    fn a_ride_off_a_leaf_at_its_stop_is_no_guess() {
        let path = ([0.0; 3], [3.0, 0.0, 0.0]);
        let mut lift = Seen::default();
        lift.add(0.0, Some(7), path, false);
        let (_, why, guess) = link(rooms::Via::Ride, (1, 2), &lift, &Traced::default());
        assert!(guess && why.contains("a guess until a playtest"), "{why}");
        let landing = |off| Landing {
            face: 0,
            stop: [-91.8, 105.4, 44.8],
            speed: 0.1,
            leave: path.0,
            land: path.1,
            off,
        };
        let mut leaf = Seen::default();
        leaf.add(0.0, Some(7), path, false);
        leaf.land(Some(landing(Off::Hover(4.0))));
        leaf.land(Some(landing(Off::Jump(1.9))));
        leaf.land(Some(landing(Off::Hover(3.0))));
        let traced = Traced {
            plants: HashMap::from([(7, 8)]),
            ..Traced::default()
        };
        let (needs, why, guess) = link(rooms::Via::Ride, (1, 2), &leaf, &traced);
        assert!(!guess, "{why}");
        assert_eq!(needs, "(jump) and (bean:8)");
        assert!(
            why.starts_with(
                "the leaf (moving floor 7) slows to 0.1 m/s at its stop near -91.8, 105.4, 44.8; a level jump of 1.9 m"
            ),
            "{why}"
        );
    }

    #[test]
    fn a_link_seen_only_on_terrain_is_a_guess() {
        let at = ([0.0; 3], [1.0, 0.0, 0.0]);
        let mut s = Seen::default();
        s.add(1.0, None, at, true);
        let (_, why, guess) = link(rooms::Via::Jump, (1, 2), &s, &Traced::default());
        assert!(guess && why.contains("terrain"), "{why}");
        s.add(1.2, None, at, false);
        let (_, why, guess) = link(rooms::Via::Jump, (1, 2), &s, &Traced::default());
        assert!(!guess && !why.contains("terrain"), "{why}");
    }

    /// A gap with a door on it, over floor the navmesh leaves out, is the
    /// seam under the door: no jump word. A bare gap is a jump, and asks
    /// for one, and so does one with a door on it over a pit.
    /// A step past the child's climb, or a level gap past his jump, is
    /// the adult's only when every sighting of it is: one the child also
    /// crosses keeps the plain word.
    #[test]
    fn a_way_only_the_adult_crosses_takes_his_word() {
        let l = limits();
        let (climb, jump) = (l.step_up(true), l.level_jump(true));
        assert!(grown(rooms::Via::Step, climb + 0.1, 0.0));
        assert!(!grown(rooms::Via::Step, climb, 0.0));
        assert!(grown(rooms::Via::Jump, jump + 0.1, 0.0));
        assert!(
            !grown(rooms::Via::Jump, jump + 0.1, 1.0),
            "a leap is the child's arc"
        );
        assert!(!grown(rooms::Via::Drop, 9.0, 0.0));
        let at = ([0.0; 3], [1.0, 0.0, 0.0]);
        for (via, high, word) in [
            (rooms::Via::Step, climb + 0.1, CLIMB_HIGH),
            (rooms::Via::Jump, jump + 0.1, JUMP_FAR),
        ] {
            let mut s = Seen::default();
            s.add(high, None, at, false);
            s.grown = 1;
            let (needs, why, _) = link(via, (1, 2), &s, &Traced::default());
            assert_eq!(needs, word);
            assert!(why.contains("the child's"), "{why}");
            s.add(0.5, None, at, false);
            let (needs, ..) = link(via, (1, 2), &s, &Traced::default());
            assert!(!needs.contains(word), "{needs}");
        }
    }

    /// A way across the room only the adult goes is paid by a link of his
    /// own, not by the same way the child takes.
    #[test]
    fn the_adults_way_across_the_room_is_paid_only_by_his_link() {
        let mut s = Seen::default();
        s.add(0.5, None, ([0.0; 3], [1.0, 0.0, 0.0]), false);
        s.inside.by.push(vec![(rooms::Via::Step, CLIMB_HIGH)]);
        let (needs, ..) = link(rooms::Via::Step, (1, 2), &s, &Traced::default());
        assert_eq!(needs, CLIMB_HIGH);
        s.grown = 1;
        let (needs, ..) = link(rooms::Via::Step, (1, 2), &s, &Traced::default());
        assert_eq!(needs, CLIMB_HIGH);
    }

    #[test]
    fn a_floored_gap_a_door_stands_on_takes_no_jump() {
        let door: Kind = toml::from_str(
            "hash = 1\nname = \"Fake Door\"\nneeds = \"always\"\nsets = \"opens\"\nwhy = \"fake\"",
        )
        .unwrap();
        let mut s = Seen::default();
        s.add(1.0, None, ([0.0; 3], [1.0, 0.0, 0.0]), false);
        let (needs, ..) = link(rooms::Via::Jump, (1, 2), &s, &Traced::default());
        assert_eq!(needs, "jump");
        s.on.insert(7, &door);
        let (needs, ..) = link(rooms::Via::Jump, (1, 2), &s, &Traced::default());
        assert_eq!(needs, "jump");
        s.floored = true;
        let (needs, why, _) = link(rooms::Via::Jump, (1, 2), &s, &Traced::default());
        assert!(!needs.contains("jump"), "{needs}");
        assert!(
            why.contains("no jump: over the seam the navmesh leaves under Fake Door 7"),
            "{why}"
        );
    }
}
