//! Return to Start's places, as the seed wrote them after the [`Look`]: each
//! age's start, and each dungeon map's way back to its entrance. The hook
//! names none of them, so a seed that moves a start changes this data
//! alone.
//!
//! A boss's room is part of his dungeon's map, but another dungeon's boss
//! door may lead there. The seed's `doors` say which one's does, and the
//! warp goes back to that dungeon's entrance.
//!
//! [`Look`]: crate::look::Look

/// A map's boss doorway: the rooms past it, the one it opens into first, and
/// the `line` it stands on: the way in, x then z, and how far along it.
///
/// `DungeonRoom` says the boss's room well before the doorway (5 m, at
/// Queen Gohma's), where Link stands in the hallway still.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Doorway<'a> {
    pub rooms: &'a [u8],
    pub line: [f32; 3],
}

impl Doorway<'_> {
    /// Whether `link`, his dungeon room and where he stands, is past it.
    fn past(&self, (room, [x, _, z]): (u8, [f32; 3])) -> bool {
        let [way_x, way_z, line] = self.line;
        if self.rooms.first() == Some(&room) {
            x * way_x + z * way_z > line
        } else {
            self.rooms.contains(&room)
        }
    }
}

/// What a start is for: an age anywhere else, or one map, with its boss
/// doorway.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place<'a> {
    Child,
    Adult,
    Map(&'a str, Doorway<'a>),
}

/// Where Link lands, and how: the map, the spot, the event that boots him
/// in, and the prompt that names where (a message ID). A warp lands as the
/// warp songs do, on a spot no exit uses (Link's house, the Temple of
/// Time). Else he lands as through an exit, at one of its arrival points.
#[derive(Debug, PartialEq)]
pub struct Arrival<'a, S: ?Sized = [u8]> {
    pub map: &'a S,
    pub spot: &'a S,
    pub boot: &'a S,
    pub ask: &'a S,
    pub warp: bool,
}

// By hand: a derive would ask `S: Copy`, which no name is.
impl<S: ?Sized> Clone for Arrival<'_, S> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<S: ?Sized> Copy for Arrival<'_, S> {}

/// One start as the seed writes it. A map with no arrival refuses the warp
/// there (the tower's collapse, the final battle).
#[cfg(not(target_os = "none"))]
#[derive(Clone, Copy, Debug)]
pub struct StartSpec<'a> {
    pub from: Place<'a>,
    pub to: Option<Arrival<'a, str>>,
}

/// The bytes the build keeps for the fixed starts at `__starts`, their
/// u16 length included: 1,118 at the time it was set, plus a quarter.
pub const STARTS_ROOM: u32 = 0x580;

/// Which dungeon's boss door leads to a room, where none does: the warp
/// goes to the age's start from there.
pub const AWAY: u8 = u8::MAX;

/// An entry's kinds.
const MAP: u8 = 0;
const CHILD: u8 = 1;
const ADULT: u8 = 2;
/// An entry's flags: it lands as a warp, or it refuses.
const WARP: u8 = 1;
const REFUSE: u8 = 2;

/// The starts' bytes: the prompts' shared beginning, the `doors`, then per
/// entry its kind (`MAP`, `CHILD`, `ADULT`), the map's name and its
/// rooms past the boss doorway (with the doorway's line, where it has any),
/// its flags, then the arrival's map, spot, boot event and the rest of its
/// prompt. A name is its bytes and a 0, a list its length and its bytes. The prompts' message IDs share all but their ends, and the
/// table's room is tight.
///
/// `doors` has a byte for each boss's room, in the fixed starts' order: the
/// entry whose boss door leads there, or [`AWAY`]. Only a seed's starts
/// have any.
#[cfg(not(target_os = "none"))]
pub fn bytes(starts: &[StartSpec], doors: &[u8]) -> Vec<u8> {
    use crate::table::push_name as name;
    let asks = || starts.iter().filter_map(|s| Some(s.to?.ask));
    let first = asks().next().unwrap_or("");
    let shared = asks().fold(first.len(), |n, ask| {
        let same = first.bytes().zip(ask.bytes()).take_while(|(a, b)| a == b);
        n.min(same.count())
    });
    let mut out = Vec::new();
    if starts.is_empty() {
        return out;
    }
    let list = |out: &mut Vec<u8>, bytes: &[u8]| {
        out.push(u8::try_from(bytes.len()).expect("a list has under 256 bytes"));
        out.extend(bytes);
    };
    name(&mut out, &first[..shared]);
    list(&mut out, doors);
    for s in starts {
        let (kind, map, door) = match s.from {
            Place::Child => (CHILD, "", Doorway::default()),
            Place::Adult => (ADULT, "", Doorway::default()),
            Place::Map(map, door) => (MAP, map, door),
        };
        out.push(kind);
        name(&mut out, map);
        list(&mut out, door.rooms);
        if !door.rooms.is_empty() {
            out.extend(door.line.iter().flat_map(|n| n.to_le_bytes()));
        }
        let flags = s.to.map_or(REFUSE, |to| u8::from(to.warp) * WARP);
        out.push(flags);
        let to = (s.to).map_or(["", "", "", ""], |to| {
            [to.map, to.spot, to.boot, &to.ask[shared..]]
        });
        for n in to {
            name(&mut out, n);
        }
    }
    out
}

/// One name: its bytes without the 0, and what follows.
fn name(mut bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    Some((crate::table::take_name(&mut bytes)?, bytes))
}

/// One list: its bytes, and what follows.
fn list(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let (&len, rest) = bytes.split_first()?;
    rest.split_at_checked(len as usize)
}

/// One boss doorway, and what follows.
fn doorway(bytes: &[u8]) -> Option<(Doorway<'_>, &[u8])> {
    let (rooms, mut rest) = list(bytes)?;
    let mut line = [0.0; 3];
    if !rooms.is_empty() {
        for n in &mut line {
            let (&le, after) = rest.split_first_chunk()?;
            *n = f32::from_le_bytes(le);
            rest = after;
        }
    }
    Some((Doorway { rooms, line }, rest))
}

/// One set of starts as [`bytes`] wrote it: the prompts' shared beginning,
/// the doors and the entries.
struct Set<'a> {
    asks: &'a [u8],
    doors: &'a [u8],
    entries: Entries<'a>,
}

impl<'a> Set<'a> {
    /// `None` for no starts at all.
    fn read(bytes: &'a [u8]) -> Option<Self> {
        let (asks, rest) = name(bytes)?;
        let (doors, rest) = list(rest)?;
        Some(Self {
            asks,
            doors,
            entries: Entries(rest),
        })
    }
}

struct Entry<'a> {
    kind: u8,
    map: &'a [u8],
    door: Doorway<'a>,
    to: Option<Arrival<'a>>,
}

#[derive(Clone)]
struct Entries<'a>(&'a [u8]);

impl<'a> Iterator for Entries<'a> {
    type Item = Entry<'a>;

    fn next(&mut self) -> Option<Entry<'a>> {
        let (&kind, rest) = self.0.split_first()?;
        let (map, rest) = name(rest)?;
        let (door, rest) = doorway(rest)?;
        let (&flags, rest) = rest.split_first()?;
        let (to, rest) = name(rest)?;
        let (spot, rest) = name(rest)?;
        let (boot, rest) = name(rest)?;
        let (ask, rest) = name(rest)?;
        self.0 = rest;
        let to = (flags & REFUSE == 0).then_some(Arrival {
            map: to,
            spot,
            boot,
            ask,
            warp: flags & WARP != 0,
        });
        Some(Entry {
            kind,
            map,
            door,
            to,
        })
    }
}

/// Where Return to Start sends Link, as [`find`] picked it.
#[derive(Debug, PartialEq)]
pub struct Found<'a> {
    /// His prompt's beginning, shared by its set's. The arrival's `ask` is
    /// its end.
    pub asks: &'a [u8],
    pub to: Arrival<'a>,
    /// It's a dungeon's entrance, not his age's start.
    pub dungeon: bool,
}

/// Where Return to Start sends Link from `map` at his age: the map's own arrival where the `fixed`
/// starts (the patch's, the same every seed) name the map, else the
/// `seed`'s start for his age. Past the map's boss doorway, going by `link`
/// (his dungeon room and where he stands), it's the arrival of the dungeon
/// the seed's doors say leads there. `None` refuses.
pub fn find<'a>(
    fixed: &'a [u8],
    seed: &'a [u8],
    map: &[u8],
    link: Option<(u8, [f32; 3])>,
    child: bool,
) -> Option<Found<'a>> {
    let seed = Set::read(seed);
    if let Some(mut set) = Set::read(fixed)
        && let Some((own, entry)) =
            (set.entries.clone().enumerate()).find(|(_, e)| e.kind == MAP && e.map == map)
    {
        let past = link.is_some_and(|l| entry.door.past(l));
        let entrance = |asks, to| Found {
            asks,
            to,
            dungeon: true,
        };
        let led = (seed.as_ref().filter(|_| past)).and_then(|s| s.doors.get(own));
        match led {
            Some(&AWAY) => {}
            Some(&door) => return Some(entrance(set.asks, set.entries.nth(door as usize)?.to?)),
            None => return Some(entrance(set.asks, entry.to?)),
        }
    }
    let mut seed = seed?;
    let age = if child { CHILD } else { ADULT };
    let to = seed.entries.find(|e| e.kind == age)?.to?;
    Some(Found {
        asks: seed.asks,
        to,
        dungeon: false,
    })
}

/// The fixed starts the patch writes in the room the build keeps for
/// them (`__starts`): a little-endian u16 length, then that many bytes of
/// [`bytes`].
#[cfg(target_os = "none")]
pub fn fixed() -> &'static [u8] {
    let at: *const u8;
    // SAFETY: a PC-relative address load (no relocation), nothing else.
    // The patch writes the length and the bytes there, in every seed, and
    // nothing writes over them.
    unsafe {
        core::arch::asm!(
            "adr {at}, __starts",
            at = out(reg) at,
            options(nomem, nostack, preserves_flags),
        );
        let len = u16::from_le_bytes([*at, *at.add(1)]) as usize;
        core::slice::from_raw_parts(at.add(2), len)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn to(map: &'static str, spot: &'static str, warp: bool) -> Arrival<'static, str> {
        let boot = if warp {
            "FakeWarp_Arrive"
        } else {
            "FakeExit_Arrive"
        };
        Arrival {
            map,
            spot,
            boot,
            ask: map,
            warp,
        }
    }

    const STARTS: &[StartSpec] = &[
        StartSpec {
            from: Place::Child,
            to: Some(to("FakeForest_Child", "FakeBed", true)),
        },
        StartSpec {
            from: Place::Adult,
            to: Some(to("FakeMarket_Adult", "FakePad", true)),
        },
        StartSpec {
            from: Place::Map(
                "FakeTemple",
                Doorway {
                    rooms: &[7, 8],
                    line: [0.0, -1.0, 40.0],
                },
            ),
            to: Some(to("FakeTemple", "FakeTemple_Entrance", false)),
        },
        StartSpec {
            from: Place::Map(
                "FakeCave",
                Doorway {
                    rooms: &[4],
                    line: [0.0, -1.0, 40.0],
                },
            ),
            to: Some(to("FakeCave", "FakeCave_Entrance", false)),
        },
        StartSpec {
            from: Place::Map(
                "FakeCollapse",
                Doorway {
                    rooms: &[],
                    line: [0.0; 3],
                },
            ),
            to: None,
        },
    ];

    /// Where `map` at an age goes, and its whole prompt: the maps' starts
    /// fixed, the ages' the seed's.
    fn found(map: &[u8], child: bool) -> Option<(Arrival<'static>, Vec<u8>)> {
        from_room(map, None, &[0, 1], child)
    }

    /// Before both maps' boss doorways, and past them.
    const HALL: [f32; 3] = [3.0, 9.0, -39.0];
    const INSIDE: [f32; 3] = [3.0, 9.0, -41.0];

    /// [`found`] with Link in a dungeon room, and the seed's `doors`.
    fn from_room(
        map: &[u8],
        link: Option<(u8, [f32; 3])>,
        doors: &[u8],
        child: bool,
    ) -> Option<(Arrival<'static>, Vec<u8>)> {
        let Found { asks, to, .. } = picked(map, link, doors, child)?;
        Some((to, [asks, to.ask].concat()))
    }

    /// [`from_room`], as [`find`] says it.
    fn picked(
        map: &[u8],
        link: Option<(u8, [f32; 3])>,
        doors: &[u8],
        child: bool,
    ) -> Option<Found<'static>> {
        let leak = |s: &[StartSpec], doors| &*Box::leak(bytes(s, doors).into_boxed_slice());
        let (fixed, seed) = (leak(&STARTS[2..], &[]), leak(&STARTS[..2], doors));
        find(fixed, seed, map, link, child)
    }

    #[test]
    fn a_boss_room_goes_to_the_dungeon_whose_door_leads_there() {
        let to = |map, room, doors| from_room(map, Some((room, INSIDE)), doors, true).unwrap();
        // The cave's boss door leads to the temple's boss, and back.
        for (map, room, other) in [
            (&b"FakeTemple"[..], 7, &b"FakeCave"[..]),
            (b"FakeTemple", 8, b"FakeCave"),
            (b"FakeCave", 4, b"FakeTemple"),
        ] {
            let (swapped, ask) = to(map, room, &[1, 0]);
            assert_eq!((swapped.map, &ask[..]), (other, other));
            assert_eq!(to(map, room, &[0, 1]).0.map, map, "not shuffled");
            assert_eq!(to(map, room, &[]).0.map, map, "no doors written");
        }
        // Any room before the doorway is its own dungeon's.
        assert_eq!(to(b"FakeTemple", 4, &[1, 0]).0.map, b"FakeTemple");
        let unknown = from_room(b"FakeTemple", None, &[1, 0], true).unwrap();
        assert_eq!(unknown.0.map, b"FakeTemple");
    }

    /// The game says the boss's room from the hallway before his door.
    #[test]
    fn the_hallway_before_a_boss_door_is_its_own_dungeons() {
        let to = |room, at| from_room(b"FakeTemple", Some((room, at)), &[1, 0], true).unwrap();
        assert_eq!(to(7, HALL).0.map, b"FakeTemple");
        assert_eq!(to(7, INSIDE).0.map, b"FakeCave");
        // A room further in may lie on either side of the door's line.
        assert_eq!(to(8, HALL).0.map, b"FakeCave");
    }

    #[test]
    fn a_boss_room_no_dungeon_leads_to_goes_to_the_ages_start() {
        let to = |child| from_room(b"FakeTemple", Some((7, INSIDE)), &[AWAY, 1], child).unwrap();
        assert_eq!(to(true), found(b"FakeField_Child", true).unwrap());
        assert_eq!(to(false), found(b"FakeField_Adult", false).unwrap());
    }

    /// What has the prompt offer his age's start too.
    #[test]
    fn only_a_dungeons_entrance_says_its_a_dungeons() {
        let dungeon = |map, link, doors| picked(map, link, doors, true).unwrap().dungeon;
        let boss = Some((7, INSIDE));
        assert!(dungeon(b"FakeTemple", None, &[0, 1]));
        assert!(dungeon(b"FakeTemple", boss, &[1, 0]), "the door's dungeon");
        assert!(!dungeon(b"FakeTemple", boss, &[AWAY, 1]), "no door's");
        assert!(!dungeon(b"FakeField_Child", None, &[0, 1]));
    }

    #[test]
    fn a_dungeon_map_goes_to_its_entrance_at_either_age() {
        let (to, ask) = found(b"FakeTemple", true).unwrap();
        assert_eq!(to.map, b"FakeTemple");
        assert_eq!(to.spot, b"FakeTemple_Entrance");
        assert_eq!(to.boot, b"FakeExit_Arrive");
        assert_eq!(ask, b"FakeTemple", "its own prompt, whole");
        assert!(!to.warp);
        assert_eq!(found(b"FakeTemple", false).unwrap().0, to);
    }

    #[test]
    fn the_prompts_shared_beginning_is_written_once() {
        let bytes = bytes(STARTS, &[]);
        let Found { asks, to, .. } = find(&[], &bytes, b"FakeField_Adult", None, false).unwrap();
        assert_eq!(asks, b"Fake");
        assert_eq!([asks, to.ask].concat(), b"FakeMarket_Adult");
    }

    #[test]
    fn anywhere_else_goes_to_the_ages_start_as_a_warp() {
        let (child, ask) = found(b"FakeField_Child", true).unwrap();
        assert_eq!(ask, b"FakeForest_Child");
        assert_eq!(
            (child.map, child.spot, child.warp),
            (&b"FakeForest_Child"[..], &b"FakeBed"[..], true)
        );
        assert_eq!(child.boot, b"FakeWarp_Arrive");
        let (adult, _) = found(b"FakeField_Adult", false).unwrap();
        assert_eq!(adult.spot, b"FakePad");
    }

    #[test]
    fn a_map_without_an_arrival_refuses() {
        assert_eq!(found(b"FakeCollapse", false), None);
    }

    #[test]
    fn no_starts_refuse_everywhere() {
        assert_eq!(find(&[], &[], b"FakeField_Child", None, true), None);
    }

    #[test]
    fn a_map_the_fixed_starts_refuse_never_falls_back_to_the_age() {
        let fixed = bytes(&STARTS[4..], &[]);
        let seed = bytes(&STARTS[..2], &[]);
        assert_eq!(find(&fixed, &seed, b"FakeCollapse", None, true), None);
        assert!(find(&fixed, &seed, b"FakeField_Child", None, true).is_some());
    }
}
