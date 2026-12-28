//! The hook's code in its rooms: each room's bytes as `build.rs` linked
//! them, with the cave's slots and Return to Start's fixed starts written
//! in, and the skips beside them.

use anyhow::{Result, ensure};
use zootr_hook::starts::STARTS_ROOM;
use zootr_hook::{MENU_CYCLE, Room, SLOTS};

use super::{Hook, Patch, branch, fit, skips};
use crate::game::Release;

/// The hook's code as `build.rs` packed and linked it: each room's, in
/// [`Regions::rooms`](zootr_hook::Regions::rooms)' order, and where in them
/// the fixed starts go.
pub(super) struct Linked {
    pub(super) rooms: &'static [Code],
    pub(super) starts: u32,
}

/// One room's code: the room's name, its bytes, and how many of them are
/// code, before its constants.
pub(super) struct Code {
    pub(super) room: &'static str,
    pub(super) bytes: &'static [u8],
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) code: usize,
}

impl Hook {
    /// Each room and its code as linked.
    pub(super) fn linked(&self) -> impl Iterator<Item = (Room, &'static Code)> {
        let rooms = self.build.regions.rooms();
        assert_eq!(
            rooms.len(),
            self.linked.rooms.len(),
            "rooms.rs lists every room"
        );
        (rooms.into_iter().zip(self.linked.rooms))
            .inspect(|(room, code)| assert_eq!(room.name, code.room, "rooms.rs's order"))
    }

    /// Each room's bytes as the patch writes them: the cave's with each
    /// slot's `b` written in, and Return to Start's fixed starts at
    /// `__starts` as a u16 length and their bytes, the same in every seed.
    pub(super) fn rooms(&self) -> Result<Vec<(Room, Vec<u8>)>> {
        let starts = zootr_hook::starts::bytes(&crate::return_start::fixed_starts(), &[]);
        let len = u16::try_from(starts.len()).expect("the fixed starts fit a u16");
        let starts = [&len.to_le_bytes()[..], &starts].concat();
        ensure!(
            starts.len() <= STARTS_ROOM as usize,
            "the {} fixed starts need {} bytes, {STARTS_ROOM} are kept",
            self.release.name(),
            starts.len()
        );
        let at = self.linked.starts;
        let mut placed = false;
        let rooms = self.linked().map(|(room, code)| {
            let mut bytes = code.bytes.to_vec();
            if room.at == self.build.regions.cave {
                let mut at = SLOTS;
                for slot in self.slots() {
                    let words = slot.bytes(room.at + at);
                    bytes[at as usize..][..words.len()].copy_from_slice(&words);
                    at += words.len() as u32;
                }
            }
            if (room.at..room.at + bytes.len() as u32).contains(&at) {
                bytes[(at - room.at) as usize..][..starts.len()].copy_from_slice(&starts);
                placed = true;
            }
            (room, bytes)
        });
        let rooms = rooms.collect();
        assert!(placed, "__starts is in a room");
        Ok(rooms)
    }

    /// The layout's word, the skips and the hook's rooms. The word goes
    /// first: a cheat writes these into a running game, and a tool that
    /// finds the hook there must find its layout too.
    pub(super) fn code(&self) -> Result<Vec<Patch>> {
        let skips = skips(&self.build).map(|(at, to)| Patch {
            at,
            bytes: branch(at, to, false).to_vec(),
        });
        // Each room ends at the first word past it the Mac's game rewrites,
        // which a cheat can't write over.
        let rooms = (self.rooms()?.into_iter())
            .map(|(room, bytes)| fit(room.at, bytes, room.end, self.release, room.name))
            .collect::<Result<Vec<_>>>()?;
        Ok([self.layout()]
            .into_iter()
            .chain(skips)
            .chain(rooms)
            .collect())
    }
}

/// What the port checks another build's rooms against: 1.1.1's hook, in
/// all its rooms together, and the table a seed with every shared slot and the
/// progressive lines writes (a seed's credits and ammo lines come on top,
/// which `the_fullest_table_fits` counts). [`MENU_CYCLE`] adds the slots.
/// Ice traps and free bombchus only set a bit, so they add no size.
pub fn needs() -> crate::port::Needs {
    use zootr_hook::{FREE_BOMBCHUS, ICE_TRAPS};
    let h = Hook::of(Release::V111);
    let flags = MENU_CYCLE | ICE_TRAPS | FREE_BOMBCHUS;
    let p = (h.plain(flags, &[])).expect("the table fits 1.1.1's room");
    let r = &h.build.regions;
    let table = p.iter().filter(|p| (r.table..r.table_end).contains(&p.at));
    let rooms = h.rooms().expect("the fixed starts fit 1.1.1's room");
    crate::port::Needs {
        code: rooms.iter().map(|(_, b)| b.len() as u32).sum(),
        table: table.map(|p| p.bytes.len() as u32).sum(),
    }
}

#[cfg(test)]
mod tests {
    use std::ops::Range;

    use super::super::tests::{assembly, terms};
    use super::*;
    use crate::port::arm;

    #[test]
    fn the_hook_never_uses_x18() {
        let x18 = |word| {
            let text = assembly(word);
            let hit = terms(&text).any(|w| w == "x18" || w == "w18");
            hit.then_some(text)
        };
        // mov x18, x0 and ldrb w18, [x9, #0x12]
        assert!(x18(0xaa00_03f2).is_some());
        assert!(x18(0x3940_4932).is_some());
        for h in Hook::all() {
            for (base, bytes, code) in pieces(h) {
                for (at, word) in words(base, &bytes[..code]) {
                    assert_eq!(x18(word), None, "at {at:#x}");
                }
            }
        }
    }

    /// Each word of `code`, which sits at `base`, and where it is.
    fn words(base: u32, code: &[u8]) -> impl Iterator<Item = (u32, u32)> {
        let words = (code.as_chunks::<4>().0.iter()).map(|&w| u32::from_le_bytes(w));
        (base..).step_by(4).zip(words)
    }

    /// Each room of `h`: where it is, the bytes the patch writes there,
    /// and how many of them are code. Each room's constants, and the fixed
    /// starts in theirs, follow its code.
    fn pieces(h: &Hook) -> Vec<(u32, Vec<u8>, usize)> {
        let code = h.linked.rooms.iter().map(|c| c.code);
        (h.rooms().unwrap().into_iter().zip(code))
            .map(|((room, bytes), code)| (room.at, bytes, code))
            .collect()
    }

    #[test]
    fn page_relative_addresses_land_in_the_hook() {
        for h in Hook::all() {
            let hook: Vec<_> = (pieces(h).into_iter())
                .map(|(at, bytes, _)| at..at + bytes.len() as u32)
                .collect();
            for (base, bytes, code) in pieces(h) {
                let code: Vec<_> = words(base, &bytes[..code]).collect();
                page_relative_addresses_land_in(&hook, &code);
            }
        }
    }

    fn page_relative_addresses_land_in(hook: &[Range<u32>], code: &[(u32, u32)]) {
        for (i, &(at, adrp)) in code.iter().enumerate() {
            let Some((register, page)) = arm::adrp(adrp, at) else {
                continue;
            };
            // The `add`, load or store that finishes the address, from the
            // same register.
            let low = (code[i + 1..].iter().take(arm::REACH as usize))
                .filter_map(|&(_, word)| arm::low12(word))
                .find(|&(from, _)| from == register);
            if let Some((_, low)) = low {
                let target = page + low;
                assert!(
                    hook.iter().any(|h| h.contains(&target)),
                    "adrp at {at:#x} to {target:#x}"
                );
            }
        }
    }
}
