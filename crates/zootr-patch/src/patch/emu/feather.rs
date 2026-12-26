use super::*;
use crate::known::actor;
use zootr_hook::Feather::{Kokiris, Rocs};
use zootr_hook::layout::data::INT;
use zootr_hook::layout::world::EventManager;
use zootr_hook::saved::FEATHER_WORN;
use zootr_hook::{CAP_SLOT, FLIP, Feather, SHUFFLED_JUMP};

/// Link's actor, where the first argument points.
const LINK: u64 = SCRATCH;
/// Where a name's pointer is, where the second argument points.
const NAME: u64 = SCRATCH + 0x100;
const TEXT: u64 = SCRATCH + 0x800;
const CELLS: u64 = SCRATCH + 0x900;
const MAP: u64 = SCRATCH + 0xa00;
const ROWS: u64 = SCRATCH + 0xb00;
const EVENTS: u64 = SCRATCH + 0x1000;
const POUCH: u64 = SCRATCH + 0x2000;
const GD: u64 = SCRATCH + 0x3000;
const PARTS: u64 = SCRATCH + 0x4000;
const RESOURCE: u64 = SCRATCH + 0x4800;
const STEPS: u64 = SCRATCH + 0x5000;
const HOP: u64 = SCRATCH + 0x5800;
const ACTIONS: u64 = SCRATCH + 0x5c00;
const OWN: u64 = SCRATCH + 0x6000;
const CONTROLLER: u64 = SCRATCH + 0x8000;
const PLAYER: u64 = SCRATCH + 0x9000;
const USER: u64 = SCRATCH + 0xe000;
/// Where the fake hop's launch is, any of the game's code.
const LAUNCH: u32 = 0x1000;

/// What the hook had the game do.
#[derive(Debug, PartialEq)]
enum Did {
    PutOn(u64, String),
    Delete,
    Launch(f32),
    Clip(String),
    Equip,
    Worn,
}

impl Machine {
    /// Writes a game in play whose Link has the feathers `owned` and his
    /// save says `saved` of them, in a seed that shuffles jumping or not.
    fn feathers(&mut self, shuffled: bool, saved: i32) {
        self.table(TableSpec {
            flags: if shuffled { SHUFFLED_JUMP } else { 0 },
            ..Default::default()
        });
        let b = &self.h.build;
        let words = [
            (at(b.got.events.at()), CELLS),
            (CELLS, EVENTS),
            (at(b.bss.manager.at()), POUCH),
            (MAP, FEATHER_WORN.id().into()),
        ];
        self.write_words(words);
        let gd = gamedata(self.h, [CELLS + 8, GD, MAP, ROWS], &INT, 1);
        self.write_words(gd);
        self.uc
            .mem_write(value_at(ROWS, &INT, 0), &saved.to_le_bytes())
            .unwrap();
    }

    fn saved_feather(&self) -> i32 {
        self.read64(value_at(ROWS, &INT, 0)) as i32
    }

    /// Points `NAME` at `text`.
    fn named(&mut self, text: &str) {
        self.uc
            .mem_write(TEXT, format!("{text}\0").as_bytes())
            .unwrap();
        self.write_words([(NAME, TEXT)]);
    }

    /// Runs on from `from` until the game's code at `end`, a Link with
    /// `owned` answering the hook's questions, and says what it did.
    fn does(&mut self, from: u64, end: u32, owned: &[Feather]) -> Vec<Did> {
        let f = self.h.build.funcs;
        let (mut from, mut did) = (from, vec![]);
        loop {
            let call = self.next_call(from).expect("the game's code");
            if call == end {
                return did;
            }
            from = self.uc.reg_read(R::X30).unwrap();
            let arg = |n: usize| self.uc.reg_read(INTS[n]).unwrap();
            let mut answer = 0;
            match call {
                c if c == f.count.at() => {
                    let item = self.text(self.read64(arg(1)));
                    answer = owned
                        .iter()
                        .any(|f| f.item().to_bytes() == item.as_bytes())
                        .into();
                }
                c if c == f.hash.at() => {}
                c if c == f.get_bool.at() || c == f.get_bool_exp.at() => {
                    let out = arg(1);
                    self.uc.mem_write(out, &[0]).unwrap();
                    answer = 1;
                }
                c if c == f.put_on.at() => {
                    assert_eq!(arg(0), USER);
                    did.push(Did::PutOn(arg(1), self.text(self.read64(arg(2)))));
                    // The game marks the slot as it makes the piece.
                    let on = At::from(USER).within(layout::EquipmentUser::ON).addr();
                    self.write_words([(on, self.read64(on) | 1 << CAP_SLOT)]);
                }
                c if c == f.delete_actor.at() => {
                    assert_eq!(arg(0), LINK);
                    did.push(Did::Delete);
                }
                c if c == f.play_clip.at() => {
                    assert_eq!(arg(0), OWN);
                    did.push(Did::Clip(self.text(self.read64(arg(2)))));
                }
                LAUNCH => {
                    assert_eq!((arg(0), arg(1)), (HOP, 1));
                    let height = At::from(HOP).within(layout::Hop::HEIGHT).addr();
                    did.push(Did::Launch(f32::from_bits(self.read64(height) as u32)));
                }
                c if c == f.equip.at() => did.push(Did::Equip),
                c if c == f.worn.at() => did.push(Did::Worn),
                _ => panic!("unexpected game call at {call:#x}"),
            }
            self.uc.reg_write(R::X0, answer).unwrap();
        }
    }

    /// Writes the actor every update below is of, named `name`, with all
    /// the hook reads of Link.
    fn stand(&mut self, name: &str) {
        use layout::{
            Actor, Components, Controller, Hop, HopMoves, Movement, Player, PlayerComponent,
        };
        let words = link(
            self.h,
            LINK.into(),
            PARTS.into(),
            PLAYER.into(),
            RESOURCE.into(),
        );
        self.write_words(words);
        self.named(name);
        let steps = Components::CONTROLLER.steps();
        let mut from = PARTS;
        for (i, step) in steps.into_iter().enumerate() {
            let to = match i + 1 == steps.len() {
                true => CONTROLLER,
                false => STEPS + 0x100 * i as u64,
            };
            self.write_words([(from + step as u64, to)]);
            from = to;
        }
        let parts = At::<Components>::from(PARTS);
        let moves = At::<HopMoves>::from(HOP + 0x100);
        let vtable = at(self.h.build.vtables.controller);
        self.write_words([
            points(LINK.into(), Actor::NAME, TEXT.into()),
            points(parts, Components::EQUIPMENT_USER, USER.into()),
            points(parts, Components::PLAYER, OWN.into()),
            points(OWN.into(), PlayerComponent::ACTIONS, ACTIONS.into()),
            (
                At::from(CONTROLLER).within(Controller::VTABLE).addr(),
                vtable,
            ),
            points(CONTROLLER.into(), Controller::HOP, HOP.into()),
            points(HOP.into(), Hop::VTABLE, moves),
            (moves.within(HopMoves::LAUNCH).addr(), at(LAUNCH)),
            (At::from(PLAYER).within(Player::VERB).addr(), 0),
            points(
                PLAYER.into(),
                Player::MOVEMENT.then(Movement::ACTOR),
                LINK.into(),
            ),
        ]);
    }

    /// One update of that actor.
    fn update(&mut self, owned: &[Feather]) -> Vec<Did> {
        let (start, on) = self.h.run_bounds(self.h.build.entries.link_update).unwrap();
        self.set_registers();
        self.does(at(start), on, owned)
    }
}

/// The jump, the side hop, the backflip and the jump attack each keep the
/// game's answer but for a yes to a Link in play with no feather on.
#[test]
fn each_move_waits_on_a_worn_feather() {
    for mut m in machines() {
        let e = m.h.build.entries;
        let checks = [
            e.jump_check,
            e.side_hop_check,
            e.backflip_check,
            e.jump_attack_check,
        ];
        let playing = At::from(EVENTS).within(EventManager::PLAYING).addr();
        for check in checks {
            for (shuffled, event, owned, moves) in [
                (true, 0, &[][..], false),
                (true, 0, &[Kokiris], true),
                (true, 0, &[Rocs], true),
                (true, 1, &[], true),
                (false, 0, &[], true),
            ] {
                m.feathers(shuffled, 0);
                m.write_words([(playing, event)]);
                for yes in [false, true] {
                    let what = format!(
                        "{} {check:#x} {shuffled} {event} {owned:?} {yes}",
                        m.h.release.name()
                    );
                    let set = m.set_registers();
                    let (start, on) = m.h.run_bounds(check).unwrap();
                    assert_eq!(m.next_call(at(start)), Some(on), "{what}");
                    let own = m.uc.reg_read(R::X30).unwrap();
                    m.uc.reg_write(R::X0, yes.into()).unwrap();
                    // The caller's own code comes next.
                    let mut from = own;
                    while let Some(call) = m.next_call(from) {
                        from = m.uc.reg_read(R::X30).unwrap();
                        let f = m.h.build.funcs;
                        let answer = if call == f.count.at() {
                            let item = m.text(m.read64(m.uc.reg_read(R::X1).unwrap()));
                            owned.iter().any(|f| f.item().to_bytes() == item.as_bytes())
                        } else {
                            assert!([f.hash.at(), f.get_bool.at()].contains(&call), "{what}");
                            false
                        };
                        m.uc.reg_write(R::X0, answer.into()).unwrap();
                    }
                    let got = m.uc.reg_read(R::X0).unwrap();
                    assert_eq!(got, u64::from(yes && moves), "{what}");
                    assert_eq!(m.changed(&set, &KEPT), [""; 0], "{what}");
                }
            }
        }
    }
}

#[test]
fn a_press_on_the_feathers_cell_puts_one_on_and_takes_it_off() {
    for mut m in machines() {
        let c = m.h.build.calls;
        let both = [Kokiris, Rocs];
        m.feathers(true, 0);
        let press = |m: &mut Machine, item: &str| {
            m.set_registers();
            m.named(item);
            m.does(at(c.cell_equip), c.cell_equip + 4, &both)
        };
        // Whether each site's worn mark is on `item`'s cell.
        let worn = |m: &mut Machine, item: &str| {
            [c.cell_worn, c.panel_worn].map(|site| {
                m.set_registers();
                m.named(item);
                assert_eq!(m.does(at(site), site + 4, &both), []);
                m.uc.reg_read(R::X0).unwrap() & 1 == 1
            })
        };
        let [kokiris, rocs] = both.map(|f| f.item().to_str().unwrap());
        // A new save's Link wears the best he has.
        assert_eq!(worn(&mut m, rocs), [true; 2]);
        for (item, now) in [
            (rocs, None),
            (kokiris, Some(kokiris)),
            (rocs, Some(rocs)),
            (kokiris, Some(kokiris)),
            (kokiris, None),
        ] {
            let before = m.saved_feather();
            assert_eq!(press(&mut m, item), []);
            assert_ne!(m.saved_feather(), before, "{item}");
            for it in [kokiris, rocs] {
                assert_eq!(worn(&mut m, it), [now == Some(it); 2], "{item}: {it}");
            }
        }
        // Anything else is the game's, and so are they all unshuffled.
        let game = |m: &mut Machine, item: &str| {
            let mut did = press(m, item);
            for site in [c.cell_worn, c.panel_worn] {
                m.set_registers();
                m.named(item);
                did.extend(m.does(at(site), site + 4, &both));
            }
            assert_eq!(did, [Did::Equip, Did::Worn, Did::Worn], "{item}");
        };
        game(&mut m, "FakeTunic");
        m.feathers(false, 0);
        game(&mut m, rocs);
    }
}

#[test]
fn links_cap_shows_the_feather_he_wears_at_either_age() {
    for mut m in machines() {
        for (name, kokiris, rocs) in [
            (
                actor::PLAYER_CHILD,
                "Rando_Feather_Kokiri_C",
                "Rando_Feather_Roc_C",
            ),
            (
                actor::POUCH_PLAYER_ADULT,
                "Rando_Feather_Kokiri_A",
                "Rando_Feather_Roc_A",
            ),
        ] {
            let slot = u64::from(CAP_SLOT);
            let on = At::from(USER).within(layout::EquipmentUser::ON).addr();
            // The game's own pieces, and nothing at the feather's.
            m.write_words([(on, 0b1001)]);
            m.feathers(true, 0);
            m.stand(name);
            assert_eq!(m.update(&[]), []);
            assert_eq!(m.update(&[Kokiris]), [Did::PutOn(slot, kokiris.into())]);
            assert_eq!(m.update(&[Kokiris]), []);
            let both = [Kokiris, Rocs];
            assert_eq!(m.update(&both), [Did::PutOn(slot, rocs.into())]);
            assert_eq!(m.update(&both), []);
            // The one he took off goes, and only that one.
            m.stand(kokiris);
            assert_eq!(m.update(&both), [Did::Delete]);
            m.stand(rocs);
            assert_eq!(m.update(&both), []);
            assert_eq!(m.update(&[]), [Did::Delete]);
            m.stand(name);
            assert_eq!(m.update(&[]), []);
            assert_eq!(m.read64(on) as u32, 0b1001, "{name}");
            // Unshuffled, he wears none.
            m.feathers(false, 0);
            assert_eq!(m.update(&both), []);
        }
    }
}

#[test]
fn rocs_feather_alone_jumps_again_once_in_midair() {
    const WALK: u64 = 1;
    const JUMP: u64 = 13;
    const FALL: u64 = 33;
    const JUMP_ATTACK: u64 = 114;
    let flip = FLIP.to_str().unwrap();
    for mut m in machines() {
        for (owned, jumps) in [(&[Kokiris][..], false), (&[Kokiris, Rocs], true)] {
            m.feathers(true, 0);
            m.stand(actor::PLAYER_CHILD.get());
            m.update(owned);
            let verb = At::from(PLAYER).within(layout::Player::VERB).addr();
            for (doing, pressed, again) in [
                (WALK, 1, false),
                // Still down from the take-off.
                (JUMP, 1, false),
                (JUMP, 0, false),
                (JUMP, 1, true),
                (JUMP, 0, false),
                (FALL, 1, false),
                (WALK, 0, false),
                (FALL, 1, true),
                (WALK, 0, false),
                (JUMP_ATTACK, 0, false),
                (FALL, 1, false),
            ] {
                m.write_words([(verb, doing), (ACTIONS, pressed)]);
                let want = match again && jumps {
                    true => vec![Did::Launch(0.7), Did::Clip(flip.into())],
                    false => vec![],
                };
                let did = m.update(owned);
                assert_eq!(did, want, "{} {owned:?} {doing}", m.h.release.name());
            }
            // Nor while an event plays.
            let playing = At::from(EVENTS).within(EventManager::PLAYING).addr();
            for (doing, pressed) in [(WALK, 0), (FALL, 1)] {
                m.write_words([(verb, doing), (ACTIONS, pressed), (playing, 1)]);
                assert_eq!(m.update(owned), [], "{} event", m.h.release.name());
            }
            m.write_words([(playing, 0)]);
        }
    }
}
