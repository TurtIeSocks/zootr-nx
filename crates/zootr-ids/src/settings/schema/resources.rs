//! The two Resource sections: what the game drops as Link goes, and how much
//! a randomizer's checks hold.

use super::*;

/// What drops and how often it comes back, then what the pool's checks hold.
pub(super) fn resource_defs() -> Vec<SettingDef> {
    let mut all = drop_defs();
    all.extend(pack_defs());
    all
}

/// What drops, and how often it comes back: any game's.
fn drop_defs() -> Vec<SettingDef> {
    let mut all = vec![
        always(toggle(
            Setting::BombchuDrops,
            place::RESOURCE_DROPS,
            "Bombchu Drops",
            "Pots, crates, rocks, grass and trees that can drop bombs can drop Bombchus too, once Link has found some. Always on in a randomizer, where he can need more",
        )),
        starting_at(
            choice(
                Setting::DropSizes,
                place::RESOURCE_DROPS,
                "Drop Sizes",
                "How much ammo one drop leaves, as loose pieces to pick up. Sparse is 1 bomb, Bombchu, Deku Nut or Deku Stick and 3 arrows or Deku Seeds. Normal is 3 bombs or Bombchus, 6 arrows or Deku Seeds and 2 Deku Nuts or Deku Sticks. Plentiful is 5, 9 and 3, and magic comes in large jars. A piece Link has no room for turns into a Green Rupee, as in the game. With high Custom numbers, cut grass can leave fewer",
                Sizes::label,
            ),
            Sizes::Vanilla,
        ),
    ];
    all.extend(custom_drops());
    all.extend(source_block(
        Setting::BreakableDrops,
        BREAKABLE_WEIGHTS,
        "Breakable Drops",
        "What pots, crates, rocks, grass, trees and beehives drop. As Needed gives the supply Link is shortest of, and a rupee once he's full. Custom rolls by the weights below. A spot where the game always drops the same thing keeps it",
    ));
    all.extend(source_block(
        Setting::EnemyDrops,
        ENEMY_WEIGHTS,
        "Enemy Drops",
        "What enemies drop. As Needed gives the supply Link is shortest of, and the enemy's own rupee once he's full. Custom rolls by the weights below. Bosses, Poes, Deku Babas and Gold Skulltulas keep their own",
    ));
    all.push(
        toggle(
            Setting::BreakablesRespawn,
            place::RESOURCE_DROPS,
            "Breakables Respawn",
            "Pots, crates, rocks, grass and beehives come back every time Link enters an area, as on the N64. Off, they come back on the game's own timer, about a quarter hour of play after Link first leaves the area",
        ),
    );
    all
}

/// What one drop leaves of each kind of ammo at Custom.
fn custom_drops() -> impl Iterator<Item = SettingDef> {
    const LABELS: [(&str, &str); DROP_AMMO.len()] = [
        ("Bombs in a Drop", "How many bombs one drop leaves"),
        ("Bombchus in a Drop", "How many Bombchus one drop leaves"),
        (
            "Arrows or Deku Seeds in a Drop",
            "How many arrows one drop leaves an adult, or Deku Seeds a child, in bundles of three",
        ),
        ("Deku Nuts in a Drop", "How many Deku Nuts one drop leaves"),
        (
            "Deku Sticks in a Drop",
            "How many Deku Sticks one drop leaves",
        ),
    ];
    let custom = Requires::is(Pick(Setting::DropSizes, Sizes::Custom.word()));
    let rows = DROP_AMMO.into_iter().zip(LABELS);
    rows.map(move |((id, kinds), (label, description))| {
        let normal = crate::packs::AMMO[kinds[0]].normal();
        let place = place::RESOURCE_DROPS;
        // Up to ten pieces of any kind.
        let range = match id {
            Setting::DropArrows => (3, 30, 3),
            _ => (1, 10, 1),
        };
        let def = number(id, place, label, description, range, normal);
        any_of(&[custom], def)
    })
}

/// What one kind of source drops, and the weights its Custom rolls by.
fn source_block(
    id: Setting,
    weights: [Setting; 4],
    label: &'static str,
    description: &'static str,
) -> impl Iterator<Item = SettingDef> {
    const LABELS: [(&str, &str); 4] = [
        ("Heart Weight", "How often Custom drops a Recovery Heart"),
        ("Magic Weight", "How often it drops a magic jar"),
        (
            "Ammo Weight",
            "How often it drops ammo: the kinds dropped here before, or any kind where none was",
        ),
        (
            "Rupee Weight",
            "How often it drops a rupee: the color dropped here before, or a Green Rupee",
        ),
    ];
    let place = place::RESOURCE_DROPS;
    let custom = Requires::is(Pick(id, DropPick::Custom.word()));
    let rows = weights.into_iter().zip(LABELS);
    let rows = rows.map(move |(id, (label, description))| {
        let def = number(id, place, label, description, (0, 100, 1), 25);
        any_of(&[custom], def)
    });
    std::iter::once(choice(id, place, label, description, DropPick::label)).chain(rows)
}

/// What a randomizer's checks hold.
fn pack_defs() -> Vec<SettingDef> {
    let mut all = vec![in_randomizer(choice(
        Setting::PackSizes,
        place::RESOURCE_POOL,
        "Pack Sizes",
        "How much ammo one check gives. Sparse is 1 bomb, Bombchu, Deku Nut or Deku Stick and 3 arrows or Deku Seeds. Normal is 3 bombs or Bombchus, 6 arrows or Deku Seeds and 2 Deku Nuts or Deku Sticks. Plentiful is 5, 9 and 3, and every magic jar is a large one. Vanilla leaves each check what the game has there",
        Sizes::label,
    ))];
    all.extend(custom_packs());
    all.extend([
        in_randomizer(choice(
            Setting::UnusableAmmo,
            place::RESOURCE_POOL,
            "Unusable Ammo Gives",
            "What a check gives while it holds ammo Link can't use yet. As Needed gives the supply he's lowest on, or the Stand-in Rupee with him full on them all. Rupees always gives the Stand-in Rupee",
            UnusableAmmo::label,
        )),
        in_randomizer(choice(
            Setting::StandInRupee,
            place::RESOURCE_POOL,
            "Stand-in Rupee",
            "The rupee that stands in for ammo Link can't use yet",
            StandInRupee::label,
        )),
        in_randomizer(number(
            Setting::RupeesForAmmo,
            place::RESOURCE_POOL,
            "Rupees Traded for Ammo",
            "The share of the pool's Green, Blue and Red Rupees, in percent, that become ammo packs instead. The cheapest go first, and a Purple or Gold Rupee never goes. Logic doesn't count rupees, so a high share can leave Link short at a shop",
            (0, 100, 5),
            0,
        )),
    ]);
    all.extend(fillers());
    all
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
        let def = choice(id, place::RESOURCE_POOL, label, description, Brings::label);
        in_randomizer(starting_at(def, usual))
    })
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
            &[Requires::is(Pick(Setting::PackSizes, Sizes::Custom.word()))],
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
            let defs = schema().iter().filter(|d| d.section == place.section);
            defs.map(|d| {
                assert_eq!(d.group, group::ENHANCEMENTS, "{}", d.id);
                assert!(!d.randomizes, "{}", d.id);
                d.id
            })
            .collect::<Vec<_>>()
        };
        assert_eq!(
            ids(place::RESOURCE_DROPS),
            [
                &[Setting::BombchuDrops, Setting::DropSizes],
                &DROP_AMMO.map(|(id, _)| id)[..],
                &[Setting::BreakableDrops],
                &BREAKABLE_WEIGHTS,
                &[Setting::EnemyDrops],
                &ENEMY_WEIGHTS,
                &[Setting::BreakablesRespawn],
            ]
            .concat()
        );
        assert_eq!(
            ids(place::RESOURCE_POOL),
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
        for d in (schema.iter()).filter(|d| d.section == place::RESOURCE_POOL.section) {
            assert!(waits(schema, &plain, d), "{}", d.id);
            assert!(!waits(schema, &random, d), "{}", d.id);
        }
        let rupee = |s: &Settings| NewGame::from_settings(s).unwrap().stand_in_rupee;
        assert_eq!(rupee(&plain), StandInRupee::Red);
        assert_eq!(rupee(&random), StandInRupee::Gold);
    }

    /// Drops are any game's, and a source's weights count only at Custom.
    #[test]
    fn the_drops_read_with_nothing_shuffled() {
        let settings = Settings::from([
            (Setting::DropSizes, Sizes::Custom.into()),
            (Setting::DropBombs, 7.into()),
            (Setting::DropArrows, 12.into()),
            (Setting::EnemyDrops, DropPick::Custom.into()),
            (ENEMY_WEIGHTS[0], 80.into()),
        ]);
        let new_game = NewGame::from_settings(&settings).unwrap();
        assert!(!new_game.randomized);
        let drops = new_game.drops;
        assert_eq!(drops.sizes.sizes, Sizes::Custom);
        assert_eq!(drops.sizes.custom, [7, 3, 12, 12, 2, 2]);
        assert_eq!(drops.enemies.weights, [80, 25, 25, 25]);
        assert_eq!(drops.breakables.pick, DropPick::Vanilla);
        let schema = schema();
        let waiting = |id: Setting| {
            let def = schema.iter().find(|d| d.id == id).unwrap();
            waits(schema, &settings, def)
        };
        assert!(BREAKABLE_WEIGHTS.into_iter().all(waiting));
        assert!(!ENEMY_WEIGHTS.into_iter().any(waiting));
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

    #[test]
    fn bombchu_drops_is_a_choice_until_a_seed_shuffles() {
        let drops = |settings: &[(Setting, bool)]| {
            let settings = (settings.iter()).map(|&(id, on)| (id, on.into()));
            let new_game = NewGame::from_settings(&settings.collect()).unwrap();
            new_game.on.has(Setting::BombchuDrops)
        };
        assert!(!drops(&[]));
        assert!(drops(&[(Setting::BombchuDrops, true)]));
        assert!(drops(&[(Setting::Chests, true)]));
        assert!(drops(&[
            (Setting::Chests, true),
            (Setting::BombchuDrops, false)
        ]));
    }
}
