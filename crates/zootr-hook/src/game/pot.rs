//! The Goron City spinning pot's prize, dealt an item shown a step at a
//! time. The pot makes its prize as the map loads and drops it in a scene,
//! so its slot starts on the first step and the hook keeps it at the level
//! Link would get: the held prize, and one lying there dropped. See
//! `docs/research/goron-pot-heart-piece.md`.

use super::chests::{hold, holder, progression_owned};
use super::{dev, func, pickup, shared};
use crate::layout::At;
use crate::layout::actor::Node;
use crate::{Chest, GORON_POT, Table, pick};

/// The holder slot the pot's prize is made in, by its name's hash.
const PRIZE: u32 = 0xd0dd_d3b5;
/// Set by the pot's own update once its prize is taken.
const TAKEN: u32 = 0x1d17_93e9;
/// Set once the scene that drops the prize has played.
const DROPPED: u32 = 0xf66c_eb94;

type MayDrop = unsafe extern "C" fn(usize) -> u32;
type Lay = unsafe extern "C" fn(usize);

/// Hold the pot's prize at Link's level, and lay it back where it dropped
/// when it already had. Never during an event: the drop scene and a get
/// hold on to the prize they started with.
///
/// # Safety
/// `node` is the pot's AI node, the table's offsets this build's.
pub(super) unsafe fn updated(main: usize, table: &Table, node: usize) -> Option<()> {
    let o = table.offsets;
    let (line, levels, first) = table.find(GORON_POT.as_bytes())?;
    unsafe {
        let gd = dev::single(main, o.gamedata)?;
        if dev::playing(main, o)? || dev::get_bool(main, o, gd, TAKEN)? {
            return None;
        }
        let next = pick(levels, progression_owned(main, o)?)?;
        let actor = At::<Node>::new(node).actor()?;
        let pot = Chest {
            actor: actor.0,
            holder: holder(actor)?.0,
            name: first.drop.as_ptr() as usize,
            index: 0,
            line,
            // Not a chest: a grant's remake leaves it to this.
            done: true,
        };
        let i = shared(main).with(|l| l.listed(pot))?;
        let ours = |c: &Chest| c.actor == actor.0;
        hold(main, o, i, PRIZE, next.as_ptr() as usize, ours);
        // The drop does nothing until the prize's actor is ready, so a new
        // one is laid a few frames on.
        let may_drop: MayDrop = func(main, o.pot_may_drop);
        if dev::get_bool(main, o, gd, DROPPED)? && may_drop(node) & 1 == 1 {
            let lay: Lay = func(main, o.pot_lay);
            lay(node);
        }
    }
    Some(())
}

/// Link takes a pickup: mark the pot's prize taken now, not at the pot's
/// next update, which would first hold the level after it.
///
/// # Safety
/// `pouched` is a live pickup's pouch content, the table's offsets this
/// build's.
pub(super) unsafe fn taken(main: usize, table: &Table, pouched: usize) -> Option<()> {
    unsafe {
        let (_, name) = pickup(pouched)?;
        if name.starts_with(GORON_POT.as_bytes()) {
            let gd = dev::single(main, table.offsets.gamedata)?;
            dev::set_bool(main, table.offsets, gd, TAKEN, true);
        }
    }
    Some(())
}
