//! The dev panel by controller (the pop-out modes spec, phase 3). While a
//! left stick click has the dev panel up as an overlay, the app takes the
//! controller's buttons from the game, so Link stands still, and turns
//! what's held into presses the panel moves by.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;

use serde::Serialize;
use specta::Type;
use tauri::AppHandle;
use tauri_specta::Event as _;
use zootr_hook::ui::input::Buttons;

use zootr_live::dev::Dev;

use crate::dev_panel::dev_game;

/// How often the controller is read while the panel takes it: about 30
/// times a second, the watch's 10 being too slow for input.
const READ: Duration = Duration::from_millis(33);
/// How long until a game that couldn't be attached to is tried again: each
/// try loads the config and probes for it.
const RETRY: Duration = Duration::from_secs(1);
/// A held direction repeats after this many reads, then every so many,
/// as the Randomizer tab's page does.
const REPEAT_AFTER: u16 = 10;
const REPEAT_EVERY: u16 = 2;

/// The buttons the panel takes: all but the sticks' clicks (the left
/// one puts the panel down) and the right stick (the camera).
const TAKES: Buttons = Buttons(
    Buttons::A.0
        | Buttons::B.0
        | Buttons::X.0
        | Buttons::Y.0
        | Buttons::L.0
        | Buttons::R.0
        | Buttons::ZL.0
        | Buttons::ZR.0
        | Buttons::PLUS.0
        | Buttons::MINUS.0
        | Buttons::D_LEFT.0
        | Buttons::D_UP.0
        | Buttons::D_RIGHT.0
        | Buttons::D_DOWN.0
        | Buttons::STICK_LEFT.0
        | Buttons::STICK_UP.0
        | Buttons::STICK_RIGHT.0
        | Buttons::STICK_DOWN.0,
);

/// What the panel does with: A presses, B backs out, L and R step through
/// its sections, the rest move.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "lowercase")]
pub(crate) enum PadButton {
    A,
    B,
    L,
    R,
    Up,
    Down,
    Left,
    Right,
}

impl PadButton {
    /// Each, with the buttons that press it: a direction is the D-pad's or
    /// the stick's.
    const ALL: [(Self, Buttons); 8] = [
        (Self::A, Buttons::A),
        (Self::B, Buttons::B),
        (Self::L, Buttons::L),
        (Self::R, Buttons::R),
        (Self::Up, Buttons(Buttons::D_UP.0 | Buttons::STICK_UP.0)),
        (
            Self::Down,
            Buttons(Buttons::D_DOWN.0 | Buttons::STICK_DOWN.0),
        ),
        (Self::Left, Buttons::LEFT),
        (Self::Right, Buttons::RIGHT),
    ];

    fn repeats(self) -> bool {
        matches!(self, Self::Up | Self::Down | Self::Left | Self::Right)
    }
}

/// A button pressed on the controller while the dev panel takes it.
#[derive(Clone, Serialize, Type)]
pub(crate) struct PadPressed {
    button: PadButton,
}

impl tauri_specta::Event for PadPressed {
    const NAME: &'static str = "pad-pressed";
}

/// Presses from reads of what's held: each button as it goes down, and a
/// held direction again every so often.
#[derive(Default)]
struct Presses {
    held: Vec<PadButton>,
    /// Reads since what's held last changed.
    since: u16,
}

impl Presses {
    fn read(&mut self, held: Buttons) -> Vec<PadButton> {
        let now: Vec<_> = (PadButton::ALL.iter())
            .filter(|(_, b)| held.any(*b))
            .map(|&(p, _)| p)
            .collect();
        self.since = match now == self.held {
            true => self.since.saturating_add(1),
            false => 0,
        };
        let repeat =
            self.since >= REPEAT_AFTER && (self.since - REPEAT_AFTER).is_multiple_of(REPEAT_EVERY);
        let pressed = (now.iter())
            .filter(|p| !self.held.contains(p) || (repeat && p.repeats()))
            .copied()
            .collect();
        self.held = now;
        pressed
    }
}

/// Whether the panel takes the controller now, and whether a reader runs.
static DRIVING: AtomicBool = AtomicBool::new(false);
static READING: AtomicBool = AtomicBool::new(false);

/// Takes the controller for the dev panel while `on`, or gives it back.
pub(super) fn drive(app: &AppHandle, on: bool) {
    DRIVING.store(on, Relaxed);
    if on && !READING.swap(true, Relaxed) {
        let app = app.clone();
        std::thread::spawn(move || read(&app));
    }
}

/// Reads the controller until the panel lets it go, then gives the game
/// its buttons back.
fn read(app: &AppHandle) {
    let mut presses = Presses::default();
    let mut dev: Option<Arc<Dev>> = None;
    loop {
        if !DRIVING.load(Relaxed) {
            if let Some(dev) = dev.or_else(|| dev_game().ok())
                && let Err(e) = dev.take(0)
            {
                log::warn!("Couldn't give the game its buttons back: {e:#}");
            }
            READING.store(false, Relaxed);
            // Driving again meanwhile, with no reader: this one goes on.
            if !DRIVING.load(Relaxed) || READING.swap(true, Relaxed) {
                return;
            }
            dev = None;
            continue;
        }
        let attached = dev.clone().map_or_else(dev_game, Ok);
        let wait = if attached.is_ok() { READ } else { RETRY };
        let read = attached.and_then(|d| Ok((d.take(TAKES.0)?, d.held()?, d)));
        match read {
            Ok((true, held, d)) => {
                dev = Some(d);
                for button in presses.read(Buttons(held)) {
                    if let Err(e) = (PadPressed { button }).emit_to(app, super::DEV) {
                        log::warn!("Couldn't tell the dev panel {button:?} was pressed: {e}");
                    }
                }
            }
            // The Randomizer tab's page holds the controller.
            Ok((false, _, d)) => {
                dev = Some(d);
                presses = Presses::default();
            }
            Err(e) => {
                dev = None;
                log::debug!("The controller can't be read: {e:#}");
            }
        }
        std::thread::sleep(wait);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_presses_once_as_it_goes_down() {
        let mut p = Presses::default();
        assert_eq!(p.read(Buttons::A), [PadButton::A]);
        assert_eq!(p.read(Buttons::A), []);
        assert_eq!(p.read(Buttons::A | Buttons::D_UP), [PadButton::Up]);
        assert_eq!(p.read(Buttons::NONE), []);
        assert_eq!(p.read(Buttons::STICK_UP), [PadButton::Up]);
    }

    #[test]
    fn a_held_direction_repeats_and_a_held_button_does_not() {
        let mut p = Presses::default();
        let mut downs = 0;
        let mut a = 0;
        for _ in 0..=REPEAT_AFTER + 4 {
            let got = p.read(Buttons::D_DOWN | Buttons::A);
            downs += got.iter().filter(|&&b| b == PadButton::Down).count();
            a += got.iter().filter(|&&b| b == PadButton::A).count();
        }
        // Down as it went down, then at REPEAT_AFTER and every 2 after.
        assert_eq!((downs, a), (4, 1));
    }
}
