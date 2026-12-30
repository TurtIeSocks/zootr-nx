//! Boots, tunics and gauntlets for a child: which of the equipment slots'
//! child refusals let him through, and what he wears for each tunic and
//! pair of gauntlets.

use core::ffi::CStr;

use crate::table::{CHILD_GEAR, CHILD_GOLDEN, CHILD_SILVER, fnv};

/// The equipment slot the tunics go in.
pub const ARMOR_SLOT: u32 = 8;
/// The equipment slot the boots go in.
pub const BOOTS_SLOT: u32 = 9;
/// The equipment slot the gauntlets go in.
pub const HANDS_SLOT: u32 = 10;

/// The Goron Bracelet a child wears, as the [`fnv`] of its name (the cave
/// has no room for it). The hook makes the Power Bracelet in its place
/// when the equip request puts it on a child who owns only that one.
pub const GORON_WORN: u32 = 0x6c3a_b38e;

/// What Link draws from a bag and lifts, a bomb and a Bombchu, each as the
/// [`fnv`] of its name. He lifts both without the Power Bracelet.
pub const BAG_BOMBS: [u32; 2] = [0x5ef3_1893, 0xf80c_f7e7];

/// Whether an actor of this name comes out of one of Link's bomb bags.
pub fn bag_bomb(name: u32) -> bool {
    BAG_BOMBS.contains(&name)
}

/// The armor a child wears for each tunic, each as the [`fnv`] of the name
/// the tunic's slot holds and the actor the seed makes for him. The Zora
/// and Goron Tunics' slots name the adult's armor, a whole adult upper
/// body: his copies show his own cloth in the tunic's color. His Kokiri
/// Tunic's slot names its pickup model, no armor at all, so it never took
/// a tunic off: his copy of the adult's empty armor does.
pub static CHILD_ARMOR: [Armor; 3] = [
    Armor::new(0xf673_35a2, "Rando_Armor_Zora"),
    Armor::new(0x71ce_9e29, "Rando_Armor_Goron"),
    Armor::new(0xa433_3f57, "Rando_Armor_Kokiri"),
];

/// The [`fnv`] of the adult's Kokiri Tunic, his empty armor, which the
/// armor slot holds after an adult turns child in it.
pub const ADULT_KOKIRI: u32 = 0xedda_5997;

/// The name of an actor the seed makes. It sits in its table itself,
/// padded, since a table of pointers would need relocating, which the hook
/// can't.
pub struct MadeName([u8; NAME]);

/// The room for a made actor's name and its NUL.
const NAME: usize = 24;

impl MadeName {
    pub(crate) const fn new(name: &str) -> Self {
        let (from, mut to) = (name.as_bytes(), [0; NAME]);
        assert!(from.len() < NAME);
        let mut i = 0;
        while i < from.len() {
            to[i] = from[i];
            i += 1;
        }
        Self(to)
    }

    pub fn get(&self) -> &CStr {
        // `new` leaves at least one NUL.
        CStr::from_bytes_until_nul(&self.0).unwrap_or_default()
    }
}

/// A tunic's armor for a child.
pub struct Armor {
    /// The [`fnv`] of the name the tunic's slot holds.
    pub worn: u32,
    name: MadeName,
}

impl Armor {
    const fn new(worn: u32, name: &str) -> Self {
        let name = MadeName::new(name);
        Self { worn, name }
    }

    /// The actor's name.
    pub fn name(&self) -> &CStr {
        self.name.get()
    }
}

/// Whether the equipment slots' child test lets `slot` through for a
/// child in a seed with `flags`: the game refuses a child the armor, boots
/// and hand armor slots (8 to 10), so nothing of theirs is made on him.
/// [`CHILD_GEAR`] lets the tunics and boots through.
pub fn gear_through(slot: u32, flags: u32) -> bool {
    matches!(slot, ARMOR_SLOT | BOOTS_SLOT) && child_gear(flags)
}

/// The gauntlets an adult wears.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gauntlets {
    Silver,
    Golden,
}

/// The gauntlets a child wears in a seed with `flags`, of the ones he
/// `owns`: the pair he lifts as. With the Silver's flag alone, the Golden
/// lift as the Silver do, so he wears the Silver for them.
pub fn child_gauntlets(flags: u32, owns: impl Fn(Gauntlets) -> bool) -> Option<Gauntlets> {
    let golden = owns(Gauntlets::Golden);
    if golden && flags & CHILD_GOLDEN != 0 {
        Some(Gauntlets::Golden)
    } else if flags & CHILD_SILVER != 0 && (golden || owns(Gauntlets::Silver)) {
        Some(Gauntlets::Silver)
    } else {
        None
    }
}

/// The armor a child wears in place of `worn`, the name his tunic's slot
/// holds, in a seed with `flags`: its index in [`CHILD_ARMOR`], or `None`
/// to keep the game's.
pub fn child_armor(worn: &[u8], flags: u32) -> Option<usize> {
    let hash = fnv(worn);
    let found = CHILD_ARMOR.iter().position(|a| a.worn == hash);
    found.filter(|_| child_gear(flags))
}

/// Whether the equipment menu marks every Kokiri Tunic cell as worn,
/// rather than testing each cell, for no armor worn (`empty`) and the
/// game's `child` answer, in a seed with `flags`. The game does for a
/// child, who wore nothing else, and for an adult with no armor, whom it
/// then dresses in the Kokiri Tunic. With [`CHILD_GEAR`] only for the
/// adult: each cell's test, with [`kokiri_worn`], marks what a child wears.
#[inline(always)]
pub fn every_kokiri_worn(empty: bool, child: bool, flags: u32) -> bool {
    if child_gear(flags) {
        empty && !child
    } else {
        empty || child
    }
}

/// Whether the equipment menu marks the cell named `cell` as worn where
/// its own test (the cell's name against the armor slot's, `worn`)
/// doesn't, in a seed with `flags`. With [`CHILD_GEAR`] the Kokiri Tunic
/// is worn when the slot holds either age's name for it, or nothing: an
/// age switch keeps the other age's name, and a new game starts empty.
#[inline(always)]
pub fn kokiri_worn(cell: &[u8], worn: &[u8], flags: u32) -> bool {
    child_gear(flags) && kokiri(cell) && (worn.is_empty() || kokiri(worn))
}

/// Whether `name` is either age's Kokiri Tunic.
#[inline(always)]
fn kokiri(name: &[u8]) -> bool {
    let hash = fnv(name);
    hash == CHILD_ARMOR[2].worn || hash == ADULT_KOKIRI
}

/// Whether the D-pad's Down icon takes Link for a child, from the HUD
/// status's own answer (`child`): it hides the boots icon from a child.
/// Not in a seed with [`CHILD_GEAR`], where he wears them too.
pub fn hud_child(child: bool, flags: u32) -> bool {
    child && !child_gear(flags)
}

/// The pouch category the pause menu greys out for a child: the armor.
pub const MENU_ARMOR: u32 = 4;

/// The pouch category the pause menu tests against [`MENU_ARMOR`] for a
/// cell of `category`, from the HUD status's child byte (`child`), in a
/// seed with `flags`. It greys the cell out when that's the armor, as the
/// game does for a child ([`hud_child`]). For anyone else the armor turns
/// 0, which the menu's next test takes as it does the armor: only
/// categories 9 and 10 go their own way there.
pub fn menu_category(child: bool, category: u32, flags: u32) -> u32 {
    if category == MENU_ARMOR && !hud_child(child, flags) {
        0
    } else {
        category
    }
}

fn child_gear(flags: u32) -> bool {
    flags & CHILD_GEAR != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_child_gear_flag_lets_only_the_tunics_and_boots_through() {
        for slot in [ARMOR_SLOT, BOOTS_SLOT, HANDS_SLOT] {
            assert!(!gear_through(slot, 0), "{slot}");
            assert!(!gear_through(slot, !CHILD_GEAR), "{slot}");
        }
        assert!(gear_through(ARMOR_SLOT, CHILD_GEAR));
        assert!(gear_through(BOOTS_SLOT, CHILD_GEAR));
        assert!(!gear_through(HANDS_SLOT, !0));
    }

    #[test]
    fn a_child_wears_the_gauntlets_he_lifts_as() {
        use Gauntlets::{Golden, Silver};
        let both = CHILD_SILVER | CHILD_GOLDEN;
        for (flags, silver, golden, all) in [
            (0, None, None, None),
            (!both, None, None, None),
            (CHILD_SILVER, Some(Silver), Some(Silver), Some(Silver)),
            (CHILD_GOLDEN, None, Some(Golden), Some(Golden)),
            (both, Some(Silver), Some(Golden), Some(Golden)),
        ] {
            assert_eq!(child_gauntlets(flags, |_| false), None, "{flags:#x}");
            assert_eq!(
                child_gauntlets(flags, |g| g == Silver),
                silver,
                "{flags:#x}"
            );
            assert_eq!(
                child_gauntlets(flags, |g| g == Golden),
                golden,
                "{flags:#x}"
            );
            assert_eq!(child_gauntlets(flags, |_| true), all, "{flags:#x}");
        }
    }

    #[test]
    fn the_child_gear_flag_shows_a_child_the_boots_icon() {
        assert!(hud_child(true, 0));
        assert!(hud_child(true, !CHILD_GEAR));
        assert!(!hud_child(true, CHILD_GEAR));
        assert!(!hud_child(false, 0));
        assert!(!hud_child(false, CHILD_GEAR));
    }

    #[test]
    fn the_pause_menu_greys_out_only_a_childs_armor_without_the_flag() {
        assert_eq!(menu_category(true, MENU_ARMOR, 0), MENU_ARMOR);
        assert_eq!(menu_category(true, MENU_ARMOR, CHILD_GEAR), 0);
        assert_eq!(menu_category(false, MENU_ARMOR, 0), 0);
        for category in [0, 2, 9, 10] {
            for (child, flags) in [(false, 0), (true, 0), (true, CHILD_GEAR)] {
                assert_eq!(menu_category(child, category, flags), category);
            }
        }
    }

    #[test]
    fn the_menu_marks_every_kokiri_cell_as_the_game_does_without_the_flag() {
        for child in [false, true] {
            assert!(every_kokiri_worn(true, child, !CHILD_GEAR));
            assert_eq!(every_kokiri_worn(false, child, !CHILD_GEAR), child);
        }
    }

    #[test]
    fn with_the_flag_only_an_adult_with_no_armor_marks_every_kokiri_cell() {
        assert!(every_kokiri_worn(true, false, CHILD_GEAR));
        assert!(!every_kokiri_worn(true, true, CHILD_GEAR));
        assert!(!every_kokiri_worn(false, true, CHILD_GEAR));
        assert!(!every_kokiri_worn(false, false, CHILD_GEAR));
    }

    #[test]
    fn another_cell_keeps_the_games_test() {
        // The Kokiri Tunics' names are checked against the dump's in `zootr-content`.
        assert!(!kokiri_worn(b"FakeArmor", b"", CHILD_GEAR));
    }

    #[test]
    fn a_child_keeps_any_other_armor() {
        // The tunics' names are checked against the dump's in `zootr-content`.
        assert_eq!(child_armor(b"FakeArmor", CHILD_GEAR), None);
    }
}
