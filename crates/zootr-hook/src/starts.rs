//! Return to Start's places, as the seed wrote them after the [`Look`]: each
//! age's start, and each dungeon map's way back to its entrance. The hook
//! names none of them, so a seed that moves a start changes this data
//! alone.
//!
//! [`Look`]: crate::look::Look

/// What a start is for: an age anywhere else, or one map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum From<'a> {
    Child,
    Adult,
    Map(&'a str),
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

const CHILD: u8 = 1;
const ADULT: u8 = 2;
/// An entry's flags: it lands as a warp, or it refuses.
const WARP: u8 = 1;
const REFUSE: u8 = 2;

/// The starts' bytes: the prompts' shared beginning, then per entry its
/// kind (0 for a map, [`CHILD`], [`ADULT`]), the map's name, its flags,
/// then the arrival's map, spot, boot event and the rest of its prompt,
/// each name its length, its bytes and a 0. The prompts' message IDs share
/// all but their ends, and the table's room is tight.
#[cfg(not(target_os = "none"))]
pub fn bytes(starts: &[StartSpec]) -> Vec<u8> {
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
    name(&mut out, &first[..shared]);
    for s in starts {
        let (kind, map) = match s.from {
            From::Child => (CHILD, ""),
            From::Adult => (ADULT, ""),
            From::Map(map) => (0, map),
        };
        out.push(kind);
        name(&mut out, map);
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
#[cfg_attr(target_os = "none", unsafe(link_section = ".far3"))]
fn name(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let (&len, rest) = bytes.split_first()?;
    let len = len as usize;
    Some((rest.get(..len)?, rest.get(len + 1..)?))
}

/// One set of starts read for a map and an age: the prompts' shared
/// beginning, the entry naming the map (`Some(None)` refuses there), and
/// the age's start.
struct Scan<'a> {
    asks: &'a [u8],
    map: Option<Option<Arrival<'a>>>,
    age: Option<Arrival<'a>>,
}

/// [`Scan`] `bytes` for `map` at `age`. `None` for no starts at all.
#[cfg_attr(target_os = "none", unsafe(link_section = ".far3"))]
fn scan<'a>(bytes: &'a [u8], map: &[u8], age: u8) -> Option<Scan<'a>> {
    let (asks, mut rest) = name(bytes)?;
    let mut start = None;
    while let Some((&kind, after)) = rest.split_first() {
        let (key, after) = name(after)?;
        let (&flags, after) = after.split_first()?;
        let (to, after) = name(after)?;
        let (spot, after) = name(after)?;
        let (boot, after) = name(after)?;
        let (ask, after) = name(after)?;
        rest = after;
        let arrival = (flags & REFUSE == 0).then_some(Arrival {
            map: to,
            spot,
            boot,
            ask,
            warp: flags & WARP != 0,
        });
        match kind {
            0 if key == map => {
                let map = Some(arrival);
                return Some(Scan {
                    asks,
                    map,
                    age: None,
                });
            }
            k if k == age => start = arrival,
            _ => {}
        }
    }
    Some(Scan {
        asks,
        map: None,
        age: start,
    })
}

/// Where Return to Start sends Link from `map` at his age: the map's own
/// arrival where the `fixed` starts (the patch's, the same every seed) or
/// the `seed`'s name the map, else his age's start, with that set's
/// prompts' shared beginning. `None` refuses. The arrival's `ask` is its
/// prompt's end. Far: the cave is full.
#[cfg_attr(target_os = "none", unsafe(link_section = ".far3"))]
pub fn find<'a>(
    fixed: &'a [u8],
    seed: &'a [u8],
    map: &[u8],
    child: bool,
) -> Option<(&'a [u8], Arrival<'a>)> {
    let age = if child { CHILD } else { ADULT };
    let mut start = None;
    for bytes in [fixed, seed] {
        let Some(s) = scan(bytes, map, age) else {
            continue;
        };
        if let Some(to) = s.map {
            return Some((s.asks, to?));
        }
        start = start.or(s.age.map(|to| (s.asks, to)));
    }
    start
}

/// The fixed starts the patch writes after the third far room's code
/// (`__starts`): a little-endian u16 length, then that many bytes of
/// [`bytes`].
#[cfg(target_os = "none")]
#[unsafe(link_section = ".far3")]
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
            from: From::Map("FakeTemple"),
            to: Some(to("FakeTemple", "FakeTemple_Entrance", false)),
        },
        StartSpec {
            from: From::Map("FakeCollapse"),
            to: None,
        },
    ];

    /// Where `map` at an age goes, and its whole prompt: the maps' starts
    /// fixed, the ages' the seed's.
    fn found(map: &[u8], child: bool) -> Option<(Arrival<'static>, Vec<u8>)> {
        let leak = |s: &[StartSpec]| &*Box::leak(bytes(s).into_boxed_slice());
        let (fixed, seed) = (leak(&STARTS[2..]), leak(&STARTS[..2]));
        let (asks, to) = find(fixed, seed, map, child)?;
        Some((to, [asks, to.ask].concat()))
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
        let bytes = bytes(STARTS);
        let (asks, to) = find(&[], &bytes, b"FakeField_Adult", false).unwrap();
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
        assert_eq!(find(&[], &[], b"FakeField_Child", true), None);
    }

    #[test]
    fn a_map_the_fixed_starts_refuse_never_falls_back_to_the_age() {
        let fixed = bytes(&STARTS[3..]);
        let seed = bytes(&STARTS[..2]);
        assert_eq!(find(&fixed, &seed, b"FakeCollapse", true), None);
        assert!(find(&fixed, &seed, b"FakeField_Child", true).is_some());
    }
}
