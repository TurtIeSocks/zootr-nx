//! The two Resource sections: what the game drops as Link goes, and how much
//! a randomizer's checks hold.

use super::*;

/// What drops and how often it comes back, then what the pool's checks hold.
pub(super) fn resource_defs() -> Vec<SettingDef> {
    let mut all = drop_defs();
    all.extend(pool_defs());
    all
}

/// What drops, and how often it comes back: any game's.
fn drop_defs() -> Vec<SettingDef> {
    vec![
        always(toggle(
            BOMBCHU_DROPS,
            place::RESOURCE_DROPS,
            "Bombchu Drops",
            "Pots, crates, rocks, grass and trees that can drop bombs can drop Bombchus too, once Link has found some. Always on in a randomizer, where he can need more",
        )),
        toggle(
            BREAKABLES_RESPAWN,
            place::RESOURCE_DROPS,
            "Breakables Respawn",
            "Pots, crates, rocks, grass and beehives come back every time Link enters an area, as on the N64. Off, they come back on the game's own timer, about a quarter hour of play after Link first leaves the area",
        ),
    ]
}

/// What a randomizer's checks hold.
fn pool_defs() -> Vec<SettingDef> {
    let mut all = vec![in_randomizer(choice(
        PACK_SIZES,
        place::RESOURCE_POOL,
        "Pack Sizes",
        "How much ammo one check gives. Sparse is 1 bomb, Bombchu, Deku Nut or Deku Stick and 3 arrows or Deku Seeds. Normal is 3 bombs or Bombchus, 6 arrows or Deku Seeds and 2 Deku Nuts or Deku Sticks. Plentiful is 5, 9 and 3, and every magic jar is a large one. Vanilla leaves each check what the game has there",
        Sizes::label,
    ))];
    all.extend(custom_packs());
    all.extend([
        in_randomizer(choice(
            UNUSABLE_AMMO,
            place::RESOURCE_POOL,
            "Unusable Ammo Gives",
            "What a check gives while it holds ammo Link can't use yet. As Needed gives the supply he's lowest on, or the Stand-in Rupee with him full on them all. Rupees always gives the Stand-in Rupee",
            UnusableAmmo::label,
        )),
        in_randomizer(choice(
            STAND_IN_RUPEE,
            place::RESOURCE_POOL,
            "Stand-in Rupee",
            "The rupee that stands in for ammo Link can't use yet",
            StandInRupee::label,
        )),
    ]);
    all
}

/// What Custom gives of each kind of ammo. Pack Sizes waits for a randomizer
/// for them, so without one they hide with it, as at any other size.
fn custom_packs() -> impl Iterator<Item = SettingDef> {
    const LABELS: [(&str, &str); PACKS.len()] = [
        ("Bombs in a Pack", "How many bombs one check gives"),
        ("Bombchus in a Pack", "How many Bombchus one check gives"),
        ("Arrows in a Pack", "How many arrows one check gives"),
        (
            "Deku Seeds in a Pack",
            "How many Deku Seeds one check gives",
        ),
        ("Deku Nuts in a Pack", "How many Deku Nuts one check gives"),
        (
            "Deku Sticks in a Pack",
            "How many Deku Sticks one check gives",
        ),
    ];
    let rows = PACKS.into_iter().zip(LABELS).zip(&crate::packs::AMMO);
    rows.map(|((id, (label, description)), ammo)| {
        any_of(
            &[Requires::is(PACK_SIZES, CUSTOM_PICK)],
            number(
                id,
                place::RESOURCE_POOL,
                label,
                description,
                (1, 20, 1),
                ammo.normal(),
            ),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_resources_are_enhancements_and_never_make_a_randomizer() {
        let ids = |place: Place| {
            let defs = schema().into_iter().filter(|d| d.section == place.section);
            defs.map(|d| {
                assert_eq!(d.group, group::ENHANCEMENTS, "{}", d.id);
                assert!(!d.randomizes, "{}", d.id);
                d.id
            })
            .collect::<Vec<_>>()
        };
        assert_eq!(
            ids(place::RESOURCE_DROPS),
            [BOMBCHU_DROPS, BREAKABLES_RESPAWN]
        );
        assert_eq!(
            ids(place::RESOURCE_POOL),
            [&[PACK_SIZES], &PACKS[..], &[UNUSABLE_AMMO, STAND_IN_RUPEE]].concat()
        );
    }

    /// Outside a randomizer the pool's rows wait, and a pick saved from one
    /// changes nothing.
    #[test]
    fn the_pool_rows_wait_for_a_randomizer() {
        let gold = (STAND_IN_RUPEE.to_owned(), "gold".into());
        let plain = Settings::from([gold.clone()]);
        let custom = (PACK_SIZES.to_owned(), CUSTOM_PICK.into());
        let random = Settings::from([gold, custom, (CHESTS.to_owned(), true.into())]);
        let schema = schema();
        for d in (schema.iter()).filter(|d| d.section == place::RESOURCE_POOL.section) {
            assert!(waits(&schema, &plain, d), "{}", d.id);
            assert!(!waits(&schema, &random, d), "{}", d.id);
        }
        let rupee = |s: &Settings| NewGame::from_settings(s, &[]).unwrap().stand_in_rupee;
        assert_eq!(rupee(&plain), StandInRupee::Red);
        assert_eq!(rupee(&random), StandInRupee::Gold);
    }

    #[test]
    fn rupees_leave_a_randomizer_no_stand_ins() {
        let stand_ins = |pick: &str| {
            let settings = Settings::from([
                (UNUSABLE_AMMO.to_owned(), pick.into()),
                (CHESTS.to_owned(), true.into()),
            ]);
            let new_game = NewGame::from_settings(&settings, &[]).unwrap();
            crate::progressive::Lines::of(&new_game).stand_ins
        };
        assert!(stand_ins("as-needed"));
        assert!(!stand_ins("rupees"));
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
