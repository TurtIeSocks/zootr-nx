use zootr_hook::layout::actor::{Actor, Component};

use super::*;
use crate::known::item;
use zootr_hook::layout::data::INT;
use zootr_hook::saved::{HEARTS, MAX_HEARTS};

const POUCH: u64 = SCRATCH + 0x2000;
const GD: u64 = SCRATCH + 0x3000;
const MAP_AT: u64 = SCRATCH + 0x4000;
const ENTRIES_AT: u64 = SCRATCH + 0x5000;
const CELL: u64 = SCRATCH + 0x6000;
const PICKUP: u64 = SCRATCH + 0x7000;
const NAME_AT: u64 = SCRATCH + 0x8000;

/// What the hook has the game do for an item.
#[derive(Debug, PartialEq)]
enum Did {
    Nothing,
    Heals,
    Bottles,
}

/// A get of `name`, of pouch category `category`.
struct Get {
    name: &'static str,
    category: u64,
    count: u64,
    /// Whether an event gives it.
    event: bool,
    /// Link's life of 12 quarter hearts.
    life: u64,
}

impl Machine {
    /// Link takes a pickup placed as the actor `name`.
    fn takes(&mut self, name: &str) {
        let actor = (PICKUP + 0x100).into();
        let words = [
            points(PICKUP.into(), Component::ACTOR, actor),
            points(actor, Actor::NAME, (PICKUP + 0x600).into()),
        ];
        self.write_words(words);
        let text = [name.as_bytes(), &[0]].concat();
        self.uc.mem_write(PICKUP + 0x600, &text).unwrap();
        self.set_registers();
        self.uc.reg_write(R::X0, PICKUP).unwrap();
        let (entry, original) = self.h.run_bounds(self.h.build.entries.taken).unwrap();
        assert_eq!(self.next_call(at(entry)), Some(original));
    }

    /// What the hook does as the pouch adds `get`.
    fn gets(&mut self, get: &Get) -> Did {
        let f = &self.h.build.funcs;
        self.write_words([
            (value_at(ENTRIES_AT, &INT, 0), get.life),
            (value_at(ENTRIES_AT, &INT, 1), 12),
        ]);
        self.set_registers();
        let named = self.uc.reg_read(R::X1).unwrap();
        let text = [get.name.as_bytes(), &[0]].concat();
        self.uc.mem_write(NAME_AT, &text).unwrap();
        self.write_words([(named, NAME_AT)]);
        for (register, value) in [
            (R::X0, POUCH),
            (R::X2, get.category),
            (R::X3, get.count),
            (R::X4, 0),
            (R::X7, u64::from(get.event)),
        ] {
            self.uc.reg_write(register, value).unwrap();
        }
        let (entry, original) = self.h.run_bounds(self.h.build.entries.granted).unwrap();
        let (mut resume, mut did) = (at(entry), Did::Nothing);
        loop {
            let call = self.next_call(resume).unwrap();
            if call == original {
                return did;
            }
            resume = self.uc.reg_read(R::X30).unwrap();
            let [x0, x1] = [R::X0, R::X1].map(|r| self.uc.reg_read(r).unwrap());
            if call == f.item_of.at() {
                // A stand-in gives the item it's for.
                let name = self
                    .text(self.read64(x1))
                    .replace("Obj_Rando_000", item::OBJ_FAIRY.get());
                self.write_words([(x0, x0 + 0x10)]);
                let text = [name.as_bytes(), &[0]].concat();
                self.uc.mem_write(x0 + 0x10, &text).unwrap();
            } else if call == f.cure.at() {
                assert_eq!((x0, self.uc.reg_read(R::X2).unwrap()), (POUCH, 1));
                assert_eq!(self.text(self.read64(x1)), item::OBJ_FAIRY.get());
                did = Did::Heals;
            } else {
                assert_eq!(call, f.fill_bottle.at(), "unexpected game call");
                let input = |i: u64| self.read64(self.read64(x0 + 0x20 + 8 * i)) as u32;
                assert_eq!(input(0), 9, "what the bottle calls a Fairy");
                assert_eq!(input(1) & 0xff, 0, "any empty bottle");
                did = Did::Bottles;
            }
        }
    }
}

#[test]
fn a_checks_fairy_heals_or_goes_in_a_bottle_and_a_wild_one_is_the_games() {
    let fairy = item::OBJ_FAIRY.get();
    let get = |name, event, life| Get {
        name,
        category: 8,
        count: 1,
        event,
        life,
    };
    let stand_in = "Obj_Rando_000";
    for mut m in machines() {
        m.write_words(gamedata(m.h, [CELL, GD, MAP_AT, ENTRIES_AT], &INT, 2));
        m.write_words([
            (MAP_AT, u64::from(HEARTS.id())),
            (MAP_AT + 8, (1 << 32) | u64::from(MAX_HEARTS.id())),
        ]);
        m.table(TableSpec::default());
        // A chest or a gift, hurt and at full health. Outside an event the
        // game's own add heals.
        assert_eq!(m.gets(&get(fairy, true, 5)), Did::Heals);
        assert_eq!(m.gets(&get(fairy, true, 12)), Did::Bottles);
        assert_eq!(m.gets(&get(fairy, false, 5)), Did::Nothing);
        assert_eq!(m.gets(&get(fairy, false, 12)), Did::Bottles);
        // A stand-in and a shop's goods.
        m.takes(stand_in);
        assert_eq!(m.gets(&get(stand_in, true, 5)), Did::Heals);
        m.takes(stand_in);
        assert_eq!(m.gets(&get(stand_in, true, 12)), Did::Bottles);
        // A wild one, and then a chest's.
        m.takes(&format!("{fairy}_FakeWild"));
        assert_eq!(m.gets(&get(fairy, false, 12)), Did::Nothing);
        assert_eq!(m.gets(&get(fairy, true, 12)), Did::Bottles);
        // Hearts, other items and a removal.
        assert_eq!(m.gets(&get(item::OBJ_HEART.get(), true, 5)), Did::Nothing);
        let other = Get {
            category: 6,
            ..get(fairy, true, 12)
        };
        assert_eq!(m.gets(&other), Did::Nothing);
        let lost = Get {
            count: 0,
            ..get(fairy, true, 12)
        };
        assert_eq!(m.gets(&lost), Did::Nothing);
    }
}
