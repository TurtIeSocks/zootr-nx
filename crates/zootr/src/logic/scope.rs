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

/// Whether `n` is a dungeon's place: a room of its map, `{node}#{room}`,
/// or its boss's room.
fn dungeons(n: &str) -> bool {
    let node = n.split_once('#').map_or(n, |(node, _)| node);
    DUNGEONS
        .iter()
        .any(|d| d.node == node || d.boss.is_some_and(|b| b == node))
}

/// The area places every edge into comes from a place `kept` keeps or
/// from one so found, and that `kept` leads to: the ledges only a
/// dungeon's exits reach. The largest such set, so ledges linked to each
/// other still count.
fn only_from(world: &World, kept: &[bool]) -> Vec<bool> {
    let mut into = vec![Vec::new(); world.places.len()];
    world.edges.iter().for_each(|e| into[e.to].push(e.from));
    let mut only: Vec<bool> = (world.places.iter().enumerate())
        .map(|(i, p)| !kept[i] && !into[i].is_empty() && !dungeons(&p.0))
        .collect();
    let mut shrank = true;
    while shrank {
        shrank = false;
        for (i, ins) in into.iter().enumerate() {
            let ok = |f: &Option<usize>| f.is_some_and(|f| kept[f] || only[f]);
            if only[i] && !ins.iter().all(ok) {
                only[i] = false;
                shrank = true;
            }
        }
    }
    // Among those, the ones a way from `kept` leads to.
    let mut led = vec![false; world.places.len()];
    let mut grew = true;
    while grew {
        grew = false;
        for e in &world.edges {
            let from = e.from.is_some_and(|f| kept[f] || led[f]);
            if only[e.to] && !led[e.to] && from {
                led[e.to] = true;
                grew = true;
            }
        }
    }
    led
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
                let mut kept: Vec<bool> = (places.iter())
                    .map(|(n, _)| {
                        n == node
                            || n.strip_prefix(node).is_some_and(|r| r.starts_with('#'))
                            || Some(n.as_str()) == boss
                    })
                    .collect();
                let mut checks: HashMap<u64, String> = (book.rooms.iter())
                    .filter(|r| r.node == node)
                    .flat_map(|r| r.file.check.iter().map(|c| (c.hash, c.name.clone())))
                    .collect();
                // The area places only its exits reach, like the Colossus
                // hands' ledges, with their checks.
                let only = only_from(world, &kept);
                let name = |h| book.check(h).map_or(String::new(), |c| c.name.clone());
                for l in world.locations.iter().filter(|l| only[l.place]) {
                    checks.entry(l.hash).or_insert_with(|| name(l.hash));
                }
                (kept.iter_mut().zip(only)).for_each(|(k, o)| *k |= o);
                let at = |era| {
                    let at = places.iter().position(|p| p.0 == node && p.1 == era);
                    at.into_iter().collect()
                };
                // Play starts inside, past the door that carries this rule.
                let enter = Some(book.inside(node, ctx)?);
                (enter, checks, kept, [at(Era::Child), at(Era::Adult)])
            }
            None => {
                let kept: Vec<bool> = (places.iter())
                    .map(|(n, _)| !dungeons(n) && super::regions::area(n) == id)
                    .collect();
                let name = |h| book.check(h).map_or(String::new(), |c| c.name.clone());
                let checks: HashMap<u64, String> = (world.locations.iter())
                    .filter(|l| kept[l.place])
                    .map(|l| (l.hash, name(l.hash)))
                    .collect();
                anyhow::ensure!(!checks.is_empty(), "no dungeon or area `{id}`");
                // A dungeon's exits are no way in, as vanilla reaches them
                // only by glitches or tricks, unless the seed moved one here.
                let from_ok =
                    |f: usize, t: usize| !dungeons(&places[f].0) || world.moved.contains(&(f, t));
                // An area's other era is past the Temple of Time, outside it.
                let ways_in =
                    |era| world.arrivals(era, &|i| kept[i] && places[i].1 == era, &from_ok);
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

    use oot_api::{Area, Check};

    use super::*;
    use crate::fill;
    use crate::known::{Name, map};
    use crate::rules::Need;
    use crate::vocab::Item;

    #[test]
    fn an_area_samples_its_maps_checks_from_every_way_in() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = Book::load().unwrap();
        let new_game = crate::settings::NewGame::default();
        let ctx = Ctx::unrolled(&new_game);
        let mut every = crate::roster::all(&romfs).unwrap();
        every.extend(crate::pickups::every(&romfs).unwrap());
        let world = World::build(&romfs, &book, &ctx, &every).unwrap();
        let scope = |id| Scope::new(&world, &book, &ctx, None, id);
        let forest = scope(Area::KokiriForest.word()).unwrap();
        // The Kokiri Sword chest, behind the child's crawlspace.
        let sword = Check::KFKokiriSwordChest.hash();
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
        let trail = scope(Area::DeathMountainTrail.word()).unwrap();
        assert_eq!(trail.eras(Check::DMTCowGrottoAdultGrass.hash()), ["adult"]);
        assert_eq!(trail.eras(Check::DMTCowGrottoChildGrass.hash()), ["child"]);
        let fortress = scope(Area::GerudoFortress.word()).unwrap();
        assert!(
            fortress.from[Era::Child as usize].is_empty(),
            "the adult's map alone"
        );
        assert!(!fortress.from[Era::Adult as usize].is_empty());
        assert!(
            scope(&crate::rules::rooms::folder(
                crate::known::map::INSIDE_THE_DEKU_TREE.get()
            ))
            .is_err(),
            "a dungeon goes by its id"
        );
    }

    /// The Spirit Temple's hand chests, on the Colossus statue's hands.
    const HANDS: [Check; 2] = [
        Check::SpiritTempleSilverGauntletsChest,
        Check::SpiritTempleMirrorShieldChest,
    ];

    /// The part of `map`'s place `n` (`d` for `{map}#01d`), if it's one.
    fn part<'n>(n: &'n str, map: &Name) -> Option<&'n str> {
        let rest = n.strip_prefix(map.get())?.strip_prefix('#')?;
        Some(rest.trim_start_matches(|c: char| c.is_ascii_digit()))
    }

    /// Whether `n` is a Colossus hand ledge, part `d` or `h` of either map.
    fn ledge(n: &str) -> bool {
        [map::DESERT_COLOSSUS_CHILD, map::DESERT_COLOSSUS_ADULT]
            .iter()
            .any(|m| matches!(part(n, m), Some("d" | "h")))
    }

    /// Every item word three times over and every small key, as `logic
    /// sample` holds them.
    fn everything(new_game: &crate::settings::NewGame) -> Have {
        let mut have = fill::start(new_game);
        (crate::keys::SINGLES.iter()).for_each(|k| (0..9).for_each(|_| have.add(k)));
        for (_, actor) in Item::all_held() {
            (0..3).for_each(|_| have.add(actor.get()));
        }
        have
    }

    /// The checks `scope` reaches at either era holding everything.
    fn reached(world: &World, scope: &Scope, have: &Have) -> Vec<u64> {
        let mut got = Vec::new();
        for era in Era::BOTH {
            let (from, inside) = (&scope.from[era as usize], |i| scope.inside(i, era));
            let play = world.play_in(from, &inside, &|_| true, have, &HashMap::new());
            got.extend(play.reached);
        }
        got
    }

    #[test]
    fn ledges_linked_to_each_other_stay_the_dungeon_s() {
        use super::super::Edge;
        let place = |name: &str| (name.to_owned(), Era::Adult);
        let edge = |from, to| Edge {
            from,
            to,
            need: Need::Always,
            words: None,
        };
        let world = World {
            places: [
                "FakeTemple",
                "FakeHill#01d",
                "FakeHill#01h",
                "FakeHill",
                "FakeHill#01x",
                "FakeHill#01y",
            ]
            .map(place)
            .to_vec(),
            // The temple's two hands, a link both ways between them, the
            // hill's own warp, and two ledges only each other reaches.
            edges: vec![
                edge(Some(0), 1),
                edge(Some(0), 2),
                edge(Some(1), 2),
                edge(Some(2), 1),
                edge(Some(2), 3),
                edge(None, 3),
                edge(Some(4), 5),
                edge(Some(5), 4),
            ],
            vias: vec![],
            moved: Default::default(),
            starts: Default::default(),
            locations: vec![],
            sources: vec![],
            obstacles: Default::default(),
            goal: vec![],
            start: 3,
        };
        let kept = [true, false, false, false, false, false];
        assert_eq!(
            only_from(&world, &kept),
            [false, true, true, false, false, false]
        );
    }

    #[test]
    fn an_area_skips_a_dungeon_s_exits() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = Book::load().unwrap();
        let new_game = crate::settings::NewGame::default();
        let ctx = Ctx::unrolled(&new_game);
        let mut every = crate::roster::all(&romfs).unwrap();
        every.extend(crate::pickups::every(&romfs).unwrap());
        let world = World::build(&romfs, &book, &ctx, &every).unwrap();
        let colossus = Scope::new(&world, &book, &ctx, None, Area::DesertColossus.word()).unwrap();
        let from: Vec<&str> = (colossus.from.iter().flatten())
            .map(|&i| world.places[i].0.as_str())
            .collect();
        assert!(!from.is_empty(), "the Colossus has ways in");
        assert!(
            !from.iter().any(|n| ledge(n)),
            "no hand ledge is a way in: {from:?}"
        );
        let got = reached(&world, &colossus, &everything(&new_game));
        assert!(
            HANDS.iter().all(|h| !got.contains(&h.hash())),
            "neither hand chest from the Colossus"
        );
    }

    #[test]
    fn a_dungeon_keeps_the_ledges_only_it_reaches() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = Book::load().unwrap();
        let new_game = crate::settings::NewGame::default();
        let ctx = Ctx::unrolled(&new_game);
        let mut every = crate::roster::all(&romfs).unwrap();
        every.extend(crate::pickups::every(&romfs).unwrap());
        let world = World::build(&romfs, &book, &ctx, &every).unwrap();
        let spirit = Scope::of(&world, &book, &ctx, "spirit-temple").unwrap();
        let ledges: Vec<usize> = (0..world.places.len())
            .filter(|&i| ledge(&world.places[i].0))
            .collect();
        assert_eq!(ledges.len(), 4, "both parts in both maps");
        assert!(
            ledges.iter().all(|&i| spirit.kept[i]),
            "the temple keeps them"
        );
        assert!(HANDS.iter().all(|h| spirit.checks.contains_key(&h.hash())));
        let got = reached(&world, &spirit, &everything(&new_game));
        assert!(
            HANDS.iter().all(|h| got.contains(&h.hash())),
            "both hand chests past the temple"
        );
        let colossus = |n: &str| {
            [map::DESERT_COLOSSUS_CHILD, map::DESERT_COLOSSUS_ADULT]
                .iter()
                .any(|m| n.starts_with(m.get()))
        };
        // Below the right hand, a drop from it alone: kept, but empty.
        let other: Vec<&str> = (0..world.places.len())
            .filter(|&i| spirit.kept[i] && !ledges.contains(&i))
            .filter(|&i| colossus(&world.places[i].0))
            .filter(|&i| world.locations.iter().any(|l| l.place == i))
            .map(|i| world.places[i].0.as_str())
            .collect();
        assert!(other.is_empty(), "no other Colossus check: {other:?}");
    }

    #[test]
    fn the_colossus_hands_join_as_played() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = Book::load().unwrap();
        let new_game = crate::settings::NewGame::default();
        let ctx = Ctx::unrolled(&new_game);
        let world =
            World::build(&romfs, &book, &ctx, &crate::roster::all(&romfs).unwrap()).unwrap();
        let hand = |key| {
            (0..world.places.len())
                .find(|&i| part(&world.places[i].0, map::DESERT_COLOSSUS_ADULT) == Some(key))
                .unwrap()
        };
        let (gauntlets, mirror) = (hand("d"), hand("h"));
        // Between the two hands alone, never back through the temple.
        let hands = |i| i == gauntlets || i == mirror;
        let reaches = |from, to, have: &Have| world.seen_in(&[from], &hands, have)[to];
        let mut have = fill::start(&new_game);
        assert!(reaches(mirror, gauntlets, &have), "off the ledge");
        have.add(Item::Hookshot.held().unwrap().get());
        assert!(!reaches(gauntlets, mirror, &have), "no chest to hook yet");
        have.set("#cfc0e03b");
        assert!(
            reaches(gauntlets, mirror, &have),
            "hooked to the dropped chest"
        );
    }

    #[test]
    fn a_moved_dungeon_exit_is_a_way_in() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        use crate::entrances::{Entrances, Table};
        let book = Book::load().unwrap();
        let ctx = Ctx::unrolled(&crate::settings::NewGame::default());
        let table = Table::read(&romfs).unwrap();
        let doors = Entrances::swapped(&table, "spirit-temple", "ice-cavern");
        let lands = |doors| {
            let world = super::super::exits::tests::shuffled(&romfs, doors, &[]);
            let fountain =
                Scope::new(&world, &book, &ctx, None, Area::ZoraFountain.word()).unwrap();
            (fountain.from[Era::Adult as usize].iter())
                .any(|&i| part(&world.places[i].0, map::ZORA_FOUNTAIN_ADULT) == Some("h"))
        };
        assert!(lands(doors), "the Spirit Temple's exit lands in part h");
        assert!(
            !lands(Entrances::default()),
            "the Ice Cavern's exit doesn't count"
        );
    }
}
