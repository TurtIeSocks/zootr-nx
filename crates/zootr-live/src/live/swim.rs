//! Where Link would come back from a void, and the water at his
//! controller: what the Bronze Scale's safe ground reads.

use std::fmt;

use anyhow::{Context, Result, ensure};
use zootr_hook::layout::actor::{Actor, Components, Controller, Player, PlayerComponent, Water};
use zootr_hook::layout::{At, Field};

use super::actors::{actors, is_link};
use super::{Main, Memory};

type RestartAt = Field<PlayerComponent, [f32; 3]>;
type RestartYaw = Field<PlayerComponent, f32>;

/// The water object at Link's controller.
pub struct WaterAt {
    pub at: u64,
    /// The in-water byte: 1 in water.
    pub inside: u8,
    /// The object's valid bits.
    pub valid: u16,
    pub surface: f32,
    pub depth: f32,
}

/// Link's swim state as the game holds it.
pub struct Swim {
    pub actor: u64,
    pub restart: At<PlayerComponent>,
    pub pos: [f32; 3],
    pub verb: u32,
    /// Both restart slots, position and yaw, and whether the second is
    /// the one in use.
    pub slots: [([f32; 3], f32); 2],
    pub second: bool,
    /// None with no water object.
    pub water: Option<WaterAt>,
    /// The controller, and how long it has been falling.
    pub controller: u64,
    pub falling: f32,
}

impl Swim {
    /// Whether the game has him in water.
    pub fn in_water(&self) -> bool {
        self.water.as_ref().is_some_and(|w| w.inside == 1)
    }
}

/// Read Link's swim state.
pub fn swim(mem: &impl Memory, main: Main) -> Result<Swim> {
    let link: At<Actor> = (actors(mem, main)?.into_iter())
        .find(|a| is_link(&a.name))
        .context("no Link actor: he isn't in play")?
        .at
        .into();
    let parts = mem.get(link, Actor::COMPONENTS)?;
    let movement = mem.get(parts, Components::MOVEMENT)?;
    ensure!(!movement.is_null(), "Link has no movement yet");
    let player = movement.outer(Player::MOVEMENT);
    let restart = mem.get(parts, Components::PLAYER)?;
    let controller = mem.along(parts, Components::CONTROLLER)?;
    let slot = |i| -> Result<_> {
        let (at, yaw) = restart_slot(i);
        Ok((mem.get(restart, at)?, mem.get(restart, yaw)?))
    };
    let water = mem.get(controller, Controller::WATER)?;
    let water = match water.is_null() {
        true => None,
        false => Some(WaterAt {
            at: water.addr(),
            inside: mem.get(water, Water::IN)?,
            valid: mem.get(water, Water::VALID)?,
            surface: mem.get(water, Water::SURFACE)?,
            depth: mem.get(water, Water::DEPTH)?,
        }),
    };
    Ok(Swim {
        actor: link.addr(),
        restart,
        pos: mem.get(link, Actor::POSITION)?,
        verb: mem.get(player, Player::VERB)?,
        slots: [slot(0)?, slot(1)?],
        second: mem.get(restart, PlayerComponent::RESTART_SLOT)? & 0x10 != 0,
        water,
        controller: controller.addr(),
        falling: mem.get(controller, Controller::FALLING)?,
    })
}

/// Restart slot `i`'s position and yaw.
fn restart_slot(i: usize) -> (RestartAt, RestartYaw) {
    (
        PlayerComponent::restart_at(i),
        PlayerComponent::restart_yaw(i),
    )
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
            let addr = self.restart.within(restart_slot(i).0).addr();
            writeln!(f, "restart {i} at {addr:#x}: {} yaw {yaw:.3}{mark}", p(*at))?;
        }
        match &self.water {
            Some(WaterAt {
                at,
                inside,
                valid,
                surface,
                depth,
            }) => write!(
                f,
                "water {at:#x}: in {inside} valid {valid:#x} surface {surface:.2} depth {depth:.2}"
            ),
            None => write!(f, "water: none"),
        }
    }
}

#[cfg(test)]
mod tests {
    use zootr_hook::layout::actor::{ActorSlot, ActorTable, Movement, Text};

    use super::*;
    use crate::live::tests::Fake;
    use zootr_game::game::Release;
    use zootr_game::known::actor as names;

    const TABLE: At<ActorTable> = At::new(0x2000_0000);
    const LINK: At<Actor> = At::new(0x3000_0000);
    const NAME: At<Text> = At::new(0x3000_0800);
    const PARTS: At<Components> = At::new(0x3000_1000);
    const PLAYER: At<Player> = At::new(0x3001_0000);
    const RESTART: At<PlayerComponent> = At::new(0x3002_0000);
    const CONTROLLER: At<Controller> = At::new(0x3003_0000);
    const WATER: At<Water> = At::new(0x3003_1000);

    /// Link alone, falling beside the water, his second slot in use.
    fn fake(main: Main) -> Fake {
        let bss = main.build.bss;
        let mem = Fake::new(vec![
            (main.at(bss.actors_capacity), vec![0; 0x10]),
            (TABLE.addr(), vec![0; 0x100]),
            (LINK.addr(), vec![0; 0x4_0000]),
        ]);
        let word = |at, v: u64| mem.write(at, &v.to_le_bytes()).unwrap();
        word(main.at(bss.actors_capacity), 1);
        word(main.at(bss.actors_table.at()), TABLE.addr());
        let slot: At<ActorSlot> = TABLE.within(ActorTable::SLOTS);
        mem.set(slot, ActorSlot::ACTOR, LINK).unwrap();
        let vtable = main.at(main.build.vtables.player) as usize;
        mem.set(LINK, Actor::VTABLE, vtable).unwrap();
        mem.set(LINK, Actor::NAME, NAME).unwrap();
        let name = names::PLAYER_CHILD.get().as_bytes();
        mem.write(NAME.addr(), name).unwrap();
        mem.set(LINK, Actor::POSITION, [1.0, 2.0, 3.0]).unwrap();
        mem.set(LINK, Actor::COMPONENTS, PARTS).unwrap();
        let movement: At<Movement> = PLAYER.within(Player::MOVEMENT);
        mem.set(PARTS, Components::MOVEMENT, movement).unwrap();
        mem.set(PARTS, Components::PLAYER, RESTART).unwrap();
        mem.set(PLAYER, Player::VERB, 7).unwrap();
        for (i, at) in [[4.0, 5.0, 6.0], [7.0, 8.0, 9.0]].into_iter().enumerate() {
            let yaw = 0.5 + i as f32;
            let slot = restart_slot(i);
            mem.set(RESTART, slot.0, at).unwrap();
            mem.set(RESTART, slot.1, yaw).unwrap();
        }
        (mem.set(RESTART, PlayerComponent::RESTART_SLOT, 0x10)).unwrap();
        let mut from = PARTS.addr();
        for (i, step) in Components::CONTROLLER.steps().into_iter().enumerate() {
            let next = if i == 3 {
                CONTROLLER.addr()
            } else {
                PARTS.addr() + 0x800 + 0x40 * i as u64
            };
            word(from + step as u64, next);
            from = next;
        }
        mem.set(CONTROLLER, Controller::FALLING, 0.25).unwrap();
        mem
    }

    #[test]
    fn a_link_with_no_movement_yet_is_no_swim_state() {
        needs_names!();
        let main = Main::new(0x1000_0000, Release::V111);
        let mem = fake(main);
        mem.set(PARTS, Components::MOVEMENT, At::new(0)).unwrap();
        assert!(swim(&mem, main).is_err());
    }

    #[test]
    fn links_swim_state_is_read_from_his_parts() {
        needs_names!();
        let main = Main::new(0x1000_0000, Release::V111);
        let mem = fake(main);
        let got = swim(&mem, main).unwrap();
        let dry = "Link 0x30000000 at 1.00,2.00,3.00 verb 7\n\
                   controller 0x30030000: falling 0.250\n\
                   restart 0 at 0x300218a4: 4.00,5.00,6.00 yaw 0.500\n\
                   restart 1 at 0x300218b4: 7.00,8.00,9.00 yaw 1.500 (in use)\n\
                   water: none";
        assert_eq!(got.to_string(), dry);
        assert!(!got.in_water());
        mem.set(CONTROLLER, Controller::WATER, WATER).unwrap();
        mem.set(WATER, Water::IN, 1).unwrap();
        mem.set(WATER, Water::VALID, 0x101).unwrap();
        mem.set(WATER, Water::SURFACE, 12.5).unwrap();
        mem.set(WATER, Water::DEPTH, 1.25).unwrap();
        let got = swim(&mem, main).unwrap();
        assert!(got.in_water());
        let got = got.to_string();
        let wet = "water 0x30031000: in 1 valid 0x101 surface 12.50 depth 1.25";
        assert_eq!(got.lines().last(), Some(wet));
    }
}
