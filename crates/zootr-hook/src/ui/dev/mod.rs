//! The dev menu's card (dev menu spec step 1): the left stick's click opens
//! it, B closes it, and the header line shows Link's age and the hour. The
//! pages — Warp, Give, Hide, Set — come in steps 2 to 4.
//!
//! The card is one line on the game's own hint band, which drops a list
//! under itself. It never fills the screen and never covers Link.

use super::Buttons;

/// The keys the card takes from the game while it's up. B closes it; the
/// click is swallowed whether the card is up or not, so nothing else sees
/// it ([`crate::game::dev_menu`]). A, the D-pad and the stick come with the
/// pages.
const TAKEN: Buttons = Buttons::B;

/// The card's bit in [`Shared::dev_card`](crate::shared::Shared::dev_card).
pub const UP: u32 = 1;

/// The card's state. Step 1 has one level, up or not, so it lives in one
/// word: the controller read steps it and the UI frame reads it. A page and
/// its cursor come in step 2, and 1.1.1's list page has no byte spare for
/// them (`docs/research/dev-menu-open-2026-12-03.md` §8).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Card {
    up: bool,
}

impl Card {
    /// The card one read left in the word.
    pub const fn of(word: u32) -> Self {
        Self { up: word & UP != 0 }
    }

    /// Back to the word.
    pub fn word(self) -> u32 {
        [0, UP][usize::from(self.up)]
    }

    /// The card after this read's fresh presses: a click opens it or closes
    /// it, B closes it. Keeping clear of the game's own menu is the screen's
    /// job, not the state's (`crate::game::dev_menu`).
    pub fn step(self, pressed: Buttons) -> Self {
        if pressed.any(Buttons::B) {
            return Self::default();
        }
        if pressed.any(Buttons::STICK_PRESS) {
            return Self { up: !self.up };
        }
        self
    }

    /// Whether the card is up.
    pub const fn up(self) -> bool {
        self.up
    }

    /// The keys to keep from the game while it's up.
    pub fn takes(self) -> Buttons {
        [Buttons::NONE, TAKEN][usize::from(self.up)]
    }
}

/// The card's panes, as its layout names them and the hook finds them.
pub const TITLE_PANE: &str = "DevTitle";
pub const AGE_PANE: &str = "DevAge";
pub const HOUR_PANE: &str = "DevHour";
pub const LINE_PANE: &str = "DevLine";
pub const PANES: [&str; 4] = [TITLE_PANE, AGE_PANE, HOUR_PANE, LINE_PANE];

/// The header's age words: (the label the hook asks for, its text).
pub const AGES: [(&str, &str); 2] = [("Child", "Child"), ("Adult", "Adult")];

/// The age word for the child flag. `usize::from` reads a bool as 1 for
/// true, so the child's word is the one at the higher index.
pub fn age(child: bool) -> &'static str {
    AGES[usize::from(!child)].0
}
/// The hour labels' prefix, and how many hours a day has: `H00` to `H23`,
/// each its time of day.
pub const HOUR: &[u8] = b"H";
pub const HOURS: u32 = 24;
/// The line under the card: what the click will do next. The card only ever
/// shows while it's up, so it has the one line.
pub const LINE: (&str, &str) = ("Shut", "click again to close");
/// The card's title, and the word for a seed with no data for a page.
pub const TITLE: (&str, &str) = ("Dev", "Dev");
pub const NO_DATA: (&str, &str) = ("NoData", "No data for this seed");

/// The label of hour `h`.
pub fn hour(h: u32) -> super::znx::Label {
    super::znx::Label::new(HOUR, h % HOURS, 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The live round read "Adult" for a child Link: the flag answers true
    /// for child, and `usize::from` reads true as 1.
    #[test]
    fn the_child_flag_picks_the_child_word() {
        assert_eq!(age(true), AGES[0].0);
        assert_eq!(age(false), AGES[1].0);
    }

    #[test]
    fn the_click_opens_the_card_and_closes_it_again() {
        let card = Card::default();
        assert!(!card.up());
        let card = card.step(Buttons::STICK_PRESS);
        assert!(card.up());
        assert!(!card.step(Buttons::NONE).step(Buttons::STICK_PRESS).up());
    }

    #[test]
    fn a_held_click_opens_once() {
        // Only a fresh press reaches `step` (`Input::pressed`), so a held
        // click opens the card once and leaves it up.
        let card = Card::default().step(Buttons::STICK_PRESS);
        assert!(card.step(Buttons::NONE).up());
        assert!(card.step(Buttons::NONE).step(Buttons::NONE).up());
    }

    #[test]
    fn b_closes_the_card_and_takes_its_key_only_while_it_is_up() {
        let card = Card::default();
        assert_eq!(card.takes(), Buttons::NONE);
        let card = card.step(Buttons::STICK_PRESS);
        assert_eq!(card.takes(), Buttons::B);
        let closed = card.step(Buttons::B);
        assert!(!closed.up());
        assert_eq!(closed.takes(), Buttons::NONE);
    }

    #[test]
    fn the_word_holds_the_card_both_ways() {
        assert_eq!(Card::default().word(), 0);
        assert_eq!(Card::of(0), Card::default());
        assert_eq!(Card { up: true }.word(), UP);
        assert_eq!(Card::of(UP), Card { up: true });
    }

    #[test]
    fn the_hours_are_a_day_of_them_and_wrap() {
        assert_eq!(HOURS, 24);
        for h in 0..HOURS {
            assert_eq!(hour(h).text(), format!("H{h:02}"));
        }
        assert_eq!(hour(HOURS).text(), "H00");
    }

    #[test]
    fn the_card_has_one_line_and_short_pane_names() {
        // The card only ever shows while it's up, so its line is its one.
        assert_eq!(LINE.1, "click again to close");
        // A layout's pane name is what the hook looks it up by; the game's
        // own stay under 16.
        assert!(PANES.iter().all(|name| name.len() <= 15), "{PANES:?}");
    }
}
