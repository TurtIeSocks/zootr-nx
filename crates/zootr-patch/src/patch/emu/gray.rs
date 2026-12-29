//! Someone gray while their soul is missing, over the age swap's faked
//! game: their model's looks, the gray one named for its condition.

use zootr_hook::layout::actor::{Actor, Components, Drawn, Look, Looks, Shape};

use super::swap::{Call, FAKE, games};
use super::*;

/// Past what the swap's fakes use.
const MORE: usize = FAKE as usize + 0x1_0000;
const PERSON: At<Actor> = At::new(MORE);
const PARTS: At<Components> = At::new(MORE + 0x800);
const SHAPE: At<Shape> = At::new(MORE + 0x1000);
const DRAWN: At<Drawn> = At::new(MORE + 0x1100);
const LOOKS: At<Looks> = At::new(MORE + 0x1200);
const FIRST: At<Look> = At::new(MORE + 0x1300);
const NAMES: usize = MORE + 0x1800;

const MISSING: u32 = 0x01ab_23cd;

#[test]
fn someone_is_recolored_only_as_their_soul_comes_or_goes() {
    for mut g in games() {
        let tables = g.build().vtables;
        g.map(MORE as u64, 0x2000);
        g.set(PERSON, Actor::COMPONENTS, PARTS);
        g.set(PARTS, Components::SHAPE, SHAPE);
        g.set(SHAPE, Shape::VTABLE, at(tables.shape) as usize);
        g.set(SHAPE, Shape::DRAWN, DRAWN);
        g.set(SHAPE, Shape::LOOKS, LOOKS);
        g.set(LOOKS, Looks::VTABLE, at(tables.looks) as usize);
        g.set(LOOKS, Looks::FIRST, FIRST);
        let names: [&[u8]; 2] = [b"Fake_Color\0", b"Rando_Gray_01ab23cd\0"];
        for (n, name) in names.into_iter().enumerate() {
            let to = NAMES + n * 0x40;
            g.write(to as u64, name);
            g.set(FIRST.nth(n), Look::NAME, At::new(to));
        }
        let gray = FIRST.nth(1);

        let update = g.build().entries.link_update;
        let mut turns = |looks: u32, missing: bool| {
            g.set(LOOKS, Looks::COUNT, looks);
            g.turn(MISSING, missing);
            g.calls.clear();
            for _ in 0..3 {
                g.call(update, PERSON.addr());
            }
            let set = std::mem::take(&mut g.calls);
            let frames = [g.get(FIRST, Look::FRAME), g.get(gray, Look::FRAME)];
            (set, frames)
        };
        let once = || vec![Call::SetColors(SHAPE, DRAWN)];
        // Made gray, which they should be.
        assert_eq!(turns(2, true), (vec![], [0.0, 0.0]));
        assert_eq!(turns(2, false), (once(), [0.0, -1.0]), "soul found");
        assert_eq!(turns(2, true), (once(), [0.0, 0.0]), "soul gone again");
        // With no gray among their looks, nothing is touched.
        assert_eq!(turns(1, false), (vec![], [0.0, 0.0]));
    }
}
