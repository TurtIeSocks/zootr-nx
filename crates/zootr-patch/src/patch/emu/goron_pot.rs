use std::collections::HashSet;

use zootr_hook::layout::actor::{Actor, AiActor, AiRun, Component, Components, Node};
use zootr_hook::layout::world::EventManager;
use zootr_hook::saved;

use super::*;
use crate::gamedata::got_item;
use crate::known::item;

/// The pot's Bools.
const TAKEN: u32 = saved::POT_PRIZE_TAKEN.id();
const DROPPED: u32 = saved::POT_PRIZE_DROPPED.id();
/// The pot's slot, and what the fake hash calls an owned pouch's Bool.
const PRIZE: u64 = 0xd0dd_d3b5;
const OWNED: u64 = 123;

// The fake game's structures, each on ground of its own.
const EVENTS: At<EventManager> = At::new(SCRATCH as usize + 0x2000);
const CELLS: u64 = SCRATCH + 0x3000;
const GAMEDATA: u64 = SCRATCH + 0x3800;
const POUCH: u64 = SCRATCH + 0x4000;
const HOLDER: u64 = SCRATCH + 0x5000;
const SLOT: u64 = SCRATCH + 0x6000;
const NODE: u64 = SCRATCH + 0x7000;
const ACTOR: u64 = SCRATCH + 0x8000;
const PICKUP: u64 = SCRATCH + 0x9000;

/// The spinning pot of a seed that deals it a Hookshot, in a fake game.
struct Pot {
    m: Machine,
    /// The pouch names Link owns, and the Bools set.
    owned: HashSet<&'static str>,
    set: HashSet<u32>,
    /// Whether the prize lies dropped.
    lies: bool,
}

/// What the hook had the game do in one update.
#[derive(Debug, Default, PartialEq)]
struct Did {
    made: Vec<String>,
    laid: bool,
}

impl Pot {
    fn new(mut m: Machine) -> Self {
        let first = zootr_hook::GORON_POT;
        let second = format!("{first}_1");
        let line: &[(&str, &str)] = &[
            (first, item::HOOKSHOT.get()),
            (&second, item::LONGSHOT.get()),
        ];
        let seed = encode(0, &[], &[line], &[], &[], &[], None, &[], &[], 8000, 100);
        let b = m.h.build;
        m.uc.mem_write(at(b.regions.table), &seed).unwrap();
        let (run, pot) = ((NODE + 0x100).into(), (ACTOR + 0x400).into());
        let (parts, pickup) = ((ACTOR + 0x800).into(), (PICKUP + 0x100).into());
        let words = [
            (at(b.got.events.at()), CELLS),
            (CELLS, EVENTS.addr()),
            (at(b.got.gamedata.at()), CELLS + 8),
            (CELLS + 8, GAMEDATA),
            (at(b.bss.manager.at()), POUCH),
            // Node to the pot's actor, its components and their holder.
            points(NODE.into(), Node::RUN, run),
            points(run, AiRun::ACTOR, ACTOR.into()),
            points(ACTOR.into(), AiActor::ACTOR, pot),
            points(pot, Actor::COMPONENTS, parts),
            points(parts, Components::HOLDER, HOLDER.into()),
            // A pickup's pouch content to its actor and name.
            points(PICKUP.into(), Component::ACTOR, pickup),
            points(pickup, Actor::NAME, (PICKUP + 0x600).into()),
        ];
        let (holder, slots) = ((HOLDER + 0x100).into(), (HOLDER + 0x200).into());
        let held = one_slot(m.h, (HOLDER.into(), holder), (slots, SLOT.into()), PRIZE);
        for (address, value) in words.into_iter().chain(held) {
            m.uc.mem_write(address, &u64::to_le_bytes(value)).unwrap();
        }
        Self {
            m,
            owned: HashSet::new(),
            set: HashSet::new(),
            lies: false,
        }
    }

    fn text(&self, mut address: u64) -> String {
        let mut out = vec![];
        loop {
            let mut byte = [0];
            self.m.uc.mem_read(address, &mut byte).unwrap();
            if byte[0] == 0 {
                return String::from_utf8(out).unwrap();
            }
            out.push(byte[0]);
            address += 1;
        }
    }

    fn read64(&self, address: u64) -> u64 {
        let mut bytes = [0; 8];
        self.m.uc.mem_read(address, &mut bytes).unwrap();
        u64::from_le_bytes(bytes)
    }

    fn event(&mut self, plays: bool) {
        let playing = EVENTS.within(EventManager::PLAYING).addr();
        let plays = u64::from(plays).to_le_bytes();
        self.m.uc.mem_write(playing, &plays).unwrap();
    }

    /// Runs `function`, hooked, with `first` in x0 until its own body,
    /// answering the hook's calls into the game.
    fn run(&mut self, function: u32, first: u64) -> Did {
        let b = self.m.h.build;
        self.m.set_registers();
        self.m.uc.reg_write(R::X0, first).unwrap();
        let mut did = Did::default();
        let mut resume = at(function);
        loop {
            let call = self.m.next_call(resume).expect("the function's own body");
            if call == function + 4 {
                return did;
            }
            let arg = |r| self.m.uc.reg_read(r).unwrap();
            resume = arg(R::X30);
            let result = match call {
                c if c == b.funcs.count.at() => 0,
                c if c == b.funcs.hash.at() => {
                    let name = self.text(arg(R::X0));
                    match got_item(&name) {
                        Some(pouch) if self.owned.contains(pouch) => OWNED,
                        _ => 0,
                    }
                }
                c if c == b.funcs.get_bool.at() => {
                    let (out, hash) = (arg(R::X1), arg(R::X2) as u32);
                    let on = u64::from(hash) == OWNED || self.set.contains(&hash);
                    self.m.uc.mem_write(out, &[u8::from(on)]).unwrap();
                    1
                }
                c if c == b.funcs.set_bool.at() => {
                    assert_eq!(arg(R::X1) as u32, 1);
                    let hash = arg(R::X2) as u32;
                    self.set.insert(hash);
                    1
                }
                c if c == b.funcs.delete.at() => 1,
                c if c == b.funcs.create.at() => {
                    assert_eq!(arg(R::X0), SLOT);
                    did.made.push(self.text(self.read64(arg(R::X2))));
                    self.lies = false;
                    1
                }
                c if c == b.funcs.pot_may_drop.at() => u64::from(!self.lies),
                c if c == b.funcs.pot_lay.at() => {
                    did.laid = true;
                    self.lies = true;
                    0
                }
                _ => panic!("unexpected game call at {call:#x}"),
            };
            self.m.uc.reg_write(R::X0, result).unwrap();
        }
    }

    fn update(&mut self) -> Did {
        self.run(self.m.h.build.entries.pot_update, NODE)
    }
}

fn made(step: &str) -> Vec<String> {
    vec![format!("{}{step}", zootr_hook::GORON_POT)]
}

#[test]
fn the_pot_holds_the_level_link_would_get() {
    for mut p in machines().map(Pot::new) {
        assert_eq!(p.update(), Did::default(), "its first step already");
        p.owned.insert(item::HOOKSHOT.get());
        p.event(true);
        assert_eq!(p.update(), Did::default(), "an event plays");
        p.event(false);
        assert_eq!(p.update().made, made("_1"));
        assert_eq!(p.update(), Did::default(), "made once");
        p.owned.clear();
        assert_eq!(p.update().made, made(""));
    }
}

#[test]
fn a_prize_that_dropped_is_laid_back_at_its_new_level() {
    for mut p in machines().map(Pot::new) {
        p.set.insert(DROPPED);
        p.lies = true;
        assert_eq!(p.update(), Did::default());
        p.owned.insert(item::HOOKSHOT.get());
        let did = p.update();
        assert_eq!((did.made, did.laid), (made("_1"), true));
        assert_eq!(p.update(), Did::default());
    }
}

/// The take counts at once: the pot's next update would else hold the
/// level after it.
#[test]
fn a_taken_prize_stays_gone() {
    for mut p in machines().map(Pot::new) {
        p.update();
        let taken = p.m.h.build.entries.taken;
        p.m.uc
            .mem_write(PICKUP + 0x600, b"Obj_Rando_007\0")
            .unwrap();
        p.run(taken, PICKUP);
        assert!(!p.set.contains(&TAKEN), "another pickup");
        let name = format!("{}\0", zootr_hook::GORON_POT);
        p.m.uc.mem_write(PICKUP + 0x600, name.as_bytes()).unwrap();
        p.run(taken, PICKUP);
        assert!(p.set.contains(&TAKEN));
        p.owned.insert(item::HOOKSHOT.get());
        assert_eq!(p.update(), Did::default());
    }
}
