//! What `logic sample`, `logic bypass` and the always list play in: a
//! dungeon or an overworld area, its checks by hash with their rule files'
//! names, and the places it keeps.

use std::collections::HashMap;

use anyhow::Result;

use super::regions::map_of;
use super::{Graph, Place, World};
use crate::checks::ItemCheck;
use crate::dungeon::Dungeon;
use crate::engine::Play;
use crate::rules::rooms::BEAN;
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

/// What one era reaches of a scope with a set of items.
pub struct Reached {
    era: Era,
    play: Play,
    /// The scope's checks among them, by hash.
    pub checks: Vec<u64>,
}

/// Whether `n` is a dungeon's place: a room of its map, `{node}#{room}`,
/// or its boss's room.
fn dungeons(n: &str) -> bool {
    Dungeon::holding(map_of(n)).is_some()
}

/// The area places every edge into comes from a place `kept` keeps or
/// from one so found, and that `kept` leads to: the ledges only a
/// dungeon's exits reach. The largest such set, so ledges linked to each
/// other still count. A place counts only when its other age's does too,
/// wherever anything leads to that one: the ground a child steps onto out
/// of a dungeon's door is no ledge of the dungeon's when an adult walks
/// there from town.
fn only_from(world: &Graph, kept: &[bool]) -> Vec<bool> {
    let mut into = vec![Vec::new(); world.places.len()];
    world.edges.iter().for_each(|e| into[e.to].push(e.from));
    let mut ages: HashMap<&str, Vec<usize>> = HashMap::new();
    let aged = world.places.iter().enumerate();
    aged.for_each(|(i, p)| ages.entry(&p.0).or_default().push(i));
    let mut only: Vec<bool> = (world.places.iter().enumerate())
        .map(|(i, p)| !kept[i] && !into[i].is_empty() && !dungeons(&p.0))
        .collect();
    let mut shrank = true;
    while shrank {
        shrank = false;
        for (i, ins) in into.iter().enumerate() {
            let ok = |f: &Option<usize>| f.is_some_and(|f| kept[f] || only[f]);
            let both = |&t: &usize| only[t] || into[t].is_empty();
            if only[i] && !(ins.iter().all(ok) && ages[world.places[i].0.as_str()].iter().all(both))
            {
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

/// Which of `places` are `d`'s own: its map's, each room of it, and its
/// boss's room.
fn own(places: &[Place], d: Dungeon) -> Vec<bool> {
    let (node, boss) = (d.name().get(), d.boss().map(|b| b.get()));
    let own = |(n, _): &Place| {
        n == node
            || n.strip_prefix(node).is_some_and(|r| r.starts_with('#'))
            || Some(n.as_str()) == boss
    };
    places.iter().map(own).collect()
}

/// The dungeon each check is inside: its area's, or the one whose exits
/// alone lead to it, as the Colossus's hands are the Spirit Temple's
/// ([`only_from`]). What a pick that keeps an item in its own dungeon
/// reads, one list for every such pick.
#[derive(Clone, Debug, Default)]
pub struct Inside(HashMap<u64, Dungeon>);

impl Inside {
    /// Where each of `checks` is in `world`.
    pub fn of(world: &Graph, checks: &[ItemCheck]) -> Self {
        let mut inside = HashMap::new();
        for &d in Dungeon::ALL {
            let area = d.area();
            let by_area = checks.iter().filter(|c| c.area == area);
            inside.extend(by_area.map(|c| (c.hash, d)));
            let only = only_from(world, &own(&world.places, d));
            let led = world.locations.iter().filter(|l| only[l.place]);
            inside.extend(led.map(|l| (l.hash, d)));
        }
        Self(inside)
    }

    /// The dungeon the check `hash` is inside, if it's in one.
    pub fn dungeon(&self, hash: u64) -> Option<Dungeon> {
        self.0.get(&hash).copied()
    }
}

impl FromIterator<(u64, Dungeon)> for Inside {
    fn from_iter<I: IntoIterator<Item = (u64, Dungeon)>>(inside: I) -> Self {
        Self(inside.into_iter().collect())
    }
}

impl<'w> Scope<'w> {
    /// The scope of `id`: a dungeon by its id (`deku-tree`), or an
    /// overworld area by its folder (`kokiri-forest`).
    pub fn of(world: &'w World, book: &Book, ctx: &Ctx, id: &str) -> Result<Self> {
        let places = &world.places;
        let (enter, checks, kept, from) = match Dungeon::from_word(id) {
            Some(d) => {
                let node = d.name().get();
                let mut kept = own(places, d);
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
    pub fn eras(&self, hash: u64) -> Vec<Era> {
        Era::BOTH
            .into_iter()
            .filter(|&era| {
                (self.world.locations.iter()).any(|l| {
                    l.hash == hash && self.kept[l.place] && self.world.places[l.place].1 == era
                })
            })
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

    /// What each era reaches holding `have`, without leaving the scope, or
    /// `None` for an era with no way in. The child plays first: a bean he
    /// plants grows the adult's ride.
    pub fn sample(&self, have: &Have) -> [Option<Reached>; 2] {
        let mut start = have.clone();
        Era::BOTH.map(|era| {
            let from = &self.from[era as usize];
            if from.is_empty() {
                return None;
            }
            let inside = |i| self.inside(i, era);
            let play = (self.world).play_in(from, &inside, &|_| true, &start, &HashMap::new());
            let beans = play.have.flags().iter().filter(|f| f.starts_with(BEAN));
            beans.for_each(|bean| start.set(bean));
            let mut checks: Vec<u64> = (play.reached.iter().copied())
                .filter(|h| self.checks.contains_key(h))
                .collect();
            checks.sort_unstable();
            Some(Reached { era, play, checks })
        })
    }

    /// The places `reached` sees, by name.
    pub fn places(&self, reached: &Reached) -> Vec<&'w str> {
        let from = &self.from[reached.era as usize];
        let inside = |i| self.inside(i, reached.era);
        let seen = self.world.seen_in(from, &inside, &reached.play.have);
        (self.world.places.iter().zip(seen))
            .filter(|(_, seen)| *seen)
            .map(|((name, _), _)| name.as_str())
            .collect()
    }

    /// The places that hold check `hash`, each with its era.
    pub fn holding(&self, hash: u64) -> Vec<(&'w str, Era)> {
        (self.world.locations.iter())
            .filter(|l| l.hash == hash)
            .map(|l| &self.world.places[l.place])
            .map(|(name, era)| (name.as_str(), *era))
            .collect()
    }
}

#[cfg(test)]
mod tests {

    use super::*;

    use crate::rules::Need;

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
        let world = Graph {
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
            start: 3,
            ..Default::default()
        };
        let kept = [true, false, false, false, false, false];
        assert_eq!(
            only_from(&world, &kept),
            [false, true, true, false, false, false]
        );
    }

    #[test]
    fn ground_the_other_age_walks_to_is_not_the_dungeon_s() {
        use super::super::Edge;
        let edge = |from, to| Edge {
            from: Some(from),
            to,
            need: Need::Always,
            words: None,
        };
        let aged = |name: &str| Era::BOTH.map(|era| (name.to_owned(), era));
        let yard = |town: Option<usize>| {
            // The castle's door opens onto the yard at both ages.
            let mut world = Graph {
                places: [aged("FakeCastle"), aged("FakeYard")].concat(),
                edges: vec![edge(0, 2), edge(1, 3)],
                ..Default::default()
            };
            // Only an adult walks there from town.
            world.places.push(("FakeTown".to_owned(), Era::Adult));
            world.edges.extend(town.map(|t| edge(4, t)));
            only_from(&world, &[true, true, false, false, false])
        };
        assert_eq!(yard(None), [false, false, true, true, false]);
        assert_eq!(yard(Some(3)), [false; 5]);
    }
}
