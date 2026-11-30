//! Return to Start's press: Y on the System page closes the pause menu,
//! then asks Link's update to start the warp once it's shut. Pure, so it
//! tests on the host. See `game/start.rs`.

use super::Buttons;
use super::songs::FRESH_MS;

/// The press that asks, and the one that closes the menu for it.
pub const ASK: Buttons = Buttons::Y;
pub const CLOSE: Buttons = Buttons::B;
/// How long the close is held, and how long the menu may take to shut
/// before the hook gives up.
pub const HOLD_MS: u64 = 100;
pub const SHUT_MS: u64 = 1000;
/// How long Link's update keeps asking while the game is busy (the menu's
/// fade, a map load), before it drops the warp.
pub const ASK_MS: u64 = 3000;

/// Idle, closing the menu since `since`, or asked at `since`, for Link's
/// update to serve. All zeros is `Idle`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C, u8)]
pub enum Return {
    #[default]
    Idle,
    Closing {
        since: u64,
    },
    Asked {
        since: u64,
    },
}

/// What the hook does for the warp this controller read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Out {
    pub swallow: Buttons,
    pub press: Buttons,
}

impl Return {
    /// Moves on one controller read: this read's `pressed` buttons, when
    /// the System page's update last ran (`page_ms`, 0 never) and the clock.
    #[inline(never)]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".far2"))]
    pub fn step(&mut self, pressed: Buttons, page_ms: u64, ms: u64) -> Out {
        let up = page_ms != 0 && ms.saturating_sub(page_ms) <= FRESH_MS;
        match *self {
            Self::Idle if up && pressed.any(ASK) => {
                *self = Self::Closing { since: ms };
                Out {
                    swallow: ASK,
                    ..Out::default()
                }
            }
            Self::Closing { since } => {
                let held = ms.saturating_sub(since);
                if !up {
                    *self = Self::Asked { since: ms };
                } else if held > SHUT_MS {
                    *self = Self::Idle;
                }
                let press = if held < HOLD_MS { CLOSE } else { Buttons::NONE };
                Out {
                    swallow: ASK,
                    press,
                }
            }
            _ => Out::default(),
        }
    }

    /// Whether Link's update should ask for the warp now, at `ms`. A warp
    /// asked too long ago is dropped.
    pub fn asked(&mut self, ms: u64) -> bool {
        match *self {
            Self::Asked { since } if ms.saturating_sub(since) <= ASK_MS => true,
            Self::Asked { .. } => {
                *self = Self::Idle;
                false
            }
            _ => false,
        }
    }

    /// The warp was asked for, or refused for good: back to idle.
    pub fn done(&mut self) {
        if matches!(self, Self::Asked { .. }) {
            *self = Self::Idle;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: u64 = 1000;

    #[test]
    fn y_on_the_system_page_closes_the_menu_then_asks() {
        let mut r = Return::default();
        let out = r.step(ASK, PAGE, PAGE + 10);
        assert_eq!(out.swallow, ASK);
        assert_eq!(r.step(Buttons::NONE, PAGE + 20, PAGE + 20).press, CLOSE);
        assert!(!r.asked(PAGE + 20));
        let late = PAGE + 20 + HOLD_MS;
        assert_eq!(r.step(Buttons::NONE, PAGE + 20, late).press, Buttons::NONE);
        let shut = PAGE + 20 + FRESH_MS + 1;
        r.step(Buttons::NONE, PAGE + 20, shut);
        assert!(r.asked(shut));
        r.done();
        assert_eq!(r, Return::Idle);
    }

    #[test]
    fn y_elsewhere_does_nothing() {
        let mut r = Return::default();
        assert_eq!(r.step(ASK, 0, PAGE), Out::default());
        assert_eq!(r.step(ASK, PAGE, PAGE + FRESH_MS + 1), Out::default());
        assert_eq!(r, Return::Idle);
    }

    #[test]
    fn a_menu_that_never_shuts_gives_up() {
        let mut r = Return::default();
        r.step(ASK, PAGE, PAGE);
        let later = PAGE + SHUT_MS + 1;
        r.step(Buttons::NONE, later, later);
        assert_eq!(r, Return::Idle);
    }

    #[test]
    fn a_warp_the_game_never_takes_is_dropped() {
        let mut r = Return::Asked { since: PAGE };
        assert!(r.asked(PAGE + ASK_MS));
        assert!(!r.asked(PAGE + ASK_MS + 1));
        assert_eq!(r, Return::Idle);
    }
}
