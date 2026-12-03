//! A warp's turn, on Link's update: what [`crate::face`] decides, written
//! to the yaw rate in his physics record. The record is found from the
//! character controller the warp moves: its body names it in the physics
//! world, which the physics manager holds. Each step is checked, and a
//! lookup that fails writes nothing. See `docs/research/link-facing.md`.

use core::sync::atomic::Ordering::{Acquire, Relaxed, Release};

use super::dev::{controller, is_player, single};
use super::{at, shared};
use crate::face::{Turn, atan2, step};
use crate::{Mailbox, Offsets};

/// Link's facing: his rotation's first row, cos then sin of his yaw.
const COS: usize = 0x328;
const SIN: usize = 0x330;
/// The controller's physics body, and in it the flags (bit 5 picks the
/// world) and the handle, whose `+8` is the body's id: its low 24 bits
/// are its index, all ones for none.
const BODY: usize = 0x20;
const FLAGS: usize = 0x70;
const WORLD_BIT: u32 = 5;
const HANDLE: usize = 0x78;
const ID: usize = 8;
const NO_INDEX: u32 = 0xff_ffff;
/// From the physics manager to a world: its worlds, the one picked by the
/// world bit, and in that the physics world itself.
const WORLDS: usize = 0xc0;
const WORLD: usize = 0xc8;
const PHYSICS_WORLD: usize = 0xe0;
/// The world's bodies: their blocks, 42 bodies of 0xc0 bytes each, and how
/// many there are. A body points back at the controller's, and names its
/// motion.
const BODY_BLOCKS: usize = 0x48;
const BODY_COUNT: usize = 0x130;
const PER_BLOCK: u32 = 42;
const BODY_SIZE: usize = 0xc0;
const OWNER: usize = 0xb8;
const MOTION_ID: usize = 0x80;
/// The world's motions: their blocks, 64 motions of 0x80 bytes each, and
/// how many there are. A motion names its first body.
const MOTION_BLOCKS: usize = 0x708;
const MOTION_COUNT: usize = 0x798;
const MOTION_SHIFT: u32 = 6;
const MOTION_SIZE: usize = 0x80;
const FIRST_BODY: usize = 0x60;
/// The record in a motion, and its yaw rate, which the game applies once
/// and rewrites each frame.
const RECORD: usize = 0x10;
const TURN: usize = 0x34;

/// A warp landed Link: turn him to the mail's yaw from this update on, or
/// stop any turn when it has none.
pub(super) fn start(main: usize, mail: &Mailbox, actor: usize) {
    let turn = Turn::to(actor, mail.yaw);
    shared(main).turned.store(turn.actor, Relaxed);
    mail.turn.store(turn.left, Release);
}

/// On Link's update: write the turn left, if one is under way.
///
/// # Safety
/// The offsets are this build's.
pub(super) unsafe fn turn(main: usize, o: &Offsets, actor: usize) {
    let sh = shared(main);
    let left = sh.dev.turn.load(Acquire);
    if left == 0 || !unsafe { is_player(main, o, actor) } {
        return;
    }
    let mut turn = Turn {
        actor: sh.turned.load(Relaxed),
        yaw: sh.dev.yaw,
        left,
    };
    let yaw = unsafe {
        let (cos, sin) = (
            *((actor + COS) as *const f32),
            *((actor + SIN) as *const f32),
        );
        atan2(sin, cos)
    };
    let rate = step(&mut turn, actor, yaw);
    sh.dev.turn.store(turn.left, Relaxed);
    if let Some(rate) = rate
        && let Some(record) = unsafe { record(main, o, actor) }
    {
        unsafe { *((record + TURN) as *mut f32) = rate };
    }
}

/// Link's physics record, from his controller's body through the physics
/// world: each step checked by its vtable, its bounds or its link back.
unsafe fn record(main: usize, o: &Offsets, actor: usize) -> Option<usize> {
    unsafe {
        let body = at(controller(main, o, actor)?, BODY)?;
        if *(body as *const usize) != main + o.body_vtable as usize {
            return None;
        }
        let world_idx = (*((body + FLAGS) as *const u64) >> WORLD_BIT) as usize & 1;
        let raw = *((at(body, HANDLE)? + ID) as *const u64);
        let id = raw as u32;
        let index = id & NO_INDEX;
        if raw == u64::MAX || index == NO_INDEX {
            return None;
        }
        let worlds = at(single(main, o.physics)?, WORLDS)?;
        let world = at(at(worlds, WORLD + world_idx * 8)?, PHYSICS_WORLD)?;
        if index >= *((world + BODY_COUNT) as *const u32) {
            return None;
        }
        let block = at(at(world, BODY_BLOCKS)?, (index / PER_BLOCK) as usize * 8)?;
        let hknp_body = block + (index % PER_BLOCK) as usize * BODY_SIZE;
        if at(hknp_body, OWNER)? != body {
            return None;
        }
        let motion_id = *((hknp_body + MOTION_ID) as *const u32);
        if motion_id == 0 || motion_id >= *((world + MOTION_COUNT) as *const u32) {
            return None;
        }
        let slot = (motion_id >> MOTION_SHIFT) as usize * 8;
        let block = at(at(world, MOTION_BLOCKS)?, slot)?;
        let motion = block + (motion_id & ((1 << MOTION_SHIFT) - 1)) as usize * MOTION_SIZE;
        (*((motion + FIRST_BODY) as *const u32) == id).then_some(motion + RECORD)
    }
}
