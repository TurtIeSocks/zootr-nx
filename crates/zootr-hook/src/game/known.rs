//! The known poll: a check's `Rando_Known` Bool is set once Link knows
//! what it holds, before he collects it, so the tracker can show it. A
//! breakable is known once it breaks, and a pickup lying in the open once
//! he comes near it ([`Spot::revealed`]).
//!
//! The poll goes round the spots a few at a time ([`look_range`]). A break key
//! stays set until the area resets, so a break is still there to find when
//! its spot comes up. The few breakables with no key (shrubs that grow
//! back, pots that always respawn) are never marked: nothing the hook
//! reads says they broke.

use super::gamedata::{get_int, set_int};
use super::start::current_banc;
use super::{dev, key_entries};
use crate::layout::At;
use crate::layout::actor::Actor;
use crate::saved::{KNOWN_NEXT, Saved};
use crate::{Spot, Table, keys, look_range};

/// Marks known what Link found out among the next few spots, while he's in
/// play.
///
/// # Safety
/// Only the hooked function's entry calls this, for any `actor`: the game
/// updates every one through it, and only Link's nearness counts.
pub(super) unsafe fn watch(main: usize, table: &Table, actor: At<Actor>) {
    let o = table.offsets;
    unsafe {
        if !dev::is_player(main, o, actor) || dev::idle(main, o).is_err() {
            return;
        }
        let Some(gd) = dev::single(main, o.gamedata) else {
            return;
        };
        let (Some(next), Some(map), Some(entries)) =
            (get_int(gd, KNOWN_NEXT), current_banc(gd), key_entries(gd))
        else {
            return;
        };
        let map = Spot::map_hash(map);
        let at = actor.get(Actor::POSITION);
        let reach = table.reach as f32 / 1000.0;
        let broken = |placed| keys::value(entries, placed).is_some_and(|v| v != 0);
        let (spots, next) = look_range(next, table.spots);
        for i in spots {
            let Some(spot) = dev::spot(main, o, gd, i) else {
                return;
            };
            let known = Saved::at(spot.known);
            // A spot that's never known has no Bool to read, nor has one
            // the seed leaves out, so neither is ever set.
            if spot.known != 0
                && spot.revealed(map, at, reach, broken)
                && dev::get_bool(main, o, gd, known) == Some(false)
            {
                dev::set_bool(main, o, gd, known, true);
            }
        }
        set_int(gd, KNOWN_NEXT, next);
    }
}
