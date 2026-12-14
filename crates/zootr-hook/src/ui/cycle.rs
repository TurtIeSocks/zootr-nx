//! Cycle mode on a shared slot, as Ship of Harkinian has it: A on the slot
//! enters, left and right step through what Link holds, A confirms and goes
//! on to the game's own select, B or leaving the slot puts back what was
//! shown before.

use super::{Age, Buttons, MultiSlot};

/// A sound for the hook to play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Enter,
    Step,
    Leave,
}

/// What the menu tells the cycle this frame.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    /// Whether the cursor is on this slot.
    pub on_slot: bool,
    pub pressed: Buttons,
    /// What the slot shows, which a cycle starts from.
    pub shown: Option<usize>,
}

/// What the hook does for the cycle this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Out {
    /// Presses the game mustn't see.
    pub swallow: Buttons,
    /// The actor to put first in the slot, by its table index.
    pub show: Option<usize>,
    /// The actor Link confirmed, to keep as his choice.
    pub chosen: Option<usize>,
    pub sound: Option<Sound>,
}

/// Off, or cycling with what the slot showed on entering and shows now.
/// All zeros is `Off`, as the game's memory starts. Each is a table index,
/// under 32 as a slot's held bits are, kept in a byte: every slot's state
/// lives in the page tail, which the third slot filled to the byte.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(u8)]
pub enum Cycle {
    #[default]
    Off,
    On {
        before: u8,
        now: u8,
    },
}

/// A table index as [`Cycle`] keeps it.
fn kept(i: usize) -> u8 {
    i as u8
}

impl Cycle {
    /// What the slot should show: the actor cycled to, else Link's
    /// `choice` while he holds it and his age can use it, else the game's
    /// own pick.
    pub fn showing(
        &self,
        slot: &MultiSlot,
        choice: Option<usize>,
        age: Age,
        held: impl Fn(usize) -> bool,
    ) -> Option<usize> {
        if let Self::On { now, .. } = *self {
            return Some(now.into());
        }
        choice
            .filter(|&i| slot.usable(i, age, &held))
            .or_else(|| slot.shown(age, held))
    }

    /// Moves on one frame of the menu.
    pub fn step(
        &mut self,
        frame: Frame,
        slot: &MultiSlot,
        age: Age,
        held: impl Fn(usize) -> bool,
    ) -> Out {
        let pressed = frame.pressed;
        let Self::On { before, now } = *self else {
            let enter = frame.on_slot && pressed.any(Buttons::A) && slot.count(age, &held) > 1;
            let Some(shown) = frame.shown.filter(|_| enter) else {
                return Out::default();
            };
            *self = Self::On {
                before: kept(shown),
                now: kept(shown),
            };
            return Out {
                swallow: Buttons::A,
                sound: Some(Sound::Enter),
                ..Out::default()
            };
        };
        if !frame.on_slot || pressed.any(Buttons::B) {
            *self = Self::Off;
            return Out {
                swallow: pressed & Buttons::B,
                show: Some(before.into()),
                sound: Some(Sound::Leave),
                ..Out::default()
            };
        }
        if pressed.any(Buttons::A) {
            *self = Self::Off;
            return Out {
                chosen: Some(now.into()),
                ..Out::default()
            };
        }
        let turn = pressed & (Buttons::LEFT | Buttons::RIGHT);
        if turn == Buttons::NONE {
            return Out::default();
        }
        let now = usize::from(now);
        let next = (slot.step(age, &held, now, turn.any(Buttons::RIGHT))).unwrap_or(now);
        *self = Self::On {
            before,
            now: kept(next),
        };
        Out {
            swallow: turn,
            show: Some(next),
            sound: Some(Sound::Step),
            ..Out::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::slots::tests::{FAKE, holding};

    const ADULT: Age = Age::Adult;

    fn on(pressed: Buttons) -> Frame {
        Frame {
            on_slot: true,
            pressed,
            shown: Some(1),
        }
    }

    fn run(cycle: &mut Cycle, frame: Frame, held: &[usize]) -> Out {
        cycle.step(frame, &FAKE, ADULT, holding(held))
    }

    #[test]
    fn a_enters_only_with_two_held_and_the_game_never_sees_it() {
        let mut cycle = Cycle::Off;
        assert_eq!(run(&mut cycle, on(Buttons::A), &[1]), Out::default());
        assert_eq!(cycle, Cycle::Off);
        let out = run(&mut cycle, on(Buttons::A), &[1, 2]);
        assert_eq!((out.swallow, out.sound), (Buttons::A, Some(Sound::Enter)));
        assert_eq!(cycle, Cycle::On { before: 1, now: 1 });
    }

    #[test]
    fn a_press_off_the_slot_does_nothing() {
        let mut cycle = Cycle::Off;
        let frame = Frame {
            on_slot: false,
            ..on(Buttons::A)
        };
        assert_eq!(run(&mut cycle, frame, &[1, 2]), Out::default());
    }

    #[test]
    fn right_steps_forward_and_is_swallowed() {
        let mut cycle = Cycle::On { before: 1, now: 1 };
        let out = run(&mut cycle, on(Buttons::D_RIGHT), &[0, 1, 2]);
        assert_eq!(out.show, Some(0));
        assert_eq!(out.swallow, Buttons::D_RIGHT);
        assert_eq!(out.sound, Some(Sound::Step));
        let out = run(&mut cycle, on(Buttons::STICK_LEFT), &[0, 1, 2]);
        assert_eq!(out.show, Some(1));
    }

    #[test]
    fn a_confirms_and_goes_on_to_the_game() {
        let mut cycle = Cycle::On { before: 1, now: 2 };
        let out = run(&mut cycle, on(Buttons::A), &[1, 2]);
        assert_eq!(out.chosen, Some(2));
        assert_eq!(out.swallow, Buttons::NONE);
        assert_eq!(cycle, Cycle::Off);
    }

    #[test]
    fn the_slot_shows_the_cycle_then_the_choice_then_the_game_s_pick() {
        let off = Cycle::Off;
        assert_eq!(
            off.showing(&FAKE, Some(2), ADULT, holding(&[1, 2])),
            Some(2)
        );
        let on = Cycle::On { before: 2, now: 0 };
        assert_eq!(on.showing(&FAKE, Some(2), ADULT, holding(&[0, 2])), Some(0));
        // Traded away, or the other age's: the game's pick.
        assert_eq!(off.showing(&FAKE, Some(2), ADULT, holding(&[1])), Some(1));
        assert_eq!(
            off.showing(&FAKE, Some(4), ADULT, holding(&[1, 4])),
            Some(1)
        );
        assert_eq!(off.showing(&FAKE, None, ADULT, holding(&[])), None);
    }

    #[test]
    fn b_or_leaving_the_slot_puts_back_what_was_shown() {
        let mut cycle = Cycle::On { before: 1, now: 2 };
        let out = run(&mut cycle, on(Buttons::B), &[1, 2]);
        assert_eq!((out.show, out.swallow), (Some(1), Buttons::B));
        assert_eq!(out.sound, Some(Sound::Leave));

        let mut cycle = Cycle::On { before: 1, now: 2 };
        let away = Frame {
            on_slot: false,
            ..on(Buttons::D_UP)
        };
        let out = run(&mut cycle, away, &[1, 2]);
        assert_eq!((out.show, out.swallow), (Some(1), Buttons::NONE));
        assert_eq!(cycle, Cycle::Off);
    }
}
