use super::*;
use crate::gamedata::got_key;
use crate::known::item;
use zootr_hook::layout::data::STRING64;
use zootr_ids::pouch::Pouch;

const POUCH: u64 = SCRATCH + 0x2000;
const GD: u64 = SCRATCH + 0x3000;
const MAP_AT: u64 = SCRATCH + 0x4000;
const ENTRIES_AT: u64 = SCRATCH + 0x5000;
const CELL: u64 = SCRATCH + 0x6000;

#[test]
fn a_first_bow_or_slingshot_grant_adds_its_missing_starter_bag() {
    let gifts = [
        (
            item::WEAPON_RANGE_SLING_SHOT,
            item::RANGE_SLING_SHOT,
            "DekuSeed",
            item::BULLET_BAG_SMALL,
        ),
        (
            item::WEAPON_RANGE_BOW,
            item::RANGE_BOW,
            "Arrow",
            item::QUIVER_SMALL,
        ),
    ];
    for mut m in machines() {
        let b = m.h.build;
        m.write_words(gamedata(
            m.h,
            [CELL, GD, MAP_AT, ENTRIES_AT],
            &STRING64,
            gifts.len(),
        ));
        m.table(TableSpec::default());
        for (i, &(_, _, kind, _)) in gifts.iter().enumerate() {
            let hash = Pouch::expansion(kind);
            let row = ((i as u64) << 32) | u64::from(hash);
            m.write_words([(MAP_AT + 8 * i as u64, row)]);
        }

        for (i, &(weapon, pickup, _, bag)) in gifts.iter().enumerate() {
            let owned = got_key(weapon);
            for (added, category, result, has_weapon, has_bag, grants_bag) in [
                (pickup.get(), 1, 1, false, false, true),
                (weapon.get(), 1, 1, false, false, true),
                ("Alias", 1, 1, true, false, true),
                (pickup.get(), 1, 1, true, true, false),
                (pickup.get(), 1, 0, false, false, false),
                ("OtherItem", 6, 1, false, false, false),
                ("OtherItem", 6, 1, true, false, true),
            ] {
                for index in 0..gifts.len() {
                    let text = if index == i && has_bag { b'I' } else { 0 };
                    m.uc.mem_write(value_at(ENTRIES_AT, &STRING64, index), &[text])
                        .unwrap();
                }
                let set = m.set_registers();
                let argument = m.uc.reg_read(R::X1).unwrap();
                let name_at = SCRATCH + 0x1000;
                m.uc.mem_write(name_at, format!("{added}\0").as_bytes())
                    .unwrap();
                m.write_words([(argument, name_at)]);
                m.uc.reg_write(R::X0, POUCH).unwrap();
                m.uc.reg_write(R::X2, category).unwrap();
                m.uc.reg_write(R::X3, 1).unwrap();
                let stack = m.uc.reg_read(R::SP).unwrap();
                m.write_words([(stack, 1)]);
                let (entry, original) = m.h.run_bounds(b.entries.granted).unwrap();
                assert_eq!(m.next_call(at(entry)), Some(original));
                let stack_arg = m.read64(m.uc.reg_read(R::SP).unwrap());
                assert_eq!(stack_arg, 1, "ninth grant argument");
                let mut resume = m.uc.reg_read(R::X30).unwrap();
                m.uc.reg_write(R::X0, result).unwrap();
                let mut bags = Vec::new();
                while let Some(call) = m.next_call(resume) {
                    resume = m.uc.reg_read(R::X30).unwrap();
                    match call {
                        call if call == b.funcs.get_bool.at() => {
                            let out = m.uc.reg_read(R::X1).unwrap();
                            let hash = m.uc.reg_read(R::X2).unwrap() as u32;
                            m.uc.mem_write(out, &[u8::from(has_weapon && hash == owned)])
                                .unwrap();
                        }
                        call if call == original => {
                            assert_eq!(m.uc.reg_read(R::X0).unwrap(), POUCH);
                            assert_eq!(m.uc.reg_read(R::X2).unwrap(), 6, "key item category");
                            assert_eq!(m.uc.reg_read(R::X3).unwrap(), 1, "one bag");
                            bags.push(m.text(m.read64(m.uc.reg_read(R::X1).unwrap())));
                        }
                        _ => panic!("unexpected game call at {call:#x}"),
                    }
                    m.uc.reg_write(R::X0, 1).unwrap();
                }
                let expected = if grants_bag { vec![bag.get()] } else { vec![] };
                assert_eq!(bags, expected, "{} {weapon}", m.h.release.name());
                assert_eq!(m.uc.reg_read(R::X0).unwrap(), result);
                assert!(m.changed(&set, &KEPT).is_empty());
            }
        }
    }
}
