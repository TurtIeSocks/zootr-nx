//! Grottos on an area's map (grotto pins spec): the checks and gossip
//! stones derive puts in each draw at its mouth, not over the surface
//! they lie under.

use std::collections::HashMap;
use std::sync::OnceLock;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::rules::Book;
use crate::rules::rooms::Grotto;

/// How near two maps' mouths stand to be one grotto's, in m: an area's
/// alternative map draws on its base map's picture.
const SAME_MOUTH: f32 = 1.0;

/// A grotto, at its mouth.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct GrottoPin {
    /// `map#part`: the map drawing it and the part Link lands in.
    pub id: String,
    /// The map drawing it.
    pub map: String,
    /// Its mouth: x, y (up), z in m.
    pub at: [f32; 3],
}

/// Every grotto, and which holds each check and stone in each map drawing
/// it.
#[derive(Debug, Default)]
pub struct Grottos {
    pub pins: Vec<GrottoPin>,
    checks: HashMap<(String, u64), String>,
    stones: HashMap<(String, u64), String>,
}

impl Grottos {
    /// The grottos `book`'s area maps hold.
    pub fn of(book: &Book) -> Self {
        Self::of_maps(
            book.rooms
                .iter()
                .map(|r| (r.node.as_str(), r.file.grotto.as_slice())),
        )
    }

    /// The grottos of each map, by the map's name. A grotto is named by
    /// the map drawing it and the part Link lands in, in the base map's
    /// file where an alternative map draws on the same picture.
    fn of_maps<'a>(maps: impl Iterator<Item = (&'a str, &'a [Grotto])>) -> Self {
        let mut maps: Vec<(&str, &[Grotto])> = maps.collect();
        // The base map's grottos first, so its parts name them.
        maps.sort_by_key(|&(node, _)| super::art::drawn(node) != node);
        let mut out = Grottos::default();
        for (node, grottos) in maps {
            let map = super::art::drawn(node);
            for g in grottos {
                let Some(land) = g.parts.first() else {
                    continue;
                };
                let mouth = g.mouth.0;
                let same = |p: &&GrottoPin| p.map == map && dist(p.at, mouth) <= SAME_MOUTH;
                let id = match out.pins.iter().find(same) {
                    Some(p) => p.id.clone(),
                    None => {
                        let id = format!("{map}#{land}");
                        out.pins.push(GrottoPin {
                            id: id.clone(),
                            map: map.to_owned(),
                            at: mouth,
                        });
                        id
                    }
                };
                for &hash in &g.checks {
                    let key = (map.to_owned(), hash);
                    out.checks.entry(key).or_insert_with(|| id.clone());
                }
                for &s in &g.stones {
                    let key = (map.to_owned(), s);
                    out.stones.entry(key).or_insert_with(|| id.clone());
                }
            }
        }
        out
    }

    /// The grotto holding check `hash` in `map`, the map drawing it.
    pub fn check(&self, map: &str, hash: u64) -> Option<String> {
        self.checks.get(&(map.to_owned(), hash)).cloned()
    }

    /// The grotto holding the gossip stone `name` in `map`.
    pub fn stone(&self, map: &str, name: &str) -> Option<String> {
        let key = (map.to_owned(), crate::known::hash(name));
        self.stones.get(&key).cloned()
    }
}

/// The grottos of the logic built in, read once.
pub fn grottos() -> Result<&'static Grottos> {
    static GROTTOS: OnceLock<Grottos> = OnceLock::new();
    if let Some(g) = GROTTOS.get() {
        return Ok(g);
    }
    let read = Grottos::of(&Book::load()?);
    Ok(GROTTOS.get_or_init(|| read))
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    let d: f32 = (0..3).map(|i| (a[i] - b[i]).powi(2)).sum();
    d.sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::{Name, map};

    /// The word naming a grotto's checks.
    const GROTTO: &str = "Grotto";
    use crate::rules::rooms::UNDER;

    /// Mouths with no grotto under them, for a cause outside the grotto
    /// code: the child's meadow has no floor in a room under this mouth,
    /// where the adult's has.
    const NO_GROTTO: [(&Name, [f32; 3]); 1] = [(
        map::SACRED_FOREST_MEADOW_CHILD,
        [-4.1511016, 100.04277, 1.9202919],
    )];
    /// Checks in a grotto that derive puts in none, by map, for a cause
    /// outside the grotto code. The tektite grotto's crates lie on a pond
    /// floor the navmesh leaves out, so derive takes them from the field's
    /// main part (the adult's hand file says the pond's edge). Derive
    /// writes no entry for either cow.
    const STRAYS: [(&Name, &str); 8] = [
        (map::HYRULE_FIELD_CHILD, "HF Tektite Grotto Child Crate 1"),
        (map::HYRULE_FIELD_CHILD, "HF Tektite Grotto Child Crate 2"),
        (map::HYRULE_FIELD_CHILD, "HF Tektite Grotto Child Crate 3"),
        (map::HYRULE_FIELD_ADULT, "HF Tektite Grotto Adult Crate 1"),
        (map::HYRULE_FIELD_ADULT, "HF Tektite Grotto Adult Crate 2"),
        (map::HYRULE_FIELD_ADULT, "HF Tektite Grotto Adult Crate 3"),
        (map::HYRULE_FIELD_CHILD, "HF Cow Grotto Cow"),
        (map::DEATH_MOUNTAIN_TRAIL_CHILD, "DMT Cow Grotto Cow"),
    ];

    fn grotto(mouth: [f32; 3], land: u16, checks: &[u64]) -> Grotto {
        Grotto {
            mouth: crate::rules::rooms::Point(mouth),
            parts: vec![crate::rules::rooms::Key(land)],
            checks: checks.to_vec(),
            stones: vec![crate::known::hash("FakeStone")],
            origin: Default::default(),
        }
    }

    /// Kakariko's adult maps: the alternative draws on the base map's
    /// picture, and its grotto at the same mouth, landing in another part,
    /// is the base map's grotto, named by the map drawing it and the base
    /// map's part, whichever file comes first.
    #[test]
    fn a_grotto_is_named_by_the_map_drawing_it() {
        let base = [grotto([1.0, 100.0, 2.0], 7, &[5])];
        let alt = [
            grotto([1.2, 100.0, 2.0], 11, &[5, 6]),
            grotto([40.0, 100.0, 2.0], 3, &[]),
        ];
        let maps = [
            ("FakeVillage_Adult_Alternative", &alt[..]),
            ("FakeVillage_Adult", &base[..]),
        ];
        let g = Grottos::of_maps(maps.into_iter());
        let ids: Vec<(&str, &str)> = g
            .pins
            .iter()
            .map(|p| (p.id.as_str(), p.map.as_str()))
            .collect();
        assert_eq!(
            ids,
            [
                ("FakeVillage_Adult#h", "FakeVillage_Adult"),
                ("FakeVillage_Adult#d", "FakeVillage_Adult")
            ]
        );
        assert_eq!(
            g.check("FakeVillage_Adult", 6).as_deref(),
            Some("FakeVillage_Adult#h")
        );
        assert_eq!(
            g.stone("FakeVillage_Adult", "FakeStone").as_deref(),
            Some("FakeVillage_Adult#h")
        );
        assert_eq!(
            g.check("FakeVillage_Adult_Alternative", 6),
            None,
            "keyed by the drawn map"
        );
    }

    /// The check named `name`'s hash.
    fn named(name: &str) -> u64 {
        let all = crate::check_names::all().iter();
        let found = all.into_iter().find(|(_, n)| *n == name);
        *found.unwrap_or_else(|| panic!("no check {name}")).0
    }

    /// The grottos holding check `hash`, in any map.
    fn holding(g: &Grottos, hash: u64) -> Vec<&GrottoPin> {
        let ids = g.checks.iter().filter(|((_, h), _)| *h == hash);
        let pin = |id: &String| g.pins.iter().find(|p| p.id == *id);
        ids.filter_map(|(_, id)| pin(id)).collect()
    }

    /// Kakariko's open grotto lies under the back yard: its chest's pin
    /// stands at the back yard's mouth.
    #[test]
    fn a_grotto_check_is_in_the_grotto_at_its_mouth() {
        needs_names!();
        let g = grottos().unwrap();
        let held = holding(g, named("Kak Open Grotto Chest"));
        assert_eq!(held.len(), 2, "both ages' Kakariko: {held:?}");
        for pin in held {
            assert!(dist(pin.at, [-26.8, 100.0, 12.4]) < 1.0, "{pin:?}");
        }
    }

    /// The graves' mouths, the same in both ages' graveyards.
    const SHIELD_GRAVE: [f32; 3] = [21.47, 102.93114, 11.2];
    const HEART_PIECE_GRAVE: [f32; 3] = [21.394, 103.00225, 23.154];

    /// Each grave is a grotto of its own at its own mouth, and Dampe's
    /// holds his race.
    #[test]
    fn each_grave_holds_its_own_checks() {
        needs_names!();
        let g = grottos().unwrap();
        let held = |name: &str| holding(g, named(name));
        let at = |pins: &[&GrottoPin], mouth: [f32; 3]| {
            pins.iter().all(|p| dist(p.at, mouth) <= SAME_MOUTH)
        };
        let (shield, heart) = (
            held("Graveyard Shield Grave Chest"),
            held("Graveyard Heart Piece Grave Chest"),
        );
        let race = held("Graveyard Dampe Race Hookshot Chest");
        assert_eq!((shield.len(), heart.len()), (2, 2), "both ages' graveyards");
        assert!(at(&shield, SHIELD_GRAVE), "{shield:?}");
        assert!(at(&heart, HEART_PIECE_GRAVE), "{heart:?}");
        assert_eq!(race.len(), 1, "the adult's alone");
        let mut all: Vec<&str> = [&shield, &heart, &race]
            .into_iter()
            .flatten()
            .map(|p| p.id.as_str())
            .collect();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), 5, "each grave its own grotto");
        // Dampe's grave is the adult's alone: no child's grave shares its mouth.
        let dampe = race[0];
        assert!(!at(&[dampe], SHIELD_GRAVE) && !at(&[dampe], HEART_PIECE_GRAVE));
        let mut child = (g.pins.iter()).filter(|p| p.map == **map::GRAVEYARD_CHILD);
        assert!(child.clone().count() >= 2);
        assert!(
            child.all(|p| dist(p.at, dampe.at) > SAME_MOUTH),
            "{dampe:?}"
        );
    }

    /// Every mouth in a live area map has one grotto under it, no check is
    /// in two of a map's grottos, every check in a grotto lies more than
    /// [`UNDER`] under its mouth, and none named at a grotto's entrance is
    /// in one. Every check named in a grotto that
    /// lies that far under its nearest mouth is in one. (`Near X Grotto` is
    /// often a grotto's own name, so names don't mark the surface.)
    #[test]
    fn every_mouth_has_one_grotto_holding_what_lies_under_it() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        needs_names!();
        let book = Book::load().unwrap();
        let g = grottos().unwrap();
        let placed = crate::warp::placed_by_map(&romfs, |_| true).unwrap();
        let mouth = crate::known::actor::LOOK_ATTENTION_ACTOR_HIDING_HOLE_ENTRANCE;
        let mut mouths: HashMap<&str, Vec<[f32; 3]>> = HashMap::new();
        let (mut odd, mut twice) = (vec![], vec![]);
        for room in (book.rooms.iter()).filter(|r| r.live && r.leaf.contains("/map-")) {
            let held = (room.file.grotto.iter()).flat_map(|gr| &gr.checks);
            let mut seen = std::collections::HashSet::new();
            twice.extend(
                held.filter(|&&h| !seen.insert(h))
                    .map(|h| format!("{} {h}", room.node)),
            );
            let here = (placed.get(&room.node).into_iter().flatten())
                .filter(|p| **mouth == p.name)
                .map(|p| p.pose.at);
            for at in here {
                let drawn = super::super::art::drawn(&room.node);
                mouths.entry(drawn).or_default().push(at);
                let n = (room.file.grotto.iter())
                    .filter(|gr| dist(gr.mouth.0, at) <= SAME_MOUTH)
                    .count();
                if n != 1 && !NO_GROTTO.iter().any(|&(m, a)| room.node == **m && a == at) {
                    odd.push(format!("{} {at:?}: {n}", room.node));
                }
            }
        }
        let floors =
            super::super::pins::dungeon_floors(&romfs, std::path::Path::new(crate::game::DEV_DUMP))
                .unwrap();
        let every = super::super::pins::every_check(&romfs).unwrap();
        let pins = super::super::pins::pins_on(&romfs, &floors, &every).unwrap();
        let (mut high, mut entrance, mut missed) = (vec![], vec![], vec![]);
        for p in &pins {
            let Some(name) = crate::check_names::of(p.hash) else {
                continue;
            };
            let words: Vec<&str> = name.split_whitespace().collect();
            let grotto = (p.grotto.as_ref()).and_then(|id| g.pins.iter().find(|q| q.id == *id));
            if let Some(q) = grotto
                && p.at[1] >= q.at[1] - UNDER
            {
                high.push(name);
            }
            if words.windows(2).any(|w| w == [GROTTO, "Entrance"]) && grotto.is_some() {
                entrance.push(name);
            }
            let nearest = (mouths.get(p.map.as_str()).into_iter().flatten()).min_by(|a, b| {
                let flat = |m: &[f32; 3]| (m[0] - p.at[0]).hypot(m[2] - p.at[2]);
                flat(a).total_cmp(&flat(b))
            });
            let under = nearest.is_some_and(|m| p.at[1] < m[1] - UNDER);
            let stray = STRAYS.iter().any(|&(m, n)| p.map == **m && n == name);
            if words.contains(&GROTTO) && under && grotto.is_none() && !stray {
                missed.push(format!("{} {name}", p.map));
            }
        }
        assert!(
            [&odd, &missed, &twice].iter().all(|l| l.is_empty())
                && high.is_empty()
                && entrance.is_empty(),
            "mouths without one grotto: {odd:?}\nin two grottos: {twice:?}\nnot under its mouth: {high:?}\nat an entrance: {entrance:?}\nin a grotto, but in none: {missed:?}"
        );
        assert!(g.pins.len() > 20, "only {} grottos", g.pins.len());
    }
}
