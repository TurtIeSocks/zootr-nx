//! The feather Link wears: which stage, kept in the save, the actor that
//! shows it on his cap, and the second jump Roc's gives him.

use core::ffi::CStr;

use crate::gear::MadeName;
use crate::table::fnv;

/// The clip of the second jump, a front flip. A seed that shuffles jumping
/// gives each Link one.
pub const FLIP: &CStr = c"RocsFlip";

/// A stage of the Progressive Feather.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feather {
    Kokiris,
    Rocs,
}

impl Feather {
    pub const ALL: [Self; 2] = [Self::Kokiris, Self::Rocs];

    /// Its bit among the ones Link owns, and its number as the one he
    /// chose.
    const fn bit(self) -> i32 {
        1 << self as i32
    }

    /// Its item's name.
    pub const fn item(self) -> &'static CStr {
        match self {
            Self::Kokiris => c"Item_Rando_KokirisFeather",
            Self::Rocs => c"Item_Rando_RocsFeather",
        }
    }

    /// The stage whose item is `name`.
    pub fn of(name: &[u8]) -> Option<Self> {
        let is = |f: &Self| f.item().to_bytes() == name;
        Self::ALL.into_iter().find(is)
    }

    /// The actor on Link's cap for it, at either age.
    pub fn on_cap(self, child: bool) -> &'static MadeName {
        &ON_CAP[self as usize][usize::from(child)]
    }

    /// Whether the actor `name` shows it, at either age.
    pub fn is_on_cap(self, name: &[u8]) -> bool {
        let mut ages = ON_CAP[self as usize].iter();
        ages.any(|it| it.get().to_bytes() == name)
    }
}

/// Each stage's actor on Link's cap, the adult's then the child's.
static ON_CAP: [[MadeName; 2]; 2] = [
    [
        MadeName::new("Rando_Feather_Kokiri_A"),
        MadeName::new("Rando_Feather_Kokiri_C"),
    ],
    [
        MadeName::new("Rando_Feather_Roc_A"),
        MadeName::new("Rando_Feather_Roc_C"),
    ],
];

/// Whether the actor `name` is Link as a child, `None` for any but Link: in
/// the world or the pause menu, by the [`fnv`] of his name.
pub fn is_child(name: &[u8]) -> Option<bool> {
    match fnv(name) {
        0x4110_be45 | 0x4b52_f658 => Some(true),
        0x3036_67d7 | 0xbe73_ee7e => Some(false),
        _ => None,
    }
}

/// What the save holds of the feather Link wears
/// ([`crate::saved::FEATHER_WORN`]), beside the ones he `owns`: his choice
/// in the menu and what he owned as he made it. A stage he got since is
/// worn, so a new save's 0 wears the best he has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FeatherWorn {
    owned: i32,
    saved: i32,
}

/// Where the ones he owned start, past the one he chose.
const OWNED: u32 = 2;

impl FeatherWorn {
    pub fn new(saved: i32, owns: impl Fn(Feather) -> bool) -> Self {
        let owned = Feather::ALL.into_iter().filter(|f| owns(*f));
        let owned = owned.fold(0, |all, f| all | f.bit());
        Self { owned, saved }
    }

    /// The stage on his cap, `None` for a bare one.
    pub fn stage(self) -> Option<Feather> {
        let owned = Feather::ALL.into_iter().rev();
        let mut owned = owned.filter(|f| self.owned & f.bit() != 0);
        if self.saved >> OWNED == self.owned {
            owned.find(|f| self.saved & ((1 << OWNED) - 1) == f.bit())
        } else {
            owned.next()
        }
    }

    /// What to save once the menu puts `shown` on him, or takes it off
    /// where he wears it.
    pub fn toggled(self, shown: Feather) -> i32 {
        let choice = match self.stage() {
            Some(worn) if worn == shown => 0,
            _ => shown.bit(),
        };
        self.owned << OWNED | choice
    }
}

/// The equipment slot the feather on Link's cap goes in, the game's last
/// and one it never fills.
pub const CAP_SLOT: u32 = 17;

/// Which of Link's equipment slots have a piece on, a bit each. The game
/// never touches the bits past [`CAP_SLOT`], so they keep what the hook has to
/// know of this Link: the pause menu has one of its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slots(pub u32);

impl Slots {
    const FEATHER: u32 = 1 << CAP_SLOT;
    /// Where the stage on his cap is, a bit for each.
    const STAGE: u32 = 28;
    /// He jumped in midair since he last stood on or held something.
    const JUMPED: u32 = 1 << 30;
    /// The jump was pressed on the last frame.
    const PRESSED: u32 = 1 << 31;

    /// Whether his cap shows something other than `worn`.
    pub fn is_behind(self, worn: Option<Feather>) -> bool {
        self != self.showing(worn) || worn.is_some() && self.0 & Self::FEATHER == 0
    }

    /// With `worn` as what his cap shows. The game sets the feather's own
    /// bit as it makes the piece.
    pub fn showing(self, worn: Option<Feather>) -> Self {
        let stages = Feather::ALL.iter().fold(0, |all, f| all | f.bit() as u32);
        let others = self.0 & !(stages << Self::STAGE);
        Self(match worn {
            Some(stage) => others | (stage.bit() as u32) << Self::STAGE,
            None => others & !Self::FEATHER,
        })
    }

    /// A frame of Link's in Roc's Feather, doing `verb`, and whether he
    /// jumps in midair: on a fresh press of the jump, from a jump or a
    /// fall, once until he stands on or holds something again. A fall out
    /// of a jump attack, a glide or a hit has none.
    pub fn air_jump(self, verb: u32, pressed: bool) -> (Self, bool) {
        let mut now = self.0 & !Self::PRESSED;
        if pressed {
            now |= Self::PRESSED;
        }
        if verb::HELD_UP.contains(&verb) {
            now &= !Self::JUMPED;
        } else if verb::SPENT.contains(&verb) {
            now |= Self::JUMPED;
        }
        let jumps = matches!(verb, verb::JUMP | verb::FALL)
            && pressed
            && self.0 & (Self::PRESSED | Self::JUMPED) == 0;
        if jumps {
            now |= Self::JUMPED;
        }
        (Self(now), jumps)
    }
}

/// What Link is doing, by the game's numbers.
mod verb {
    pub const JUMP: u32 = 13;
    pub const FALL: u32 = 33;
    /// With ground, water, a ledge or a climb under him: walking, landing,
    /// waiting, locked on (still and moving), rolling, swimming, hanging
    /// from a ledge, climbing onto one, on a wall and on a ladder.
    pub const HELD_UP: [u32; 11] = [1, 32, 40, 65, 66, 99, 84, 25, 68, 70, 71];
    /// What leaves him falling with no jump left: a glide, a jump attack,
    /// then the hits: a beam on his shield, small, medium and huge ones, one
    /// guarded, one that breaks his guard or beats it, a burn, and a gust,
    /// strong or weak. No jump of the game's starts out of any.
    pub const SPENT: [u32; 13] = [
        82, 114, 63, 134, 135, 136, 142, 144, 256, 147, 150, 279, 280,
    ];
}

#[cfg(test)]
mod tests {
    use super::Feather::{Kokiris, Rocs};
    use super::*;

    fn worn(saved: i32, owned: &[Feather]) -> FeatherWorn {
        FeatherWorn::new(saved, |f| owned.contains(&f))
    }

    #[test]
    fn a_stage_he_gets_is_worn() {
        assert_eq!(worn(0, &[]).stage(), None);
        assert_eq!(worn(0, &[Kokiris]).stage(), Some(Kokiris));
        assert_eq!(worn(0, &[Kokiris, Rocs]).stage(), Some(Rocs));
        // Whatever he chose before he had it.
        for before in [Some(Kokiris), None] {
            let one = worn(0, &[Kokiris]);
            let saved = one.toggled(Kokiris);
            let saved = match before {
                None => saved,
                Some(f) => worn(saved, &[Kokiris]).toggled(f),
            };
            assert_eq!(worn(saved, &[Kokiris]).stage(), before);
            assert_eq!(worn(saved, &[Kokiris, Rocs]).stage(), Some(Rocs));
        }
    }

    #[test]
    fn the_menu_swaps_the_stages_and_takes_the_worn_one_off() {
        let both = [Kokiris, Rocs];
        let saved = worn(0, &both).toggled(Kokiris);
        assert_eq!(worn(saved, &both).stage(), Some(Kokiris));
        let saved = worn(saved, &both).toggled(Kokiris);
        assert_eq!(worn(saved, &both).stage(), None);
        let saved = worn(saved, &both).toggled(Rocs);
        assert_eq!(worn(saved, &both).stage(), Some(Rocs));
    }

    #[test]
    fn a_stage_he_lost_is_not_worn() {
        let saved = worn(0, &[Kokiris, Rocs]).toggled(Rocs);
        assert_eq!(worn(saved, &[]).stage(), None);
    }

    #[test]
    fn an_item_s_name_is_its_stage() {
        for f in Feather::ALL {
            assert_eq!(Feather::of(f.item().to_bytes()), Some(f));
        }
        assert_eq!(Feather::of(b"FakeItem"), None);
    }

    #[test]
    fn a_cap_is_behind_until_it_shows_the_worn_stage() {
        let made = |s: Slots| Slots(s.0 | Slots::FEATHER);
        // The game's own slots, which nothing here may change.
        let bare = Slots(0b1001);
        assert!(!bare.is_behind(None));
        assert!(bare.is_behind(Some(Kokiris)));
        // One the game couldn't make yet is asked for again.
        assert!(bare.showing(Some(Kokiris)).is_behind(Some(Kokiris)));
        let on = made(bare.showing(Some(Kokiris)));
        assert!(!on.is_behind(Some(Kokiris)));
        assert!(on.is_behind(Some(Rocs)) && on.is_behind(None));
        assert_eq!(on.showing(None), bare);
        let swapped = made(on.showing(Some(Rocs)));
        assert!(!swapped.is_behind(Some(Rocs)));
        assert_eq!(swapped.showing(None), bare);
    }

    /// Whether each frame, a verb and the press, jumps in midair.
    fn jumps(frames: &[(u32, bool)]) -> Vec<bool> {
        let mut slots = Slots(Slots::FEATHER);
        let step = |&(verb, pressed)| {
            let (now, jumps) = slots.air_jump(verb, pressed);
            slots = now;
            jumps
        };
        frames.iter().map(step).collect()
    }

    const WALK: u32 = 1;

    #[test]
    fn a_fresh_press_in_a_jump_or_a_fall_jumps_once() {
        use super::verb::{FALL, JUMP};
        // The press he takes off with is still down in the air.
        let takeoff = [(WALK, true), (JUMP, true), (JUMP, false)];
        assert_eq!(jumps(&takeoff), [false; 3]);
        let again = [(JUMP, true), (JUMP, false), (FALL, true)];
        assert_eq!(jumps(&again), [true, false, false]);
        assert_eq!(jumps(&[(WALK, false), (FALL, true)]), [false, true]);
    }

    #[test]
    fn it_comes_back_on_whatever_holds_him_up_and_not_in_the_air() {
        use super::verb::{FALL, HELD_UP, JUMP};
        for up in HELD_UP {
            let frames = [(JUMP, true), (up, false), (FALL, true)];
            assert_eq!(jumps(&frames), [true, false, true], "{up}");
        }
        for hop in [8, 10] {
            let frames = [(JUMP, true), (hop, false), (hop, true)];
            assert_eq!(jumps(&frames), [true, false, false], "{hop}");
            let frames = [(JUMP, true), (hop, false), (FALL, true)];
            assert_eq!(jumps(&frames), [true, false, false], "{hop}");
        }
    }

    #[test]
    fn a_jump_attack_a_glide_or_a_hit_leaves_none() {
        use super::verb::{FALL, SPENT};
        for spent in SPENT {
            let frames = [(WALK, false), (spent, true), (FALL, false), (FALL, true)];
            assert_eq!(jumps(&frames), [false; 4], "{spent}");
            let landed = [(spent, false), (WALK, false), (FALL, true)];
            assert_eq!(jumps(&landed), [false, false, true], "{spent}");
        }
    }
}
