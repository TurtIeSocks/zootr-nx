//! How each hooked function enters the hook and goes on in the game:
//! the slots the patch fills after the hook's entries, and where a run
//! into each hook starts.

use super::*;

/// `ret`.
const RET: u32 = 0xd65f_03c0;

/// What one of the hook's slots holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Slot {
    /// A `b` to where its hook goes on in the game.
    To(u32),
    /// A body hook's: the word its `bl` took the place of, then `ret`.
    Run(u32),
    /// A leaf hook's: the word its `b` took the place of, then a `b` to
    /// the word after it.
    Then(u32, u32),
}

impl Slot {
    /// Its words, placed at `at`.
    pub(super) fn bytes(self, at: u32) -> Vec<u8> {
        match self {
            Slot::To(to) => branch(at, to, false).to_vec(),
            Slot::Run(word) => [word, RET].iter().flat_map(|w| w.to_le_bytes()).collect(),
            Slot::Then(word, to) => [&word.to_le_bytes()[..], &branch(at + 4, to, false)].concat(),
        }
    }
}

impl Hook {
    /// What each of the hook's slots holds, in their order: a `b` past each
    /// entry hook's `pacibsp`, to each wrapped function, then each body
    /// hook's word and `ret`, then each leaf hook's word and a `b` past it,
    /// then a `b` to each controller read's stub,
    /// to the system tick's, back into the Randomizer tab's code, and to
    /// the actor creator.
    pub(super) fn slots(&self) -> impl Iterator<Item = Slot> + use<> {
        let b = &self.build;
        let to = (hooks(b).into_iter())
            .map(|(at, _)| at + 4)
            .chain(wraps(b, self.release).map(|w| w.function))
            .map(Slot::To);
        let run = (bodies(b, self.release).into_iter()).map(|body| Slot::Run(body.word));
        let then = (leaves(b).into_iter()).map(|l| Slot::Then(l.word, l.function + 4));
        let stubs = (npad_stubs(b).into_iter())
            .chain(tick_stubs(b))
            .chain(znx::resumes(b))
            .chain(gear::creator(b))
            .map(Slot::To);
        to.chain(run).chain(then).chain(stubs)
    }

    /// Where a run into the hook for the hooked function at `function`
    /// starts, and where it goes on in the game: an entry or leaf hook's
    /// `b` and the word past it, a body hook's `bl` and the word past that, a call
    /// wrap's hook entry and the function itself.
    pub fn run_bounds(&self, function: u32) -> Option<(u32, u32)> {
        let b = &self.build;
        let entry = (hooks(b).into_iter())
            .map(|(at, _)| at)
            .chain(leaves(b).map(|l| l.function))
            .find(|&at| at == function)
            .map(|at| (at, at + 4));
        let body = || {
            (bodies(b, self.release).into_iter())
                .find(|body| body.function == function)
                .map(|body| (body.at, body.at + 4))
        };
        let wrap = || {
            (wraps(b, self.release).into_iter())
                .find(|w| w.function == function)
                .map(|w| (b.regions.cave + w.entry, function))
        };
        entry.or_else(body).or_else(wrap)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{assembly, terms};
    use super::*;
    use zootr_hook::SLOTS;

    #[test]
    fn each_release_checks_baba_bags_at_the_drop_selector_s_calls() {
        for hook in Hook::all() {
            let (release, selector) = (hook.release, hook.build.entries.select_drops);
            let (entry, on) = hook.run_bounds(selector).unwrap();
            assert_eq!(on, selector, "{}", release.name());
            assert_eq!(hook.site(selector), None, "{}", release.name());
            let wrap = (wraps(&hook.build, release).into_iter())
                .find(|w| w.function == selector)
                .unwrap();
            for c in wrap.calls {
                let want = branch(c.at, entry, c.link).to_vec();
                assert_eq!(hook.site(c.at), Some(want), "{}", release.name());
            }
        }
    }

    #[test]
    fn each_slot_goes_on_past_its_pacibsp_into_its_function_or_to_its_stub() {
        let word =
            |b: &[u8], at: u32| u32::from_le_bytes(b[at as usize..][..4].try_into().unwrap());
        for h in Hook::all() {
            let (b, cave) = (&h.build, h.build.regions.cave);
            let (raw, code) = (h.linked.rooms[0].bytes, &h.rooms().unwrap()[0].1);
            let resumes = (hooks(b).into_iter()).map(|(at, _)| at + 4);
            let wrapped = wraps(b, h.release).map(|w| w.function);
            let stubs = (npad_stubs(b).into_iter())
                .chain(tick_stubs(b))
                .chain(znx::resumes(b))
                .chain(gear::creator(b));
            let mut slots: Vec<_> = resumes.chain(wrapped).map(Slot::To).collect();
            slots.extend(bodies(b, h.release).map(|body| Slot::Run(body.word)));
            slots.extend(leaves(b).map(|l| Slot::Then(l.word, l.function + 4)));
            slots.extend(stubs.map(Slot::To));
            let mut at = SLOTS;
            for (i, slot) in slots.into_iter().enumerate() {
                let want = match slot {
                    Slot::To(to) => branch(cave + at, to, false).to_vec(),
                    // The word, then `ret`.
                    Slot::Run(word) => [word.to_le_bytes(), 0xd65f_03c0u32.to_le_bytes()].concat(),
                    // The word, then a `b` past the one it took the place of.
                    Slot::Then(word, to) => {
                        [word.to_le_bytes(), branch(cave + at + 4, to, false)].concat()
                    }
                };
                for w in (at..).step_by(4).take(want.len() / 4) {
                    // brk #0 until the patch fills it.
                    assert_eq!(word(raw, w), 0xd420_0000, "slot {i}");
                }
                assert_eq!(code[at as usize..][..want.len()], want, "slot {i}");
                at += want.len() as u32;
            }
            assert_eq!(code[..SLOTS as usize], raw[..SLOTS as usize]);
            let end = at as usize;
            // Up to the fixed starts, if the cave holds them.
            let starts = (h.linked.starts.checked_sub(cave)).map_or(raw.len(), |s| s as usize);
            let rest = end..starts.min(raw.len());
            assert_eq!(code[rest.clone()], raw[rest]);
            // Past the last slot is code, not another slot left unfilled.
            assert_ne!(word(raw, end as u32), 0xd420_0000);
        }
    }

    #[test]
    fn a_body_or_leaf_hook_s_word_runs_as_well_in_the_hook() {
        for h in Hook::all() {
            let words = (bodies(&h.build, h.release)
                .map(|body| body.word)
                .into_iter())
            .chain(leaves(&h.build).map(|l| l.word));
            for word in words {
                let text = assembly(word);
                let mut words = terms(&text);
                // A load or store off a register: no literal, no branch,
                // and nothing of x30, which a body hook's `bl` changed.
                let op = words.next().unwrap();
                assert!(["ldr", "str", "ldp", "stp"].contains(&op), "{text}");
                assert!(text.contains('['), "{text}");
                assert!(words.all(|w| w != "x30" && w != "w30"), "{text}");
            }
        }
    }

    /// `br` and its signed forms: a jump to an address in a register.
    fn jumps_to_a_register(word: u32) -> bool {
        word & 0xfeff_f000 == 0xd61f_0000
    }

    /// A build that translates the game's code ahead of time follows a `b`
    /// to the function it names, but can't tell where a `br` goes, and may
    /// hand the caller back other x19 to x28 than it had. So the hook goes
    /// on to a game function through a slot, never a register.
    #[test]
    fn the_hook_never_jumps_to_an_address_in_a_register() {
        let jumps: Vec<_> = (Hook::all().iter())
            .flat_map(|h| h.linked.rooms.iter().map(move |r| (h.release.name(), r)))
            .flat_map(|(release, r)| {
                let words = r.bytes[..r.code].as_chunks::<4>().0.iter();
                (words.map(|&w| u32::from_le_bytes(w)).enumerate())
                    .filter(|&(_, w)| jumps_to_a_register(w))
                    .map(move |(i, w)| format!("{release} {}+{:#x} {}", r.room, i * 4, assembly(w)))
            })
            .collect();
        assert!(jumps.is_empty(), "{jumps:#?}");
    }

    /// The hook words of the build that translates the game's code ahead
    /// of time, in the functions we hook that it hooks as well, 1.1.1's,
    /// and the two drop functions, from its build of 2026-12-05: each
    /// `(start, length)`, a hook's point or the words it's found by, a
    /// masked one too. It refuses a patch that writes one, even a `bl`
    /// its mask still matches.
    const AHEAD_OF_TIME_HOOK_WORDS: [(u32, u32); 13] = [
        (0x6e_6cc0, 0x8),
        (0xa7_140c, 0x14),
        (0xa7_1478, 0xc),
        (0xa7_16a8, 0x18),
        (0xa7_180c, 0x1c),
        (0xa7_24e8, 0xc),
        (0x110_d570, 0x4),
        (0x110_d590, 0x10),
        (0x110_de20, 0x10),
        (0x2c2_171c, 0x14),
        (0x2c2_1774, 0xc),
        (0x2ef_4878, 0x18),
        (0x2ef_6550, 0x18),
    ];

    #[test]
    fn the_patch_writes_none_of_the_ahead_of_time_build_s_hook_words() {
        for p in Hook::of(Release::V111).plain(0, &[]).unwrap() {
            let end = p.at + p.bytes.len() as u32;
            for (at, len) in AHEAD_OF_TIME_HOOK_WORDS {
                assert!(
                    end <= at || at + len <= p.at,
                    "{:#x}..{end:#x} writes {at:#x}..{:#x}",
                    p.at,
                    at + len
                );
            }
        }
    }
}
