//! The boss doorways (boss entrances spec). A boss's room is part of its
//! dungeon's map, so its way in is a room link: here each such link is a
//! door of the entrance table instead ([`crate::entrances::boss`]),
//! whether or not the doors shuffle. The way in asks the dungeon's route,
//! its boss key and its small keys. The rooms past it ask none of them,
//! since Link may have come through another dungeon's door.

use anyhow::{Context, Result};

use super::rooms::{Part, RoomPlaces};
use super::worst;
use crate::entrances::{self, DUNGEONS, Role};
use crate::keys;
use crate::rules::rooms::heat::TUNIC;
use crate::rules::rooms::{Key, Link, MAIN, Room};
use crate::rules::{Book, Ctx, Expr, Need};
use crate::world::Era;

/// One dungeon's doorway, in its rooms.
struct Doorway {
    /// The part Link stands in before the door.
    hall: Part,
    /// The rooms past it, the one it opens into first.
    rooms: &'static [u8],
}

/// Each doorway, in [`DUNGEONS`]' order.
const DOORWAYS: [Doorway; 8] = [
    doorway(9, MAIN, &[10]),
    // The cracked floor, then King Dodongo's room under it.
    doorway(19, MAIN, &[21, 22]),
    doorway(16, MAIN, &[15]),
    doorway(27, MAIN, &[29]),
    doorway(2, MAIN, &[33]),
    doorway(11, MAIN, &[23]),
    // The ledge over Bongo Bongo's hole, then his room.
    doorway(22, MAIN, &[23, 24]),
    // Part `d` of the statue hall, the Iron Knuckle's room, then
    // Twinrova's.
    doorway(7, Key(3), &[32, 33]),
];

const fn doorway(hall: u32, part: Key, rooms: &'static [u8]) -> Doorway {
    Doorway {
        hall: (hall, part),
        rooms,
    }
}

/// The doorway of the dungeon at `node`, with its number in [`DUNGEONS`].
fn of(node: &str) -> Option<(usize, &'static Doorway)> {
    const ALL: &[Doorway] = &DOORWAYS;
    let d = DUNGEONS.iter().position(|d| d.node == node)?;
    Some((d, ALL.get(d)?))
}

impl Doorway {
    /// Whether room `r` is past it.
    fn past(&self, r: u32) -> bool {
        self.rooms.iter().any(|&p| u32::from(p) == r)
    }

    /// The part the door opens into.
    fn room(&self) -> Part {
        (self.rooms[0].into(), MAIN)
    }
}

/// The rooms past the boss doorway of the dungeon at `node`, which the hook
/// reads too ([`crate::return_start::fixed_starts`]).
pub(crate) fn rooms(node: &str) -> &'static [u8] {
    of(node).map_or(&[], |(_, d)| d.rooms)
}

/// Whether `link` of `room` goes through its dungeon's boss doorway.
pub(super) fn crosses(room: &Room, link: &Link) -> bool {
    of(&room.node).is_some_and(|(_, d)| d.past(room.file.room) != d.past(link.to))
}

/// The part each arrival point of `node`'s boss doorway is in, by name.
pub(super) fn arrivals(node: &str) -> impl Iterator<Item = (&'static str, Part)> {
    of(node).into_iter().flat_map(|(d, door)| {
        [
            (entrances::boss::name(Role::Into(d)), door.hall),
            (entrances::boss::name(Role::OutOf(d)), door.room()),
        ]
    })
}

/// Whether the place node `place` is past a boss doorway: a room there, or
/// the boss's own map.
pub(super) fn past(rooms: &RoomPlaces, place: &str) -> bool {
    let start = rooms.start_copy(place);
    let map = start.split_once('#').map_or(start, |(m, _)| m);
    let boss = |d: usize| DUNGEONS[d].boss.is_some_and(|b| *b == *map);
    (0..DOORWAYS.len()).any(boss)
        || of(map).is_some_and(|(_, d)| {
            let room = rooms.part_at(map, start).map(|(r, _)| r);
            room.is_some_and(|r| d.past(r))
        })
}

/// One way through a boss door: where it's left from, and what it asks.
pub(super) struct Way {
    pub from: String,
    pub need: Need,
    /// The link's own rule, its keys aside.
    pub link: Expr,
}

/// What the boss doors read.
pub(super) struct Doorways<'a> {
    pub book: &'a Book,
    pub ctx: &'a Ctx,
    /// `ctx` at each water level.
    pub waters: &'a std::collections::HashMap<String, Ctx>,
    pub rooms: &'a RoomPlaces,
}

impl Doorways<'_> {
    /// The live links of `d`'s rooms `pick` takes, each with its room.
    fn links(&self, d: usize, pick: impl Fn(&Room, &Link) -> bool) -> Vec<(u32, &Link)> {
        let node = DUNGEONS[d].node.get();
        (self.book.rooms.iter())
            .filter(|r| r.live && r.node == node)
            .flat_map(|r| r.file.link.iter().map(move |l| (r, l)))
            .filter(|(r, l)| crosses(r, l) && pick(r, l))
            .map(|(r, l)| (r.file.room, l))
            .collect()
    }

    fn ctx_at(&self, level: Option<&str>) -> &Ctx {
        level.and_then(|l| self.waters.get(l)).unwrap_or(self.ctx)
    }

    /// Each way Link takes door `way` at `era`: each link into the boss's
    /// room, with its dungeon's keys, or the one way out of it, which asks
    /// nothing. At each of the dungeon's water levels.
    pub fn ways(&self, way: Role, era: Era) -> Result<Vec<Way>> {
        let d = way.dungeon();
        let node = DUNGEONS[d].node.get();
        let door = &DOORWAYS[d];
        let mut out = Vec::new();
        match way {
            Role::Into(_) => {
                let keys = self.keys(d, era)?;
                for (room, link) in self.links(d, |_, l| door.past(l.to)) {
                    for level in self.rooms.levels(node) {
                        let from = self.rooms.node_at(node, (room, link.from), level);
                        let need = self.book.need(&link.expr, self.ctx_at(level))?;
                        if self.rooms.off_start(&from) && !need.ever(era) {
                            continue;
                        }
                        out.push(Way {
                            from,
                            need: match &keys {
                                Some(keys) => Need::All(vec![need, keys.clone()]),
                                None => need,
                            },
                            link: link.expr.clone(),
                        });
                    }
                }
            }
            Role::OutOf(_) => {
                let back = self.links(d, |r, _| door.past(r.file.room));
                let link = Expr::Any(back.iter().map(|(_, l)| l.expr.clone()).collect());
                for from in self.rooms.copies(node, door.room()) {
                    out.push(Way {
                        from,
                        need: Need::Always,
                        link: link.clone(),
                    });
                }
            }
        }
        Ok(out)
    }

    /// What door `d`'s lock asks: its boss key, and the small keys of the
    /// room past it.
    fn keys(&self, d: usize, era: Era) -> Result<Option<Need>> {
        let node = DUNGEONS[d].node.get();
        let room = self.rooms.node(node, DOORWAYS[d].room());
        let boss = DUNGEONS[d].boss.context("a boss door with no boss")?;
        worst::door_need(self.book, self.rooms, boss.get(), &(room, era), self.ctx)
    }

    /// What landing beside door `way` asks, whichever door led there: the
    /// Goron Tunic in a hot room and, in the hallway, all its dungeon's
    /// inside asks, the way on from the door, and every small key: the
    /// calculator's counts are from the front door, and Link comes from
    /// the far end.
    pub fn landing(&self, way: Role) -> Result<Need> {
        let d = way.dungeon();
        let node = DUNGEONS[d].node.get();
        let room = match way {
            Role::Into(_) => DOORWAYS[d].room().0,
            Role::OutOf(_) => DOORWAYS[d].hall.0,
        };
        let mut asks = Vec::new();
        let hot = |r: &Room| r.live && r.node == node && r.file.room == room && r.file.hot;
        if self.book.rooms.iter().any(hot) {
            asks.push(self.book.resolve(TUNIC, self.ctx)?);
        }
        if let Role::OutOf(_) = way {
            asks.push(self.book.inside(node, self.ctx)?);
            let on = (self.links(d, |r, _| DOORWAYS[d].past(r.file.room)).iter())
                .map(|(_, l)| self.book.need(&l.expr, self.ctx))
                .collect::<Result<Vec<_>>>()?;
            asks.push(match on.contains(&Need::Always) {
                true => Need::Always,
                false if on.is_empty() => Need::Never,
                false => Need::Any(on),
            });
            let small = keys::dungeon_in(node);
            asks.extend(small.and_then(|n| keys::smalls(n, keys::copies_of(n), self.ctx)));
        }
        asks.retain(|n| *n != Need::Always);
        Ok(match asks.len() {
            0 => Need::Always,
            1 => asks.remove(0),
            _ => Need::All(asks),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use ounce_formats::Romfs;

    use super::*;
    use crate::entrances::{Entrances, Shuffle, Table};
    use crate::known::item;
    use crate::logic::World;
    use crate::rules::vocab;
    use crate::settings::{self, BossEntrances, BossKeys, DungeonKeys, NewGame};
    use crate::{checks, fill, key_tints};

    /// Each boss by the word rules beat him with, in [`DUNGEONS`]' order.
    const BOSS_WORDS: [&str; 8] = [
        "gohma",
        "king-dodongo",
        "barinade",
        "phantom-ganon",
        "volvagia",
        "morpha",
        "bongo-bongo",
        "twinrova",
    ];
    /// Each boss behind his own door.
    const HOME: [usize; 8] = [0, 1, 2, 3, 4, 5, 6, 7];
    const DODONGO: usize = 1;
    const BARINADE: usize = 2;
    const FOREST: usize = 3;
    const FIRE: usize = 4;

    /// A seed with every key its own copy, shuffled.
    fn keysanity() -> NewGame {
        NewGame {
            keys: DungeonKeys::Singles,
            boss_keys: BossKeys::Shuffled,
            ..Default::default()
        }
    }

    /// [`keysanity`] with the boss doors shuffled, door `a` leading into
    /// `b`'s room and `b`'s into `a`'s. The rest stay home: a rolled one can
    /// shut Link out of a room he has to beat as a child.
    fn swapped(romfs: &Romfs, a: usize, b: usize) -> NewGame {
        let mut rooms = HOME;
        rooms.swap(a, b);
        led(romfs, rooms)
    }

    /// [`keysanity`] with each boss door leading into the room `rooms` has
    /// for it.
    fn led(romfs: &Romfs, rooms: [usize; 8]) -> NewGame {
        let table = Table::read(romfs).unwrap();
        let mut new_game = NewGame {
            boss_entrances: BossEntrances::On,
            ..keysanity()
        };
        let id = |d| table.exit(table.boss(Role::Into(d)).unwrap()).id.clone();
        let pins: Vec<String> = (rooms.iter().enumerate())
            .map(|(d, &room)| format!("{}={}", id(d), id(room)))
            .collect();
        let mut rng = crate::rng::Rng::new(1);
        new_game.entrances =
            Entrances::roll(&table, Shuffle::of(&new_game), &pins, &mut rng).unwrap();
        new_game
    }

    fn built(romfs: &Romfs, new_game: &NewGame) -> World {
        let checks = checks::dealt(romfs, new_game).unwrap();
        let book = Book::load().unwrap();
        World::build(romfs, &book, &Ctx::new(new_game), &checks).unwrap()
    }

    /// Whether Link beats dungeon `d`'s boss with every item but `without`.
    fn beats(world: &World, new_game: &NewGame, d: usize, without: &[&str]) -> bool {
        let mut have = fill::start(new_game);
        let words = (vocab::ITEMS.iter()).map(|(_, actor)| actor.get());
        let pool: Vec<&str> = (keys::SINGLES.iter().copied())
            .chain((0..3).flat_map(|_| words.clone()))
            .filter(|i| !without.contains(i))
            .collect();
        pool.into_iter().for_each(|i| have.add(i));
        let beat = vocab::id(&format!("beat:{}", BOSS_WORDS[d])).unwrap();
        let play = world.play(&have, &HashMap::new());
        play.have.items.contains_key(&*beat)
    }

    /// Dungeon `d`'s small key and boss key.
    fn keys_of(d: usize) -> [String; 2] {
        let n = keys::dungeon_in(DUNGEONS[d].node).unwrap();
        [key_tints::ring(n), key_tints::boss(n)]
    }

    #[test]
    fn every_boss_waits_behind_his_own_door_s_keys() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let new_game = keysanity();
        let world = built(&romfs, &new_game);
        for (d, boss) in BOSS_WORDS.iter().enumerate() {
            assert!(beats(&world, &new_game, d, &[]), "{boss}");
            if d < FOREST {
                continue;
            }
            for key in keys_of(d) {
                // The Hover Boots cross to Volvagia's door with no small key.
                let without = [&*key, item::HOVER_BOOT.get()];
                assert!(!beats(&world, &new_game, d, &without), "{key}");
            }
        }
    }

    /// A boss's room asks the keys of the door that leads there, and none
    /// of its own dungeon's.
    #[test]
    fn a_swapped_room_asks_the_door_that_leads_there() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let new_game = swapped(&romfs, FOREST, FIRE);
        let world = built(&romfs, &new_game);
        for (boss, door) in [(FIRE, FOREST), (FOREST, FIRE)] {
            assert!(beats(
                &world,
                &new_game,
                boss,
                &keys_of(boss).each_ref().map(|k| &**k)
            ));
            for key in keys_of(door) {
                let without = [&*key, item::HOVER_BOOT.get()];
                assert!(!beats(&world, &new_game, boss, &without), "{key}");
            }
        }
        // Volvagia's room is hot, whichever door leads there.
        let tunic = Book::load().unwrap();
        let tunic = tunic.resolve(TUNIC, &Ctx::new(&new_game)).unwrap();
        let mut hot = (world.vias.iter()).filter(|v| {
            v.boss_room
                && world.places[world.edges[v.edge].to]
                    .0
                    .contains(DUNGEONS[FIRE].node.get())
        });
        assert!(hot.all(|v| v.parts.as_ref().unwrap().1 == tunic));
    }

    /// A child's boss is an adult's once an adult's door leads there.
    #[test]
    fn any_door_s_room_counts_for_both_ages() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let new_game = swapped(&romfs, FOREST, 0);
        let world = built(&romfs, &new_game);
        for key in keys_of(FOREST) {
            assert!(!beats(&world, &new_game, 0, &[&key]), "{key}");
        }
    }

    /// Warp (N64) leads from a boss's room back to the dungeon Link came
    /// from, never to the boss's own: the Deku Tree's boss door to King
    /// Dodongo doesn't open Dodongo's Cavern, its rock never blown up.
    #[test]
    fn the_warp_out_of_a_boss_s_room_never_opens_his_dungeon() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut new_game = swapped(&romfs, 0, DODONGO);
        new_game.on.insert(settings::RETURN_TO_START.to_string());
        let world = built(&romfs, &new_game);
        let place = |node: &str| {
            let at = |(n, era): &(String, Era)| n == node && *era == Era::Child;
            world.places.iter().position(at).unwrap()
        };
        let boss = DUNGEONS[DODONGO].node.get();
        let boss = place(&format!("{boss}#{}", rooms(boss)[0]));
        let seen = world.seen_in(&[boss], &|_| true, &Default::default());
        let entered = |d: usize| seen[place(DUNGEONS[d].node.get())];
        assert!(entered(0), "the way back to the Deku Tree's entrance");
        assert!(!entered(DODONGO), "the warp opened the cavern");
    }

    /// A door that leads to a boss doesn't lead through his dungeon: a child
    /// at Phantom Ganon's by another door never crosses the Forest Temple.
    #[test]
    fn a_boss_s_room_leads_no_child_through_his_dungeon() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut rooms = HOME;
        (rooms[DODONGO], rooms[FOREST], rooms[BARINADE]) = (FOREST, BARINADE, DODONGO);
        // The warp is on there, and the Door of Time open, for adult Link to
        // clear the temple's way first.
        let mut settings = settings::favorite("randomizer").unwrap();
        settings.insert(settings::BOSS_ENTRANCES.into(), "on".into());
        let new_game = NewGame {
            entrances: led(&romfs, rooms).entrances,
            ..NewGame::from_settings(&settings, &[]).unwrap()
        };
        let world = built(&romfs, &new_game);
        assert!(beats(&world, &new_game, DODONGO, &[]));
        assert!(!beats(&world, &new_game, BARINADE, &[]));
    }
}
