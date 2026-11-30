//! Where Link would come back from a void, and the water at his
//! controller: what the Bronze Scale's safe ground reads.

use std::fmt;

use anyhow::{Context, Result};

use super::Memory;
use super::actors::actors;

/// Where Link's actor keeps his components, and where among them his
/// movement component and his restart point sit.
const COMPONENTS: u64 = 0x270;
const MOVEMENT: u64 = 0x320;
const RESTART: u64 = 0x358;
/// The movement component's place in the player object, and the player's
/// action verb.
const MOVEMENT_IN_OWNER: u64 = 0x1d50;
const VERB: u64 = 0x36e8;
/// The restart point's two slots (position, then yaw), and the byte whose
/// bit picks the second.
const RESTART_POS: u64 = 0x18a4;
const RESTART_YAW: u64 = 0x18c4;
const RESTART_SECOND: u64 = 0x1c34;
/// The steps from the components to the character controller, and where
/// it keeps its water.
const CONTROLLER: [u64; 4] = [0x50, 0x20, 0x10, 0x8];
const WATER: u64 = 0x38;
/// The water's in-water byte, its valid bits, its surface height and
/// Link's depth under it.
const IN_WATER: u64 = 0x190;
const VALID: u64 = 0x1d0;
const SURFACE: u64 = 0xec;
const DEPTH: u64 = 0x120;
const POS: u64 = 0x31c;
/// How long the controller has been falling.
const FALLING: u64 = 0x1dc;

/// Link's swim state as the game holds it.
pub struct Swim {
    pub actor: u64,
    pub restart: u64,
    pub pos: [f32; 3],
    pub verb: u32,
    /// Both restart slots, position and yaw, and whether the second is
    /// the one in use.
    pub slots: [([f32; 3], f32); 2],
    pub second: bool,
    /// The water at his controller: its address, in-water byte, valid
    /// bits, surface and depth. None with no water object.
    pub water: Option<(u64, u8, u16, f32, f32)>,
    /// The controller, and how long it has been falling.
    pub controller: u64,
    pub falling: f32,
}

fn f32s<const N: usize>(mem: &impl Memory, at: u64) -> Result<[f32; N]> {
    let b = mem.read(at, 4 * N)?;
    Ok(std::array::from_fn(|i| {
        f32::from_le_bytes(b[4 * i..4 * i + 4].try_into().unwrap())
    }))
}

/// Read Link's swim state, `main` being where `main` loads.
pub fn swim(mem: &impl Memory, main: u64) -> Result<Swim> {
    let actor = (actors(mem, main)?.into_iter())
        .find(|a| a.name.starts_with("Player_"))
        .context("no Player_ actor: Link isn't in play")?
        .at;
    let components = mem.u64(actor + COMPONENTS)?;
    let owner = mem.u64(components + MOVEMENT)? - MOVEMENT_IN_OWNER;
    let restart = mem.u64(components + RESTART)?;
    let mut controller = components;
    for step in CONTROLLER {
        controller = mem.u64(controller + step)?;
    }
    let water = mem.u64(controller + WATER)?;
    let slot = |i: u64| -> Result<_> {
        let [yaw] = f32s(mem, restart + RESTART_YAW + 4 * i)?;
        Ok((f32s(mem, restart + RESTART_POS + 16 * i)?, yaw))
    };
    let water = match water {
        0 => None,
        w => Some((
            w,
            mem.read(w + IN_WATER, 1)?[0],
            mem.u32(w + VALID)? as u16,
            f32s::<1>(mem, w + SURFACE)?[0],
            f32s::<1>(mem, w + DEPTH)?[0],
        )),
    };
    Ok(Swim {
        actor,
        restart,
        pos: f32s(mem, actor + POS)?,
        verb: mem.u32(owner + VERB)?,
        slots: [slot(0)?, slot(1)?],
        second: mem.read(restart + RESTART_SECOND, 1)?[0] & 0x10 != 0,
        water,
        controller,
        falling: f32s::<1>(mem, controller + FALLING)?[0],
    })
}

impl fmt::Display for Swim {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let p = |[x, y, z]: [f32; 3]| format!("{x:.2},{y:.2},{z:.2}");
        writeln!(
            f,
            "Link {:#x} at {} verb {}",
            self.actor,
            p(self.pos),
            self.verb
        )?;
        let (c, fall) = (self.controller, self.falling);
        writeln!(f, "controller {c:#x}: falling {fall:.3}")?;
        let in_use = usize::from(self.second);
        for (i, (at, yaw)) in self.slots.iter().enumerate() {
            let mark = if i == in_use { " (in use)" } else { "" };
            let addr = self.restart + RESTART_POS + 16 * i as u64;
            writeln!(f, "restart {i} at {addr:#x}: {} yaw {yaw:.3}{mark}", p(*at))?;
        }
        match self.water {
            Some((at, in_water, valid, surface, depth)) => write!(
                f,
                "water {at:#x}: in {in_water} valid {valid:#x} surface {surface:.2} depth {depth:.2}"
            ),
            None => write!(f, "water: none"),
        }
    }
}
