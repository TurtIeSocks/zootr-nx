//! What each switch of the 3D map sets in the game (map in 3D spec, 4): the
//! flags of its pieces, how high the Water Temple's pools stand, and which
//! pieces the game's code has moved ([`super::moved`]). The art's way of
//! drawing the same states is [`super::states`]'.

use std::collections::BTreeMap;

use oot_api::Placement;
use serde::{Deserialize, Serialize};

use super::art::{Area, Floor, LAKE_HYLIA};
use super::moved::Moved;
use crate::dungeon::Dungeon;
use crate::known::{FlagName, MapName, flag, map};
use crate::world::{Presence, alternative_map, on_new_file};

/// The Water Temple's levels, the lowest first: the flag each sets, and how
/// high its pools stand then, in m, as Link floated in them (2026-12-12, 13
/// and 27): the lowest is the main pool's alone.
const LEVELS: [(&FlagName, f32); 3] = [
    (flag::WATER_TEMPLE_WATER_LEVEL_CHANGE01, 96.6),
    (flag::WATER_TEMPLE_WATER_LEVEL_CHANGE02, 111.0),
    (flag::WATER_TEMPLE_WATER_LEVEL_CHANGE03, 118.9),
];

/// The waters that rise with the main pool. At the lowest level each is as
/// high as it's placed.
const RISING: [Placement; 6] = [
    Placement::WaterTempleNorthPool,
    Placement::WaterTempleWestPool,
    Placement::WaterTempleSouthPool,
    Placement::WaterTempleHallPool,
    Placement::WaterTempleFarWestPool,
    Placement::WaterTempleEastPool,
];

/// The floors whose second state sets flags of their dungeon's pieces: the
/// well drained, and the Shadow Temple's pillar fallen.
const STATES: [(Dungeon, &str, &[&FlagName]); 2] = [
    (
        Dungeon::BottomOfTheWell,
        "B1",
        &[flag::BOTTOM_OF_THE_WELL_ROOM_01_BLOW_OCARINA],
    ),
    (
        Dungeon::ShadowTemple,
        "B4",
        &[
            flag::SHADOW_TEMPLE_ROOM_B3_FB4_FJ_TOWER_BREAK_GROUP01,
            flag::SHADOW_TEMPLE_ROOM_B3_FB4_FJ_TOWER_BREAK_GROUP02,
        ],
    ),
];

/// What the Water Temple's end sets of what thaws and fills.
const AFTER: [&FlagName; 4] = [
    flag::SAGE_OF_WATER_IS_COMPLETED_EXP,
    flag::SAGE_OF_WATER_ICEDELETE,
    flag::HAVE_PLAYED_EVENT_DM_LAKE_HRL_0020,
    flag::ZORA_DOMAIN_EXIST_WATER,
];

/// The state a map is shown in.
pub trait State {
    /// Whether the piece placed as `placed`, shown by `presence`, is there.
    fn there(&self, placed: Option<u64>, presence: Option<&Presence>) -> bool;

    /// How high the water placed as `placed` stands, in m, where that isn't
    /// how it's placed.
    fn height(&self, placed: Option<u64>) -> Option<f32> {
        let _ = placed;
        None
    }
}

impl<F: Fn(Option<&Presence>) -> bool> State for F {
    fn there(&self, _: Option<u64>, presence: Option<&Presence>) -> bool {
        self(presence)
    }
}

/// What the 3D map's switches say: with none, a new file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename = "MapShown")]
pub struct Shown {
    /// For a child.
    pub child: bool,
    /// The Water Temple's level, 1 the lowest: none elsewhere.
    pub water: Option<u32>,
    /// The state of each of a dungeon's floors, by its label.
    pub states: BTreeMap<String, u32>,
    /// The floor looked at: a piece on several goes by its state.
    pub at: Option<String>,
    /// The Water Temple is done.
    pub after: bool,
    /// The seed fills Lake Hylia from the start.
    pub refilled: bool,
}

impl Shown {
    /// A new file's, for a child or an adult.
    pub fn new_file(child: bool) -> Self {
        Self {
            child,
            ..Self::default()
        }
    }

    /// How high the water placed as `placed` ever stands, in m: none where
    /// it never rises.
    pub fn highest(placed: Option<u64>) -> Option<f32> {
        let water = Some(LEVELS.len() as u32);
        let full = Self {
            water,
            ..Self::default()
        };
        full.height(placed)
    }

    /// Whether the flag `set` is, none where no switch says.
    fn sets(&self, set: &str) -> Option<bool> {
        if AFTER.iter().any(|f| *f == set) {
            // The Domain froze over after Link's childhood.
            let water = self.child && *flag::ZORA_DOMAIN_EXIST_WATER == set;
            return (self.after || water).then_some(true);
        }
        if let Some(i) = LEVELS.iter().position(|(f, _)| *f == set) {
            return self.water.map(|w| w as usize == i + 1);
        }
        let (_, floor, _) = (STATES.iter()).find(|(.., flags)| flags.iter().any(|f| *f == set))?;
        self.states.get(*floor).map(|state| *state == 1)
    }

    /// Whether `piece` is moved, none where no switch says.
    fn moved(&self, piece: &Moved) -> Option<bool> {
        let at = (self.at.as_deref()).filter(|at| piece.floors.contains(at));
        let state = (at.iter().chain(piece.floors)).find_map(|f| self.states.get(*f))?;
        Some(piece.states.contains(state))
    }

    /// Whether the piece `placed` that `presence` shows is there whatever its
    /// flag says, none where its flag is what says.
    fn always(&self, placed: u64, presence: Option<&Presence>) -> Option<bool> {
        if let Some(piece) = Moved::of(placed) {
            return Some(presence? == &piece.shown(self.moved(piece)?));
        }
        let fills = self.refilled && !self.after;
        fills.then(|| zootr_edits::lake::refills(placed)).flatten()
    }
}

impl State for Shown {
    fn there(&self, placed: Option<u64>, presence: Option<&Presence>) -> bool {
        if let Some(there) = placed.and_then(|p| self.always(p, presence)) {
            return there;
        }
        let set = presence.and_then(|p| Some(self.sets(&p.flag)? != p.negated));
        set.unwrap_or_else(|| on_new_file(presence, self.child))
    }

    fn height(&self, placed: Option<u64>) -> Option<f32> {
        let is = |p: &Placement| placed == Some(p.hash());
        let main = is(&Placement::WaterTempleMainPool);
        let at = self.water?.checked_sub(1)? as usize;
        let rises = main || (at > 0 && RISING.iter().any(is));
        let (_, y) = LEVELS.get(at).filter(|_| rises)?;
        Some(*y)
    }
}

/// Whether two pieces are always there together, told each one's placement
/// and what shows it: no switch tells them apart.
pub fn together(
    (a, by): (Option<u64>, Option<&Presence>),
    (b, on): (Option<u64>, Option<&Presence>),
) -> bool {
    let own = |placed: Option<u64>| {
        placed.filter(|p| Moved::of(*p).is_some() || zootr_edits::lake::refills(*p).is_some())
    };
    by == on && own(a) == own(b)
}

/// Whether adult Link's `area` changes with the Water Temple's end.
pub fn thaws(area: &Area) -> bool {
    let adult = area.maps[1].as_deref();
    let maps = [
        map::ZORA_DOMAIN_ADULT,
        map::ZORA_FOUNTAIN_ADULT,
        map::ZORA_RIVER_ADULT,
    ];
    // The lake is a corner of the field's map.
    !area.plan && (area.name == LAKE_HYLIA || maps.iter().any(|m| adult == Some(m.get())))
}

/// The map the game loads for `map` once the Water Temple is done: Zora's
/// Domain has a second, thawed.
pub fn after(map: &MapName) -> MapName {
    match map == map::ZORA_DOMAIN_ADULT {
        true => alternative_map(map),
        false => *map,
    }
}

/// Whether adult Link's `area` has another map once the Water Temple is
/// done.
pub fn second_map(area: &Area) -> bool {
    (area.maps[1].as_deref().map(MapName::of)).is_some_and(|m| after(&m) != m)
}

/// Whether the states of `floor`, in the dungeon whose pictures are named
/// `dungeon`, only change its art here: no flag of its pieces says them, and
/// what the game moves for them isn't known.
pub fn still(dungeon: &str, floor: &Floor) -> bool {
    let mut states: Vec<_> = floor.variants.iter().filter_map(|v| v.state).collect();
    states.sort_unstable();
    states.dedup();
    let tagged =
        |(d, label, _): &(Dungeon, &str, _)| d.name().get() == dungeon && *label == floor.label;
    let moves = Moved::on(dungeon).any(|m| m.floors.contains(&floor.label.as_str()));
    states.len() > 1 && !moves && !STATES.iter().any(tagged)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::area;

    fn by(flag: &FlagName, negated: bool) -> Option<Presence> {
        Some(Presence {
            flag: flag.to_string(),
            negated,
        })
    }

    fn there(shown: &Shown, flag: &FlagName, negated: bool) -> bool {
        shown.there(None, by(flag, negated).as_ref())
    }

    #[test]
    fn a_water_level_sets_its_own_flag_and_its_pools() {
        let pool = Some(Placement::WaterTempleMainPool.hash());
        for (level, (_, height)) in (1..).zip(LEVELS) {
            let shown = Shown {
                water: Some(level),
                ..Shown::default()
            };
            let set: Vec<u32> = (1..)
                .zip(LEVELS)
                .filter(|(_, (flag, _))| there(&shown, flag, false))
                .map(|(i, _)| i)
                .collect();
            assert_eq!(set, [level]);
            assert_eq!(shown.height(pool), Some(height));
            assert_eq!(shown.height(Some(1)), None);
            for pool in RISING {
                let up = (level > 1).then_some(height);
                assert_eq!(shown.height(Some(pool.hash())), up, "{pool:?}");
            }
        }
        assert_eq!(Shown::default().height(pool), None);
        assert_eq!(Shown::highest(pool), Some(118.9));
        assert_eq!(Shown::highest(Some(1)), None);
    }

    #[test]
    fn a_floors_second_state_sets_its_flags() {
        for (_, floor, flags) in STATES {
            for (state, set) in [(0, false), (1, true)] {
                let shown = Shown {
                    states: [(floor.to_owned(), state)].into(),
                    ..Shown::default()
                };
                for flag in flags {
                    assert_eq!(there(&shown, flag, false), set, "{flag}");
                    assert_eq!(there(&shown, flag, true), !set, "{flag}");
                }
            }
        }
    }

    /// The floor looked at says, and another of the piece's where that one
    /// has no state. With none, it's as on a new file.
    #[test]
    fn a_moved_piece_goes_by_the_floor_looked_at() {
        let raised = Moved::of(Placement::FireTemplePillarRaised.hash()).unwrap();
        let up = |states: &[(&str, u32)], at: Option<&str>| {
            let shown = Shown {
                states: states.iter().map(|(f, s)| (f.to_string(), *s)).collect(),
                at: at.map(str::to_owned),
                ..Shown::default()
            };
            let there = [false, true]
                .map(|moved| shown.there(Some(raised.piece.hash()), Some(&raised.shown(moved))));
            assert_ne!(there[0], there[1]);
            there[0]
        };
        assert!(up(&[], None));
        assert!(!up(&[("1F", 1), ("2F", 1)], None));
        assert!(!up(&[("1F", 0), ("2F", 1)], Some("2F")));
        assert!(up(&[("1F", 0), ("2F", 1)], Some("1F")));
        assert!(up(&[("1F", 0), ("2F", 1)], Some("4F")));
        assert!(!up(&[("2F", 1)], Some("1F")));
    }

    /// The lake starts drained, unless the seed fills it. The ice over its
    /// tunnel goes only with the temple done.
    #[test]
    fn the_lake_fills_after_the_temple_or_with_its_setting() {
        let full = (
            Some(Placement::LHFullWaterPlane1.hash()),
            by(flag::HAVE_PLAYED_EVENT_DM_LAKE_HRL_0020, false),
        );
        let drained = (
            Some(Placement::LHDrainedWaterPlane.hash()),
            by(flag::SAGE_OF_WATER_IS_COMPLETED_EXP, true),
        );
        let ice = (
            Some(Placement::LHIce.hash()),
            by(flag::SAGE_OF_WATER_ICEDELETE, true),
        );
        let shows = |after, refilled| {
            let shown = Shown {
                after,
                refilled,
                ..Shown::default()
            };
            [&full, &drained, &ice].map(|(p, by)| shown.there(*p, by.as_ref()))
        };
        assert_eq!(shows(false, false), [false, true, true]);
        assert_eq!(shows(false, true), [true, false, true]);
        assert_eq!(shows(true, false), [true, false, false]);
        assert_eq!(shows(true, true), [true, false, false]);
    }

    #[test]
    fn what_no_switch_says_is_as_on_a_new_file() {
        let child = flag::SEQUENCE_IS_CHILDHOOD;
        assert!(there(&Shown::new_file(true), child, false));
        let water = flag::ZORA_DOMAIN_EXIST_WATER;
        assert!(there(&Shown::new_file(true), water, false));
        assert!(!there(&Shown::new_file(false), water, false));
        assert!(there(&Shown::new_file(false), child, true));
        let level = LEVELS[0].0;
        assert!(!there(&Shown::new_file(false), level, false));
        assert!(Shown::default().there(None, None));
    }

    #[test]
    fn only_the_domain_has_a_second_map() {
        let domain = map::ZORA_DOMAIN_ADULT;
        assert_ne!(after(domain), *domain);
        let river = map::ZORA_RIVER_ADULT;
        assert_eq!(after(river), *river);
    }

    /// In the dump: the four areas that thaw, and the one floor whose states
    /// only the art has here.
    #[test]
    fn the_areas_that_thaw_and_the_floor_that_stands_still() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        // Only the dump spells the domain's name to add to.
        let thawed = map::ZORA_DOMAIN_ADULT_ALTERNATIVE;
        assert_eq!(after(map::ZORA_DOMAIN_ADULT), *thawed);
        let areas = crate::map::art::areas(&romfs).unwrap();
        let (_, floors) = crate::map::rooms::drawn(&romfs).unwrap();
        let mut found: Vec<&str> = (areas.iter().filter(|a| thaws(a)))
            .map(|a| a.name.as_str())
            .collect();
        found.sort_unstable();
        let zoras = [area::ZORA_DOMAIN, area::ZORA_FOUNTAIN, area::ZORA_RIVER];
        assert_eq!(found[0], LAKE_HYLIA);
        assert_eq!(found[1..], zoras.map(|a| a.get()));
        let still: Vec<String> = (floors.iter())
            .flat_map(|(name, floors)| {
                let still = floors.iter().filter(|f| still(name, f));
                still.map(move |f| format!("{name} {}", f.label))
            })
            .collect();
        // Its states go by a call not read yet.
        assert_eq!(still, [format!("{} 5F", map::FIRE_TEMPLE.get())]);
    }
}
