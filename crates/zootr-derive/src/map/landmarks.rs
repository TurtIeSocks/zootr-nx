//! What on a map asks a skill of Link, from what derive already reads
//! (landmark derive spec, phase 0): obstacles and switches with a need,
//! small-key doors, climbs, crawlspaces, water and Hookshot targets, each
//! with the derived links that name it.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use anyhow::Result;
use oot_api::Ability;
use ounce_formats::murmur3;
use ounce_romfs::Romfs;
use serde::Serialize;

use super::rooms::LOCK as CHAIN;
use crate::nav::Level;
use crate::nav::bounds::rooms_on;
use zootr_game::known::{MapName, actor};
use zootr_logic::keys::doors;
use zootr_logic::rules::Book;
use zootr_logic::rules::kinds::{Kind, Sets};
use zootr_logic::rules::rooms::{LOCK, room_part};

/// What a landmark is, for its icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "kebab-case")]
pub enum Sort {
    Door,
    Hookshot,
    Climb,
    Crawl,
    Water,
    /// Where a Gold Skulltula hides until Link rolls into its tree or
    /// drops bugs on its soil.
    Hidden,
    /// Something in the way: a rock, a crack, a block, a web.
    Obstacle,
    /// Something to hit or light: a switch, a torch.
    Switch,
}

/// One landmark.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Landmark {
    /// Its placement's hash, as a link's `why` names it. A small-key
    /// door's is its door's, as its `lock:` word names it.
    pub id: String,
    pub sort: Sort,
    /// Its actor's name.
    pub name: String,
    /// What getting past or using it needs.
    pub needs: String,
    pub at: [f32; 3],
    /// The floor it stands on, as pins name it (`1F`). None off a dungeon.
    pub floor: Option<String>,
    /// The derived and hand links that name it.
    pub links: Vec<Through>,
}

/// A link through a landmark.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Through {
    /// Parts as a room file writes them (`12b`).
    pub from: String,
    pub to: String,
    pub via: String,
    pub needs: String,
}

/// How far a Gold Skulltula hiding under soil stands from it, in m. One
/// hiding with no soil this near hides in a tree.
const SOIL: f32 = 2.0;

/// Switches that are a foe or a chore, not a landmark of the map.
fn kept(needs: &str) -> bool {
    !(needs == "always" || needs.starts_with("kill-") || needs == Ability::BreakGrass.word())
}

/// The kind tables by actor name hash.
fn by_hash(book: &Book) -> HashMap<u32, &Kind> {
    book.kinds.iter().map(|k| (k.hash, k)).collect()
}

/// `map`'s landmarks, each with the links among `book`'s rooms there that
/// name it.
pub fn landmarks(romfs: &Romfs, game: &Path, map: &MapName, book: &Book) -> Result<Vec<Landmark>> {
    let level = Level::of(romfs, game, map)?;
    let kinds = by_hash(book);
    let mut out = vec![];
    let mut mark = |sort, name: &str, needs: &str, at, id: Option<u64>| {
        out.push(Landmark {
            id: id.map(|h| h.to_string()).unwrap_or_default(),
            sort,
            name: name.to_owned(),
            needs: needs.to_owned(),
            at,
            floor: None,
            links: vec![],
        })
    };
    let hidden = zootr_game::placed::pops_out(romfs, map)?;
    let soils: Vec<[f32; 3]> = (level.placed.iter())
        .filter(|p| p.name == **actor::OBJ_SMALL_FARM_A_01)
        .map(|p| p.pose.at)
        .collect();
    for p in &level.placed {
        if p.hash.is_some_and(|h| hidden.contains(&h)) {
            let [x, _, z] = p.pose.at;
            let soil = (soils.iter()).any(|t| (t[0] - x).hypot(t[2] - z) < SOIL);
            let needs = if soil { "bugs" } else { Ability::Roll.word() };
            mark(Sort::Hidden, &p.name, needs, p.pose.at, p.hash);
        } else if p.name.contains("HookShotTarget") {
            let needs = Ability::Hookshot.word();
            mark(Sort::Hookshot, &p.name, needs, p.pose.at, p.hash);
        } else if let Some(k) = kinds.get(&murmur3(&p.name))
            && kept(&k.needs)
            && !p.name.contains("CrawlHole")
            && !p.name.contains(CHAIN)
        {
            let sort = match k.sets {
                Sets::Opens => Sort::Obstacle,
                _ => Sort::Switch,
            };
            mark(sort, &p.name, &k.needs, p.pose.at, p.hash);
        }
    }
    let at: HashMap<u64, [f32; 3]> = (level.placed.iter())
        .filter_map(|p| Some((p.hash?, p.pose.at)))
        .collect();
    let mut seen = BTreeSet::new();
    for (lock, door) in doors::doors(&level.placed) {
        if seen.insert(door) {
            let p = at.get(&lock).copied().unwrap_or_default();
            mark(
                Sort::Door,
                "small-key door",
                &format!("{LOCK}{door}"),
                p,
                Some(door),
            );
        }
    }
    for c in &level.climbs {
        mark(Sort::Climb, &c.name, "climb", c.foot, c.hash);
    }
    for c in &level.crawls {
        mark(Sort::Crawl, "crawlspace", "child", c.ends[0], c.hash);
    }
    for w in &level.waters {
        let n = w.corners.len() as f32;
        let sum = |k: usize| w.corners.iter().map(|c| c[k]).sum::<f32>() / n;
        mark(
            Sort::Water,
            &w.name,
            Ability::Swim.word(),
            [sum(0), w.surface, sum(1)],
            w.hash,
        );
    }
    let rooms = rooms_on(book, map);
    for l in &mut out {
        if l.id.is_empty() {
            continue;
        }
        let through: BTreeSet<Through> = (rooms.iter())
            .flat_map(|r| r.file.link.iter().map(move |k| (r.file.room, k)))
            .filter(|(_, k)| k.why.contains(&l.id) || k.needs.contains(&l.id))
            .map(|(room, k)| Through {
                from: room_part(room, k.from),
                to: room_part(k.to, k.to_part),
                via: k.via.word().to_owned(),
                needs: k.needs.clone(),
            })
            .collect();
        l.links = through.into_iter().collect();
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use oot_api::Placement;

    use super::*;

    #[test]
    fn a_foe_or_a_free_switch_is_no_landmark() {
        assert!(!kept("always"));
        assert!(!kept("kill-keese"));
        assert!(!kept(Ability::BreakGrass.word()));
        assert!(kept(Ability::Smash.word()));
        assert!(kept("sticks or fire"));
    }

    /// The maintainer's drawing of Hyrule Castle marks eight gates on its
    /// spine (2026-12-13). Seven are an object at the spot, each a
    /// landmark here; the eighth, a jump, is a gap with no object.
    #[test]
    fn hyrule_castle_holds_the_gates_of_the_maintainers_drawing() {
        use zootr_game::known::map::HYRULE_CASTLE;
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let game = Path::new(zootr_game::game::DEV_DUMP);
        let book = Book::load().unwrap();
        let marks = landmarks(&romfs, game, HYRULE_CASTLE, &book).unwrap();
        let near = |sort: Sort, needs: &str, x: f32, z: f32| {
            marks.iter().any(|m| {
                m.sort == sort && m.needs == needs && (m.at[0] - x).hypot(m.at[2] - z) < 3.0
            })
        };
        let gates = [
            ("climb by the entrance", Sort::Climb, "climb", 29.9, -21.9),
            ("climb on the west wall", Sort::Climb, "climb", -18.9, -88.5),
            (
                "the tree to roll into",
                Sort::Hidden,
                Ability::Roll.word(),
                -12.4,
                -94.9,
            ),
            (
                "Song of Storms",
                Sort::Obstacle,
                Ability::SongOfStorms.word(),
                35.9,
                -106.2,
            ),
            (
                "the boxes to push",
                Sort::Obstacle,
                Ability::Push.word(),
                31.6,
                -145.1,
            ),
            (
                "the wall to smash",
                Sort::Obstacle,
                Ability::Smash.word(),
                67.5,
                -63.2,
            ),
        ];
        for (what, sort, needs, x, z) in gates {
            assert!(near(sort, needs, x, z), "{what}");
        }
        assert!(marks.iter().any(|m| m.sort == Sort::Water), "the moat");
        // The drawn links ask `smash` of the fountain's zone and name no
        // placement, so the crack is a landmark with no link of its own.
        let crack = Placement::HCStormsGrottoWallCrack.hash().to_string();
        assert!(marks.iter().any(|m| m.id == crack), "the grotto's crack");
    }
}
