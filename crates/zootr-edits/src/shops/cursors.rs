//! Each shelf stand-in's cursor entry: where it stands and how far the
//! shelf's cursor moves from there to sit on its middle. The hook reads
//! them from GameData ([`zootr_hook::Cursor`]). The game places the cursor
//! a set lift over the goods' own position, which suits vanilla goods,
//! centred on their origin, but misses a stand-in resting on the plank or
//! leaning.

use zootr_hook::Cursor;

/// How far over the position it's given the cursor stands: the select
/// effect's own lift, in metres.
pub(crate) const LIFT: f32 = 0.25;

/// The entry for a stand-in whose slot stands at `pos`, risen by `rise`,
/// with its middle `middle` from its origin
/// ([`crate::heights::Hull::middle`]).
pub(crate) fn entry(pos: [f32; 3], rise: f32, middle: [f32; 3]) -> Cursor {
    let [x, y, z] = pos;
    let [mx, my, mz] = middle;
    let units = |v: f32, per_metre: f32| (v * per_metre).round() as i16;
    Cursor {
        at: [x, y + rise, z].map(|v| units(v, 100.0)),
        by: [mx, my - LIFT, mz].map(|v| units(v, 1000.0)),
    }
}

/// The GameData UInt64s each of `cursors` takes, by hash.
pub fn words(cursors: &[Cursor]) -> Vec<(u32, u64)> {
    (cursors.iter().zip(0..))
        .flat_map(|(c, i)| {
            (0..)
                .zip(c.words())
                .map(move |(w, v)| (Cursor::key(i, w).id(), v))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::shops::slots;
    use ounce_formats::vec3::dist;
    use zootr_hook::CURSOR_REACH;

    #[test]
    fn an_entry_is_where_the_stand_in_stands_and_its_middle_under_the_lift() {
        let c = entry([-3.641, 111.0, -26.0], 0.1, [0.05, 0.4, -0.02]);
        assert_eq!(c.at, [-364, 11_110, -2_600]);
        assert_eq!(c.by, [50, 150, -20]);
    }

    #[test]
    fn each_entry_takes_its_own_two_hashes() {
        let a = entry([1.0, 2.0, 3.0], 0.0, [0.0; 3]);
        let b = entry([4.0, 5.0, 6.0], 0.0, [0.0; 3]);
        let got = words(&[a, b]);
        let keys: Vec<u32> = got.iter().map(|(k, _)| *k).collect();
        assert_eq!(
            keys,
            [0, 1, 2, 3].map(|n| crate::saved::CURSORS.nth(n).id())
        );
        assert_eq!(Cursor::from_words([got[2].1, got[3].1]), b);
    }

    /// The hook takes the nearest entry within reach of where the game
    /// places the cursor, with no map to tell shops apart. A stand-in
    /// stands on its own entry, so the nearest is its own; goods with no
    /// entry (vanilla, unshuffled) must lie beyond reach of every other
    /// slot's. So no two slots in the game sit within reach (the closest,
    /// two of the Kokiri Shop's, are 0.59 m apart). And every slot's
    /// centimetres fit an i16.
    #[test]
    fn no_two_slots_anywhere_are_within_reach() {
        let Some(romfs) = dev_dump() else { return };
        let slots = slots(&romfs).unwrap();
        for (i, a) in slots.iter().enumerate() {
            assert!(
                a.pos.iter().all(|v| v.abs() < 327.0),
                "{} {:?}",
                a.holder(),
                a.pos
            );
            for b in &slots[i + 1..] {
                let d = dist(a.pos, b.pos);
                let (a, b) = (a.holder(), b.holder());
                assert!(d > CURSOR_REACH, "{a} and {b} are {d:.2} m apart");
            }
        }
    }
}
