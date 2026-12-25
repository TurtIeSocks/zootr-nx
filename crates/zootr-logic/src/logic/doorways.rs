//! The boss doorways (boss entrances spec). A boss's room is part of its
//! dungeon's map, so its way in is a room link: here each such link is a
//! door of the entrance table instead ([`crate::entrances::boss`]),
//! whether or not the doors shuffle. The way in asks the dungeon's route,
//! its boss key and its small keys. The rooms past it ask none of them,
//! since Link may have come through another dungeon's door.

use anyhow::{Context, Result};

use super::regions::map_of;
use super::rooms::{Part, RoomPlaces};
use super::worst;
use crate::dungeon::Dungeon;
use crate::entrances::{self, Role};
use crate::keys;
use crate::rules::rooms::heat::TUNIC;
use crate::rules::rooms::{Link, MAIN, Room};
use crate::rules::{Book, Ctx, Expr, Need};
use crate::world::Era;

/// One dungeon's doorway, in its rooms.
struct Doorway {
    dungeon: Dungeon,
    /// The room before the door.
    hall: u32,
    /// The rooms past it, the one it opens into first.
    rooms: &'static [u8],
}

/// Each doorway, in [`Dungeon`]'s order.
const DOORWAYS: [Doorway; 8] = [
    doorway(Dungeon::DekuTree, 9, &[10]),
    // The cracked floor, then King Dodongo's room under it.
    doorway(Dungeon::DodongosCavern, 19, &[21, 22]),
    doorway(Dungeon::JabuJabu, 16, &[15]),
    doorway(Dungeon::ForestTemple, 27, &[29]),
    doorway(Dungeon::FireTemple, 2, &[33]),
    doorway(Dungeon::WaterTemple, 11, &[23]),
    // The ledge over Bongo Bongo's hole, then his room.
    doorway(Dungeon::ShadowTemple, 22, &[23, 24]),
    // The statue hall, then the Iron Knuckle's room and Twinrova's.
    doorway(Dungeon::SpiritTemple, 7, &[32, 33]),
];

const fn doorway(dungeon: Dungeon, hall: u32, rooms: &'static [u8]) -> Doorway {
    Doorway {
        dungeon,
        hall,
        rooms,
    }
}

/// The doorway of the dungeon at `node`.
fn of(node: &str) -> Option<&'static Doorway> {
    let d = Dungeon::from_name(node)?;
    DOORWAYS.iter().find(|door| door.dungeon == d)
}

/// The doorway `way` goes through.
fn through(way: Role) -> &'static Doorway {
    (DOORWAYS.iter())
        .find(|door| door.dungeon == way.dungeon())
        .expect("a way through a boss doorway")
}

impl Doorway {
    /// Whether room `r` is past it.
    fn past(&self, r: u32) -> bool {
        self.rooms.iter().any(|&p| u32::from(p) == r)
    }

    /// The part before the door: the one the hall's link through it leaves
    /// from.
    fn before(&self, rooms: &[&Room]) -> Part {
        let hall = rooms.iter().find(|r| r.file.room == self.hall);
        let through = hall.and_then(|r| r.file.link.iter().find(|l| self.past(l.to)));
        (self.hall, through.map_or(MAIN, |l| l.from))
    }

    /// The part the door opens into.
    fn room(&self) -> Part {
        (self.rooms[0].into(), MAIN)
    }
}

/// The rooms past the boss doorway of the dungeon at `node`, which the hook
/// reads too ([`crate::return_start::fixed_starts`]).
pub(crate) fn rooms(node: &str) -> &'static [u8] {
    of(node).map_or(&[], |door| door.rooms)
}

/// The two rooms the boss door of the dungeon at `node` stands between, the
/// one before it first: none where the boss's room is another map.
pub fn joins(node: &str) -> Option<[u32; 2]> {
    of(node).map(|door| [door.hall, door.room().0])
}

/// Whether `link` of `room` goes through its dungeon's boss doorway.
pub(super) fn crosses(room: &Room, link: &Link) -> bool {
    of(&room.node).is_some_and(|door| door.past(room.file.room) != door.past(link.to))
}

/// The part each arrival point of `node`'s boss doorway is in, by name,
/// `rooms` its rooms.
pub(super) fn arrivals(node: &str, rooms: &[&Room]) -> impl Iterator<Item = (&'static str, Part)> {
    of(node).into_iter().flat_map(|door| {
        [
            (
                entrances::boss::name(Role::Into(door.dungeon)),
                door.before(rooms),
            ),
            (
                entrances::boss::name(Role::OutOf(door.dungeon)),
                door.room(),
            ),
        ]
    })
}

/// Whether the place node `place` is past a boss doorway: a room there, or
/// the boss's own map.
pub(super) fn past(rooms: &RoomPlaces, place: &str) -> bool {
    let start = rooms.start_copy(place);
    let map = map_of(start);
    let boss = |door: &Doorway| door.dungeon.boss().is_some_and(|b| *b == *map);
    DOORWAYS.iter().any(boss)
        || of(map).is_some_and(|door| {
            let room = rooms.part_at(map, start).map(|(r, _)| r);
            room.is_some_and(|r| door.past(r))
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
    fn links(&self, d: Dungeon, pick: impl Fn(&Room, &Link) -> bool) -> Vec<(u32, &Link)> {
        let node = d.name().get();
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
        let node = d.name().get();
        let door = through(way);
        let mut out = Vec::new();
        match way {
            Role::Into(_) => {
                let keys = self.keys(door, era)?;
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

    /// What `door`'s lock asks: its boss key, and the small keys of the
    /// room past it.
    fn keys(&self, door: &Doorway, era: Era) -> Result<Option<Need>> {
        let room = self.rooms.node(door.dungeon.name().get(), door.room());
        let boss = door.dungeon.boss().context("a boss door with no boss")?;
        worst::door_need(self.book, self.rooms, boss.get(), &(room, era), self.ctx)
    }

    /// What landing beside door `way` asks, whichever door led there: the
    /// Goron Tunic in a hot room and, in the hallway, all its dungeon's
    /// inside asks, the way on from the door, and every small key: the
    /// calculator's counts are from the front door, and Link comes from
    /// the far end.
    pub fn landing(&self, way: Role) -> Result<Need> {
        let (d, door) = (way.dungeon(), through(way));
        let node = d.name().get();
        let room = match way {
            Role::Into(_) => door.room().0,
            Role::OutOf(_) => door.hall,
        };
        let mut asks = Vec::new();
        let hot = |r: &Room| r.live && r.node == node && r.file.room == room && r.file.hot;
        if self.book.rooms.iter().any(hot) {
            asks.push(self.book.resolve(TUNIC, self.ctx)?);
        }
        if let Role::OutOf(_) = way {
            asks.push(self.book.inside(node, self.ctx)?);
            let on = (self.links(d, |r, _| door.past(r.file.room)).iter())
                .map(|(_, l)| self.book.need(&l.expr, self.ctx))
                .collect::<Result<Vec<_>>>()?;
            asks.push(match on.contains(&Need::Always) {
                true => Need::Always,
                false if on.is_empty() => Need::Never,
                false => Need::Any(on),
            });
            // One with no keys asks none.
            asks.extend(keys::smalls(d, d.keys(), self.ctx));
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

    use ounce_romfs::Romfs;

    use super::*;
    use crate::entrances::{Entrances, Shuffle, Table};
    use crate::keys;
    use crate::known::{ItemName, item};
    use crate::logic::{World, held};
    use crate::settings::{
        self, BossEntrances, BossKeys, DoorOfTime, DungeonKeys, NewGame, Setting, Settings,
    };
    use crate::vocab::{Beat, Item};

    /// Each boss, by his dungeon.
    const BOSSES: [(Dungeon, Beat); 8] = [
        (Dungeon::DekuTree, Beat::Gohma),
        (Dungeon::DodongosCavern, Beat::KingDodongo),
        (Dungeon::JabuJabu, Beat::Barinade),
        (Dungeon::ForestTemple, Beat::PhantomGanon),
        (Dungeon::FireTemple, Beat::Volvagia),
        (Dungeon::WaterTemple, Beat::Morpha),
        (Dungeon::ShadowTemple, Beat::BongoBongo),
        (Dungeon::SpiritTemple, Beat::Twinrova),
    ];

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
    fn swapped(romfs: &Romfs, a: Dungeon, b: Dungeon) -> (NewGame, Entrances) {
        led(romfs, &[(a, b), (b, a)])
    }

    /// [`keysanity`] with each boss door of `moved`, `(door, room)`, leading
    /// into that room, and the rest into their own.
    fn led(romfs: &Romfs, moved: &[(Dungeon, Dungeon)]) -> (NewGame, Entrances) {
        let table = Table::read(romfs).unwrap();
        let new_game = NewGame {
            boss_entrances: BossEntrances::On,
            ..keysanity()
        };
        let id = |d| table.exit(table.boss(Role::Into(d)).unwrap()).id.clone();
        let room = |door| {
            (moved.iter())
                .find(|(d, _)| *d == door)
                .map_or(door, |(_, r)| *r)
        };
        let pins: Vec<String> = (DOORWAYS.iter())
            .map(|d| format!("{}={}", id(d.dungeon), id(room(d.dungeon))))
            .collect();
        let mut rng = crate::rng::Rng::new(1);
        let doors = Entrances::roll(&table, Shuffle::of(&new_game), &pins, &mut rng).unwrap();
        (new_game, doors)
    }

    fn built(romfs: &Romfs, new_game: &NewGame, doors: &Entrances) -> World {
        let checks = crate::holders::roster::dealt(romfs, new_game).unwrap();
        let book = Book::built_in().unwrap();
        World::build(romfs, book, &Ctx::new(new_game, doors), &checks).unwrap()
    }

    /// Whether Link beats `d`'s boss with every item but `without`.
    fn beats(world: &World, new_game: &NewGame, d: Dungeon, without: &[&str]) -> bool {
        let (_, boss) = (BOSSES.iter()).find(|(of, _)| *of == d).unwrap();
        let mut have = held::start(new_game);
        let items = || Item::all_held().map(|(_, actor)| actor.get());
        let pool: Vec<&str> = (keys::SINGLES.iter().map(|k| k.get()))
            .chain((0..3).flat_map(|_| items()))
            .filter(|i| !without.contains(i))
            .collect();
        pool.into_iter().for_each(|i| have.add(i));
        let play = world.play(&have, &HashMap::new());
        play.have.items.contains_key(&*boss.id())
    }

    /// `d`'s small key and boss key.
    fn keys_of(d: Dungeon) -> [ItemName; 2] {
        [keys::ring(d), keys::boss_copy(d)]
    }

    #[test]
    fn every_boss_waits_behind_his_own_door_s_keys() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let new_game = keysanity();
        let world = built(&romfs, &new_game, &Entrances::default());
        for (d, boss) in BOSSES {
            assert!(beats(&world, &new_game, d, &[]), "{boss}");
            if d < Dungeon::ForestTemple {
                continue;
            }
            // Morpha's door is past none of his temple's locks.
            for key in keys_of(d)
                .into_iter()
                .skip(usize::from(d == Dungeon::WaterTemple))
            {
                // The Hover Boots cross to Volvagia's door with no small key.
                let without = [key.get(), item::HOVER_BOOT.get()];
                assert!(!beats(&world, &new_game, d, &without), "{key}");
            }
        }
    }

    /// A new file starts at the high water, so the way to Morpha asks no
    /// small key and no Lullaby. The Hover Boots or a swim cross the lobby.
    #[test]
    fn morpha_asks_the_longshot_a_way_across_and_his_boss_key() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let settings = Settings::from([
            (Setting::Keys, DungeonKeys::Singles.into()),
            (Setting::BossKeys, BossKeys::Shuffled.into()),
            (Setting::ShuffleSwim, true.into()),
            // Or the diving game gives Link its scale.
            (Setting::NpcGifts, true.into()),
            // Closed, it opens only past child Link's swims.
            (Setting::DoorOfTime, DoorOfTime::Open.into()),
        ]);
        let new_game = NewGame::from_settings(&settings).unwrap();
        let world = built(&romfs, &new_game, &Entrances::default());
        let water = Dungeon::WaterTemple;
        let falls = |without: &[&str]| beats(&world, &new_game, water, without);
        let [small, boss] = keys_of(water);
        let held = |item: Item| item.held().unwrap().get();
        let scales = [Item::BronzeScale, Item::SilverScale].map(held);
        let boots = held(Item::HoverBoots);
        assert!(falls(&[small.get(), held(Item::ZeldasLullaby)]));
        assert!(falls(&scales));
        assert!(falls(&[boots]));
        assert!(!falls(&[scales[0], scales[1], boots]));
        for needed in [boss.get(), held(Item::Longshot), held(Item::IronBoots)] {
            assert!(!falls(&[needed]), "{needed}");
        }
    }

    /// A boss's room asks the keys of the door that leads there, and none
    /// of its own dungeon's.
    #[test]
    fn a_swapped_room_asks_the_door_that_leads_there() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (new_game, doors) = swapped(&romfs, Dungeon::ForestTemple, Dungeon::FireTemple);
        let world = built(&romfs, &new_game, &doors);
        for (boss, door) in [
            (Dungeon::FireTemple, Dungeon::ForestTemple),
            (Dungeon::ForestTemple, Dungeon::FireTemple),
        ] {
            assert!(beats(
                &world,
                &new_game,
                boss,
                &keys_of(boss).map(|k| k.get())
            ));
            for key in keys_of(door) {
                let without = [key.get(), item::HOVER_BOOT.get()];
                assert!(!beats(&world, &new_game, boss, &without), "{key}");
            }
        }
        // Volvagia's room is hot, whichever door leads there.
        let tunic = Book::built_in().unwrap();
        let tunic = tunic.resolve(TUNIC, &Ctx::unrolled(&new_game)).unwrap();
        let mut hot = (world.vias.iter()).filter(|v| {
            v.boss_room
                && world.places[world.edges[v.edge].to]
                    .0
                    .contains(Dungeon::FireTemple.name().get())
        });
        assert!(hot.all(|v| v.parts.as_ref().unwrap().1 == tunic));
    }

    /// A child's boss is an adult's once an adult's door leads there.
    #[test]
    fn any_door_s_room_counts_for_both_ages() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (new_game, doors) = swapped(&romfs, Dungeon::ForestTemple, Dungeon::DekuTree);
        let world = built(&romfs, &new_game, &doors);
        for key in keys_of(Dungeon::ForestTemple) {
            assert!(
                !beats(&world, &new_game, Dungeon::DekuTree, &[&key]),
                "{key}"
            );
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
        let (mut new_game, doors) = swapped(&romfs, Dungeon::DekuTree, Dungeon::DodongosCavern);
        new_game.on.insert(Setting::ReturnToStart);
        let world = built(&romfs, &new_game, &doors);
        let place = |node: &str| {
            let at = |(n, era): &(String, Era)| n == node && *era == Era::Child;
            world.places.iter().position(at).unwrap()
        };
        let boss = Dungeon::DodongosCavern.name().get();
        let boss = place(&format!("{boss}#{}", rooms(boss)[0]));
        let seen = world.seen_in(&[boss], &|_| true, &Default::default());
        let entered = |d: Dungeon| seen[place(d.name().get())];
        assert!(
            entered(Dungeon::DekuTree),
            "the way back to the Deku Tree's entrance"
        );
        assert!(
            !entered(Dungeon::DodongosCavern),
            "the warp opened the cavern"
        );
    }

    /// A door that leads to a boss doesn't lead through his dungeon: a child
    /// at Phantom Ganon's by another door never crosses the Forest Temple.
    #[test]
    fn a_boss_s_room_leads_no_child_through_his_dungeon() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let moved = [
            (Dungeon::DodongosCavern, Dungeon::ForestTemple),
            (Dungeon::ForestTemple, Dungeon::JabuJabu),
            (Dungeon::JabuJabu, Dungeon::DodongosCavern),
        ];
        // The warp is on there, and the Door of Time open, for adult Link to
        // clear the temple's way first.
        let mut settings = settings::favorites::randomizer();
        settings.set(Setting::ShuffleBossEntrances, BossEntrances::On);
        let new_game = NewGame::from_settings(&settings).unwrap();
        let (_, doors) = led(&romfs, &moved);
        let world = built(&romfs, &new_game, &doors);
        assert!(beats(&world, &new_game, Dungeon::DodongosCavern, &[]));
        assert!(!beats(&world, &new_game, Dungeon::JabuJabu, &[]));
    }
}
