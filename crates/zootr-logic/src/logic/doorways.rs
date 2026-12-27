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
use crate::rules::{Book, Ctx, Expr, Need, tricks};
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
pub fn rooms(node: &str) -> &'static [u8] {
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
pub fn past(rooms: &RoomPlaces, place: &str) -> bool {
    let start = rooms.start_copy(place);
    let map = map_of(start);
    let boss = |door: &Doorway| door.dungeon.boss().is_some_and(|b| *b == *map);
    DOORWAYS.iter().any(boss)
        || of(map).is_some_and(|door| {
            let room = rooms.part_at(map, start).map(|(r, _)| r);
            room.is_some_and(|r| door.past(r))
        })
}

/// The small keys the boss door of the dungeon `node` asks in `era`, by the
/// rule of the room past it: nothing where it has no doorway, or its keys
/// file no rule there. Read at no water level, as the door's lock is
/// (`Doorways::keys`).
pub fn small_keys(
    book: &Book,
    rooms: &RoomPlaces,
    node: &str,
    era: Era,
    ctx: &Ctx,
) -> Result<Option<Need>> {
    let Some(door) = of(node) else {
        return Ok(None);
    };
    let place = (rooms.node(node, door.room()), era);
    Ok(worst::small_keys(book, rooms, &place, ctx, || None)?.flatten())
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
        if let Some(r) = self.book.rooms.iter().find(|r| hot(r)) {
            let tunic = tricks::scoped(TUNIC.word(), r.place()?);
            asks.push(self.book.resolve(tunic, self.ctx)?);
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
    use super::super::rooms::tests::room;
    use super::*;

    /// Phantom Ganon's room is 29, past the hall in room 27.
    #[test]
    fn a_boss_door_stands_between_its_hall_and_the_boss_s_room() {
        needs_names!();
        let forest = Dungeon::ForestTemple.name().get();
        assert_eq!(joins(forest), Some([27, 29]));
        assert_eq!(rooms(forest), [29]);
        let link =
            |to| format!("[[link]]\nto = {to}\nvia = \"door\"\nneeds = \"always\"\nwhy = \"\"\n");
        let text = format!("room = 27\nname = \"Hall\"\n{}{}", link(29), link(1));
        let hall = room(forest, &text);
        let through: Vec<bool> = (hall.file.link.iter()).map(|l| crosses(&hall, l)).collect();
        assert_eq!(through, [true, false]);
    }

    /// Ganondorf's room is a map of its own.
    #[test]
    fn a_dungeon_with_no_boss_door_joins_nothing() {
        needs_names!();
        let ice = Dungeon::IceCavern.name().get();
        assert_eq!(joins(ice), None);
        assert!(rooms(ice).is_empty());
    }
}
