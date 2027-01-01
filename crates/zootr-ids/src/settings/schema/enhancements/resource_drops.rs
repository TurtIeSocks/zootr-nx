//! The Resource Drops section: what the game drops as Link goes, in any
//! game.

use crate::settings::{
    self, BREAKABLE_WEIGHTS, DROP_AMMO, DropPick, ENEMY_WEIGHTS, Pick, Place, Requires, Role,
    Setting, SettingDef, Sizes, place,
};

use super::ENHANCEMENTS_GROUP;

pub(crate) const RESOURCE_DROPS_PLACE: Place = place::rows(
    Role::Extras,
    ENHANCEMENTS_GROUP,
    "Resource Drops",
    "What pots, grass and the like drop, in any game",
);

/// What drops, and how often it comes back: any game's.
pub(super) fn defs() -> Vec<SettingDef> {
    let mut all = vec![
        settings::always(settings::toggle(
            Setting::BombchuDrops,
            RESOURCE_DROPS_PLACE,
            "Bombchu Drops",
            "Pots, crates, rocks, grass and trees that can drop bombs can drop Bombchus too, once Link has found some. Always on in a randomizer, where he can need more",
        )),
        settings::starting_at(
            settings::choice(
                Setting::DropSizes,
                RESOURCE_DROPS_PLACE,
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
    all.push(settings::toggle(
        Setting::BreakablesRespawn,
        RESOURCE_DROPS_PLACE,
        "Breakables Respawn",
        "Pots, crates, rocks, grass and beehives come back every time Link enters an area, as on the N64. Off, they come back on the game's own timer, about a quarter hour of play after Link first leaves the area",
    ));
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
        // Up to ten pieces of any kind.
        let range = match id {
            Setting::DropArrows => (3, 30, 3),
            _ => (1, 10, 1),
        };
        let def = settings::number(id, RESOURCE_DROPS_PLACE, label, description, range, normal);
        settings::any_of(&[custom], def)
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
    let place = RESOURCE_DROPS_PLACE;
    let custom = Requires::is(Pick(id, DropPick::Custom.word()));
    let rows = weights.into_iter().zip(LABELS);
    let rows = rows.map(move |(id, (label, description))| {
        let def = settings::number(id, place, label, description, (0, 100, 1), 25);
        settings::any_of(&[custom], def)
    });
    std::iter::once(settings::choice(
        id,
        place,
        label,
        description,
        DropPick::label,
    ))
    .chain(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{NewGame, Settings, schema, waits};

    /// Drops never make a randomizer.
    #[test]
    fn the_drops_never_make_a_randomizer() {
        let ids = (schema().iter())
            .filter(|d| d.section == RESOURCE_DROPS_PLACE.section)
            .map(|d| {
                assert!(!d.randomizes, "{}", d.id);
                d.id
            })
            .collect::<Vec<_>>();
        assert_eq!(
            ids,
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
