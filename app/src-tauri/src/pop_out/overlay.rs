//! Overlays: pop outs on the game's picture, each kept as a part of the
//! game's window so it follows the game as it moves and scales with it,
//! maybe stuck to the picture's edges, and shown always, or by the left
//! stick's click (toggled or held), as the hook counts it.

use serde::{Deserialize, Serialize};
use specta::Type;
use zootr_live::dev::Stick;
use zootr_live::game_window::Frame;

/// How near an edge of the game's picture, in points, an overlay let go
/// sticks to it.
const SNAP: f64 = 24.0;
/// A windowed game's title bar, above its picture. Only the Mac counts it
/// in the window's frame.
const TITLE_BAR: f64 = if cfg!(target_os = "macos") { 28.0 } else { 0.0 };

/// Where an overlay sits, as fractions of the game's window: 0 is its left
/// or top edge, 1 its right or bottom. Stuck to the picture's left or
/// right edge alone, it's the picture's full height; stuck to a corner, or
/// to the top or bottom alone, it keeps its size.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize, Type)]
pub(crate) struct OnGame {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// The picture's left (start) or right (end) edge it's stuck to.
    #[serde(default)]
    pub snap_x: Option<Edge>,
    /// The picture's top (start) or bottom (end) edge it's stuck to.
    #[serde(default)]
    pub snap_y: Option<Edge>,
}

/// One end of the game's picture, across or down.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize, Type)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Edge {
    Start,
    End,
}

impl Edge {
    /// Where something `size` long starts, flush with this end of `from`
    /// to `from + len`.
    fn at(self, from: f64, len: f64, size: f64) -> f64 {
        match self {
            Edge::Start => from,
            Edge::End => from + len - size,
        }
    }

    /// The end of `from` to `from + len` that `at` to `at + size` lies
    /// against, if either.
    fn near(from: f64, len: f64, at: f64, size: f64) -> Option<Self> {
        let close = |a: f64, b: f64| (a - b).abs() <= SNAP;
        if close(at, from) {
            Some(Edge::Start)
        } else if close(at + size, from + len) {
            Some(Edge::End)
        } else {
            None
        }
    }
}

/// The game's picture in its window `game`: below the title bar, unless
/// it's `fullscreen`.
pub fn picture(game: &Frame, fullscreen: bool) -> Frame {
    if fullscreen {
        return *game;
    }
    let bar = TITLE_BAR.min(game.height);
    Frame {
        y: game.y + bar,
        height: game.height - bar,
        ..*game
    }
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
    /// It shows only in play: hidden in menus, loads, events and the title.
    pub in_play: bool,
    /// It takes clicks; otherwise they reach the game through it.
    pub clicks: bool,
    /// It sizes itself to what it draws, so only its spot is the game's.
    pub fits: bool,
}

impl OnGame {
    /// The frame this part of `game` is, stuck to its `picture`'s edges as
    /// it says. One that sizes itself is given its `own` size, no bigger
    /// than the picture, instead of its part of the game's, and moved back
    /// onto the picture where that hangs off it.
    pub fn frame_in(self, game: &Frame, picture: &Frame, own: Option<(f64, f64)>) -> Frame {
        let (width, height) = match own {
            Some((width, height)) => (width.min(picture.width), height.min(picture.height)),
            None => (self.width * game.width, self.height * game.height),
        };
        let mut at = Frame {
            x: game.x + self.x * game.width,
            y: game.y + self.y * game.height,
            width,
            height,
        };
        if own.is_some() {
            at.x = at.x.min(picture.x + picture.width - width).max(picture.x);
            at.y = at.y.min(picture.y + picture.height - height).max(picture.y);
        }
        if let Some(side) = self.snap_x {
            at.x = side.at(picture.x, picture.width, at.width);
        }
        match self.snap_y {
            Some(side) => at.y = side.at(picture.y, picture.height, at.height),
            None if self.snap_x.is_some() => {
                at.y = picture.y;
                if own.is_none() {
                    at.height = picture.height;
                }
            }
            None => {}
        }
        at
    }

    /// `window` as a part of `game`, moved onto it where it hangs off it,
    /// and stuck to the edges of the `picture` it lies against. One that
    /// spans the picture's height sticks to its side alone, so it keeps
    /// spanning it.
    pub fn of_window(window: &Frame, game: &Frame, picture: &Frame) -> Self {
        let width = (window.width / game.width).min(1.0);
        let height = (window.height / game.height).min(1.0);
        let snap_x = Edge::near(picture.x, picture.width, window.x, window.width);
        let spans = (window.height - picture.height).abs() <= SNAP;
        let snap_y = Edge::near(picture.y, picture.height, window.y, window.height)
            .filter(|_| !(spans && snap_x.is_some()));
        Self {
            x: ((window.x - game.x) / game.width).clamp(0.0, 1.0 - width),
            y: ((window.y - game.y) / game.height).clamp(0.0, 1.0 - height),
            width,
            height,
            snap_x,
            snap_y,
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
    /// Brought up by a click, not just up from the start: the dev panel
    /// takes the controller only then, so a game starting with it up
    /// still plays.
    pub opened: bool,
    pub held: bool,
}

impl Default for Toggle {
    /// Toggled overlays start up, so a pop out opened as one shows.
    fn default() -> Self {
        Self {
            clicks: None,
            up: true,
            opened: false,
            held: false,
        }
    }
}

impl Toggle {
    /// Takes in a read of the stick: each click since the last flips them.
    /// A count below the last is a new game's, which counts from 0 again:
    /// no click, only where counting starts.
    pub fn read(&mut self, stick: Stick) {
        if let Some(was) = self.clicks
            && stick.clicks >= was
        {
            let new = stick.clicks - was;
            if new % 2 == 1 {
                self.up = !self.up;
                self.opened = self.up;
            }
        }
        self.clicks = Some(stick.clicks);
        self.held = stick.held;
    }

    /// Puts toggled overlays down, as a click would.
    pub fn close(&mut self) {
        self.up = false;
        self.opened = false;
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

    /// A spot in the middle of the game, stuck to nothing.
    const MIDDLE: OnGame = OnGame {
        x: 0.25,
        y: 0.25,
        width: 0.25,
        height: 0.5,
        snap_x: None,
        snap_y: None,
    };

    #[test]
    fn a_part_of_the_game_follows_it_and_scales_with_it() {
        let at = MIDDLE.frame_in(&GAME, &GAME, None);
        assert_eq!(
            (at.x, at.y, at.width, at.height),
            (420.0, 230.0, 320.0, 360.0)
        );
        let bigger = Frame {
            width: 2560.0,
            height: 1440.0,
            ..GAME
        };
        assert_eq!(MIDDLE.frame_in(&bigger, &bigger, None).width, 640.0);
        assert_eq!(OnGame::of_window(&at, &GAME, &GAME), MIDDLE);
    }

    #[test]
    fn let_go_by_an_edge_it_sticks_and_a_side_spans_the_picture() {
        let shown = picture(&GAME, false);
        let (top, tall) = (GAME.y + TITLE_BAR, GAME.height - TITLE_BAR);
        assert_eq!((shown.y, shown.height), (top, tall));
        assert_eq!(picture(&GAME, true), GAME);
        // Near the left edge: stuck there, the picture's full height.
        let left = Frame {
            x: GAME.x + 10.0,
            y: 300.0,
            width: 300.0,
            height: 200.0,
        };
        let on = OnGame::of_window(&left, &GAME, &shown);
        assert_eq!((on.snap_x, on.snap_y), (Some(Edge::Start), None));
        let at = on.frame_in(&GAME, &shown, None);
        assert_eq!((at.x, at.y, at.height), (GAME.x, top, tall));
        // Fullscreen, the same spot spans the whole window.
        assert_eq!(on.frame_in(&GAME, &GAME, None).height, GAME.height);
        // Once it spans the height, it stays stuck to the side alone.
        assert_eq!(OnGame::of_window(&at, &GAME, &shown).snap_y, None);
        // In the bottom right corner: flush both ways, its size kept.
        let corner = Frame {
            x: 1050.0,
            y: 510.0,
            width: 320.0,
            height: 250.0,
        };
        let on = OnGame::of_window(&corner, &GAME, &shown);
        assert_eq!((on.snap_x, on.snap_y), (Some(Edge::End), Some(Edge::End)));
        let at = on.frame_in(&GAME, &shown, None);
        assert_eq!((at.x + at.width, at.y + at.height), (1380.0, 770.0));
        assert_eq!(at.width, 320.0);
        // Away from every edge: stuck to none.
        let free = OnGame::of_window(&MIDDLE.frame_in(&GAME, &shown, None), &GAME, &shown);
        assert_eq!((free.snap_x, free.snap_y), (None, None));
    }

    #[test]
    fn a_window_off_the_game_comes_onto_it() {
        let off = Frame {
            x: 1500.0,
            y: -20.0,
            width: 320.0,
            height: 180.0,
        };
        let on = OnGame::of_window(&off, &GAME, &GAME);
        assert_eq!((on.x, on.y), (0.75, 0.0));
        let huge = Frame {
            width: 4000.0,
            ..off
        };
        assert_eq!(
            (
                OnGame::of_window(&huge, &GAME, &GAME).x,
                OnGame::of_window(&huge, &GAME, &GAME).width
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
        assert!(!t.opened, "up from the start isn't opened");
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
        assert!(t.up && t.opened, "a click brought it up");
        t.close();
        assert!(!t.up && !t.opened);
    }

    #[test]
    fn a_new_games_count_from_zero_is_no_click() {
        let stick = |clicks| Stick {
            clicks,
            held: false,
        };
        let mut t = Toggle::default();
        t.read(stick(4));
        t.read(stick(5));
        assert!(!t.up, "a click put it down");
        // The game restarts: its hook counts from 0, below the last 5, an
        // odd gap that read as a click.
        t.read(stick(0));
        assert!(!t.up && !t.opened, "a restart brought it up");
        t.read(stick(1));
        assert!(t.up && t.opened, "the new game's click counts");
    }

    #[test]
    fn arranging_shows_every_overlay() {
        let t = Toggle {
            clicks: None,
            up: false,
            opened: false,
            held: false,
        };
        assert!(!t.shows(Show::Toggle, false) && !t.shows(Show::Held, false));
        assert!(t.shows(Show::Always, false));
        assert!(t.shows(Show::Held, true));
    }

    #[test]
    fn one_that_sizes_itself_keeps_its_size_on_a_smaller_screen() {
        // 480 wide on the right of a 2560 screen, then of the Deck's.
        let deck = Frame {
            x: 0.0,
            y: 0.0,
            width: 1280.0,
            height: 800.0,
        };
        let free = OnGame {
            x: 0.75,
            y: 0.7,
            width: 0.1875,
            ..MIDDLE
        };
        let at = free.frame_in(&deck, &deck, Some((480.0, 300.0)));
        assert_eq!(
            (at.x, at.y, at.width, at.height),
            (800.0, 500.0, 480.0, 300.0)
        );
        let stuck = OnGame {
            snap_x: Some(Edge::End),
            ..free
        };
        let at = stuck.frame_in(&deck, &deck, Some((480.0, 300.0)));
        assert_eq!((at.x, at.y, at.height), (800.0, 0.0, 300.0));
        let tall = free.frame_in(&deck, &deck, Some((480.0, 2128.0)));
        assert_eq!((tall.y, tall.height), (0.0, 800.0));
    }
}
