//! The shop cursor's hook: the shelf's placing of its `select`
//! effect, moved onto the selected stand-in's middle ([`crate::moved`]).

use super::{dev, main, table};
use crate::layout::At;
use crate::layout::data::GameData;
use crate::{Cursor, OFFSETS, Offsets};

/// More entries than every shop's slots together: the reads stop at the
/// first entry the seed didn't write.
const MOST: u32 = 256;

/// The cursor entries the seed wrote to GameData, in order.
struct Cursors {
    main: usize,
    o: &'static Offsets,
    gd: At<GameData>,
    next: u32,
}

impl Iterator for Cursors {
    type Item = Cursor;

    fn next(&mut self) -> Option<Cursor> {
        if self.next == MOST {
            return None;
        }
        let c = unsafe { dev::cursor(self.main, self.o, self.gd, self.next) }?;
        self.next += 1;
        Some(c)
    }
}

/// Called in place of the shelf's placing of the cursor on the goods just
/// selected, with its arguments. Places it on a copy of `pos` moved by the
/// nearest cursor entry the seed wrote, so the node's own copy (and Navi's
/// target, set from it) stays as the game set it. With no entry near, or
/// no table, the game's own arguments, untouched.
///
/// # Safety
/// Only the game calls this, from the rewritten call site.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn shop_select(
    handle: usize,
    dir: *const [f32; 3],
    pos: *const [f32; 3],
    scale: f32,
) -> u64 {
    unsafe {
        let moved = table().and_then(|(main, table)| {
            let o = table.offsets;
            let gd = dev::single(main, o.gamedata)?;
            crate::moved(
                Cursors {
                    main,
                    o,
                    gd,
                    next: 0,
                },
                *pos,
            )
        });
        let place = OFFSETS.funcs.place_effect.of(main());
        match &moved {
            Some(at) => place(handle, dir, at, scale),
            None => place(handle, dir, pos, scale),
        }
    }
}
