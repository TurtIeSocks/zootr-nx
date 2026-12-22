//! The Resources section: what the game hands out as Link goes, and how
//! much.

use super::*;

/// What drops, and how often it comes back.
pub(super) fn resource_defs() -> Vec<SettingDef> {
    vec![
        always(toggle(
            BOMBCHU_DROPS,
            place::RESOURCES,
            "Bombchu Drops",
            "Pots, crates, rocks, grass and trees that can drop bombs can drop Bombchus too, once Link has found some. Always on in a randomizer, where he can need more",
        )),
        toggle(
            BREAKABLES_RESPAWN,
            place::RESOURCES,
            "Breakables Respawn",
            "Pots, crates, rocks, grass and beehives come back every time Link enters an area, as on the N64. Off, they come back on the game's own timer, about a quarter hour of play after Link first leaves the area",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_resources_are_enhancements_and_never_make_a_randomizer() {
        let defs: Vec<_> = (schema().into_iter())
            .filter(|d| d.section == place::RESOURCES.section)
            .collect();
        let ids: Vec<_> = defs.iter().map(|d| d.id.as_str()).collect();
        assert_eq!(ids, [BOMBCHU_DROPS, BREAKABLES_RESPAWN]);
        for d in &defs {
            assert_eq!(d.group, group::ENHANCEMENTS, "{}", d.id);
            assert!(!d.randomizes, "{}", d.id);
        }
    }

    #[test]
    fn bombchu_drops_is_a_choice_until_a_seed_shuffles() {
        let drops = |settings: &[(&str, bool)]| {
            let settings = (settings.iter()).map(|&(id, on)| (id.to_owned(), on.into()));
            let new_game = NewGame::from_settings(&settings.collect(), &[]).unwrap();
            new_game.on.contains(BOMBCHU_DROPS)
        };
        assert!(!drops(&[]));
        assert!(drops(&[(BOMBCHU_DROPS, true)]));
        assert!(drops(&[(CHESTS, true)]));
        assert!(drops(&[(CHESTS, true), (BOMBCHU_DROPS, false)]));
    }
}
