//! Pack Sizes: how much one of a randomizer's ammo packs gives. The pool
//! holds one pack for each kind of ammo, whose count is its pouch row's,
//! and every other form a check holds is dealt as it ([`given`]). At
//! Vanilla each check brings what the game put there.

use crate::known::{ItemName, item};
use crate::settings::Sizes;

/// One kind of ammo.
pub struct Ammo {
    /// The one form a seed deals. Nothing outside the checks gives it but
    /// the bomb scrub (`pack_rows::scrubs`), so its count and words are the seed's.
    pub pack: &'static ItemName,
    /// The other forms a check can hold.
    forms: &'static [&'static ItemName],
    /// What the pack gives in the game.
    pub vanilla: i32,
    /// What it gives at Sparse, Normal and Plentiful.
    scale: [i32; 3],
    /// Whose lines name the pack.
    pub text: &'static ItemName,
    /// Whose lines name one of the ammo.
    pub one: &'static ItemName,
    /// Lines naming two to four of it and five or more, each with its count.
    /// Polish and Russian decline the two apart.
    pub few: (&'static ItemName, i32),
    pub many: (&'static ItemName, i32),
    /// Whether the pack's caption counts it.
    pub counts: bool,
}

/// How many kinds of ammo come in packs.
pub const KINDS: usize = 6;

/// Every kind, in the order the settings list them.
pub const AMMO: [Ammo; KINDS] = [
    Ammo {
        pack: item::BOMB_BUNDLE_SMALL,
        forms: &[item::OBJ_BOMB],
        vanilla: 5,
        scale: [1, 3, 5],
        text: item::BOMB_BUNDLE_SMALL,
        one: item::BOMB,
        // The game never names two to four bombs (`pack_rows::FEW_BOMBS`).
        few: (item::BOMB_BUNDLE_SMALL, 5),
        many: (item::BOMB_BUNDLE_SMALL, 5),
        counts: true,
    },
    Ammo {
        pack: item::BOMBCHU_BUNDLE_SMALL,
        forms: &[item::BOMBCHU_BUNDLE_MEDIUM, item::BOMBCHU_BUNDLE_LARGE],
        vanilla: 5,
        scale: [1, 3, 5],
        text: item::BOMBCHU_BUNDLE_SMALL,
        one: item::BOMBCHU,
        few: (item::SHOP_BOMBCHU_BUNDLE_04, 3),
        many: (item::BOMBCHU_BUNDLE_SMALL, 5),
        counts: true,
    },
    // A chest's three and five share their words with the loose ones enemies
    // drop, which keep the game's count. Nothing drops the ten.
    Ammo {
        pack: item::T_BOX_ARROW_BUNDLE_LARGE,
        forms: &[
            item::T_BOX_ARROW_BUNDLE_SMALL,
            item::T_BOX_ARROW_BUNDLE_MEDIUM,
            item::OBJ_ARROW_BUNDLE_SMALL,
            item::OBJ_ARROW_BUNDLE_MEDIUM,
            item::OBJ_ARROW_BUNDLE_LARGE,
        ],
        vanilla: 10,
        scale: [3, 6, 9],
        text: item::OBJ_ARROW_BUNDLE_LARGE,
        one: item::ARROW_NORMAL,
        few: (item::OBJ_ARROW_BUNDLE_SMALL, 3),
        many: (item::OBJ_ARROW_BUNDLE_LARGE, 10),
        counts: false,
    },
    Ammo {
        pack: item::T_BOX_DEKU_SEED_BUNDLE,
        forms: &[item::OBJ_DEKU_SEED],
        vanilla: 5,
        scale: [3, 6, 9],
        text: item::T_BOX_DEKU_SEED_BUNDLE,
        one: item::DEKU_SEED,
        few: (item::OBJ_DEKU_SEED, 3),
        many: (item::T_BOX_DEKU_SEED_BUNDLE, 5),
        counts: false,
    },
    Ammo {
        pack: item::T_BOX_DEKU_NUT_BUNDLE,
        forms: &[item::OBJ_DEKU_NUT],
        vanilla: 3,
        scale: [1, 2, 3],
        text: item::T_BOX_DEKU_NUT_BUNDLE,
        one: item::DEKU_NUT,
        few: (item::T_BOX_DEKU_NUT_BUNDLE, 3),
        many: (item::SHOP_DEKU_NUT_BUNDLE_01, 5),
        counts: false,
    },
    Ammo {
        pack: item::DEKU_STICK_BUNDLE_SMALL,
        forms: &[item::OBJ_DEKU_STICK],
        vanilla: 3,
        scale: [1, 2, 3],
        text: item::DEKU_STICK_BUNDLE_SMALL,
        one: item::DEKU_STICK,
        few: (item::DEKU_STICK_BUNDLE_SMALL, 3),
        many: (item::SHOP_DEKU_STICK_BUNDLE_MEDIUM, 5),
        counts: true,
    },
];

impl Ammo {
    /// What the pack gives at Normal, where Custom starts.
    pub fn normal(&self) -> i32 {
        self.scale[1]
    }
}

/// How much a seed's packs give.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Packs {
    pub sizes: Sizes,
    /// What each of [`AMMO`] gives at Custom.
    pub custom: [i32; KINDS],
}

/// The game's own.
impl Default for Packs {
    fn default() -> Self {
        Self {
            sizes: Sizes::Vanilla,
            custom: AMMO.map(|a| a.normal()),
        }
    }
}

impl Packs {
    /// `sizes`, with Custom's numbers where they start.
    #[cfg(any(test, feature = "fixture"))]
    pub fn at(sizes: Sizes) -> Self {
        Self {
            sizes,
            ..Self::default()
        }
    }

    /// Each kind whose pack gives another count than the game's, and that
    /// count.
    pub fn changed(&self) -> impl Iterator<Item = (&'static Ammo, i32)> {
        let counts = self.counts();
        (AMMO.iter().zip(counts)).filter(|(a, n)| a.vanilla != *n)
    }

    pub fn counts(&self) -> [i32; KINDS] {
        let at = match self.sizes {
            Sizes::Vanilla => return AMMO.map(|a| a.vanilla),
            Sizes::Custom => return self.custom,
            Sizes::Sparse => 0,
            Sizes::Normal => 1,
            Sizes::Plentiful => 2,
        };
        AMMO.map(|a| a.scale[at])
    }
}

/// The pack a pool at `sizes` deals for `item`, or `None` where it deals
/// `item` as it is. Magic comes in jars, small until Plentiful. Custom
/// numbers no jar, so each stays as the game has it.
pub fn given(sizes: Sizes, item: &ItemName) -> Option<&'static ItemName> {
    let large = [item::OBJ_MAGIC_JAR_LARGE, item::TBOX_MAGIC_JAR_LARGE];
    match sizes {
        Sizes::Vanilla => return None,
        Sizes::Sparse | Sizes::Normal if large.iter().any(|j| **j == *item) => {
            return Some(item::OBJ_MAGIC_JAR_SMALL);
        }
        Sizes::Plentiful if *item::OBJ_MAGIC_JAR_SMALL == *item => {
            return Some(item::OBJ_MAGIC_JAR_LARGE);
        }
        _ => {}
    }
    let of = AMMO.iter().find(|a| a.forms.iter().any(|f| **f == *item));
    of.map(|a| a.pack)
}

/// Every form of ammo a check holds: [`AMMO`]'s kinds in order, each kind's
/// pack first.
pub fn forms() -> impl Iterator<Item = &'static ItemName> {
    AMMO.iter()
        .flat_map(|a| std::iter::once(a.pack).chain(a.forms.iter().copied()))
}

/// Whether `item` is ammo, as a pack or in any form a check holds.
pub fn is_ammo(item: &ItemName) -> bool {
    forms().any(|f| f == item)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ammo;
    use crate::settings::{NewGame, PACKS, Setting, Settings};

    #[test]
    fn each_ammo_a_check_can_hold_is_one_pack_unless_the_sizes_are_vanilla() {
        needs_names!();
        let forms = || ammo::NEEDS.iter().map(|(a, _)| *a);
        for sizes in [Sizes::Sparse, Sizes::Normal, Sizes::Plentiful] {
            let mut dealt: Vec<_> = forms().map(|a| given(sizes, a).unwrap_or(a)).collect();
            dealt.sort();
            dealt.dedup();
            // A pack for each kind, and jars of one size: a chest's large one
            // is a form of its own.
            let jars = if sizes == Sizes::Plentiful { 2 } else { 1 };
            assert_eq!(dealt.len(), KINDS + jars, "{sizes:?}: {dealt:?}");
            assert!(AMMO.iter().all(|a| dealt.contains(&a.pack)));
        }
        assert!(forms().all(|a| given(Sizes::Vanilla, a).is_none()));
        let jar = |sizes| given(sizes, item::TBOX_MAGIC_JAR_LARGE);
        assert_eq!(jar(Sizes::Normal), Some(item::OBJ_MAGIC_JAR_SMALL));
        assert_eq!(jar(Sizes::Plentiful), None);
        assert_eq!(jar(Sizes::Custom), None);
    }

    #[test]
    fn the_games_packs_change_nothing() {
        assert_eq!(Packs::at(Sizes::Vanilla).changed().count(), 0);
        // Plentiful bombs, Bombchus, nuts and sticks are the game's own.
        assert_eq!(Packs::at(Sizes::Plentiful).changed().count(), 2);
        assert_eq!(Packs::at(Sizes::Normal).changed().count(), KINDS);
    }

    #[test]
    fn custom_reads_a_number_for_each_kind() {
        let mut settings = Settings::from([(Setting::Chests, true.into())]);
        settings.set(Setting::PackSizes, Sizes::Custom);
        settings.set(PACKS[2], 12);
        let packs = NewGame::from_settings(&settings).unwrap().packs;
        assert_eq!(packs.counts(), [3, 3, 12, 6, 2, 2]);
        let plain = NewGame::from_settings(&Default::default()).unwrap();
        assert_eq!(plain.packs, Packs::default());
    }
}
