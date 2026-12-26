//! The supply Link is lowest on, over the age swap's faked game, whose
//! Bools change as the game's do: written now, read next frame.

use zootr_hook::layout::data::INT;
use zootr_hook::low::{Rule, SUPPLIES, SUPPLY};
use zootr_hook::saved;

use super::swap::{CAMERA, FAKE, LINK, games};
use super::*;

/// Past what the swap's fakes use.
const MORE: u64 = FAKE + 0x1_0000;

#[test]
fn a_map_full_of_actors_writes_what_link_is_low_on_once_a_frame() {
    let rule = Rule {
        child: 0xff,
        adult: 0xff,
    };
    // Low on hearts alone: he holds none of the rest.
    let ints = [
        (saved::DUNGEON_ROOM.id(), -1),
        (saved::LOW_RULE.id(), rule.pack()),
        (saved::HEARTS.id(), 4),
        (saved::MAX_HEARTS.id(), 12),
    ];
    for mut g in games() {
        let [cell, gd, map, rows] = [0, 0x1000, 0x2000, 0x3000].map(|n| MORE + n);
        g.map(MORE, 0x4000);
        for (to, word) in gamedata(g.hook(), [cell, gd, map, rows], &INT, ints.len()) {
            g.write(to, &word.to_le_bytes());
        }
        for (i, (id, n)) in ints.into_iter().enumerate() {
            let row = ((i as u64) << 32) | u64::from(id);
            g.write(map + 8 * i as u64, &row.to_le_bytes());
            g.write(value_at(rows, &INT, i), &n.to_le_bytes());
        }

        let update = g.build().entries.link_update;
        g.queued = true;
        let mut frame = || {
            g.calls.clear();
            for actor in [CAMERA, LINK].into_iter().chain([CAMERA; 20]) {
                g.call(update, actor.addr());
            }
            g.flush();
            g.calls.len()
        };
        // The new room's, and Link's own, which can't read that one yet.
        assert_eq!(frame(), 2 * SUPPLIES, "written by every actor");
        assert_eq!(frame(), 0, "written again once it reads");
        let low = SUPPLY.map(|s| g.bool(s.low.id()));
        assert_eq!(low, SUPPLY.map(|s| s.low == saved::LOW_HEARTS));
    }
}
