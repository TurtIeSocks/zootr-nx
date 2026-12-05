//! Overlays: pop outs on the game's picture, each kept as a part of the
//! game's window so it follows the game as it moves and scales with it,
//! and shown always, or by the left stick's click (toggled or held), as
//! the hook counts it.

use serde::{Deserialize, Serialize};
use specta::Type;
use zootr_live::dev::Stick;
use zootr_live::game_window::Frame;

/// Where an overlay sits, as fractions of the game's window: 0 is its left
/// or top edge, 1 its right or bottom.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize, Type)]
pub(crate) struct OnGame {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// When an overlay shows.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Type)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Show {
    Always,
    /// Each left stick click shows or hides it.
    Toggle,
    /// While the left stick's click is held.
    Held,
}

/// An overlay's part of a pop out's shape.
#[derive(Clone, Copy, Debug, Deserialize, Type)]
pub(crate) struct OverlayShape {
    /// Where it sits, or none to take where the window is now.
    pub on: Option<OnGame>,
    pub show: Show,
    /// It takes clicks; otherwise they reach the game through it.
    pub clicks: bool,
    /// It sizes itself to what it draws, so only its spot is the game's.
    pub fits: bool,
}

impl OnGame {
    /// The frame this part of `game` is.
    pub fn of(self, game: &Frame) -> Frame {
        Frame {
            x: game.x + self.x * game.width,
            y: game.y + self.y * game.height,
            width: self.width * game.width,
            height: self.height * game.height,
        }
    }

    /// `window` as a part of `game`, moved onto it where it hangs off it.
    pub fn from(window: &Frame, game: &Frame) -> Self {
        let width = (window.width / game.width).min(1.0);
        let height = (window.height / game.height).min(1.0);
        Self {
            x: ((window.x - game.x) / game.width).clamp(0.0, 1.0 - width),
            y: ((window.y - game.y) / game.height).clamp(0.0, 1.0 - height),
            width,
            height,
        }
    }
}

/// The left stick, as the overlays see it: whether toggled ones are up, and
/// whether it's held now.
#[derive(Debug)]
pub(crate) struct Toggle {
    /// The clicks as last read, none before the first read.
    clicks: Option<u32>,
    pub up: bool,
    pub held: bool,
}

impl Default for Toggle {
    /// Toggled overlays start up, so a pop out opened as one shows.
    fn default() -> Self {
        Self {
            clicks: None,
            up: true,
            held: false,
        }
    }
}

impl Toggle {
    /// Takes in a read of the stick: each click since the last flips them.
    pub fn read(&mut self, stick: Stick) {
        if let Some(was) = self.clicks {
            let new = stick.clicks.wrapping_sub(was);
            self.up ^= new % 2 == 1;
        }
        self.clicks = Some(stick.clicks);
        self.held = stick.held;
    }

    /// Whether an overlay shown `show` is up, while arranging or not.
    pub fn shows(&self, show: Show, arranging: bool) -> bool {
        arranging
            || match show {
                Show::Always => true,
                Show::Toggle => self.up,
                Show::Held => self.held,
            }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAME: Frame = Frame {
        x: 100.0,
        y: 50.0,
        width: 1280.0,
        height: 720.0,
    };

    #[test]
    fn a_part_of_the_game_follows_it_and_scales_with_it() {
        let on = OnGame {
            x: 0.75,
            y: 0.5,
            width: 0.25,
            height: 0.5,
        };
        let at = on.of(&GAME);
        assert_eq!(
            (at.x, at.y, at.width, at.height),
            (1060.0, 410.0, 320.0, 360.0)
        );
        let bigger = Frame {
            width: 2560.0,
            height: 1440.0,
            ..GAME
        };
        assert_eq!(on.of(&bigger).width, 640.0);
        assert_eq!(OnGame::from(&at, &GAME), on);
    }

    #[test]
    fn a_window_off_the_game_comes_onto_it() {
        let off = Frame {
            x: 1500.0,
            y: -20.0,
            width: 320.0,
            height: 180.0,
        };
        let on = OnGame::from(&off, &GAME);
        assert_eq!((on.x, on.y), (0.75, 0.0));
        let huge = Frame {
            width: 4000.0,
            ..off
        };
        assert_eq!(
            (
                OnGame::from(&huge, &GAME).x,
                OnGame::from(&huge, &GAME).width
            ),
            (0.0, 1.0)
        );
    }

    #[test]
    fn each_click_flips_toggled_overlays_from_up() {
        let mut t = Toggle::default();
        t.read(Stick {
            clicks: 7,
            held: false,
        });
        assert!(t.up, "the first read is where counting starts");
        t.read(Stick {
            clicks: 8,
            held: true,
        });
        assert!(!t.up && t.held);
        // Two clicks between reads leave it as it was.
        t.read(Stick {
            clicks: 10,
            held: false,
        });
        assert!(!t.up);
        t.read(Stick {
            clicks: 11,
            held: false,
        });
        assert!(t.up);
    }

    #[test]
    fn arranging_shows_every_overlay() {
        let t = Toggle {
            clicks: None,
            up: false,
            held: false,
        };
        assert!(!t.shows(Show::Toggle, false) && !t.shows(Show::Held, false));
        assert!(t.shows(Show::Always, false));
        assert!(t.shows(Show::Held, true));
    }
}
