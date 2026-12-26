//! The Dream World's checks, as the seed wrote them. Its chests' are in the
//! table, after the starts:
//! each holder's placement, the saved Bool set once it gives its item, and
//! the vanilla drop it holds from then on.
//!
//! The Hall of Fallen Foes swaps Link's pouch for its own on the way in
//! and puts his back on the way out, so what a check gives inside would
//! go with the Hall's pouch. While the swap holds, the hook also writes
//! each grant of a check here into the Hall's stash of Link's own pouch,
//! which the way out adds back (`game/dream.rs`).
//!
//! What breaks there is a [`crate::Spot`] as anywhere, its once flag and
//! all. The table has no room for what else the hook asks of it, so that's
//! in GameData: what each spot's item is in Link's pouch ([`pouched`]), and
//! each item a step of one asks whether Link owns ([`owned`]).

use crate::saved::{self, Saved, String64, UInt64};

/// The reasons the pouch add is called with by the Hall's swap: its own
/// loadout on the way in, and Link's pouch put back on the way out. Never
/// a find.
pub const LOADOUT: u32 = 10;
pub const RESTORED: u32 = 11;

/// Whether the pouch add's `reason` is the Hall's swap.
pub fn swapping(reason: u32) -> bool {
    reason == LOADOUT || reason == RESTORED
}

/// What the item dropped at spot `i` is in Link's pouch: written only for a
/// spot of the Dream World.
pub fn pouched(i: u32) -> Saved<String64> {
    saved::DREAM_PICKUPS.nth(i)
}

/// Asked item `k`: its name, and the id of the Bool the hook keeps true
/// while Link's own pouch holds it, inside the Hall and out.
pub fn owned(k: u32) -> (Saved<String64>, Saved<UInt64>) {
    let item = saved::DREAM_OWNED.nth(k.wrapping_mul(2));
    (item, Saved::at(item.nth(1).id()))
}

/// One check as the seed writes it.
#[cfg(not(target_os = "none"))]
#[derive(Clone, Copy, Debug)]
pub struct DreamSpec<'a> {
    pub placement: u64,
    /// The murmur3 of its once flag's name.
    pub flag: u32,
    /// The drop it holds once the flag is set.
    pub vanilla: &'a str,
}

/// The checks' bytes, grouped by vanilla drop so each is written once:
/// the drop as the table writes a name, how many checks hold it, then per
/// check its placement and flag, little endian.
#[cfg(not(target_os = "none"))]
pub fn bytes(checks: &[DreamSpec]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut drops: Vec<&str> = checks.iter().map(|c| c.vanilla).collect();
    drops.sort_unstable();
    drops.dedup();
    for drop in drops {
        let group: Vec<_> = checks.iter().filter(|c| c.vanilla == drop).collect();
        crate::table::push_name(&mut out, drop);
        out.push(u8::try_from(group.len()).expect("under 256 checks share a drop"));
        for c in group {
            out.extend(c.placement.to_le_bytes());
            out.extend(c.flag.to_le_bytes());
        }
    }
    out
}

/// The once flag and vanilla drop of the check placed as `placement`.
pub fn find(mut rest: &[u8], placement: u64) -> Option<(u32, &[u8])> {
    while !rest.is_empty() {
        let vanilla = crate::table::take_name(&mut rest)?;
        let (&n, after) = rest.split_first()?;
        rest = after;
        let mut i = 0;
        while i < n {
            let (at, after) = rest.split_first_chunk::<8>()?;
            let (flag, after) = after.split_first_chunk::<4>()?;
            rest = after;
            if u64::from_le_bytes(*at) == placement {
                return Some((u32::from_le_bytes(*flag), vanilla));
            }
            i += 1;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHECKS: &[DreamSpec] = &[
        DreamSpec {
            placement: 7,
            flag: 0xdead_beef,
            vanilla: "FakeRupee",
        },
        DreamSpec {
            placement: u64::MAX,
            flag: 3,
            vanilla: "FakeGold",
        },
    ];

    #[test]
    fn each_check_is_found_by_its_placement() {
        let b = bytes(CHECKS);
        assert_eq!(find(&b, 7), Some((0xdead_beef, &b"FakeRupee"[..])));
        assert_eq!(find(&b, u64::MAX), Some((3, &b"FakeGold"[..])));
        assert_eq!(find(&b, 8), None);
        assert_eq!(find(&[], 7), None);
    }

    #[test]
    fn each_drop_is_written_once() {
        let mut checks = CHECKS.to_vec();
        checks.push(DreamSpec {
            placement: 9,
            flag: 4,
            vanilla: "FakeRupee",
        });
        let b = bytes(&checks);
        assert_eq!(b.windows(9).filter(|w| w == b"FakeRupee").count(), 1);
        assert_eq!(find(&b, 9), Some((4, &b"FakeRupee"[..])));
        assert_eq!(find(&b, 7), Some((0xdead_beef, &b"FakeRupee"[..])));
    }

    #[test]
    fn a_cut_short_section_finds_nothing_past_the_cut() {
        let b = bytes(CHECKS);
        assert_eq!(find(&b[..b.len() - 3], 7), None);
        assert!(find(&b[..b.len() - 3], u64::MAX).is_some());
    }

    #[test]
    fn only_the_swap_s_own_adds_are_swapping() {
        assert!(swapping(10) && swapping(11));
        assert!(!swapping(0) && !swapping(12));
    }
}
