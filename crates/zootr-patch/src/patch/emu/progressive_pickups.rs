use super::*;
use crate::gamedata::got_flag;
use crate::known::item;
use std::mem::offset_of;
use zootr_hook::Chest;
use zootr_hook::layout::world::EventManager;

#[test]
fn a_loose_quiver_updates_a_closed_chest_after_the_pickup_event() {
    let bow = item::RANGE_BOW.get();
    let quiver = item::QUIVER_MEDIUM.get();
    let larger = item::QUIVER_LARGE.get();
    let line = &[
        (bow, item::WEAPON_RANGE_BOW.get()),
        (quiver, quiver),
        (larger, larger),
    ];
    let spec = TableSpec {
        lines: &[line],
        ..Default::default()
    };
    let seed = encode(&spec);
    let name = |s: &str| {
        seed.windows(s.len() + 1)
            .position(|b| b.ends_with(&[0]) && b.starts_with(s.as_bytes()))
            .unwrap() as u64
    };
    for mut m in machines() {
        let b = m.h.build;
        let table = at(b.regions.table);
        let events = SCRATCH + 0x2000;
        let playing = At::from(events).within(EventManager::PLAYING).addr();
        let cell = SCRATCH + 0x3000;
        let pouch = SCRATCH + 0x4000;
        let holder = SCRATCH + 0x5000;
        let entry = SCRATCH + 0x6000;
        let slots = SCRATCH + 0x7000;
        let slot = SCRATCH + 0x8000;
        let gd = SCRATCH + 0x9000;
        // One closed chest still holds the Quiver model from the first get.
        let list = at(zootr_hook::list(&b)) + 8;
        let chest = list + 8;
        m.table(spec);
        m.write_words([
            (at(b.got.events.at()), cell),
            (cell, events),
            (at(b.got.gamedata.at()), cell + 8),
            (cell + 8, gd),
            (at(b.bss.manager.at()), pouch),
            (list, 1),
            (chest + offset_of!(Chest, holder) as u64, holder),
            (chest + offset_of!(Chest, name) as u64, table + name(quiver)),
        ]);
        // The updates are Link's: the actor the registers are set to.
        let [parts, player, resource] = [0xa000, 0xb000, 0xf000].map(|n| SCRATCH + n);
        let link = link(
            m.h,
            SCRATCH.into(),
            parts.into(),
            player.into(),
            resource.into(),
        );
        m.write_words(link);
        // The content slot, by its hash.
        let (names, slots) = ((holder.into(), entry.into()), (slots.into(), slot.into()));
        m.write_words(one_slot(m.h, names, slots, 0x4290_322e));
        m.set_registers();
        let take = b.entries.taken;
        assert_eq!(m.next_call(at(take)), Some(take + 4));

        let (update, on) = m.h.run_bounds(b.entries.link_update).unwrap();
        m.write_words([(playing, 1)]);
        m.set_registers();
        to_own_body(&mut m);
        assert_eq!(m.read64(chest + 16), table + name(quiver));

        m.write_words([(playing, 0)]);
        m.set_registers();
        let mut resume = at(update);
        let mut created = 0;
        loop {
            let call = m.next_call(resume).expect("link update's own body");
            if call == on {
                break;
            }
            resume = m.uc.reg_read(R::X30).unwrap();
            let result = match call {
                call if call == b.funcs.count.at() => {
                    let arg = m.uc.reg_read(R::X1).unwrap();
                    u64::from(m.read64(arg) == table + name(item::WEAPON_RANGE_BOW.get()))
                }
                call if call == b.funcs.hash.at() => {
                    let arg = m.uc.reg_read(R::X0).unwrap();
                    let owned = m.text(arg) == got_flag(quiver);
                    if owned { 123 } else { 42 }
                }
                call if call == b.funcs.get_bool.at() || call == b.funcs.get_bool_exp.at() => {
                    let out = m.uc.reg_read(R::X1).unwrap();
                    let hash = m.uc.reg_read(R::X2).unwrap();
                    m.uc.mem_write(out, &[u8::from(hash == 123)]).unwrap();
                    1
                }
                call if call == b.funcs.delete.at() => 1,
                call if call == b.funcs.create.at() => {
                    let arg = m.uc.reg_read(R::X2).unwrap();
                    assert_eq!(m.read64(arg), table + name(larger));
                    created += 1;
                    1
                }
                _ => panic!("unexpected game call at {call:#x}"),
            };
            m.uc.reg_write(R::X0, result).unwrap();
        }
        assert_eq!(created, 1, "{}", m.h.release.name());
        m.set_registers();
        to_own_body(&mut m);
    }
}

/// Runs Link's update into its own body, answering each frame's reads of a
/// Bool or a BoolExp with false (not loading) and failing on any other call
/// into the game.
fn to_own_body(m: &mut Machine) {
    let b = m.h.build;
    let (update, on) = m.h.run_bounds(b.entries.link_update).unwrap();
    let mut resume = at(update);
    loop {
        let call = m.next_call(resume).expect("link update's own body");
        if call == on {
            return;
        }
        assert!(
            [b.funcs.get_bool.at(), b.funcs.get_bool_exp.at()].contains(&call),
            "unexpected game call at {call:#x}"
        );
        resume = m.uc.reg_read(R::X30).unwrap();
        let out = m.uc.reg_read(R::X1).unwrap();
        m.uc.mem_write(out, &[0]).unwrap();
        m.uc.reg_write(R::X0, 1).unwrap();
    }
}
