//! What `logic sample`, `logic bypass` and the always list play in: a
//! dungeon or an overworld area, its checks by hash with their rule files'
//! names, and the places it keeps.

use std::collections::HashMap;

use anyhow::Result;

use super::World;
use crate::entrances::{DUNGEONS, Dungeon};
use crate::rules::{Book, Ctx, Have, Need};
use crate::world::Era;

pub struct Scope<'w> {
    world: &'w World,
    /// The dungeon's inside rule, or `None` for an area.
    pub enter: Option<Need>,
    pub checks: HashMap<u64, String>,
    /// Whether each place is the dungeon's or the area's, in either era.
    pub kept: Vec<bool>,
    /// Where play starts in each era: the dungeon's entrance, or every way
    /// into the area's maps.
    pub from: [Vec<usize>; 2],
}

/// The dungeon `id` names (`deku-tree`), if it names one.
pub fn dungeon(id: &str) -> Option<&'static Dungeon> {
    DUNGEONS.iter().find(|d| d.id == id)
}

impl<'w> Scope<'w> {
    /// The scope of `id`: a dungeon by its id (`deku-tree`), or an
    /// overworld area by its folder (`kokiri-forest`).
    pub fn of(world: &'w World, book: &Book, ctx: &Ctx, id: &str) -> Result<Self> {
        Self::new(world, book, ctx, dungeon(id), id)
    }

    pub fn new(
        world: &'w World,
        book: &Book,
        ctx: &Ctx,
        dungeon: Option<&'static Dungeon>,
        id: &str,
    ) -> Result<Self> {
        let places = &world.places;
        let (enter, checks, kept, from) = match dungeon {
            Some(d) => {
                let (node, boss) = (d.node.get(), d.boss.map(|b| b.get()));
                let kept = (places.iter())
                    .map(|(n, _)| {
                        n == node
                            || n.strip_prefix(node).is_some_and(|r| r.starts_with('#'))
                            || Some(n.as_str()) == boss
                    })
                    .collect();
                let checks = (book.rooms.iter())
                    .filter(|r| r.node == node)
                    .flat_map(|r| r.file.check.iter().map(|c| (c.hash, c.name.clone())))
                    .collect();
                let at = |era| {
                    let at = places.iter().position(|p| p.0 == node && p.1 == era);
                    at.into_iter().collect()
                };
                // Play starts inside, past the door that carries this rule.
                let enter = Some(book.inside(node, ctx)?);
                (enter, checks, kept, [at(Era::Child), at(Era::Adult)])
            }
            None => {
                // A dungeon room's place is its map's, `{node}#{room}`.
                let dungeon = |n: &str| {
                    let node = n.split_once('#').map_or(n, |(node, _)| node);
                    DUNGEONS.iter().any(|d| d.node == node)
                };
                let kept: Vec<bool> = (places.iter())
                    .map(|(n, _)| !dungeon(n) && super::regions::area(n) == id)
                    .collect();
                let name = |h| book.check(h).map_or(String::new(), |c| c.name.clone());
                let checks: HashMap<u64, String> = (world.locations.iter())
                    .filter(|l| kept[l.place])
                    .map(|l| (l.hash, name(l.hash)))
                    .collect();
                anyhow::ensure!(!checks.is_empty(), "no dungeon or area `{id}`");
                // An area's other era is past the Temple of Time, outside it.
                let ways_in = |era| world.arrivals(era, &|i| kept[i] && places[i].1 == era);
                let from = [ways_in(Era::Child), ways_in(Era::Adult)];
                (None, checks, kept, from)
            }
        };
        Ok(Scope {
            world,
            enter,
            checks,
            kept,
            from,
        })
    }

    /// The eras whose maps hold the check: a grass tuft in an adult map is
    /// the adult's alone, and no item set makes it the child's.
    pub fn eras(&self, hash: u64) -> Vec<String> {
        Era::BOTH
            .into_iter()
            .filter(|&era| {
                (self.world.locations.iter()).any(|l| {
                    l.hash == hash && self.kept[l.place] && self.world.places[l.place].1 == era
                })
            })
            .map(|era| era.to_string())
            .collect()
    }

    /// Whether play at `era` may go to the place at `i`.
    pub fn inside(&self, i: usize, era: Era) -> bool {
        self.kept[i] && (self.enter.is_some() || self.world.places[i].1 == era)
    }

    /// Whether `have` lets `era` in: the dungeon's inside rule, or for an
    /// area, whether it has a way in at that era.
    pub fn lets_in(&self, have: &Have, era: Era) -> bool {
        match &self.enter {
            Some(enter) => enter.met(have, era),
            None => !self.from[era as usize].is_empty(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::{checks, fill};

    #[test]
    fn an_area_samples_its_maps_checks_from_every_way_in() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = Book::load().unwrap();
        let new_game = crate::settings::NewGame::default();
        let ctx = Ctx::new(&new_game);
        let mut every = checks::all(&romfs).unwrap();
        every.extend(crate::pickups::every(&romfs).unwrap());
        let world = World::build(&romfs, &book, &ctx, &every).unwrap();
        let scope = |id| Scope::new(&world, &book, &ctx, None, id);
        let forest = scope("kokiri-forest").unwrap();
        // The Kokiri Sword chest, behind the child's crawlspace.
        let sword = 16757992849254467386;
        assert!(forest.checks.contains_key(&sword));
        assert!(
            forest.from.iter().all(|f| !f.is_empty()),
            "both ages walk in"
        );
        let reached = |era: Era| {
            let inside = |i| forest.inside(i, era);
            let from = &forest.from[era as usize];
            let have = fill::start(&new_game);
            (world.play_in(from, &inside, &|_| true, &have, &HashMap::new())).reached
        };
        assert!(reached(Era::Child).contains(&sword));
        assert!(
            !reached(Era::Adult).contains(&sword),
            "not through the child's map"
        );
        // The cow grotto's adult grass and child grass: each in one map.
        let trail = scope("death-mountain-trail").unwrap();
        assert_eq!(trail.eras(11830620217139163618), ["adult"]);
        assert_eq!(trail.eras(4790064441201624663), ["child"]);
        let fortress = scope("gerudo-fortress").unwrap();
        assert!(
            fortress.from[Era::Child as usize].is_empty(),
            "the adult's map alone"
        );
        assert!(!fortress.from[Era::Adult as usize].is_empty());
        assert!(
            scope("inside-the-deku-tree").is_err(),
            "a dungeon goes by its id"
        );
    }
}
