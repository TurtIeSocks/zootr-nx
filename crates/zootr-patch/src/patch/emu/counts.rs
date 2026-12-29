use super::*;
use zootr_hook::counted::{Counted, Kind};
use zootr_hook::saved::Saved;

#[test]
fn a_soul_s_count_is_how_many_of_its_kind_link_holds() {
    const COOK: &str = "Item_FakeCookSoul";
    const BAT: &str = "Item_FakeBatSoul";
    const PUP: &str = "Item_FakeHoundSoul";
    let soul = |name, id, kind| Counted::new(name, Saved::at(id), kind);
    let souls = [
        soul("Item_FakeKingSoul", 0x11, Kind::Npc),
        soul(COOK, 0x12, Kind::Npc),
        soul("Item_FakeMaidSoul", 0x13, Kind::Npc),
        soul(BAT, 0x14, Kind::Enemy),
        soul("Item_FakePupSoul", 0x15, Kind::Dog),
        soul(PUP, 0x16, Kind::Dog),
    ];
    let held = [0x11, 0x13, 0x14, 0x15, 0x16];
    let (cell, gd, got) = (SCRATCH + 0x1000, SCRATCH + 0x2000, SCRATCH + 0x5000);
    for mut m in machines() {
        let b = m.h.build;
        m.write_words([
            (at(b.got.gamedata.at()), cell),
            (cell, gd),
            (got, got + 0x10),
        ]);
        m.table(TableSpec::default());
        // The window asks by the soul's name, a shelf by its goods'.
        for (site, name, shows) in [
            (b.calls.pickup_count, COOK, 2),
            (b.calls.pickup_count, BAT, 1),
            (b.calls.pickup_count, PUP, 2),
            (b.calls.shelf_recount, "Item_FakeGoods", 2),
        ] {
            let what = format!("{} {name}'s count at {site:#x}", m.h.release.name());
            m.uc.mem_write(got + 0x10, format!("{name}\0").as_bytes())
                .unwrap();
            let set = m.set_registers();
            m.uc.reg_write(R::X1, got).unwrap();
            let mut resume = at(site);
            loop {
                let call = m.next_call(resume).expect("the site goes on");
                if call == site + 4 {
                    break;
                }
                resume = m.uc.reg_read(R::X30).unwrap();
                let (x0, x1) = (m.uc.reg_read(R::X0).unwrap(), m.uc.reg_read(R::X1).unwrap());
                let hash = m.uc.reg_read(R::X2).unwrap() as u32;
                let found = if call == b.funcs.get_u64.at() {
                    let listed = souls.get(hash.wrapping_sub(Counted::key(0).id()) as usize);
                    if let Some(s) = listed {
                        m.uc.mem_write(x1, &s.word().to_le_bytes()).unwrap();
                    }
                    listed.is_some()
                } else if call == b.funcs.get_bool.at() {
                    let has = held.contains(&hash);
                    m.uc.mem_write(x1, &[has.into()]).unwrap();
                    true
                } else {
                    assert_eq!(call, b.funcs.item_of.at(), "{what}");
                    let text = m.read64(x0);
                    m.uc.mem_write(text, format!("{COOK}\0").as_bytes())
                        .unwrap();
                    true
                };
                m.uc.reg_write(R::X0, found.into()).unwrap();
            }
            assert_eq!(m.uc.reg_read(R::X0).unwrap() as u32, shows, "{what}");
            assert_eq!(m.changed(&set, &KEPT), [""; 0], "{what}");
        }
    }
}
