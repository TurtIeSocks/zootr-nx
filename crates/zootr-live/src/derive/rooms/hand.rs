//! Checks taken by hand (room reach spec, rule 14): from the room's floor
//! within the holder's measured reach, in any part, paying what stands on
//! the way from the room's main part to that floor.

use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap, HashMap};

use crate::checks::ItemCheck;
use crate::derive::ALWAYS;
use crate::nav::graph::{Graph, Snap};
use crate::nav::limits::{Holder, limits};
use crate::rules::kinds::Kind;
use crate::rules::rooms::{self, SpotLink};

/// Whether `holder` is a chest, big or small.
pub(super) fn is_chest(holder: &str) -> bool {
    holder.contains("TBox")
}

/// The kind of holder `check` is, for its hand reach: `None` for one no
/// reach is kept for (a scrub, a person, an item on the floor).
pub(super) fn holder(check: &ItemCheck) -> Option<Holder> {
    if is_chest(&check.holder) {
        Some(Holder::SmallChest)
    } else if crate::pickups::POTS.holds(check) {
        Some(Holder::Pot)
    } else {
        None
    }
}

/// An arc from one part of a room to another: the obstacles on it,
/// how Link goes (a crawl is a child's), and the confirmed link it is.
pub(super) struct Crossing<'k> {
    pub from: usize,
    pub to: usize,
    pub on: Vec<(u64, &'k Kind)>,
    pub via: rooms::Via,
    pub puzzle: Option<&'k SpotLink>,
    /// Over floor the navmesh leaves out (a blind gap): a guess.
    pub blind: bool,
    /// A jump over collision floor level with it: see [`super::seen::seam`].
    pub floored: bool,
    /// Only the adult crosses it: see [`super::seen::grown`].
    pub grown: bool,
}

/// A way across: how Link goes and the ability word that takes.
pub(super) type Way = (rooms::Via, &'static str);

impl Crossing<'_> {
    /// The ability word its way takes, when no confirmed link says what
    /// it needs instead.
    pub fn tool(&self) -> Option<&'static str> {
        let seam = super::seen::seam(!self.on.is_empty(), self.floored);
        let tool = super::seen::tool(self.via, seam, self.grown);
        self.puzzle.is_none().then_some(tool).flatten()
    }

    /// How the why says its way: "through a crawl", "by hookshot".
    pub fn by(via: rooms::Via) -> String {
        match via {
            rooms::Via::Crawl => "through a crawl".to_owned(),
            _ => format!("by {}", via.word()),
        }
    }

    /// What it costs: each obstacle, a tool as one more, and a confirmed
    /// link that needs something.
    pub fn cost(&self) -> usize {
        self.cost_past(&BTreeSet::new())
    }

    /// [`Crossing::cost`] on a way that has paid the obstacles `paid`
    /// already: each counts once, however many crossings it stands on.
    fn cost_past(&self, paid: &BTreeSet<u64>) -> usize {
        let fresh: BTreeSet<u64> = (self.on.iter().map(|(h, _)| *h))
            .filter(|h| !paid.contains(h))
            .collect();
        let puzzle = self.puzzle.is_some_and(|p| !super::confirmed::free(p));
        fresh.len() + usize::from(self.tool().is_some()) + usize::from(puzzle)
    }

    /// `paid` with this crossing's obstacles.
    fn paying(&self, paid: &BTreeSet<u64>) -> BTreeSet<u64> {
        paid.iter()
            .copied()
            .chain(self.on.iter().map(|(h, _)| *h))
            .collect()
    }
}

/// What `way` costs: each obstacle once, however many of its crossings it
/// stands on (a wall crack a walk passes over several parts).
pub(super) fn cost(way: &[&Crossing]) -> usize {
    let mut paid = BTreeSet::new();
    (way.iter())
        .map(|c| {
            let n = c.cost_past(&paid);
            paid = c.paying(&paid);
            n
        })
        .sum()
}

/// A tool crossing's ways across among `crossings`: its own and each other
/// tool crossing's between the same two parts at its cost past the same
/// obstacles. A pool swum or hovered over takes either tool.
pub(super) fn ways_across<'a, 'k>(
    crossings: &'a [Crossing<'k>],
) -> impl Fn(&Crossing) -> Vec<Way> + 'a {
    let mut between: HashMap<(usize, usize), Vec<&'a Crossing<'k>>> = HashMap::new();
    for c in crossings.iter().filter(|c| c.tool().is_some()) {
        between.entry((c.from, c.to)).or_default().push(c);
    }
    let hashes = |c: &Crossing| c.on.iter().map(|(h, _)| *h).collect::<Vec<_>>();
    move |c: &Crossing| {
        let mut vias: Vec<Way> = (between.get(&(c.from, c.to)).into_iter().flatten())
            .filter(|o| o.cost() == c.cost() && hashes(o) == hashes(c))
            .map(|o| (o.via, o.tool()))
            .chain([(c.via, c.tool())])
            .filter_map(|(v, t)| Some((v, t?)))
            .collect();
        vias.sort_unstable();
        vias.dedup();
        vias
    }
}

/// The cheapest way by `crossings` from a part `main` holds to part `to`,
/// as the crossings taken in order: none when `to` is main, `None` when
/// no way gets there.
pub(super) fn way<'a, 'k>(
    crossings: &'a [Crossing<'k>],
    main: impl Fn(usize) -> bool,
    to: usize,
) -> Option<Vec<&'a Crossing<'k>>> {
    if main(to) {
        return Some(vec![]);
    }
    let mut best: HashMap<usize, (usize, Option<usize>)> = HashMap::new();
    // The obstacles each part's best way has paid.
    let mut paid: HashMap<usize, BTreeSet<u64>> = HashMap::new();
    let mut heap = BinaryHeap::new();
    for c in crossings.iter().filter(|c| main(c.from)) {
        best.entry(c.from).or_insert((0, None));
        heap.push(Reverse((0, c.from)));
    }
    while let Some(Reverse((cost, part))) = heap.pop() {
        if best.get(&part).is_some_and(|(b, _)| *b < cost) {
            continue;
        }
        if part == to {
            break;
        }
        let before = paid.get(&part).cloned().unwrap_or_default();
        for (i, c) in crossings.iter().enumerate().filter(|(_, c)| c.from == part) {
            let next = cost + c.cost_past(&before);
            if best.get(&c.to).is_none_or(|(b, _)| next < *b) && !main(c.to) {
                best.insert(c.to, (next, Some(i)));
                paid.insert(c.to, c.paying(&before));
                heap.push(Reverse((next, c.to)));
            }
        }
    }
    let mut taken = vec![];
    let mut part = to;
    while let (_, Some(i)) = *best.get(&part)? {
        taken.push(&crossings[i]);
        part = crossings[i].from;
    }
    taken.reverse();
    Some(taken)
}

/// "NAME HASH in front: USES" for each of `blocking`.
pub(super) fn in_front(blocking: &[(u64, &Kind)]) -> String {
    (blocking.iter())
        .map(|(h, k)| format!("{} {h} in front: {}", k.name, k.needs))
        .collect::<Vec<_>>()
        .join("; ")
}

/// What a map's checks are taken from: its graph, each face's room and
/// part, and the arcs between parts of a room.
pub(super) struct TakenBy<'a, 'g, 'k> {
    pub graph: &'a Graph<'g>,
    pub room: &'a [Option<u32>],
    pub part: &'a [usize],
    pub crossings: &'a [Crossing<'k>],
}

impl<'k> TakenBy<'_, '_, 'k> {
    /// A check of holder `kind` in room `r` at `at`, taken by hand (rule
    /// 14): from its room's floor within the holder's reach, the main
    /// part's first. Its obstacles (those in front of it, and on the way
    /// from the main part to that floor), why, and whether it's a guess;
    /// the why alone when no floor of its room is in reach.
    pub fn hand(
        &self,
        kind: Holder,
        r: u32,
        at: [f32; 3],
        main: &dyn Fn(usize) -> bool,
        on: &dyn Fn([f32; 3], [f32; 3]) -> Vec<(u64, &'k Kind)>,
    ) -> Result<Taken<'k>, String> {
        let word = kind.word();
        // Derive measures the child (Floor::of).
        let Some(reach) = limits().hand(true, kind) else {
            return Ok(Taken::guess(format!("no hand reach measured for a {word}")));
        };
        let graph = self.graph;
        let own = |f: usize| self.room[f] == Some(r) && !graph.deep(graph.centers[f]);
        let flat = |p: [f32; 3]| (p[0] - at[0]).hypot(p[2] - at[2]);
        let within = |keep: &dyn Fn(usize) -> bool| {
            graph
                .nearest_floor(at, reach, keep)
                .filter(|n| flat(n.at) <= reach)
        };
        let in_main = within(&|f| own(f) && main(self.part[f]));
        let Some(n) = in_main.or_else(|| within(&own)) else {
            return Err(format!(
                "no floor of its room within a {word}'s reach ({reach} m)"
            ));
        };
        let off = flat(n.at);
        let why = format!("{off:.1} m from its room's floor, within a {word}'s reach ({reach} m)");
        Ok(self.on_floor(n, why, at, main, on))
    }

    /// A check in room `r` at `at` standing in a part `main` doesn't hold
    /// (on the floor within a walk's reach): taken from there, paying what
    /// closes that part off. `None` in a main part, or off any floor.
    pub fn stands(
        &self,
        r: u32,
        at: [f32; 3],
        main: &dyn Fn(usize) -> bool,
        on: &dyn Fn([f32; 3], [f32; 3]) -> Vec<(u64, &'k Kind)>,
    ) -> Option<Taken<'k>> {
        let graph = self.graph;
        let own = |f: usize| self.room[f] == Some(r) && !graph.deep(graph.centers[f]);
        let n = super::reach::floor_near(graph, at, super::reach::LOOSE_GRAB, own)?;
        let why = "it stands in a part of its room closed off".to_owned();
        (!main(self.part[n.face])).then(|| self.on_floor(n, why, at, main, on))
    }

    /// A check taken neither by hand nor from a part closed off: what
    /// stands between it and the face `nearest` of its room's main part.
    pub fn straight(
        &self,
        nearest: Option<usize>,
        at: [f32; 3],
        on: &dyn Fn([f32; 3], [f32; 3]) -> Vec<(u64, &'k Kind)>,
    ) -> Taken<'k> {
        let blocking = (nearest.map(|f| on(at, self.graph.centers[f]))).unwrap_or_default();
        let why = match &blocking[..] {
            [] => "in reach from its room".to_owned(),
            _ => in_front(&blocking),
        };
        Taken {
            guess: blocking.iter().any(|(_, k)| k.guess),
            on: blocking,
            needs: vec![],
            why,
        }
    }

    /// Taken from the floor `n`: what stands between it and `at`, and on
    /// the way from the main part to `n`'s, after `why`.
    fn on_floor(
        &self,
        n: Snap,
        mut why: String,
        at: [f32; 3],
        main: &dyn Fn(usize) -> bool,
        on: &dyn Fn([f32; 3], [f32; 3]) -> Vec<(u64, &'k Kind)>,
    ) -> Taken<'k> {
        let mut blocking = on(at, n.at);
        let Some(way) = way(self.crossings, main, self.part[n.face]) else {
            why.push_str(", but no way there from where Link enters the room");
            return Taken {
                on: blocking,
                needs: vec![],
                why,
                guess: true,
            };
        };
        let (mut needs, mut guess, mut puzzles) = (vec![], false, vec![]);
        let (mut vias, mut blind) = (vec![], false);
        for c in way {
            blocking.extend(c.on.iter().filter(|(_, k)| k.needs != ALWAYS).cloned());
            vias.extend(c.tool().map(|t| (c.via, t)));
            blind |= c.blind;
            if let Some(p) = c.puzzle {
                needs.push(p.needs.clone());
                guess |= p.guess;
                puzzles.push(format!("confirmed: {}", p.why));
            }
        }
        blocking.sort_by_key(|(h, _)| *h);
        blocking.dedup_by_key(|(h, _)| *h);
        if !blocking.is_empty() {
            why = format!("{why}; {}", in_front(&blocking));
        }
        vias.sort_unstable();
        vias.dedup();
        for (via, tool) in vias {
            why = format!("{why}; {}: {tool}", Crossing::by(via));
            needs.push(tool.to_owned());
        }
        if blind {
            why.push_str("; across a gap the navmesh leaves out, with no collision to read");
        }
        for p in puzzles {
            why = format!("{why}; {p}");
        }
        Taken {
            guess: guess || blind || blocking.iter().any(|(_, k)| k.guess),
            on: blocking,
            needs,
            why,
        }
    }
}

/// How a check is taken: the obstacles on the way, what else the way
/// needs (a crawl's age, a pull's hookshot, confirmed links'), why, and
/// whether it's a guess.
pub(super) struct Taken<'k> {
    pub on: Vec<(u64, &'k Kind)>,
    pub needs: Vec<String>,
    pub why: String,
    pub guess: bool,
}

impl Taken<'_> {
    pub(super) fn guess(why: String) -> Self {
        Taken {
            on: vec![],
            needs: vec![],
            why,
            guess: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn web() -> Kind {
        let kind =
            "hash = 1\nname = \"Fake Web\"\nneeds = \"fire\"\nsets = \"opens\"\nwhy = \"fake\"";
        toml::from_str(kind).unwrap()
    }

    #[test]
    fn the_way_to_a_part_takes_the_fewest_obstacles() {
        let web = web();
        let cross = |from, to, n: usize| Crossing {
            from,
            to,
            on: (0..n).map(|i| (i as u64, &web)).collect(),
            via: rooms::Via::Walk,
            puzzle: None,
            blind: false,
            floored: false,
            grown: false,
        };
        // Main is part 1. Part 3 is behind one web by way of part 2, or two
        // webs straight.
        let crossings = [cross(1, 3, 2), cross(1, 2, 0), cross(2, 3, 1)];
        let main = |p| p == 1;
        let way = way(&crossings, main, 3).unwrap();
        assert_eq!(
            way.iter().map(|c| (c.from, c.to)).collect::<Vec<_>>(),
            [(1, 2), (2, 3)]
        );
        assert!(super::way(&crossings, main, 1).unwrap().is_empty());
        assert!(super::way(&crossings, main, 9).is_none());
    }

    /// A web a way crosses over several parts is paid once: three walks
    /// past web 7 cost less than a longshot pull past web 8.
    #[test]
    fn an_obstacle_on_several_crossings_of_a_way_is_paid_once() {
        let web = web();
        let cross = |from, to, h: u64, via| Crossing {
            from,
            to,
            on: vec![(h, &web)],
            via,
            puzzle: None,
            blind: false,
            floored: false,
            grown: false,
        };
        use rooms::Via::{Longshot, Walk};
        let crossings = [
            cross(1, 2, 7, Walk),
            cross(2, 3, 7, Walk),
            cross(3, 4, 7, Walk),
            cross(1, 4, 8, Longshot),
        ];
        let way = way(&crossings, |p| p == 1, 4).unwrap();
        assert_eq!(
            way.iter().map(|c| (c.from, c.to)).collect::<Vec<_>>(),
            [(1, 2), (2, 3), (3, 4)]
        );
        assert_eq!(cost(&way), 1);
    }

    #[test]
    fn a_crossing_goes_any_way_that_crosses_alike() {
        let web = web();
        let cross = |to, via, n: usize| Crossing {
            from: 1,
            to,
            on: (0..n).map(|i| (i as u64, &web)).collect(),
            via,
            puzzle: None,
            blind: false,
            floored: false,
            grown: false,
        };
        use rooms::Via::{Hover, Jump, Swim};
        // Part 1 to 2 by hover or swim; a jump past a web costs more; a
        // swim to part 3 goes elsewhere.
        let crossings = [
            cross(2, Hover, 0),
            cross(2, Swim, 0),
            cross(2, Jump, 1),
            cross(3, Swim, 0),
        ];
        let ways = ways_across(&crossings);
        assert_eq!(
            ways(&crossings[0]),
            [(Hover, "hover-boots"), (Swim, "swim")]
        );
        assert_eq!(ways(&crossings[2]), [(Jump, "jump")]);
        assert_eq!(ways(&crossings[3]), [(Swim, "swim")]);
    }

    #[test]
    fn a_check_standing_in_a_part_closed_off_pays_what_closes_it() {
        use crate::nav::fixture::{mesh, quad};
        let web = web();
        let m = mesh(&[
            quad(0.0, 0.0, 4.0, 4.0, 0.0),
            quad(10.0, 0.0, 14.0, 4.0, 0.0),
        ]);
        let graph = Graph::build(&m, &[], crate::nav::graph::step_up(true));
        // Main is part 1, the left quad; the right one, part 3, is behind
        // the web.
        let part: Vec<usize> = (graph.centers.iter())
            .map(|c| if c[0] < 5.0 { 1 } else { 3 })
            .collect();
        let room = vec![Some(0); part.len()];
        let crossings = [Crossing {
            from: 1,
            to: 3,
            on: vec![(7, &web)],
            via: rooms::Via::Walk,
            puzzle: None,
            blind: false,
            floored: false,
            grown: false,
        }];
        let by = TakenBy {
            graph: &graph,
            room: &room,
            part: &part,
            crossings: &crossings,
        };
        let main = |p: usize| p == 1;
        let none = |_: [f32; 3], _: [f32; 3]| vec![];
        let behind = by.stands(0, [12.0, 0.0, 2.0], &main, &none).unwrap();
        assert_eq!(behind.on.iter().map(|(h, _)| *h).collect::<Vec<_>>(), [7]);
        assert!(by.stands(0, [2.0, 0.0, 2.0], &main, &none).is_none());
        assert!(by.stands(0, [12.0, 5.0, 2.0], &main, &none).is_none());
    }
}
