//! The Resource Pool section: what a randomizer's checks hold.

use crate::settings::{
    self, Brings, FILLERS, Fillers, PACKS, Pick, Place, Requires, Role, Setting, SettingDef, Sizes,
    StandInRupee, UnusableAmmo, place,
};

use super::POOL_GROUP;

pub(crate) const RESOURCE_POOL_PLACE: Place = place::rows(
    Role::Extras,
    POOL_GROUP,
    "Resource Pool",
    "The ammo and rupees a randomizer's checks hold",
);

/// What a randomizer's checks hold.
pub(super) fn defs() -> Vec<SettingDef> {
    let mut all = vec![settings::in_randomizer(settings::choice(
        Setting::PackSizes,
        RESOURCE_POOL_PLACE,
        "Pack Sizes",
        "How much ammo one check gives. Sparse is 1 bomb, Bombchu, Deku Nut or Deku Stick and 3 arrows or Deku Seeds. Normal is 3 bombs or Bombchus, 6 arrows or Deku Seeds and 2 Deku Nuts or Deku Sticks. Plentiful is 5, 9 and 3, and every magic jar is a large one. Vanilla leaves each check what the game has there",
        Sizes::label,
    ))];
    all.extend(custom_packs());
    all.extend([
        settings::in_randomizer(settings::choice(
            Setting::UnusableAmmo,
            RESOURCE_POOL_PLACE,
            "Unusable Ammo Gives",
            "What a check gives while it holds ammo Link can't use yet. As Needed gives the supply he's lowest on, or the Stand-in Rupee with him full on them all. Rupees always gives the Stand-in Rupee",
            UnusableAmmo::label,
        )),
        settings::in_randomizer(settings::choice(
            Setting::StandInRupee,
            RESOURCE_POOL_PLACE,
            "Stand-in Rupee",
            "The rupee that stands in for ammo Link can't use yet",
            StandInRupee::label,
        )),
        settings::in_randomizer(settings::number(
            Setting::RupeesForAmmo,
            RESOURCE_POOL_PLACE,
            "Rupees Traded for Ammo",
            "The share of the pool's Green, Blue and Red Rupees, in percent, that become ammo packs instead. The cheapest go first, and a Purple or Gold Rupee never goes. Logic doesn't count rupees, so a high share can leave Link short at a shop",
            (0, 100, 5),
            0,
        )),
    ]);
    all.extend(fillers());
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
        settings::any_of(
            &[Requires::is(Pick(Setting::PackSizes, Sizes::Custom.word()))],
            settings::number(
                id,
                RESOURCE_POOL_PLACE,
                label,
                description,
                (1, 20, 1),
                ammo.normal(),
            ),
        )
    })
}

/// What each source of filler brings.
fn fillers() -> impl Iterator<Item = SettingDef> {
    const LABELS: [(&str, &str); FILLERS.len()] = [
        ("Fish Filler", "What each fish in the pond adds to the pool"),
        ("Sign Filler", "What each sign adds to the pool"),
        (
            "Bush & Tree Filler",
            "What each bush adds to the pool, and each tree the game has no item in",
        ),
        (
            "Boulder Filler",
            "What each boulder, silver rock and gold rock adds to the pool",
        ),
        (
            "Breakable Filler",
            "What each pot, crate, small rock, patch of grass and beehive with no drop of its own adds to the pool",
        ),
        (
            "Thank-You Filler",
            "What the Beggar, the Fisherman's Hat and each of the frogs' songs add to the pool",
        ),
        (
            "Refill Filler",
            "What each bottle refill in a shop, and each scrub that never sells out, adds to the pool",
        ),
        (
            "Key Filler",
            "What fills the pool where a key or silver rupee was, for each one the seed doesn't deal back as itself, as with key rings",
        ),
        (
            "Starting Item Filler",
            "What fills the pool where an item Link starts with was, or a bottle past the last he can carry",
        ),
    ];
    let rows = FILLERS.into_iter().zip(LABELS).zip(Fillers::USUAL);
    rows.map(|((id, (label, description)), usual)| {
        let def = settings::choice(id, RESOURCE_POOL_PLACE, label, description, Brings::label);
        settings::in_randomizer(settings::starting_at(def, usual))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{NewGame, Settings, schema, waits};

    /// The pool's rows never make a randomizer.
    #[test]
    fn the_pool_rows_never_make_a_randomizer() {
        let ids = (schema().iter())
            .filter(|d| d.section == RESOURCE_POOL_PLACE.section)
            .map(|d| {
                assert!(!d.randomizes, "{}", d.id);
                d.id
            })
            .collect::<Vec<_>>();
        assert_eq!(
            ids,
            [
                &[Setting::PackSizes],
                &PACKS[..],
                &[
                    Setting::UnusableAmmo,
                    Setting::StandInRupee,
                    Setting::RupeesForAmmo,
                ],
                &FILLERS,
            ]
            .concat()
        );
    }

    /// Outside a randomizer the pool's rows wait, and a pick saved from one
    /// changes nothing.
    #[test]
    fn the_pool_rows_wait_for_a_randomizer() {
        let gold = (Setting::StandInRupee, StandInRupee::Gold.into());
        let plain = Settings::from([gold.clone()]);
        let custom = (Setting::PackSizes, Sizes::Custom.into());
        let random = Settings::from([gold, custom, (Setting::Chests, true.into())]);
        let schema = schema();
        for d in (schema.iter()).filter(|d| d.section == RESOURCE_POOL_PLACE.section) {
            assert!(waits(schema, &plain, d), "{}", d.id);
            assert!(!waits(schema, &random, d), "{}", d.id);
        }
        let rupee = |s: &Settings| NewGame::from_settings(s).unwrap().stand_in_rupee;
        assert_eq!(rupee(&plain), StandInRupee::Red);
        assert_eq!(rupee(&random), StandInRupee::Gold);
    }

    #[test]
    fn rupees_leave_a_randomizer_no_stand_ins() {
        let stand_ins = |pick: &str| {
            let settings = Settings::from([
                (Setting::UnusableAmmo, pick.into()),
                (Setting::Chests, true.into()),
            ]);
            let new_game = NewGame::from_settings(&settings).unwrap();
            crate::progressive::Lines::of(&new_game).stand_ins
        };
        assert!(stand_ins("as-needed"));
        assert!(!stand_ins("rupees"));
    }
}
