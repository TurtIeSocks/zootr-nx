//! The twinned holders whose drop sets a flag as Link takes it: where each
//! stands and what it drops ([`Spot`]), and which one a take ticks
//! ([`nearest`]).

use crate::saved::{self, Saved, UInt64};
use crate::table::fnv;

/// How far a drop may lie from its holder, in metres: a pot thrown breaks
/// where it lands. A spot may reach further ([`Spot::far`]).
pub const REACH: f32 = 8.0;

/// A [`Spot::far`] that reaches any distance: its drop's name is its own,
/// so the name alone finds it, on any map.
pub const ANYWHERE: u16 = u16::MAX >> 1;

/// The holder whose drop Link just took: `name`, lying `at` on the map
/// hashed `here` ([`Spot::map_hash`], 0 when it isn't known). The nearest
/// of `spots` on that map within its reach that drops that name, of those
/// not yet `picked`. A field's two ages share their coordinates, so without
/// the map a take could tick the other age's holder. A twinned holder takes
/// the tick only once it broke: its key is set at the break, so one still
/// `whole` (by its placement) can't have dropped anything. Its mark would
/// go while it stands, and one take that runs this twice would tick it too.
/// A holder without a twin (a Gold Skulltula) keeps no key at the break, so
/// `whole` isn't asked. A spot with no flag of its own (a walk-up: the game
/// takes it, the hook only marks it known) never ticks. Gives its index
/// among `spots` with it.
pub fn nearest(
    spots: impl Iterator<Item = Spot>,
    name: &[u8],
    at: [f32; 3],
    here: u16,
    picked: impl Fn(u32) -> bool,
    whole: impl Fn(u64) -> bool,
) -> Option<(u32, Spot)> {
    let name = Spot::name_hash(name);
    let standing = |s: &Spot| s.twin != 0 && whole(s.placed);
    let mut best: Option<(f32, u32, Spot)> = None;
    let named = |s: &Spot| s.flag != 0 && s.name == name && s.on(here);
    for (i, s) in (0..).zip(spots).filter(|(_, s)| named(s)) {
        let d = s.distance2(at);
        let nearer = best.is_none_or(|(b, _, _)| d < b);
        let reach = s.reach();
        if nearer && d <= reach * reach && !picked(s.flag) && !standing(&s) {
            best = Some((d, i, s));
        }
    }
    best.map(|(_, i, s)| (i, s))
}

/// A twinned holder (a pot, box, rock or hive), or one of its step
/// copies: the Bool its drop sets once taken, the drop's name by
/// [`Spot::name_hash`], where it stands, in whole metres, its own
/// placement and its twin's (0 for none), whose keys ([`crate::keys`]) the
/// take keeps alike, the Bool that holds that twin back from the take until
/// the next map load (0 for none), how far its drop may lie, in whole
/// metres (0 for [`REACH`], or [`ANYWHERE`]), and whether it's a step copy
/// of the holder before it ([`break_together`]). The seed writes each as
/// unsaved UInt64s in GameData, at [`Spot::key`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub flag: u32,
    pub name: u16,
    pub at: [i16; 3],
    pub placed: u64,
    pub twin: u64,
    pub held: u32,
    /// A flying pot breaks where it hits Link, often further off than a
    /// thrown pot lands.
    pub far: u16,
    /// Whether it's a pickup lying in the open, which Link coming near marks
    /// known. A holder's break marks it instead.
    pub open: bool,
    /// A step copy of the same holder as the spot before it.
    pub follows: bool,
    /// The Bool the seed marks known once Link reveals this drop: a
    /// breakable's break or a walk-up's reach (0 for none).
    pub known: u32,
    /// The map it stands in, by [`Spot::map_hash`].
    pub map: u16,
}

impl Spot {
    /// How many GameData words a spot takes.
    pub const WORDS: u32 = 5;

    /// Spot `i`'s `word` in GameData: 0 its flag, name and
    /// map, 1 where it stands, how far it reaches and whether it lies in
    /// the open, 2 its placement, 3 its twin's, 4 its twin's hold and its
    /// known Bool.
    pub fn key(i: u32, word: u32) -> Saved<UInt64> {
        saved::SPOTS.nth(i.wrapping_mul(Self::WORDS)).nth(word)
    }

    /// The low half of a name's FNV-1a.
    pub fn name_hash(name: &[u8]) -> u16 {
        fnv(name) as u16
    }

    /// 15 bits of a map's name, never 0.
    pub fn map_hash(map: &[u8]) -> u16 {
        ((fnv(map) >> MAP_SHIFT) as u16).max(1)
    }

    /// The spot from its GameData words.
    pub fn from_words([who, at, placed, twin, held]: [u64; Self::WORDS as usize]) -> Self {
        Self {
            flag: who as u32,
            name: (who >> 32) as u16,
            follows: who >> FOLLOWS & 1 != 0,
            map: (who >> MAP) as u16,
            at: unpack(at),
            placed,
            twin,
            held: held as u32,
            known: (held >> 32) as u32,
            far: (at >> FAR) as u16 & ANYWHERE,
            open: at >> OPEN != 0,
        }
    }

    /// Its GameData words: the flag, name, whether it follows and its
    /// map, where it stands, how far it reaches and whether it lies in the
    /// open, its placement, its twin's, then
    /// its twin's hold and its known Bool.
    #[cfg(not(target_os = "none"))]
    pub fn words(self) -> [u64; Self::WORDS as usize] {
        let who = u64::from(self.flag)
            | u64::from(self.name) << 32
            | u64::from(self.follows) << FOLLOWS
            | u64::from(self.map) << MAP;
        let at = pack(self.at) | u64::from(self.far) << FAR | u64::from(self.open) << OPEN;
        let held = u64::from(self.held) | u64::from(self.known) << 32;
        [who, at, self.placed, self.twin, held]
    }

    /// Whether what it drops can be taken on the map hashed `here`, 0 when
    /// that isn't known.
    fn on(&self, here: u16) -> bool {
        here == 0 || self.far == ANYWHERE || self.map == here
    }

    /// How far its drop may lie from it, in metres.
    fn reach(&self) -> f32 {
        match self.far {
            0 => REACH,
            ANYWHERE => f32::INFINITY,
            far => f32::from(far),
        }
    }

    fn distance2(&self, at: [f32; 3]) -> f32 {
        at.iter()
            .zip(self.at)
            .map(|(a, s)| a - f32::from(s))
            .map(|d| d * d)
            .sum()
    }

    /// Whether Link, `at` in the map hashed `map`, knows what it holds: he
    /// came within `reach` metres of a pickup lying in the open, or a
    /// holder is `broken` (by its placement).
    pub fn revealed(
        &self,
        map: u16,
        at: [f32; 3],
        reach: f32,
        broken: impl Fn(u64) -> bool,
    ) -> bool {
        match self.open {
            false => broken(self.placed),
            true => self.map == map && self.distance2(at) <= reach * reach,
        }
    }
}

/// Where a spot's second word keeps its [`Spot::far`], in 15 bits.
const FAR: u32 = 48;
/// The top bit of a spot's second word, which says it lies [`Spot::open`].
const OPEN: u32 = 63;
/// The bit of a spot's first word that says it [`Spot::follows`].
const FOLLOWS: u32 = 48;
/// Where a spot's first word keeps its [`Spot::map`], to its top.
const MAP: u32 = 49;
/// What a map's name hash drops, to fit there.
const MAP_SHIFT: u32 = 32 - (64 - MAP);

/// How many spots the known poll looks at in one of Link's updates. A full
/// seed holds about 2,000, so it comes round to each within about half a
/// second at 60 updates a second.
const LOOK: u32 = 64;

/// The spots of `count` to look at from `next` on, and where the look after
/// that starts.
pub fn look_range(next: i32, count: u32) -> (core::ops::Range<u32>, i32) {
    let from = u32::try_from(next).ok().filter(|&n| n < count).unwrap_or(0);
    let to = from.saturating_add(LOOK).min(count);
    (from..to, if to == count { 0 } else { to as i32 })
}

/// Breaks every step copy of a holder once one of them broke: each run
/// of the `count` spots ([`Spot::follows`]) gets its most broken key,
/// among the GameData `entries`. A level-up stands the next copy up, and
/// it has to stand as broken as the one it replaces, its drop already
/// lying there (`pickups::stale`). They all reset with the area, as the
/// one holder did. A run with no key broken, or no key, stays.
pub fn break_together(count: u32, spot: impl Fn(u32) -> Option<Spot>, entries: &mut [u8]) {
    let mut start = 0;
    for i in 0..=count {
        let next = (i < count).then(|| spot(i)).flatten();
        if next.is_some_and(|s| s.follows) {
            continue;
        }
        if i > start + 1 {
            let run = (start..i).filter_map(&spot).map(|s| s.placed);
            crate::keys::together(entries, run);
        }
        if next.is_none() {
            return;
        }
        start = i;
    }
}

/// Three i16s in one GameData word, X lowest.
#[inline(always)]
pub(crate) fn pack(v: [i16; 3]) -> u64 {
    (v.iter().zip([0, 16, 32])).fold(0, |w, (&v, shift)| w | u64::from(v as u16) << shift)
}

/// The three i16s [`pack`] put in `w`.
#[inline(always)]
pub(crate) fn unpack(w: u64) -> [i16; 3] {
    [w as i16, (w >> 16) as i16, (w >> 32) as i16]
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Two pots dropping a green rupee 3 m apart, one a stand-in further
    /// on, and one far off.
    pub(crate) const SPOTS: &[Spot] = &[
        spot(1, "Obj_FakeGreen", [10, 0, 10]),
        spot(2, "Obj_FakeGreen", [13, 0, 10]),
        spot(3, "Obj_FakeStandIn_001", [16, 0, 10]),
        spot(4, "Obj_FakeGreen", [100, 0, 10]),
    ];

    pub(crate) const fn spot(flag: u32, name: &str, at: [i16; 3]) -> Spot {
        Spot {
            flag,
            name: fnv(name.as_bytes()) as u16,
            at,
            placed: flag as u64 + 100,
            twin: flag as u64 + 200,
            held: 0,
            far: 0,
            open: false,
            follows: false,
            known: 0,
            map: 0,
        }
    }

    fn take(name: &str, at: [f32; 3], picked: &[u32]) -> Option<u32> {
        take_whole(name, at, picked, &[])
    }

    /// A take while the holders placed as `whole` still stand unbroken.
    fn take_whole(name: &str, at: [f32; 3], picked: &[u32], whole: &[u64]) -> Option<u32> {
        let spots = SPOTS.iter().map(|s| Spot::from_words(s.words()));
        let (picked, whole) = (|f| picked.contains(&f), |p| whole.contains(&p));
        nearest(spots, name.as_bytes(), at, 0, picked, whole).map(|(_, s)| s.flag)
    }

    #[test]
    fn a_take_ticks_the_nearest_holder_dropping_that_name() {
        assert_eq!(take("Obj_FakeGreen", [10.4, 0.2, 9.0], &[]), Some(1));
        assert_eq!(take("Obj_FakeGreen", [12.0, 0.0, 10.0], &[]), Some(2));
        assert_eq!(take("Obj_FakeStandIn_001", [10.0, 0.0, 10.0], &[]), Some(3));
    }

    #[test]
    fn a_take_ticks_the_holder_of_links_map_not_its_other_ages_on_one_spot() {
        // A field's child and adult trees stand on one spot and keep no key
        // at a bonk, so only the map tells whose heart Link took.
        let [child, adult] = [&b"FakeHill_Child"[..], b"FakeHill_Adult"].map(Spot::map_hash);
        let tree = |flag, map| Spot {
            map,
            ..spot(flag, "Obj_FakeHeart", [10, 0, 10])
        };
        let trees = [tree(1, adult), tree(2, child)];
        let take = |here, trees: &[Spot]| {
            let spots = trees.iter().map(|s| Spot::from_words(s.words()));
            let at = [10.0, 0.0, 10.0];
            nearest(spots, b"Obj_FakeHeart", at, here, |_| false, |_| false).map(|(_, s)| s.flag)
        };
        assert_eq!(take(child, &trees), Some(2));
        assert_eq!(take(adult, &trees), Some(1));
        assert_eq!(take(child, &trees[..1]), None);
        // A drop whose name is its own ticks from any map, and with Link's
        // map unknown none is ruled out.
        let own = Spot {
            far: ANYWHERE,
            ..trees[0]
        };
        assert_eq!(take(child, &[own]), Some(1));
        assert_eq!(take(0, &trees), Some(1));
    }

    #[test]
    fn a_picked_holder_passes_the_tick_to_the_next() {
        assert_eq!(take("Obj_FakeGreen", [10.0, 0.0, 10.0], &[1]), Some(2));
        assert_eq!(take("Obj_FakeGreen", [10.0, 0.0, 10.0], &[1, 2]), None);
    }

    #[test]
    fn a_flagless_walk_up_spot_never_ticks() {
        // A walk-up spot has no flag and no drop of its own: the game
        // takes it and the hook only marks it known. Even sharing a name
        // with a take, it ticks nothing, and a real holder takes it.
        let mut walk_up = spot(0, "Obj_FakeGreen", [10, 0, 10]);
        walk_up.twin = 0;
        walk_up.map = Spot::map_hash(b"FakeHill_Child");
        let ticked = nearest(
            [walk_up, SPOTS[0]]
                .iter()
                .map(|s| Spot::from_words(s.words())),
            b"Obj_FakeGreen",
            [10.0, 0.0, 10.0],
            0,
            |_| false,
            |_| false,
        );
        assert_eq!(ticked.map(|(i, s)| (i, s.flag)), Some((1, 1)));
        // Alone, it ticks nothing.
        let alone = nearest(
            [walk_up].into_iter(),
            b"Obj_FakeGreen",
            [10.0, 0.0, 10.0],
            0,
            |_| false,
            |_| false,
        );
        assert_eq!(alone, None);
    }

    #[test]
    fn a_holder_still_standing_never_takes_the_tick() {
        // Holder 1 broke, but its drop lies nearer holder 2, still whole.
        let whole = [SPOTS[1].placed];
        assert_eq!(
            take_whole("Obj_FakeGreen", [12.0, 0.0, 10.0], &[], &whole),
            Some(1)
        );
        // A second tick of the same take finds no other broken holder.
        assert_eq!(
            take_whole("Obj_FakeGreen", [12.0, 0.0, 10.0], &[1], &whole),
            None
        );
        // A holder without a twin keeps no key at the break (a Gold
        // Skulltula), so whole or not it may take the tick.
        let mut skulltula = SPOTS[0];
        skulltula.twin = 0;
        let whole = |p| p == skulltula.placed;
        let picked = |_| false;
        let ticked = nearest(
            [skulltula].into_iter(),
            b"Obj_FakeGreen",
            [10.0, 0.0, 10.0],
            0,
            picked,
            whole,
        );
        assert_eq!(ticked, Some((0, skulltula)));
    }

    #[test]
    fn a_take_far_from_every_holder_or_of_another_name_ticks_none() {
        assert_eq!(take("Obj_FakeGreen", [50.0, 0.0, 10.0], &[]), None);
        assert_eq!(take("Obj_FakeGreen", [10.0, 9.0, 10.0], &[]), None);
        assert_eq!(take("Obj_FakeBlue", [10.0, 0.0, 10.0], &[]), None);
        assert_eq!(take("Obj_FakeGreen", [100.0, 7.0, 13.0], &[]), Some(4));
    }

    #[test]
    fn a_far_reaching_spot_takes_a_drop_past_reach_and_no_further() {
        // A flying pot at 10, 0, 10 that broke on Link 20 m away.
        let mut flying = SPOTS[0];
        flying.far = 24;
        let flying = Spot::from_words(flying.words());
        let take = |at| {
            nearest(
                [flying].into_iter(),
                b"Obj_FakeGreen",
                at,
                0,
                |_| false,
                |_| false,
            )
        };
        assert_eq!(take([30.0, 0.0, 10.0]), Some((0, flying)));
        assert_eq!(take([35.0, 0.0, 10.0]), None);
        // A spot whose drop is its own takes it from anywhere.
        let mut own = flying;
        own.far = ANYWHERE;
        let own = Spot::from_words(own.words());
        let take = |at| {
            nearest(
                [own].into_iter(),
                b"Obj_FakeGreen",
                at,
                0,
                |_| false,
                |_| false,
            )
        };
        assert_eq!(take([-30000.0, 0.0, 30000.0]), Some((0, own)));
        // Nearer spots still come first.
        let spots = [flying, SPOTS[1]].into_iter();
        let ticked = nearest(
            spots,
            b"Obj_FakeGreen",
            [14.0, 0.0, 10.0],
            0,
            |_| false,
            |_| false,
        );
        assert_eq!(ticked.map(|(i, s)| (i, s.flag)), Some((1, 2)));
    }

    #[test]
    fn a_spot_round_trips_through_its_words_and_far_off_spots_keep_their_sign() {
        let mut far = spot(u32::MAX, "Obj_FakeGreen", [-32768, -1, 32767]);
        far.held = u32::MAX;
        far.far = ANYWHERE;
        far.open = true;
        far.follows = true;
        far.known = u32::MAX;
        far.map = u16::MAX >> 1;
        assert_eq!(Spot::from_words(far.words()), far);
        assert_eq!(Spot::from_words(far.words()).name, far.name);
        assert_eq!(
            (Spot::key(0, 0), Spot::key(0, 4), Spot::key(1, 0)),
            (saved::SPOTS, saved::SPOTS.nth(4), saved::SPOTS.nth(5))
        );
    }

    #[test]
    fn a_holders_copies_break_together_and_no_other_runs() {
        use crate::keys::value;
        use crate::layout::InRows;
        use crate::layout::data::Key;
        // Holder 1's three copies, holder 2's two, holder 3 alone.
        let runs = [
            (1, false),
            (1, true),
            (1, true),
            (2, false),
            (2, true),
            (3, false),
        ];
        let spots: Vec<Spot> = (runs.iter().zip(0u64..))
            .map(|(&(flag, follows), n)| Spot {
                placed: 10 + n,
                follows,
                ..spot(flag, "Obj_FakeGreen", [0; 3])
            })
            .collect();
        // Sorted keys: holder 1's middle copy broke, holder 3 broke.
        let broken = [11, 15];
        let mut entries: Vec<u8> = (10..16)
            .flat_map(|key: u64| {
                let mut e = [0; Key::SIZE];
                e[..8].copy_from_slice(&key.to_le_bytes());
                e[Key::VALUE.at()] = u8::from(broken.contains(&key));
                e
            })
            .collect();
        let count = spots.len() as u32;
        let words = |i: u32| spots.get(i as usize).map(|s| Spot::from_words(s.words()));
        break_together(count, words, &mut entries);
        let values: Vec<_> = (10..16).map(|k| value(&entries, k).unwrap()).collect();
        assert_eq!(values, [1, 1, 1, 0, 0, 1]);
        // A table that ends early stops there.
        break_together(count + 3, words, &mut entries);
        assert_eq!(value(&entries, 13), Some(0));
    }

    #[test]
    fn the_name_hash_is_fnvs_low_half() {
        assert_eq!(Spot::name_hash(b"Obj_FakeGreen"), SPOTS[0].name);
        assert_eq!(fnv(b""), 0x811c_9dc5);
    }

    #[test]
    fn a_pickup_is_known_within_reach_on_its_own_map_only() {
        let [here, there] = [&b"FakeHill_Child"[..], b"FakeHill_Adult"].map(Spot::map_hash);
        let pickup = Spot {
            map: here,
            open: true,
            ..spot(0, "", [10, 0, 10])
        };
        let near = |map, at| pickup.revealed(map, at, 8.0, |_| true);
        assert!(near(here, [14.0, 0.0, 10.0]));
        assert!(near(here, [18.0, 0.0, 10.0]));
        assert!(!near(here, [18.5, 0.0, 10.0]));
        assert!(!near(here, [10.0, 9.0, 10.0]));
        // The same coordinates on another map are another place.
        assert!(!near(there, [10.0, 0.0, 10.0]));
    }

    #[test]
    fn a_holder_is_known_once_broken_however_near_link_stands() {
        let pot = SPOTS[0];
        let known = |broken| pot.revealed(1, [10.0, 0.0, 10.0], 8.0, |p| broken && p == pot.placed);
        assert!(known(true));
        assert!(!known(false));
    }

    #[test]
    fn the_looks_come_round_to_every_spot_once() {
        for count in [0, 1, LOOK, LOOK + 1, 5 * LOOK + 3] {
            let (mut next, mut seen) = (0, Vec::new());
            loop {
                let (spots, after) = look_range(next, count);
                assert!(spots.len() <= LOOK as usize);
                seen.extend(spots);
                next = after;
                if next == 0 {
                    break;
                }
            }
            assert_eq!(seen, (0..count).collect::<Vec<_>>());
        }
        // A cursor out of range starts over.
        assert_eq!(look_range(-1, 10), (0..10, 0));
        assert_eq!(look_range(10, 10), (0..10, 0));
    }
}
