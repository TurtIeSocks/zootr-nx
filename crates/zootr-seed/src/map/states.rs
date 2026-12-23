//! Which way the game's pause map draws each dungeon floor, picked from
//! the GameData values its map loader reads, so the app's map can follow
//! a running game. The loader is `main`'s 0xb2fce0; the research note on
//! dungeon map floors has each dungeon's branch.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::art::{DungeonFloors, Floor, level};
use crate::known::{MapName, map};

/// The Water Temple's water level, an Int: 0 to 2 for the map's L1 to L3.
pub const WATER_LEVEL: u32 = 0xbeb09982;
/// Set by the Water Temple's Stinger Block Room (room 14) floor switch.
const STINGER_ROOM: u32 = 0xde971aa8;
/// The two Bools the Deku Tree's map reads, unnamed in the dump: the
/// second wins over the first.
const DEKU_FIRST: u32 = 0xa356fb4c;
const DEKU_SECOND: u32 = 0xc0cd8da8;
/// The Fire Temple's dropped pillar (room 10).
const FIRE_PILLAR: u32 = 0xedb96a4c;
/// The Forest Temple's two twisted corridors, each set while twisted.
const CORRIDOR_ONE: u32 = 0x98c5e49d;
const CORRIDOR_TWO: u32 = 0x8f83a5b8;
/// The Shadow Temple's scene 0015 played.
const SHADOW_SCENE: u32 = 0xe9235fd3;
/// Bottom of the Well's room 1, unnamed in the dump.
const WELL_ROOM: u32 = 0x5d3edb04;

/// Every Bool a [`Dungeon`] reads, to read in one go.
pub const BOOLS: [u32; 8] = [
    STINGER_ROOM,
    DEKU_FIRST,
    DEKU_SECOND,
    FIRE_PILLAR,
    CORRIDOR_ONE,
    CORRIDOR_TWO,
    SHADOW_SCENE,
    WELL_ROOM,
];

/// A dungeon whose map draws some floor more than one way, by GameData.
/// The Fire Temple's 5F and the Spirit Temple pick by a call not read
/// yet, so they aren't followed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dungeon {
    Deku,
    Forest,
    Fire,
    Water,
    Shadow,
    Well,
}

impl Dungeon {
    pub const ALL: [Dungeon; 6] = [
        Dungeon::Deku,
        Dungeon::Forest,
        Dungeon::Fire,
        Dungeon::Water,
        Dungeon::Shadow,
        Dungeon::Well,
    ];

    /// Its map, whose name its floors' pictures start with.
    pub fn map(self) -> &'static MapName {
        match self {
            Dungeon::Deku => map::INSIDE_THE_DEKU_TREE,
            Dungeon::Forest => map::FOREST_TEMPLE,
            Dungeon::Fire => map::FIRE_TEMPLE,
            Dungeon::Water => map::WATER_TEMPLE,
            Dungeon::Shadow => map::SHADOW_TEMPLE,
            Dungeon::Well => map::BOTTOM_OF_THE_WELL,
        }
    }

    /// The dungeon whose pictures are named `name`.
    pub fn of(name: &str) -> Option<Dungeon> {
        Dungeon::ALL.into_iter().find(|d| d.map().get() == name)
    }

    /// The water level and state the game draws `floor` at (`B1` is -1,
    /// `1F` is 1), each `None` where the game names none, given `read`'s
    /// GameData values (a Bool is 0 or 1). `None` where the water level
    /// is out of range.
    pub fn pick(self, floor: i32, read: impl Fn(u32) -> i64) -> Option<Drawn> {
        // The loader counts from 1F as 0, B1 as -1.
        let at = if floor > 0 { floor - 1 } else { floor };
        let on = |hash| read(hash) != 0;
        let state = |hash| Some(on(hash) as u32);
        let only = |floors: &[i32], hash| floors.contains(&at).then(|| state(hash)).flatten();
        let drawn = match self {
            Dungeon::Water => {
                let water = read(WATER_LEVEL);
                return (0..3).contains(&water).then(|| Drawn {
                    water: Some(water as u32 + 1),
                    state: (at == 0).then(|| on(STINGER_ROOM) as u32),
                });
            }
            Dungeon::Deku => {
                let first = !on(DEKU_SECOND) && at != -2 && (at < 0 || !on(DEKU_FIRST));
                Some(first as u32)
            }
            Dungeon::Fire => only(&[0, 1], FIRE_PILLAR),
            Dungeon::Forest => {
                [1, 2]
                    .contains(&at)
                    .then(|| match (on(CORRIDOR_ONE), on(CORRIDOR_TWO)) {
                        (false, true) => 0,
                        (true, true) => 1,
                        (false, false) => 2,
                        (true, false) => 3,
                    })
            }
            Dungeon::Shadow => only(&[-4], SHADOW_SCENE),
            Dungeon::Well => only(&[-1], WELL_ROOM),
        };
        drawn.map(|state| Drawn {
            water: None,
            state: Some(state),
        })
    }

    /// `floor`'s variant the game draws, given `read`: only on a floor
    /// drawn more than one way, and only one of its own.
    pub fn drawn(self, floor: &Floor, read: impl Fn(u32) -> i64) -> Option<Drawn> {
        if floor.variants.len() < 2 {
            return None;
        }
        let want = self.pick(level(&floor.label)?, read)?;
        (floor.variants.iter())
            .any(|v| v.water == want.water && v.state == want.state)
            .then_some(want)
    }
}

/// One way a floor is drawn: a [`super::art::Variant`]'s axes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Drawn {
    pub water: Option<u32>,
    pub state: Option<u32>,
}

/// The way the game draws each followed floor, by dungeon picture name,
/// then floor label.
pub type Following = BTreeMap<String, BTreeMap<String, Drawn>>;

/// Each followed floor of `floors` as the game draws it, given `read`.
pub fn following(floors: &DungeonFloors, read: impl Fn(u32) -> i64) -> Following {
    (floors.iter())
        .filter_map(|(name, floors)| {
            let dungeon = Dungeon::of(name)?;
            let drawn: BTreeMap<String, Drawn> = (floors.iter())
                .filter_map(|f| Some((f.label.clone(), dungeon.drawn(f, &read)?)))
                .collect();
            (!drawn.is_empty()).then(|| (name.clone(), drawn))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::art::floors;

    /// A read of `set`'s values, every other value 0.
    fn reading(set: &[(u32, i64)]) -> impl Fn(u32) -> i64 + '_ {
        |hash| set.iter().find(|(h, _)| *h == hash).map_or(0, |(_, v)| *v)
    }

    fn pick(d: Dungeon, floor: &str, set: &[(u32, i64)]) -> Option<(Option<u32>, Option<u32>)> {
        let drawn = d.pick(level(floor).unwrap(), reading(set))?;
        Some((drawn.water, drawn.state))
    }

    /// The level picks every floor's water, and the Stinger Block Room's
    /// switch 1F's state alone.
    #[test]
    fn water_follows_its_level_and_the_stinger_room() {
        let set = [(WATER_LEVEL, 2), (STINGER_ROOM, 1)];
        assert_eq!(pick(Dungeon::Water, "1F", &set), Some((Some(3), Some(1))));
        assert_eq!(pick(Dungeon::Water, "B1", &set), Some((Some(3), None)));
        assert_eq!(pick(Dungeon::Water, "1F", &[]), Some((Some(1), Some(0))));
        assert_eq!(pick(Dungeon::Water, "1F", &[(WATER_LEVEL, -1)]), None);
    }

    /// The second Bool draws every floor State00. Without it, a basement
    /// but B2 draws State01, and a floor above does while the first is
    /// unset.
    #[test]
    fn deku_follows_its_two_bools() {
        let s = |floor, set: &[(u32, i64)]| pick(Dungeon::Deku, floor, set).unwrap().1;
        assert_eq!(s("B1", &[]), Some(1));
        assert_eq!(s("B2", &[]), Some(0));
        assert_eq!(s("1F", &[]), Some(1));
        assert_eq!(s("1F", &[(DEKU_FIRST, 1)]), Some(0));
        assert_eq!(s("B1", &[(DEKU_FIRST, 1)]), Some(1));
        assert_eq!(s("B1", &[(DEKU_SECOND, 1)]), Some(0));
    }

    /// The pillar draws 1F and 2F. 5F picks by a call not read yet.
    #[test]
    fn fire_follows_its_pillar_on_two_floors() {
        let set = [(FIRE_PILLAR, 1)];
        assert_eq!(pick(Dungeon::Fire, "1F", &set), Some((None, Some(1))));
        assert_eq!(pick(Dungeon::Fire, "2F", &[]), Some((None, Some(0))));
        assert_eq!(pick(Dungeon::Fire, "5F", &set), None);
    }

    /// The corridors' two Bools pick 2F and 3F's four states.
    #[test]
    fn forest_follows_its_corridors() {
        let s = |set: &[(u32, i64)]| pick(Dungeon::Forest, "2F", set).unwrap().1;
        assert_eq!(s(&[(CORRIDOR_TWO, 1)]), Some(0));
        assert_eq!(s(&[(CORRIDOR_ONE, 1), (CORRIDOR_TWO, 1)]), Some(1));
        assert_eq!(s(&[]), Some(2));
        assert_eq!(s(&[(CORRIDOR_ONE, 1)]), Some(3));
        assert_eq!(pick(Dungeon::Forest, "3F", &[]), Some((None, Some(2))));
        assert_eq!(pick(Dungeon::Forest, "1F", &[]), None);
    }

    /// One floor each.
    #[test]
    fn shadow_and_the_well_follow_one_floor() {
        let shadow = [(SHADOW_SCENE, 1)];
        assert_eq!(pick(Dungeon::Shadow, "B4", &shadow), Some((None, Some(1))));
        assert_eq!(pick(Dungeon::Shadow, "B3", &shadow), None);
        let well = [(WELL_ROOM, 1)];
        assert_eq!(pick(Dungeon::Well, "B1", &well), Some((None, Some(1))));
        assert_eq!(pick(Dungeon::Well, "B2", &well), None);
    }

    /// Only a floor drawn several ways follows, to one of its own.
    #[test]
    fn a_floor_follows_only_to_its_own_variant() {
        let names: Vec<String> = (1..=3)
            .flat_map(|lv| (0..2).map(move |st| format!("FakeKeep_1F_Lv{lv}_State0{st}_Main")))
            .chain(["FakeKeep_2F_Main".into()])
            .collect();
        let fl = floors("FakeKeep", names.iter().map(String::as_str));
        let set = [(WATER_LEVEL, 2), (STINGER_ROOM, 1)];
        let want = Drawn {
            water: Some(3),
            state: Some(1),
        };
        assert_eq!(Dungeon::Water.drawn(&fl[0], reading(&set)), Some(want));
        assert_eq!(Dungeon::Water.drawn(&fl[1], reading(&set)), None, "one way");
        assert_eq!(
            Dungeon::Deku.drawn(&fl[0], reading(&set)),
            None,
            "no such variant"
        );
    }

    /// In the dump, each followed dungeon's pick names one of its floor's
    /// own variants for every value it reads, and the floors drawn
    /// several ways that nothing follows are those the module names.
    #[test]
    fn every_pick_is_a_drawn_variant() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = std::path::Path::new(crate::game::DEV_DUMP);
        let (_, drawn) = crate::map::rooms::drawn(&romfs, game).unwrap();
        let mut unfollowed = vec![];
        for (name, floors) in &drawn {
            for f in floors.iter().filter(|f| f.variants.len() > 1) {
                let Some(d) = Dungeon::of(name) else {
                    unfollowed.push(format!("{name} {}", f.label));
                    continue;
                };
                let mut any = false;
                for bits in 0..1u32 << BOOLS.len() {
                    for water in 0..3 {
                        let read = |h: u32| match BOOLS.iter().position(|b| *b == h) {
                            Some(i) => i64::from(bits >> i & 1),
                            None if h == WATER_LEVEL => water,
                            None => 0,
                        };
                        let Some(want) = d.pick(level(&f.label).unwrap(), read) else {
                            continue;
                        };
                        any = true;
                        let known = (f.variants.iter())
                            .any(|v| v.water == want.water && v.state == want.state);
                        assert!(known, "{name} {} has no {want:?}", f.label);
                    }
                }
                if !any {
                    unfollowed.push(format!("{name} {}", f.label));
                }
            }
        }
        let fire = map::FIRE_TEMPLE.get();
        let spirit = map::SPIRIT_TEMPLE.get();
        assert_eq!(
            unfollowed,
            [
                format!("{fire} 5F"),
                format!("{spirit} 3F"),
                format!("{spirit} 4F")
            ]
        );
    }
}
