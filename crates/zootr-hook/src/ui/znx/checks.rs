//! The check view (znx menu spec, step 4): A on an area lists its checks,
//! each a row with its name and, once done, the item Link got from it. X
//! hides the done ones, B goes back to the areas.

use super::{Digits, Reads};

/// Whether the check view hides done checks, as GameData keeps it (saved).
pub const HIDE_DONE: (&str, u32) = ("Znx.HideDone", 0xe558_028e);
/// The labels of a check's name and of the item Link got from it, each
/// numbered by the check's place over every area's checks.
pub const CHECK_NAME: &[u8] = b"C";
pub const CHECK_ITEM: &[u8] = b"I";
/// The footer's words the hook writes over the game's guides, as (label,
/// text): A's on the areas, B's and X's in the check view.
pub const GUIDE_CHECKS: (&str, &str) = ("GuideChecks", "Checks");
pub const GUIDE_AREAS: (&str, &str) = ("GuideAreas", "Areas");
pub const GUIDE_HIDE: (&str, &str) = ("GuideHide", "Hide done");
/// The data label naming the pause overlay's first guide's text pane, by
/// its path from the overlay's root. Its first two digits are the
/// guide's number.
pub const GUIDE_PANE: &[u8] = b"GuidePane\0";

/// One area's checks, read from the data labels a check at a time.
pub struct Checks<'a> {
    flags: Digits<'a>,
    next: u16,
    end: u16,
}

impl<'a> Checks<'a> {
    /// Area `area`'s, from the `Areas` and `Flags` labels, the areas before
    /// it read past. None past the labels' end.
    #[cfg_attr(target_os = "none", unsafe(link_section = ".far5"))]
    #[inline(never)]
    pub fn of(areas: &[u8], flags: &'a [u8], area: usize) -> Option<Self> {
        let (mut counts, mut flags) = (Digits::new(areas), Digits::new(flags));
        let mut first = 0u16;
        for _ in 0..area {
            let n = counts.count()?;
            for _ in 0..n {
                for _ in 0..flags.flags()? {
                    flags.flag()?;
                }
            }
            first += n;
        }
        let n = counts.count()?;
        Some(Self {
            flags,
            next: first,
            end: first + n,
        })
    }

    /// The next check: its place over every area's checks, and whether
    /// any of its flags is set.
    #[cfg_attr(target_os = "none", unsafe(link_section = ".far5"))]
    pub fn next(&mut self, game: &mut dyn Reads) -> Option<(u16, bool)> {
        if self.next >= self.end {
            return None;
        }
        let mut done = false;
        for _ in 0..self.flags.flags()? {
            let flag = self.flags.flag()?;
            done |= game.done(flag);
        }
        self.next += 1;
        Some((self.next - 1, done))
    }

    /// Its done and total checks.
    #[cfg_attr(target_os = "none", unsafe(link_section = ".far5"))]
    #[inline(never)]
    pub fn count(mut self, game: &mut dyn Reads) -> (u16, u16) {
        let total = self.end - self.next;
        let mut found = 0;
        while let Some((_, done)) = self.next(game) {
            found += done as u16;
        }
        (found, total)
    }

    /// The checks the view shows, done ones left out when `hide`: how many,
    /// and the one at `rank` among them.
    #[cfg_attr(target_os = "none", unsafe(link_section = ".far5"))]
    #[inline(never)]
    pub fn shown(
        mut self,
        game: &mut dyn Reads,
        hide: bool,
        rank: u16,
    ) -> (u16, Option<(u16, bool)>) {
        let (mut n, mut at) = (0, None);
        while let Some((i, done)) = self.next(game) {
            if hide && done {
                continue;
            }
            if n == rank {
                at = Some((i, done));
            }
            n += 1;
        }
        (n, at)
    }
}

/// The check view's place: its area, and the cursor's and top row's ranks
/// among the checks it shows.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct View {
    pub area: u16,
    pub cursor: u16,
    pub top: u16,
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::{Flag, encode_areas, encode_check};
    use super::*;

    /// A game whose `set` Bools are set.
    pub(crate) struct Set<'a>(pub &'a [u32]);

    impl Reads for Set<'_> {
        fn int(&mut self, _: u32) -> u32 {
            0
        }
        fn done(&mut self, flag: Flag) -> bool {
            matches!(flag, Flag::Bool(h) if self.0.contains(&h))
        }
    }

    /// Two areas: the first's two checks (flags 1; none), the second's
    /// three (flags 2; 3 or 4; 5).
    pub(crate) fn labels() -> (String, String) {
        let mut flags = String::new();
        for check in [&[1][..], &[], &[2], &[3, 4], &[5]] {
            let check: Vec<Flag> = check.iter().map(|&h| Flag::Bool(h)).collect();
            encode_check(&mut flags, &check);
        }
        (encode_areas(&[2, 3]), flags)
    }

    #[test]
    fn an_area_s_checks_are_numbered_over_every_area_s() {
        let (areas, flags) = labels();
        let (areas, flags) = (areas.as_bytes(), flags.as_bytes());
        let mut game = Set(&[4, 5]);
        let mut second = Checks::of(areas, flags, 1).unwrap();
        let read: Vec<_> = core::iter::from_fn(|| second.next(&mut game)).collect();
        assert_eq!(read, [(2, false), (3, true), (4, true)]);
        let count = |a| {
            Checks::of(areas, flags, a)
                .unwrap()
                .count(&mut Set(&[1, 4]))
        };
        assert_eq!((count(0), count(1)), ((1, 2), (1, 3)));
        assert!(Checks::of(areas, flags, 2).is_none());
    }

    #[test]
    fn hiding_done_checks_leaves_the_rest_in_order() {
        let (areas, flags) = labels();
        let shown = |hide, rank| {
            let checks = Checks::of(areas.as_bytes(), flags.as_bytes(), 1).unwrap();
            checks.shown(&mut Set(&[3]), hide, rank)
        };
        assert_eq!(shown(false, 1), (3, Some((3, true))));
        assert_eq!(shown(true, 1), (2, Some((4, false))));
        assert_eq!(shown(true, 2), (2, None));
    }
}
