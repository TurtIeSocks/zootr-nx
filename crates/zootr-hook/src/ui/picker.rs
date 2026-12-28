//! What the pause menu's footer says about a slot Link can pick from
//! (slot picker arrows spec): `Choose` on A with several held, since A
//! opens the picker there, and `Cancel` on B while it's open. On what Link
//! has on, the game's own prompt under the cell says A takes it off: true
//! with the picker open, when the footer says so too, and hidden before.

use super::{MAX_SLOTS, MultiSlot, Store};

/// The words the hook writes over the game's guides, as (label, text).
pub const CHOOSE: (&str, &str) = ("PickChoose", "Choose");
pub const CANCEL: (&str, &str) = ("PickCancel", "Cancel");
/// Over A's guide while the picker is open on what Link has on, as the
/// prompt under the cell says it.
pub const UNEQUIP: (&str, &str) = ("PickUnequip", "Unequip");

/// What the footer's A and B say. All zeros is `Plain`, as the game's
/// memory starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Prompt {
    /// The game's own guides.
    #[default]
    Plain,
    /// A opens the picker.
    Choose,
    /// The picker is open: A equips, as the game says, and B cancels.
    Pick,
    /// The picker is open on what Link has on: A takes it off.
    TakeOff,
}

impl Store {
    /// What the footer should say now, `None` where it says it already, and
    /// from here on takes as said. The game sets its own guides each time a
    /// page opens ([`Self::guides_set`]).
    pub fn prompt(&mut self, slots: &[Option<MultiSlot>; MAX_SLOTS]) -> Option<Prompt> {
        let now = (self.slots.iter().zip(slots))
            .find_map(|(state, slot)| state.prompt(slot.as_ref()?))
            .unwrap_or_default();
        let was = core::mem::replace(&mut self.said, now);
        // With no page up the footer is another's, or gone.
        (was != now && self.pages.iter().any(|p| p.up)).then_some(now)
    }

    /// The game set the footer's guides.
    pub fn guides_set(&mut self) {
        self.said = Prompt::Plain;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::slots::tests::FAKE;
    use crate::ui::{Buttons, PageUp, Seen};

    const ONE: [Option<MultiSlot>; MAX_SLOTS] = [Some(FAKE), None, None, None];

    /// The page up, its cursor on a slot holding `held`.
    fn on_slot(held: u32) -> Store {
        let mut store = Store::default();
        store.pages[0].up = true;
        store.slots[0].seen = Seen {
            on_slot: true,
            child: false,
            held,
            worn: false,
        };
        store
    }

    fn press(store: &mut Store, button: Buttons) {
        store.read(button, &ONE, None, 0);
        store.read(Buttons::NONE, &ONE, None, 0);
    }

    #[test]
    fn a_slot_holding_one_keeps_the_game_s_words() {
        assert_eq!(on_slot(1 << 1).prompt(&ONE), None);
    }

    #[test]
    fn several_held_say_choose_then_cancel_until_b_and_each_once() {
        let mut store = on_slot(1 << 1 | 1 << 2);
        assert_eq!(store.prompt(&ONE), Some(Prompt::Choose));
        assert_eq!(store.prompt(&ONE), None, "said");
        press(&mut store, Buttons::A);
        assert_eq!(store.prompt(&ONE), Some(Prompt::Pick));
        press(&mut store, Buttons::B);
        assert_eq!(store.prompt(&ONE), Some(Prompt::Choose));
    }

    #[test]
    fn unequip_is_said_only_with_the_picker_open_on_what_he_has_on() {
        let mut store = on_slot(1 << 1 | 1 << 2);
        store.slots[0].seen.worn = true;
        assert_eq!(store.prompt(&ONE), Some(Prompt::Choose));
        press(&mut store, Buttons::A);
        assert_eq!(store.prompt(&ONE), Some(Prompt::TakeOff));
        store.slots[0].seen.worn = false;
        assert_eq!(store.prompt(&ONE), Some(Prompt::Pick), "a step off it");
    }

    #[test]
    fn opening_the_picker_draws_the_cell_again() {
        let mut store = on_slot(1 << 1 | 1 << 2);
        press(&mut store, Buttons::A);
        assert_eq!(store.slots[0].redraws, 1);
    }

    #[test]
    fn leaving_the_slot_gives_the_game_its_words_back() {
        let mut store = on_slot(1 << 1 | 1 << 2);
        store.prompt(&ONE);
        store.slots[0].seen.on_slot = false;
        assert_eq!(store.prompt(&ONE), Some(Prompt::Plain));
    }

    #[test]
    fn a_page_change_says_it_again_and_a_closed_menu_says_nothing() {
        let mut store = on_slot(1 << 1 | 1 << 2);
        store.prompt(&ONE);
        store.guides_set();
        assert_eq!(store.prompt(&ONE), Some(Prompt::Choose));
        store.pages[0] = PageUp::default();
        store.slots[0].seen.on_slot = false;
        assert_eq!(store.prompt(&ONE), None);
    }
}
