//! The shop cursor: where each shelf stand-in stands and how far the
//! shelf's select effect, the cursor, moves from where the game
//! places it to sit on the item's middle ([`moved`]). The game places the
//! effect on the goods' own position, a set lift above it, which misses an
//! item resting on the plank or leaning.

use crate::spots::{pack, unpack};

/// How far from an entry's spot the effect may be placed and still take
/// its offset, in metres. A stand-in stands on its own entry, and no two
/// slots in the game sit this near (the closest are 0.59 m apart), so
/// goods with no entry never take another's.
pub const CURSOR_REACH: f32 = 0.3;

/// Where the cursor entries' GameData hashes start, [`Cursor::WORDS`] to
/// an entry: murmur3 of `Rando_Cursor`, so the hook needs no name hashing.
pub const CURSOR_KEY: u32 = 0x5ea3_1bfc;

/// One shelf stand-in's entry: where it stands, in centimetres, and how
/// far the cursor moves from where the game places it, in millimetres.
/// The seed writes each as unsaved UInt64s in GameData, at [`Cursor::key`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cursor {
    pub at: [i16; 3],
    pub by: [i16; 3],
}

impl Cursor {
    /// How many GameData words an entry takes.
    pub const WORDS: u32 = 2;

    /// The GameData hash of entry `i`'s `word`: 0 where it stands, 1 its
    /// offset.
    pub fn key(i: u32, word: u32) -> u32 {
        CURSOR_KEY
            .wrapping_add(i.wrapping_mul(Self::WORDS))
            .wrapping_add(word)
    }

    /// Its GameData words: where it stands, then its offset.
    pub fn words(&self) -> [u64; Self::WORDS as usize] {
        [pack(self.at), pack(self.by)]
    }

    /// The entry from its GameData words.
    pub fn from_words([at, by]: [u64; Self::WORDS as usize]) -> Self {
        Self {
            at: unpack(at),
            by: unpack(by),
        }
    }

    /// The square of its distance from `cm`, in centimetres.
    fn distance2(&self, [x, y, z]: [i32; 3]) -> i32 {
        let [ax, ay, az] = self.at;
        let (dx, dy, dz) = (i32::from(ax) - x, i32::from(ay) - y, i32::from(az) - z);
        dx * dx + dy * dy + dz * dz
    }
}

/// [`CURSOR_REACH`] in centimetres, squared.
const REACH_CM2: i32 = 30 * 30;

/// Where the cursor goes when the game places it at `pos`: moved by the
/// offset of the nearest of `cursors` within [`CURSOR_REACH`], or `None`
/// with none that near (vanilla goods), where it stays. Whole centimetres, to
/// keep it small: it's cave code, as the far code is full.
#[inline(never)]
pub fn moved(cursors: impl Iterator<Item = Cursor>, pos: [f32; 3]) -> Option<[f32; 3]> {
    let [x, y, z] = pos;
    let cm = [(x * 100.0) as i32, (y * 100.0) as i32, (z * 100.0) as i32];
    let (mut best, mut near) = (REACH_CM2, None);
    for c in cursors {
        let d = c.distance2(cm);
        if d <= best {
            (best, near) = (d, Some(c.by));
        }
    }
    let [bx, by, bz] = near?;
    let mm = |v: i16| f32::from(v) * 0.001;
    Some([x + mm(bx), y + mm(by), z + mm(bz)])
}

#[cfg(test)]
mod tests {
    use super::*;

    const SLOT: Cursor = Cursor {
        at: [-364, 11_196, -2_601],
        by: [120, -85, 40],
    };

    fn near(a: [f32; 3], b: [f32; 3]) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() < 1e-3)
    }

    #[test]
    fn an_entry_comes_back_from_its_words() {
        let far = Cursor {
            at: [i16::MAX, i16::MIN, 0],
            by: [i16::MAX, i16::MIN, -1],
        };
        for c in [SLOT, far] {
            assert_eq!(Cursor::from_words(c.words()), c);
        }
    }

    #[test]
    fn the_cursor_takes_the_offset_of_the_entry_it_lands_on() {
        let got = moved([SLOT].into_iter(), [-3.6, 111.95, -26.0]).unwrap();
        assert!(near(got, [-3.48, 111.865, -25.96]), "{got:?}");
    }

    #[test]
    fn goods_with_no_entry_near_keep_the_games_place() {
        let pos = [-3.0, 111.96, -26.01];
        assert_eq!(moved([SLOT].into_iter(), pos), None);
        assert_eq!(moved([].into_iter(), pos), None);
    }

    #[test]
    fn the_nearest_entry_wins() {
        let next = Cursor {
            at: [-344, 11_196, -2_601],
            by: [0, 500, 0],
        };
        let got = moved([SLOT, next].into_iter(), [-3.47, 111.96, -26.01]).unwrap();
        assert!(near(got, [-3.47, 112.46, -26.01]), "{got:?}");
    }
}
