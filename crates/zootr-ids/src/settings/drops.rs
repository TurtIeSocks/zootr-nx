//! Resource Drops: what breakables and enemies drop, and how much ammo one
//! drop leaves. `zootr-edits`' `drops` writes them.

use super::{Setting, SettingDef, Settings, Sizes, chosen, chosen_or, number_of, picks};
use crate::packs::Packs;

picks! {
    /// What a breakable or an enemy drops.
    DropPick {
        /// As the game has it.
        #[default]
        Vanilla = "vanilla": "Vanilla";
        /// The supply Link is shortest of.
        AsNeeded = "as-needed": "As Needed";
        /// Rolled by the row's own weights.
        Custom = "custom": "Custom";
        Nothing = "nothing": "Nothing";
    }
}

/// What Custom weighs, in the order of [`Source::weights`].
pub(crate) const BREAKABLE_WEIGHTS: [Setting; 4] = [
    Setting::BreakableDropHearts,
    Setting::BreakableDropMagic,
    Setting::BreakableDropAmmo,
    Setting::BreakableDropRupees,
];
pub(crate) const ENEMY_WEIGHTS: [Setting; 4] = [
    Setting::EnemyDropHearts,
    Setting::EnemyDropMagic,
    Setting::EnemyDropAmmo,
    Setting::EnemyDropRupees,
];

/// What one drop leaves at Custom, each with the kinds of
/// [`crate::packs::AMMO`] it counts.
pub(crate) const DROP_AMMO: [(Setting, &[usize]); 5] = [
    (Setting::DropBombs, &[0]),
    (Setting::DropBombchus, &[1]),
    (Setting::DropArrows, &[2, 3]),
    (Setting::DropNuts, &[4]),
    (Setting::DropSticks, &[5]),
];

/// What one kind of source drops.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Source {
    pub pick: DropPick,
    /// How often Custom rolls hearts, magic, ammo and rupees.
    pub weights: [i32; 4],
}

/// What a seed's drops are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Drops {
    pub breakables: Source,
    pub enemies: Source,
    pub sizes: Packs,
}

impl Drops {
    pub(super) fn read(schema: &[SettingDef], settings: &Settings) -> Self {
        let source = |pick, weights: [Setting; 4]| Source {
            pick: chosen(settings, pick),
            weights: weights.map(|id| number_of(schema, settings, id)),
        };
        let mut custom = Packs::default().custom;
        for (id, kinds) in DROP_AMMO {
            for kind in kinds {
                custom[*kind] = number_of(schema, settings, id);
            }
        }
        Self {
            breakables: source(Setting::BreakableDrops, BREAKABLE_WEIGHTS),
            enemies: source(Setting::EnemyDrops, ENEMY_WEIGHTS),
            sizes: Packs {
                sizes: chosen_or(settings, Setting::DropSizes, Sizes::Vanilla),
                custom,
            },
        }
    }
}
