//! Any fish wins. The pond owner weighs the kept fish against 40, then 50
//! (the child's heart piece), then 60 for an adult (the Golden Scale). Each
//! goes to 0, so the first fish kept wins its age's prize. The loach is
//! asked about before, and stays its own prize.

use anyhow::Result;
use ounce_formats::Romfs;

use super::revalue;
use crate::flows::{self, IS_INT, Rewrites};
use crate::known::{flag, flow};

/// The weights a kept fish must reach, in the order the owner asks them.
const WEIGHTS: [i32; 3] = [40, 50, 60];

pub(super) fn flow(romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
    flows::edit(romfs, rewrites, flow::MINI_GAME_FISHING, |f| {
        for weight in WEIGHTS {
            revalue(f, IS_INT, flag::MINI_GAME_FISHING_KEEP_FISH_SIZE, weight, 0)?;
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use ounce_formats::Flowchart;

    use super::super::tests::{FAKE, dealt, on, written};
    use super::super::walk::Walk;
    use super::*;
    use crate::known::{actor, item};
    use crate::settings::Setting;

    /// What the owner gives for a kept fish weighing 1, of `items`, to a
    /// child or not.
    fn reward(flow: &Flowchart, child: bool, items: &[&str]) -> Vec<String> {
        let mut walk = Walk::new(flow);
        walk.ints
            .insert(flag::MINI_GAME_FISHING_KEEP_FISH_SIZE.get().into(), 1);
        let age = flow::EVENT_QUERY_PLAYER_IS_CHILD.get();
        walk.answers.push((age, if child { 0 } else { 1 }));
        walk.run(flow::GIVE_REWARD);
        let given = items.iter().filter(|i| !walk.given(i).is_empty());
        given.map(|i| (*i).to_owned()).collect()
    }

    #[test]
    fn a_tiny_fish_wins_each_ages_prize() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (heart, scale) = (actor::OBJ_HEART_PIECE.get(), item::SCALE_GOLD.get());
        let items = [heart, scale];
        let flow = written(
            &romfs,
            &on(&[Setting::FishingAnySize]),
            flow::MINI_GAME_FISHING,
        );
        assert_eq!(reward(&flow, true, &items), [heart]);
        assert_eq!(reward(&flow, false, &items), [scale]);
        let vanilla = flows::timeline(&romfs, flow::MINI_GAME_FISHING).unwrap();
        assert!(reward(&vanilla, true, &items).is_empty());
        assert!(reward(&vanilla, false, &items).is_empty());
        for (giver, child) in [("Fishing as a child", true), ("Fishing as an adult", false)] {
            let flow = dealt(&romfs, &on(&[Setting::FishingAnySize]), giver);
            assert_eq!(reward(&flow, child, &[FAKE]), [FAKE], "{giver}");
        }
    }
}
