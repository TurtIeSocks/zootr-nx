//! The page's order (znx menu spec, Behaviour): Nearest (hops from Link's
//! area), Recent (the maps he last entered) or A to Z, up or down, ties A
//! to Z. Areas with no key (one he hasn't been to, or can't reach) come
//! last either way. A row's area is picked by rank each frame, so the
//! order needs no memory of its own.

#[cfg(not(target_os = "none"))]
use super::put;
use super::{BOOL, COUNT, Digits, MAX_AREAS, ZERO};

/// The data labels the order reads: each map's area, and the hops between
/// each pair of areas.
pub const MAPS: &[u8] = b"Maps\0";
pub const HOPS: &[u8] = b"Hops\0";
/// The most hops a count says: one digit.
pub const FAR: u8 = 63;
/// No key: last, up or down.
pub const NONE: u8 = u8::MAX;
/// How many maps `Znx.Recent` keeps, newest first.
pub const RECENT: usize = 32;
/// The GameData entries the seed adds for the order, with their names'
/// hashes: the key (an Int), whether it runs down (a Bool), and the maps
/// Link last entered (a UInt64Array of [`RECENT`] map names' `fnv`).
pub const SORT_KEY: (&str, u32) = ("Znx.SortKey", 0x5f02_0be0);
pub const SORT_DOWN: (&str, u32) = ("Znx.SortDown", 0x50e6_121d);
pub const RECENT_MAPS: (&str, u32) = ("Znx.Recent", 0xcb6c_c64d);

/// What the page orders by. X steps through them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Nearest,
    Recent,
    Az,
}

impl Key {
    /// The key `Znx.SortKey` holds.
    #[cfg_attr(target_os = "none", unsafe(link_section = ".far5"))]
    pub fn of(v: u32) -> Self {
        match v % 3 {
            0 => Self::Nearest,
            1 => Self::Recent,
            _ => Self::Az,
        }
    }

    pub fn next(self) -> Self {
        Self::of(self as u32 + 1)
    }
}

/// The player's choice: the key, and whether it runs down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sort {
    pub key: Key,
    pub down: bool,
}

/// The title naming each order, `TITLE` then [`Sort::title`].
pub const TITLE: &[u8] = b"Title";
/// The keys' names, in [`Key`] order, for the titles.
#[cfg(not(target_os = "none"))]
pub const KEY_NAMES: [&str; 3] = ["Nearest", "Recent", "A-Z"];

impl Sort {
    /// Its title's number: two a key, up then down.
    pub fn title(self) -> u32 {
        self.key as u32 * 2 + u32::from(self.down)
    }

    /// The titles' lines, in number order.
    #[cfg(not(target_os = "none"))]
    pub fn titles(page: &str) -> Vec<(String, String)> {
        let label = String::from_utf8_lossy(TITLE);
        (KEY_NAMES.iter().enumerate())
            .flat_map(|(k, name)| {
                [("▲", false), ("▼", true)].map(|(arrow, down)| {
                    let n = k as u32 * 2 + u32::from(down);
                    (format!("{label}{n}"), format!("{page}   {name} {arrow}"))
                })
            })
            .collect()
    }
}

/// The `Maps` label: each map, by its name's `fnv`, with its area.
#[cfg(not(target_os = "none"))]
pub fn encode_maps(maps: &[(u32, usize)]) -> String {
    let mut out = String::new();
    for &(hash, area) in maps {
        put(&mut out, hash.into(), BOOL);
        put(&mut out, area as u64, COUNT);
    }
    out
}

/// The `Hops` label for `n` areas: the hops from each area to each,
/// row by row. Both ways, since an exit can be one way.
#[cfg(not(target_os = "none"))]
pub fn encode_hops(n: usize, hops: impl Fn(usize, usize) -> u8) -> String {
    let mut out = String::new();
    for a in 0..n {
        for b in 0..n {
            put(&mut out, hops(a, b).min(FAR).into(), 1);
        }
    }
    out
}

/// The area of the map whose name's `fnv` is `hash`, from a `Maps` label.
#[cfg_attr(target_os = "none", unsafe(link_section = ".far5"))]
pub fn map_area(maps: &[u8], hash: u32) -> Option<usize> {
    let mut d = Digits::new(maps);
    loop {
        let h = d.take(BOOL)? as u32;
        let area = d.take(COUNT)? as usize;
        if h == hash {
            return Some(area);
        }
    }
}

/// The hops from area `a` to area `b` of `n`, from a `Hops` label:
/// [`NONE`] past its end, as for a seed without one.
#[cfg_attr(target_os = "none", unsafe(link_section = ".far5"))]
pub fn hops(text: &[u8], n: usize, a: usize, b: usize) -> u8 {
    if a == b {
        return 0;
    }
    match Digits::new(text).text.get(a * n + b) {
        Some(&c) if c - ZERO < FAR => c - ZERO,
        _ => NONE,
    }
}

/// Each of `n` areas' key for `key`, into `out`. `here` is Link's area,
/// `recent` the maps `Znx.Recent` holds, newest first, and `maps` the
/// `Maps` label that gives their areas.
#[cfg_attr(target_os = "none", unsafe(link_section = ".far5"))]
#[inline(never)]
pub fn keys(
    key: Key,
    n: usize,
    here: Option<usize>,
    (maps, hop_text): (&[u8], &[u8]),
    recent: &[u64],
    out: &mut [u8; MAX_AREAS],
) {
    let n = n.min(MAX_AREAS);
    for (a, k) in out.iter_mut().enumerate().take(n) {
        *k = match key {
            // Nowhere known: every area alike, so A to Z.
            Key::Nearest => here.map_or(0, |h| hops(hop_text, n, h, a)),
            Key::Recent => NONE,
            Key::Az => a as u8,
        };
    }
    if key == Key::Recent {
        // Oldest first, so an area's newest map has the last word.
        for (i, &map) in recent.iter().enumerate().take(RECENT).rev() {
            if let Some(k) = map_area(maps, map as u32)
                .filter(|&a| a < n)
                .and_then(|a| out.get_mut(a))
            {
                *k = i as u8;
            }
        }
    }
}

/// `recent` with `map` first: moved there if it's in it, else pushed on,
/// the oldest falling off. Whether it changed.
#[cfg_attr(target_os = "none", unsafe(link_section = ".far5"))]
pub fn remember(recent: &mut [u64], map: u64) -> bool {
    if recent.first().is_none_or(|&m| m == map) {
        return false;
    }
    // Each slot takes the one before it, down to the map's old place or
    // the end: a carried value, since a shifting copy pulls in `memmove`.
    let mut carry = map;
    for slot in recent.iter_mut() {
        let was = core::mem::replace(slot, carry);
        if was == map {
            break;
        }
        carry = was;
    }
    true
}

/// `n` areas in order of their `keys`.
pub struct Order<'a> {
    pub keys: &'a [u8],
    pub down: bool,
}

impl Order<'_> {
    pub fn len(&self) -> usize {
        self.keys.len()
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    /// Whether area `a` comes before area `b`.
    #[cfg_attr(target_os = "none", unsafe(link_section = ".far5"))]
    fn before(&self, a: usize, b: usize) -> bool {
        let key = |i: usize| self.keys.get(i).copied().unwrap_or(NONE);
        let (x, y) = (key(a), key(b));
        match (x == NONE, y == NONE) {
            (false, true) => true,
            (true, false) => false,
            _ if x != y => (x < y) != self.down,
            _ => a < b,
        }
    }

    /// Area `a`'s place in the order, from 0.
    #[cfg_attr(target_os = "none", unsafe(link_section = ".far6"))]
    pub fn rank(&self, a: usize) -> usize {
        (0..self.len()).filter(|&b| self.before(b, a)).count()
    }

    /// The area at place `rank`.
    #[cfg_attr(target_os = "none", unsafe(link_section = ".far6"))]
    pub fn at(&self, rank: usize) -> Option<usize> {
        (0..self.len()).find(|&a| self.rank(a) == rank)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(keys: &[u8], down: bool) -> Vec<usize> {
        let o = Order { keys, down };
        (0..keys.len()).map(|r| o.at(r).unwrap()).collect()
    }

    #[test]
    fn areas_order_by_key_then_a_to_z_with_no_key_last() {
        let keys = [3, 1, NONE, 1, 0];
        assert_eq!(order(&keys, false), [4, 1, 3, 0, 2]);
        // Down flips the key, not the ties, and no key stays last.
        assert_eq!(order(&keys, true), [0, 1, 3, 4, 2]);
        let o = Order {
            keys: &keys,
            down: false,
        };
        assert_eq!(o.rank(3), 2);
        assert_eq!(o.at(5), None);
    }

    #[test]
    fn each_key_gives_each_area_its_place() {
        let hop_text = encode_hops(3, |a, b| (a * 2 + b) as u8);
        let mut out = [0; MAX_AREAS];
        keys(
            Key::Nearest,
            3,
            Some(1),
            (b"", hop_text.as_bytes()),
            &[],
            &mut out,
        );
        assert_eq!(out[..3], [2, 0, 4], "from area 1, one way");
        keys(
            Key::Nearest,
            3,
            None,
            (b"", hop_text.as_bytes()),
            &[],
            &mut out,
        );
        assert_eq!(out[..3], [0, 0, 0]);
        // Area 2 was entered last and before that too; area 1 never, and
        // map 9 has no area.
        let maps = encode_maps(&[(10, 0), (20, 2)]);
        let labels = (maps.as_bytes(), &b""[..]);
        keys(Key::Recent, 3, None, labels, &[20, 9, 10, 20], &mut out);
        assert_eq!(out[..3], [2, NONE, 0]);
        keys(Key::Az, 3, None, labels, &[], &mut out);
        assert_eq!(order(&out[..3], true), [2, 1, 0]);
    }

    #[test]
    fn maps_and_hops_read_back_what_was_written() {
        let maps = encode_maps(&[(0xdead_beef, 7), (0x1234_5678, 120)]);
        assert_eq!(map_area(maps.as_bytes(), 0x1234_5678), Some(120));
        assert_eq!(map_area(maps.as_bytes(), 0xdead_beef), Some(7));
        assert_eq!(map_area(maps.as_bytes(), 5), None);
        let n = 5;
        let text = encode_hops(n, |a, b| (a * 10 + b) as u8);
        for a in 0..n {
            for b in 0..n {
                let want = match a == b {
                    true => 0,
                    false => (a * 10 + b).min(usize::from(FAR) - 1) as u8,
                };
                assert_eq!(hops(text.as_bytes(), n, a, b), want, "{a} {b}");
            }
        }
        assert_eq!(hops(b"", n, 0, 1), NONE);
    }

    #[test]
    fn a_map_entered_goes_first_once() {
        let mut recent = [3, 2, 1, 0];
        assert!(remember(&mut recent, 7));
        assert_eq!(recent, [7, 3, 2, 1]);
        assert!(remember(&mut recent, 2));
        assert_eq!(recent, [2, 7, 3, 1]);
        assert!(remember(&mut recent, 1));
        assert_eq!(recent, [1, 2, 7, 3]);
        assert!(!remember(&mut recent, 1), "still there");
        assert!(!remember(&mut [], 2));
    }

    #[test]
    fn each_order_has_its_title() {
        let titles = Sort::titles("Fake");
        let down = Sort {
            key: Key::Recent,
            down: true,
        };
        assert_eq!(titles.len(), 6);
        assert_eq!(
            titles[down.title() as usize],
            ("Title3".into(), "Fake   Recent ▼".into())
        );
    }

    #[test]
    fn the_key_steps_round() {
        let keys: Vec<Key> = (0..4).map(Key::of).collect();
        assert_eq!(keys, [Key::Nearest, Key::Recent, Key::Az, Key::Nearest]);
        assert_eq!(Key::Az.next(), Key::Nearest);
    }
}
