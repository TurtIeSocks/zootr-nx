//! The settings the hook acts on, as the table's flag bits.

use crate::ageless::toggles::Enabled;
use crate::ice_traps;
use crate::settings::{Bombchus, NewGame};

/// The settings the hook acts on, as the table's flag bits.
pub(super) fn hook_flags(new_game: &NewGame) -> u32 {
    [
        (
            new_game.bombchus == Bombchus::Free,
            zootr_hook::FREE_BOMBCHUS,
        ),
        (new_game.bombchus == Bombchus::Bag, zootr_hook::BOMBCHU_BAG),
        (new_game.shuffle_nut_bag, zootr_hook::SHUFFLED_NUT_BAG),
        (new_game.shuffle_stick_bag, zootr_hook::SHUFFLED_STICK_BAG),
        (new_game.shuffle_lift, zootr_hook::SHUFFLED_LIFT),
        (new_game.shuffle_swim, zootr_hook::SHUFFLED_SWIM),
        (new_game.shuffle_jump, zootr_hook::SHUFFLED_JUMP),
        (new_game.bunny_hood, zootr_hook::BUNNY_HOOD),
        (ice_traps::springs(new_game), zootr_hook::ICE_TRAPS),
        (
            !crate::menu_slots::Cycled::of(new_game).is_empty(),
            zootr_hook::MENU_CYCLE,
        ),
        (
            new_game.on.contains(crate::settings::RANDOMIZER_TAB),
            zootr_hook::RANDOMIZER_TAB,
        ),
        (Enabled::of(&new_game.on).gear(), zootr_hook::CHILD_GEAR),
        (
            new_game.on.contains(crate::settings::ONE_TAP_SONGS),
            zootr_hook::ONE_TAP_SONGS,
        ),
        (new_game.returns(), zootr_hook::WARP),
        (
            new_game.difficulty.damage == crate::settings::DamageMultiplier::OneHitKo,
            zootr_hook::ONE_HIT_KO,
        ),
        (
            new_game.on.contains(crate::settings::FULL_WALLETS),
            zootr_hook::FULL_WALLETS,
        ),
    ]
    .into_iter()
    .filter_map(|(on, bit)| on.then_some(bit))
    .fold(0, |all, bit| all | bit)
}

#[cfg(test)]
mod tests {
    use clap::ValueEnum;
    use zootr_hook::{BUNNY_HOOD, FREE_BOMBCHUS, MENU_CYCLE};

    use crate::settings::{DamageMultiplier, Difficulty};

    use super::*;

    #[test]
    fn each_hook_setting_sets_its_own_bit() {
        assert_eq!(FREE_BOMBCHUS & BUNNY_HOOD & MENU_CYCLE, 0);
        let flags = |free: bool, bunny_hood| {
            hook_flags(&NewGame {
                bombchus: [Bombchus::BombBag, Bombchus::Free][usize::from(free)],
                bunny_hood,
                ..Default::default()
            })
        };
        assert_eq!(flags(false, false), 0);
        assert_eq!(flags(true, false), FREE_BOMBCHUS);
        assert_eq!(flags(false, true), BUNNY_HOOD);
        assert_eq!(flags(true, true), FREE_BOMBCHUS | BUNNY_HOOD);
        let plain = hook_flags(&NewGame::default());
        for (nuts, sticks, want) in [
            (false, false, 0),
            (true, false, zootr_hook::SHUFFLED_NUT_BAG),
            (false, true, zootr_hook::SHUFFLED_STICK_BAG),
            (
                true,
                true,
                zootr_hook::SHUFFLED_NUT_BAG | zootr_hook::SHUFFLED_STICK_BAG,
            ),
        ] {
            let game = NewGame {
                shuffle_nut_bag: nuts,
                shuffle_stick_bag: sticks,
                ..Default::default()
            };
            assert_eq!(hook_flags(&game), plain | want);
        }
        assert_eq!(plain & zootr_hook::CHILD_GEAR, 0);
        let with = |id: &str| {
            hook_flags(&NewGame {
                on: [id.to_string()].into_iter().collect(),
                ..Default::default()
            })
        };
        // Any boots or tunic, and nothing else.
        for toggle in &crate::ageless::toggles::TOGGLES {
            let gear = Enabled::of(&[toggle.id.to_string()].into_iter().collect()).gear();
            let want = [plain, plain | zootr_hook::CHILD_GEAR][usize::from(gear)];
            assert_eq!(with(toggle.id), want, "{}", toggle.id);
        }
        assert_eq!(with("both-ages-iron-boots"), plain | zootr_hook::CHILD_GEAR);
        assert_eq!(with("both-ages-hammer"), plain);
        let songs = crate::settings::ONE_TAP_SONGS;
        assert_eq!(plain & zootr_hook::ONE_TAP_SONGS, 0);
        assert_eq!(with(songs), plain | zootr_hook::ONE_TAP_SONGS);
        assert_eq!(with(crate::settings::MENU_CYCLING), plain | MENU_CYCLE);
        assert_eq!(
            with(crate::settings::HOOKSHOT_SELECT),
            plain | MENU_CYCLE,
            "its own slot alone"
        );
        let randomizer = NewGame {
            randomized: true,
            ..Default::default()
        };
        assert_eq!(hook_flags(&randomizer), plain | MENU_CYCLE);
        assert_eq!(
            with(crate::settings::RANDOMIZER_TAB),
            plain | zootr_hook::RANDOMIZER_TAB
        );
        assert_eq!(plain & zootr_hook::WARP, 0);
        assert_eq!(
            with(crate::settings::RETURN_TO_START),
            plain | zootr_hook::WARP
        );
        for damage in DamageMultiplier::value_variants() {
            let difficulty = Difficulty {
                damage: *damage,
                ..Default::default()
            };
            let one_hit = match damage {
                DamageMultiplier::OneHitKo => zootr_hook::ONE_HIT_KO,
                _ => 0,
            };
            let seed = NewGame {
                difficulty,
                ..Default::default()
            };
            assert_eq!(hook_flags(&seed), plain | one_hit, "{damage:?}");
        }
        let wallets = crate::settings::FULL_WALLETS;
        assert_eq!(plain & zootr_hook::FULL_WALLETS, 0);
        assert_eq!(with(wallets), plain | zootr_hook::FULL_WALLETS);
    }
}
