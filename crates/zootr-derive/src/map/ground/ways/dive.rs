//! Down to the bed of deep water and back up: Link dives as deep as his
//! scale takes him and floats up again, or sinks in the Iron Boots and walks
//! there.

use zootr_game::known::MapName;
use zootr_game::world::exits;
use zootr_logic::rules::rooms::spot;

use super::*;
use crate::derive::rooms::exit_markers;
use crate::nav::Level as MapLevel;

/// How far off its depth the navmesh's sheet over swum water may lie, in m.
/// It's as deep as a child floats, on an adult's map too.
const SHEET_OFF: f32 = 0.5;

/// How far from a ledge's edge the bed at its foot may be, in m, from the
/// middle of a piece of it.
const FOOT: f32 = 1.5;

/// A face of a bed, under one he swims on.
#[derive(Clone, Copy, Debug)]
pub struct Bed {
    pub face: usize,
    /// The face he swims on over it.
    pub over: usize,
    /// Its middle, and the spot over that on the surface.
    pub at: [f32; 3],
    pub top: [f32; 3],
    /// How deep it is, in m.
    pub deep: f32,
}

impl Ground {
    /// The faces of `graph` among `bottoms` with one he swims on over them.
    pub fn beds(&self, graph: &Graph, bottoms: &[bool], state: &impl State) -> Vec<Bed> {
        let sheet = float(true);
        (0..bottoms.len())
            .filter(|f| bottoms[*f])
            .filter_map(|face| {
                let at @ [x, y, z] = graph.centers[face];
                let deep = self.over(at, state).first()?.deep;
                let swum = y + deep - sheet;
                let (over, top) = (graph.faces_over(x, z).filter(|g| !bottoms[*g]))
                    .filter_map(|g| Some((g, graph.mesh.height_on(g, x, z)?)))
                    .filter(|(_, h)| (h - swum).abs() <= SHEET_OFF)
                    .min_by(|a, b| (a.1 - swum).abs().total_cmp(&(b.1 - swum).abs()))?;
                let top = [x, top, z];
                Some(Bed {
                    face,
                    over,
                    at,
                    top,
                    deep,
                })
            })
            .collect()
    }

    /// Whether each of `places` is its bed: each exit it has stands on one,
    /// too deep for the scale he swims with.
    pub fn sunk(
        &self,
        romfs: &Romfs,
        map: &MapName,
        level: &MapLevel,
        places: &[Place],
        state: &impl State,
    ) -> Result<Vec<bool>> {
        let placed: Vec<_> = level.placed.iter().collect();
        let deep: HashMap<u32, bool> = (exits(romfs)?.iter())
            .filter(|e| e.from == *map)
            .filter_map(|e| {
                let at = exit_markers(&placed, e.name.as_deref()?).first()?.pose.at;
                let over = self.over(at, state);
                let deep = over
                    .iter()
                    .any(|w| w.deep > limits().dive.bronze_scale.value);
                Some((spot(&e.to, &e.to_start), deep))
            })
            .collect();
        let on_bed = |e: &u32| deep.get(e).copied().unwrap_or(false);
        Ok((places.iter())
            .map(|p| !p.exits.is_empty() && p.exits.iter().all(on_bed))
            .collect())
    }
}

/// Gives a face he swims on that's in no place that of the bed under it.
pub fn surfaces(beds: &[Bed], of: &mut [Option<usize>]) {
    for b in beds {
        of[b.over] = of[b.over].or(of[b.face]);
    }
}

/// What gets him `deep` m down: the scale that dives that far. None past the
/// best one's.
fn dives(deep: f32) -> Option<Ask> {
    let dive = &limits().dive;
    [
        (&dive.bronze_scale, Ask::Swim),
        (&dive.silver_scale, Ask::Silver),
        (&dive.gold_scale, Ask::Gold),
    ]
    .into_iter()
    .find(|(most, _)| deep <= most.value)
    .map(|(_, ask)| ask)
}

/// The steps down to `beds` from the surface and back up.
pub fn dived(beds: &[Bed]) -> Vec<Step> {
    let step = |from: (usize, [f32; 3]), to: (usize, [f32; 3]), via, ask| Step {
        crossing: Crossing {
            from: from.0,
            to: to.0,
            leave: from.1,
            land: to.1,
            via,
            by: None,
        },
        asks: vec![ask],
        far: 0.0,
    };
    (beds.iter())
        .flat_map(|b| {
            let (bed, top) = ((b.face, b.at), (b.over, b.top));
            [
                dives(b.deep).map(|ask| step(top, bed, Via::Dive, ask)),
                Some(step(top, bed, Via::Sink, Ask::Bed)),
                Some(step(bed, top, Via::Swim, Ask::Swim)),
            ]
        })
        .flatten()
        .collect()
}

/// The steps among `steps` from land into water he'd swim, taken in the Iron
/// Boots: down to the bed under where he lands, no further than [`ROUND`] off.
pub fn sinks(steps: &[Step], beds: &[Bed]) -> Vec<Step> {
    let mut under: HashMap<usize, Vec<&Bed>> = HashMap::new();
    beds.iter()
        .for_each(|b| under.entry(b.over).or_default().push(b));
    let wet: BTreeSet<usize> = beds.iter().flat_map(|b| [b.face, b.over]).collect();
    (steps.iter().filter(|s| s.asks.contains(&Ask::Swim)))
        .filter(|s| !wet.contains(&s.crossing.from))
        .filter_map(|s| Some((s, under.get(&s.crossing.to)?)))
        .filter_map(|(s, beds)| {
            let off = |b: &Bed| flat(b.at, s.crossing.land);
            let bed = (beds.iter())
                .filter(|b| off(b) <= ROUND)
                .min_by(|a, b| off(a).total_cmp(&off(b)))?;
            let asks = s.asks.iter().copied().filter(|a| *a != Ask::Swim);
            Some(Step {
                crossing: Crossing {
                    to: bed.face,
                    land: bed.at,
                    ..s.crossing
                },
                asks: asks.chain([Ask::Bed]).collect(),
                far: s.far,
            })
        })
        .collect()
}

/// The steps among `steps` that swim out of the water onto land, taken in the
/// Iron Boots: off a bed by where he leaves it, onto what's no more than `up`
/// over it.
pub fn rises(steps: &[Step], beds: &[Bed], up: f32) -> Vec<Step> {
    let wet: BTreeSet<usize> = beds.iter().flat_map(|b| [b.face, b.over]).collect();
    let swum: BTreeSet<usize> = beds.iter().map(|b| b.over).collect();
    (steps.iter().filter(|s| s.asks.contains(&Ask::Swim)))
        .filter(|s| swum.contains(&s.crossing.from) && !wet.contains(&s.crossing.to))
        .filter_map(|s| {
            let land = s.crossing.land;
            let off = |b: &Bed| flat(b.at, land);
            let bed = (beds.iter())
                .filter(|b| off(b) <= FOOT && land[1] - b.at[1] <= up)
                .min_by(|a, b| off(a).total_cmp(&off(b)))?;
            let asks = s.asks.iter().copied().filter(|a| *a != Ask::Swim);
            Some(Step {
                crossing: Crossing {
                    from: bed.face,
                    leave: bed.at,
                    ..s.crossing
                },
                asks: asks.chain([Ask::Bed]).collect(),
                far: s.far,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::asks::tests::over;
    use super::super::tests::zone;
    use super::*;
    use zootr_seed::map::shown::Shown;

    fn bed(deep: f32) -> Bed {
        Bed {
            face: 2,
            over: 1,
            at: [1.0, -deep, 0.0],
            top: [1.0, -0.8, 0.0],
            deep,
        }
    }

    /// Each scale dives its own depth, the boots any, and he floats up from
    /// all of them.
    #[test]
    fn a_dive_asks_for_the_scale_that_gets_that_deep() {
        let down = |deep: f32| {
            let steps = dived(&[bed(deep)]);
            let (up, down): (Vec<_>, Vec<_>) = steps.iter().partition(|s| s.crossing.from == 2);
            assert_eq!(up.len(), 1);
            assert_eq!(up[0].asks, [Ask::Swim]);
            down.iter().map(|s| s.asks[0]).collect::<Vec<_>>()
        };
        assert_eq!(down(3.0), [Ask::Swim, Ask::Bed]);
        assert_eq!(down(5.7), [Ask::Silver, Ask::Bed]);
        assert_eq!(down(9.1), [Ask::Gold, Ask::Bed]);
        assert_eq!(down(9.5), [Ask::Bed]);
    }

    /// In the boots he goes under where he'd have swum: from land, onto the
    /// bed right there.
    #[test]
    fn he_walks_in_with_the_boots_on() {
        let enter = |from: usize, far: f32| Step {
            crossing: over(from, 1, Via::Walk, far, 0.0),
            asks: vec![Ask::Swim],
            far: 0.0,
        };
        let got = sinks(&[enter(0, 1.0)], &[bed(5.7)]);
        assert_eq!(got.len(), 1);
        assert_eq!((got[0].crossing.to, &got[0].asks[..]), (2, &[Ask::Bed][..]));
        assert!(sinks(&[enter(0, 9.0)], &[bed(5.7)]).is_empty());
        assert!(sinks(&[enter(2, 1.0)], &[bed(5.7)]).is_empty());
    }

    /// The water over a zone on the bed is the zone's, unless another has it.
    #[test]
    fn the_surface_over_a_bed_is_its_zones() {
        let mut of = [Some(0), None, Some(4)];
        surfaces(&[bed(5.7)], &mut of);
        assert_eq!(of, [Some(0), Some(4), Some(4)]);
        of[1] = Some(0);
        surfaces(&[bed(5.7)], &mut of);
        assert_eq!(of[1], Some(0));
    }

    /// The maintainer walks out of the Deku Tree's pool under the web in the
    /// Iron Boots with no scale: up a bank too steep for him on dry land, and
    /// off its bed onto the ledges round it.
    #[test]
    fn he_walks_out_of_a_deep_pool_in_the_boots() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let deku = zootr_game::known::map::INSIDE_THE_DEKU_TREE;
        let ground = Ground::of(&romfs, deku, None).unwrap();
        let places = [
            zone([-3.2, -4.0, 3.2, 3.0], 79.5),
            zone([-7.0, -2.0, -3.2, 4.0], 82.3),
            zone([4.0, -4.0, 7.0, 3.0], 82.1),
        ];
        let search = Search {
            book: &Book::load().unwrap(),
            places: &places,
            jumps: 1.0,
            stop: &AtomicBool::new(false),
        };
        let ways = ground
            .ways(&romfs, deku, &search, &Shown::new_file(true))
            .unwrap();
        let out = ways.iter().find(|w| (w.from, w.to) == (0, 1)).unwrap();
        assert_eq!(out.needs, "swim or iron-boots");
    }
}
