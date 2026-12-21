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

/// What a start is for: an age anywhere else, or one map, with its rooms
/// past the boss doorway.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum From<'a> {
    Child,
    Adult,
    Map(&'a str, &'a [u8]),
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
    pub from: From<'a>,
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
/// entry its kind ([`MAP`], [`CHILD`], [`ADULT`]), the map's name and its
/// rooms past the boss doorway, its flags, then the arrival's map, spot,
/// boot event and the rest of its prompt. A name is its length, its bytes
/// and a 0, a list its length and its bytes. The prompts' message IDs share
/// all but their ends, and the table's room is tight.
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
        let (kind, map, past) = match s.from {
            From::Child => (CHILD, "", &[][..]),
            From::Adult => (ADULT, "", &[][..]),
            From::Map(map, past) => (MAP, map, past),
        };
        out.push(kind);
        name(&mut out, map);
        list(&mut out, past);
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

/// One name: its bytes without the 0, and what follows. Far, as
/// [`find`].
fn name(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let (&len, rest) = bytes.split_first()?;
    let len = len as usize;
    Some((rest.get(..len)?, rest.get(len + 1..)?))
}

/// One list: its bytes, and what follows.
fn list(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let (&len, rest) = bytes.split_first()?;
    rest.split_at_checked(len as usize)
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
    past: &'a [u8],
    to: Option<Arrival<'a>>,
}

#[derive(Clone)]
struct Entries<'a>(&'a [u8]);

impl<'a> Iterator for Entries<'a> {
    type Item = Entry<'a>;

    fn next(&mut self) -> Option<Entry<'a>> {
        let (&kind, rest) = self.0.split_first()?;
        let (map, rest) = name(rest)?;
        let (past, rest) = list(rest)?;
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
            past,
            to,
        })
    }
}

/// Where Return to Start sends Link from `map` at his age, with its set's
/// prompts' shared beginning: the map's own arrival where the `fixed`
/// starts (the patch's, the same every seed) name the map, else the
/// `seed`'s start for his age. In a `room` past the map's boss doorway, it's
/// the arrival of the dungeon the seed's doors say leads there. `None`
/// refuses. The arrival's `ask` is its prompt's end.
pub fn find<'a>(
    fixed: &'a [u8],
    seed: &'a [u8],
    map: &[u8],
    room: Option<u8>,
    child: bool,
) -> Option<(&'a [u8], Arrival<'a>)> {
    let seed = Set::read(seed);
    if let Some(mut set) = Set::read(fixed)
        && let Some((own, entry)) =
            (set.entries.clone().enumerate()).find(|(_, e)| e.kind == MAP && e.map == map)
    {
        let past = room.is_some_and(|r| entry.past.contains(&r));
        let led = (seed.as_ref().filter(|_| past)).and_then(|s| s.doors.get(own));
        match led {
            Some(&AWAY) => {}
            Some(&door) => return Some((set.asks, set.entries.nth(door as usize)?.to?)),
            None => return Some((set.asks, entry.to?)),
        }
    }
    let mut seed = seed?;
    let age = if child { CHILD } else { ADULT };
    let to = seed.entries.find(|e| e.kind == age)?.to?;
    Some((seed.asks, to))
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
            from: From::Child,
            to: Some(to("FakeForest_Child", "FakeBed", true)),
        },
        StartSpec {
            from: From::Adult,
            to: Some(to("FakeMarket_Adult", "FakePad", true)),
        },
        StartSpec {
            from: From::Map("FakeTemple", &[7, 8]),
            to: Some(to("FakeTemple", "FakeTemple_Entrance", false)),
        },
        StartSpec {
            from: From::Map("FakeCave", &[4]),
            to: Some(to("FakeCave", "FakeCave_Entrance", false)),
        },
        StartSpec {
            from: From::Map("FakeCollapse", &[]),
            to: None,
        },
    ];

    /// Where `map` at an age goes, and its whole prompt: the maps' starts
    /// fixed, the ages' the seed's.
    fn found(map: &[u8], child: bool) -> Option<(Arrival<'static>, Vec<u8>)> {
        from_room(map, None, &[0, 1], child)
    }

    /// [`found`] from `room`, with the seed's `doors`.
    fn from_room(
        map: &[u8],
        room: Option<u8>,
        doors: &[u8],
        child: bool,
    ) -> Option<(Arrival<'static>, Vec<u8>)> {
        let leak = |s: &[StartSpec], doors| &*Box::leak(bytes(s, doors).into_boxed_slice());
        let (fixed, seed) = (leak(&STARTS[2..], &[]), leak(&STARTS[..2], doors));
        let (asks, to) = find(fixed, seed, map, room, child)?;
        Some((to, [asks, to.ask].concat()))
    }

    #[test]
    fn a_boss_room_goes_to_the_dungeon_whose_door_leads_there() {
        let to = |map, room, doors| from_room(map, Some(room), doors, true).unwrap();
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

    #[test]
    fn a_boss_room_no_dungeon_leads_to_goes_to_the_ages_start() {
        let to = |child| from_room(b"FakeTemple", Some(7), &[AWAY, 1], child).unwrap();
        assert_eq!(to(true), found(b"FakeField_Child", true).unwrap());
        assert_eq!(to(false), found(b"FakeField_Adult", false).unwrap());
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
        let (asks, to) = find(&[], &bytes, b"FakeField_Adult", None, false).unwrap();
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
