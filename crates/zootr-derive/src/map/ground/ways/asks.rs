//! What a crossing asks of Link: what gets him over a gap, up a ledge and
//! out of the water.

use zootr_logic::rules::rooms::Via;

use super::*;

/// A gap no wider than this, in m, is none: he walks over.
const SEAM: f32 = 0.2;
/// A ledge no further than this past where he stands, in m, he pulls
/// himself up: he falls about as far out from it.
const PULL: f32 = 0.6;

/// What a way asks of Link.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    Swim,
    Crawl,
    Jump,
    /// An obstacle out of the way, by its place in the list.
    Clear(usize),
    /// An invisible wall out of the way, which goes with that obstacle.
    Wall(usize),
    Hover,
    /// A Cucco held overhead.
    Glide,
    /// A dive deeper than the scale he swims with takes him.
    Silver,
    Gold,
    /// The bed of deep water walked on.
    Bed,
    /// A bean's leaf ridden, by its place in the list.
    Ride(usize),
}

impl Ask {
    /// How much sooner another way is taken.
    pub fn weight(self) -> u64 {
        match self {
            Self::Swim => 10,
            Self::Crawl => 15,
            Self::Jump => 20,
            Self::Silver => 30,
            Self::Clear(_) | Self::Wall(_) => 40,
            Self::Gold => 60,
            Self::Hover => 80,
            Self::Ride(_) => 100,
            Self::Glide => 120,
            Self::Bed => 160,
        }
    }

    /// Whether what meets it meets `other` too.
    pub fn does(self, other: Self) -> bool {
        match (self, other) {
            (Self::Hover, Self::Jump) => true,
            (Self::Silver | Self::Gold, Self::Swim) | (Self::Gold, Self::Silver) => true,
            _ => self == other || self.breaks().is_some_and(|i| other.breaks() == Some(i)),
        }
    }

    /// Whether it's what a scale does.
    pub fn floats(self) -> bool {
        matches!(self, Self::Swim | Self::Silver | Self::Gold)
    }

    /// The obstacle it takes out of the way.
    pub fn breaks(self) -> Option<usize> {
        match self {
            Self::Clear(i) | Self::Wall(i) => Some(i),
            _ => None,
        }
    }
}

impl Crossing {
    /// Whether it's the way up a ledge by his hands alone ([`Self::up`]).
    pub fn pulls(&self) -> bool {
        self.via == Via::Climb && self.by.is_none()
    }

    /// Where he stands once he's up on the ledge he lands on: straight on
    /// from its edge.
    pub fn onward(&self) -> [f32; 3] {
        let ([ax, _, az], [x, y, z]) = (self.leave, self.land);
        let on = PULL / flat(self.leave, self.land).max(1e-6);
        [x + (x - ax) * on, y, z + (z - az) * on]
    }

    /// The way back up this fall, where it's no higher than the `most` he
    /// pulls himself up, and he leaves from no further out than `reach`: past
    /// that he'd cross something to get to its foot.
    pub fn up(&self, most: f32, reach: f32) -> Option<Self> {
        let rise = self.leave[1] - self.land[1];
        let falls = matches!(self.via, Via::Drop | Via::Jump | Via::Hover);
        let near = flat(self.leave, self.land) <= reach;
        (falls && near && rise > DROP && rise <= most).then_some(Self {
            from: self.to,
            to: self.from,
            leave: self.land,
            land: self.leave,
            via: Via::Climb,
            by: None,
        })
    }
}

/// What crossing `c`, `far` across, asks of Link afloat, in place of `asks`:
/// he goes over a fall with the water and pulls himself out onto what's no
/// higher than `out`, and there's no jump from it.
pub fn afloat(c: &Crossing, far: f32, out: f32, asks: Vec<Ask>) -> Option<Vec<Ask>> {
    let over = c.leave[1] - c.land[1] > DROP && far <= SHORT;
    let onto = asks.is_empty() && c.land[1] <= out;
    (over || onto).then_some(vec![])
}

/// Whether `c` is a gap jumped or floated over.
pub fn hops(c: &Crossing) -> bool {
    matches!(c.via, Via::Jump | Via::Hover)
}

/// What crossing `c`, `far` across, asks by its kind. None for one further
/// than he gets.
pub fn asked(c: &Crossing, far: f32, jumps: &Jumps) -> Option<Vec<Ask>> {
    let fall = c.leave[1] - c.land[1];
    let hops = hops(c) || c.pulls();
    Some(match c.via {
        _ if hops && far <= if c.pulls() { PULL } else { SEAM } => vec![],
        _ if hops => {
            let jumped = match fall < 0.0 {
                true => jumps.level() + fall,
                false => jumps.level().max(jumps.leap(fall)),
            };
            match far {
                _ if far <= jumped => vec![Ask::Jump],
                // The boots carry him level, never up.
                _ if far <= jumps.floats(fall) && !c.pulls() => vec![Ask::Hover],
                _ => return None,
            }
        }
        Via::Crawl => vec![Ask::Crawl],
        Via::Swim => vec![Ask::Swim],
        _ => vec![],
    })
}

/// What gliding over crossing `c`, `far` across, with a Cucco asks: a jump
/// first where running off doesn't do. None for one further than that.
pub fn glided(c: &Crossing, far: f32, jumps: &Jumps) -> Option<Vec<Ask>> {
    let out = jumps.glide(c.leave[1] - c.land[1]);
    match far {
        _ if far <= SEAM => None,
        _ if far <= out => Some(vec![Ask::Glide]),
        _ if far <= jumps.level() + out => Some(vec![Ask::Glide, Ask::Jump]),
        _ => None,
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A crossing of `far` m from face `from` to `to`, `rise` m up.
    pub fn over(from: usize, to: usize, via: Via, far: f32, rise: f32) -> Crossing {
        Crossing {
            from,
            to,
            leave: [0.0; 3],
            land: [far, rise, 0.0],
            via,
            by: None,
        }
    }

    /// A seam is walked, and a gap asks for what gets him that far: less far
    /// where he lands higher.
    #[test]
    fn a_gap_asks_for_what_crosses_it() {
        let jumps = limits().measured(1.0);
        let level = jumps.level();
        let ask = |far: f32, rise: f32| asked(&over(0, 1, Via::Jump, far, rise), far, &jumps);
        assert_eq!(ask(SEAM, 0.0), Some(vec![]));
        assert_eq!(ask(level, 0.0), Some(vec![Ask::Jump]));
        assert_eq!(ask(level, 0.5), Some(vec![Ask::Hover]));
        assert_eq!(ask(jumps.hover(), 0.0), Some(vec![Ask::Hover]));
        assert_eq!(ask(jumps.hover() + 0.1, 0.0), None);
        assert_eq!(ask(jumps.hover() + 0.1, -1.0), Some(vec![Ask::Hover]));
        assert_eq!(ask(jumps.floats(1.0) + 0.1, -1.0), None);
        let up = asked(&over(0, 1, Via::Climb, level, 0.5), level, &jumps);
        assert_eq!(up, None, "the boots don't lift him");
    }

    /// A swim takes the swim.
    #[test]
    fn a_swim_asks_for_the_swim() {
        let c = over(0, 1, Via::Swim, 4.0, 0.0);
        assert_eq!(
            asked(&c, 4.0, &limits().measured(1.0)),
            Some(vec![Ask::Swim])
        );
    }

    /// Afloat, a fall takes him along and nothing is jumped.
    #[test]
    fn there_is_no_jump_from_deep_water() {
        let from = |far: f32, rise: f32, asks: &[Ask]| {
            afloat(&over(0, 1, Via::Jump, far, rise), far, 0.6, asks.to_vec())
        };
        assert_eq!(from(1.2, -4.0, &[Ask::Jump]), Some(vec![]));
        assert_eq!(from(3.0, -4.0, &[Ask::Jump]), None);
        assert_eq!(from(1.2, 0.0, &[Ask::Jump]), None);
        assert_eq!(from(0.1, 0.5, &[]), Some(vec![]));
        assert_eq!(from(0.1, 0.9, &[]), None, "too high to climb out");
    }

    /// Breaking the rocks takes the invisible wall by them away too.
    #[test]
    fn what_breaks_an_obstacle_takes_its_wall() {
        assert!(Ask::Clear(1).does(Ask::Wall(1)) && Ask::Wall(1).does(Ask::Clear(1)));
        assert!(!Ask::Clear(1).does(Ask::Wall(2)) && !Ask::Swim.does(Ask::Wall(1)));
    }

    /// With a Cucco he runs off onto what's far enough down, and jumps first
    /// for what's further out.
    #[test]
    fn a_glide_asks_for_a_jump_past_where_running_off_gets() {
        let jumps = limits().measured(1.0);
        let ask = |far: f32| glided(&over(0, 1, Via::Hover, far, -2.0), far, &jumps);
        let out = jumps.glide(2.0);
        assert_eq!(ask(out), Some(vec![Ask::Glide]));
        assert_eq!(ask(out + 0.1), Some(vec![Ask::Glide, Ask::Jump]));
        assert_eq!(ask(out + jumps.level() + 0.1), None);
    }

    /// A fall is climbed back up from its foot, not from the far bank.
    #[test]
    fn a_ledge_is_climbed_from_right_under_it() {
        let up = |far: f32| over(0, 1, Via::Hover, far, -1.5).up(2.0, 4.7).is_some();
        assert!(up(4.7) && !up(4.8));
    }

    /// Up a ledge he goes straight on from its edge, by his body's width.
    #[test]
    fn he_stands_straight_on_from_the_edge_he_climbs() {
        let [x, y, z] = over(0, 1, Via::Climb, 0.5, 2.0).onward();
        assert!(
            (x - 1.1).abs() < 1e-3 && y == 2.0 && z == 0.0,
            "{x},{y},{z}"
        );
    }
}
