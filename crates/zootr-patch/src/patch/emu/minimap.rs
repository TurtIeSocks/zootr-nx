//! The switch that hides the game's minimap, over the age swap's faked
//! game. The update it runs in is every actor's, and the game holds only so
//! many flag writes a frame: too many crash it.

use std::mem::offset_of;

use zootr_hook::layout::Plain;
use zootr_hook::{Shared, saved, switches};

use super::swap::{CAMERA, Call, LINK, games};

#[test]
fn the_switch_hides_the_minimap_with_one_write_from_link_alone() {
    for mut g in games() {
        let update = g.build().entries.link_update;
        g.call(update, LINK.addr());
        assert_eq!(g.calls, [], "written with the switch off");

        let word = g.list() + offset_of!(Shared, switches) as u64;
        g.write(word, &switches::HIDE_MINIMAP.bytes());
        g.call(update, CAMERA.addr());
        assert_eq!(g.calls, [], "written for an actor that isn't Link");

        g.call(update, LINK.addr());
        g.call(update, LINK.addr());
        let hidden = Call::SetBool(saved::NO_MINIMAP.id(), true);
        assert_eq!(g.calls, [hidden], "written again once hidden");
    }
}
