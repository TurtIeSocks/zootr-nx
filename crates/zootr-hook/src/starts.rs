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
/// in. A warp lands as the warp songs do, on a spot no exit uses (Link's
/// house, the Temple of Time). Else he lands as through an exit, at one of
/// its arrival points.
#[derive(Debug, PartialEq)]
pub struct Arrival<'a, S: ?Sized = [u8]> {
    pub map: &'a S,
    pub spot: &'a S,
    pub boot: &'a S,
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

/// The starts' bytes: per entry its kind (0 for a map, [`CHILD`],
/// [`ADULT`]), the map's name, its flags, then the arrival's map, spot and
/// boot event, each name its length, its bytes and a 0.
#[cfg(not(target_os = "none"))]
pub fn bytes(starts: &[StartSpec]) -> Vec<u8> {
    use crate::table::push_name as name;
    let mut out = Vec::new();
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
        let to = s.to.map_or(["", "", ""], |to| [to.map, to.spot, to.boot]);
        for n in to {
            name(&mut out, n);
        }
    }
    out
}

/// One name: its bytes without the 0, and what follows. Far, as
/// [`find`].
#[cfg_attr(target_os = "none", unsafe(link_section = ".far2"))]
fn name(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let (&len, rest) = bytes.split_first()?;
    let len = len as usize;
    Some((rest.get(..len)?, rest.get(len + 1..)?))
}

/// Where Return to Start sends Link from `map` at his age, from the
/// starts' `bytes`: the map's own arrival when the seed names the map, else
/// his age's start. `None` refuses. Far: the cave is full.
#[cfg_attr(target_os = "none", unsafe(link_section = ".far2"))]
pub fn find<'a>(bytes: &'a [u8], map: &[u8], child: bool) -> Option<Arrival<'a>> {
    let age = if child { CHILD } else { ADULT };
    let mut rest = bytes;
    let mut found = None;
    while let Some((&kind, after)) = rest.split_first() {
        let (key, after) = name(after)?;
        let (&flags, after) = after.split_first()?;
        let (to, after) = name(after)?;
        let (spot, after) = name(after)?;
        let (boot, after) = name(after)?;
        rest = after;
        let arrival = (flags & REFUSE == 0).then_some(Arrival {
            map: to,
            spot,
            boot,
            warp: flags & WARP != 0,
        });
        match kind {
            0 if key == map => return arrival,
            k if k == age => found = arrival,
            _ => {}
        }
    }
    found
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

    #[test]
    fn a_dungeon_map_goes_to_its_entrance_at_either_age() {
        let bytes = bytes(STARTS);
        let to = find(&bytes, b"FakeTemple", true).unwrap();
        assert_eq!(to.map, b"FakeTemple");
        assert_eq!(to.spot, b"FakeTemple_Entrance");
        assert_eq!(to.boot, b"FakeExit_Arrive");
        assert!(!to.warp);
        assert_eq!(find(&bytes, b"FakeTemple", false), Some(to));
    }

    #[test]
    fn anywhere_else_goes_to_the_ages_start_as_a_warp() {
        let bytes = bytes(STARTS);
        let child = find(&bytes, b"FakeField_Child", true).unwrap();
        assert_eq!(
            (child.map, child.spot, child.warp),
            (&b"FakeForest_Child"[..], &b"FakeBed"[..], true)
        );
        assert_eq!(child.boot, b"FakeWarp_Arrive");
        let adult = find(&bytes, b"FakeField_Adult", false).unwrap();
        assert_eq!(adult.spot, b"FakePad");
    }

    #[test]
    fn a_map_without_an_arrival_refuses() {
        assert_eq!(find(&bytes(STARTS), b"FakeCollapse", false), None);
    }

    #[test]
    fn no_starts_refuse_everywhere() {
        assert_eq!(find(&[], b"FakeField_Child", true), None);
    }
}
