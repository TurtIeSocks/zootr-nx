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

    /// The skips and the hook's rooms.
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
        Ok(skips.into_iter().chain(rooms).collect())
    }
}

/// What the port checks another build's rooms against: 1.1.1's hook, in
/// all its rooms together, and the table a seed with every flag and the
/// progressive lines writes (a seed's credits and ammo lines come on top,
/// which `the_fullest_table_fits` counts).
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

    use super::*;

    #[test]
    fn the_hook_never_uses_x18() {
        use yaxpeax_arch::{Decoder, U8Reader};
        use yaxpeax_arm::armv8::a64::InstDecoder;
        let x18 = |word: &[u8]| {
            let inst = InstDecoder::default()
                .decode(&mut U8Reader::new(word))
                .unwrap();
            let text = inst.to_string();
            let hit = text
                .split(|c: char| !c.is_alphanumeric())
                .any(|w| w == "x18" || w == "w18");
            hit.then_some(text)
        };
        // mov x18, x0 and ldrb w18, [x9, #0x12]
        assert!(x18(&0xaa00_03f2u32.to_le_bytes()).is_some());
        assert!(x18(&0x3940_4932u32.to_le_bytes()).is_some());
        for h in Hook::all() {
            for (at, bytes, code) in pieces(h) {
                for (i, word) in bytes[..code].chunks(4).enumerate() {
                    assert_eq!(x18(word), None, "at {:#x}", at as usize + i * 4);
                }
            }
        }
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
                .map(|(at, bytes, _)| i64::from(at)..i64::from(at) + bytes.len() as i64)
                .collect();
            for (base, bytes, code) in pieces(h) {
                page_relative_addresses_land_in(&hook, base, &bytes, code);
            }
        }
    }

    fn page_relative_addresses_land_in(hook: &[Range<i64>], base: u32, bytes: &[u8], code: usize) {
        let word = |i: usize| u32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
        for i in 0..code / 4 {
            let adrp = word(i);
            if adrp & 0x9f00_0000 != 0x9000_0000 {
                continue;
            }
            let pages = ((adrp >> 29) & 3) | (((adrp >> 5) & 0x7ffff) << 2);
            let pages = i64::from(((pages << 11) as i32) >> 11);
            let at = i64::from(base) + i as i64 * 4;
            let page = (at & !0xfff) + (pages << 12);
            // The `add` that finishes the address, from the same register.
            let rd = adrp & 0x1f;
            let add = (i + 1..(i + 8).min(code / 4))
                .map(word)
                .find(|w| w & 0xffc0_0000 == 0x9100_0000 && (w >> 5) & 0x1f == rd);
            if let Some(add) = add {
                let target = page + i64::from((add >> 10) & 0xfff);
                assert!(
                    hook.iter().any(|h| h.contains(&target)),
                    "adrp at {at:#x} to {target:#x}"
                );
            }
        }
    }
}
