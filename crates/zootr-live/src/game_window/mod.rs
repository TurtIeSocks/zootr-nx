//! Where the running game's window sits on screen, for the app's windows
//! that dock beside it or lie on it. The game is found by its process, and
//! its window through the system's window list: the Mac's, Windows' or, on
//! Linux, X11's. Elsewhere it's [`Unsupported`](crate::live::Unsupported).

use anyhow::Result;
use serde::{Deserialize, Serialize};
use zootr_services::config::Target;

#[cfg(target_os = "linux")]
mod gamescope;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
pub use gamescope::overlay_display;
#[cfg(target_os = "linux")]
use linux as imp;
#[cfg(target_os = "linux")]
pub use linux::{belong, focus};
#[cfg(target_os = "macos")]
use mac as imp;
#[cfg(windows)]
use windows as imp;
#[cfg(windows)]
pub use windows::{focus, focused, over};

/// A window's frame in the desktop's coordinates: from the top left of the
/// main screen, in points on the Mac (what the app's windows are placed in,
/// as logical pixels), and in the display's own pixels elsewhere
/// ([`Frame::shrunk`] makes them logical).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Why the window of `target`'s game can't be found here, or none when it
/// can, or could once the game runs.
pub fn refused(target: Option<&Target>) -> Option<String> {
    imp::refused(target)
}

/// The processes of `target`'s running game: what [`main_window`] takes.
/// Slower than the window read, so a watcher reads it now and then.
pub fn pids(target: &Target) -> Result<Vec<i32>> {
    imp::pids(target)
}

/// Whether the game of `pids` was started by the harness, for an agent's
/// run: the app leaves such a game alone.
pub fn harnessed(pids: &[i32]) -> bool {
    let (name, value) = zootr_services::config::HARNESS;
    crate::live::started_with(pids, &format!("{name}={value}")).unwrap_or(false)
}

/// The main window of `target`'s running game, or None while it isn't
/// running or has no window yet.
pub fn frame(target: &Target) -> Result<Option<Frame>> {
    Ok(main_window(&pids(target)?)?.map(|w| w.frame))
}

/// A window of the game's.
#[derive(Clone, Copy, Debug)]
pub struct Window {
    /// The system's number for it: what `screencapture -l` takes, its X11
    /// id, or its handle on Windows, which is no wider than this.
    pub id: u32,
    /// With its title bar on the Mac, and without it elsewhere, where it's
    /// the game's picture.
    pub frame: Frame,
}

/// The game's largest normal window owned by one of `pids`, if any.
pub fn main_window(pids: &[i32]) -> Result<Option<Window>> {
    Ok(on_screen(pids)?.map(|s| s.game))
}

/// The game's window, and what's in front of it.
#[derive(Clone, Debug)]
pub struct OnScreen {
    pub game: Window,
    /// The game's window with its title bar and borders: what stands beside
    /// it stands clear of these.
    pub outer: Frame,
    /// Normal windows in front of the game that overlap it: what covers
    /// its picture. Other apps' windows, and the game's own title strip
    /// while fullscreen shows it. Floating windows (the app's overlays
    /// among them) aren't counted.
    pub above: Vec<Frame>,
}

/// The game's window owned by one of `pids` ([`main_window`]), and the
/// windows in front of it, if it has one.
pub fn on_screen(pids: &[i32]) -> Result<Option<OnScreen>> {
    imp::on_screen(pids)
}

impl Frame {
    /// Whether the two share any area.
    pub fn overlaps(&self, other: &Frame) -> bool {
        self.x < other.x + other.width
            && other.x < self.x + self.width
            && self.y < other.y + other.height
            && other.y < self.y + self.height
    }

    /// Whether the point is on it.
    pub fn contains(&self, x: f64, y: f64) -> bool {
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }

    pub fn middle(&self) -> (f64, f64) {
        (self.x + self.width / 2.0, self.y + self.height / 2.0)
    }

    /// This frame in logical pixels, on a display that draws each as
    /// `scale` of its own.
    pub fn shrunk(&self, scale: f64) -> Frame {
        Frame {
            x: self.x / scale,
            y: self.y / scale,
            width: self.width / scale,
            height: self.height / scale,
        }
    }

    fn area(&self) -> f64 {
        self.width * self.height
    }
}

/// A normal-layer window on screen, as the system lists them.
#[cfg(any(target_os = "macos", windows, test))]
#[derive(Clone, Copy)]
struct Listed {
    pid: i32,
    window: Window,
    /// The window with its title bar and borders ([`OnScreen::outer`]).
    outer: Frame,
}

/// The game's window among `listed` (front to back): the largest of `pids`'
/// windows, since in fullscreen the game also has a title strip as tall as
/// the menu bar, in front of the picture. Then what's in front of it,
/// the strip too once it slides down over the picture: hidden, it waits
/// above the screen, see-through.
#[cfg(any(target_os = "macos", windows, test))]
fn find(listed: Vec<Listed>, pids: &[i32]) -> Option<OnScreen> {
    let (at, game) = listed
        .iter()
        .enumerate()
        .filter(|(_, l)| pids.contains(&l.pid))
        .max_by(|(_, a), (_, b)| (a.window.frame.area()).total_cmp(&b.window.frame.area()))
        .map(|(at, l)| (at, *l))?;
    let above = listed[..at]
        .iter()
        .filter(|l| l.outer.overlaps(&game.window.frame))
        .map(|l| l.outer)
        .collect();
    Some(OnScreen {
        game: game.window,
        outer: game.outer,
        above,
    })
}

/// Process `first` and every one started from it, each found by its
/// parent's `children`: a launcher may listen for the game it runs.
#[cfg(any(target_os = "linux", windows))]
fn family(first: Option<u32>, children: impl Fn(u32) -> Vec<u32>) -> Vec<i32> {
    let mut pids: Vec<u32> = first.into_iter().collect();
    let mut next = 0;
    while let Some(&pid) = pids.get(next) {
        pids.extend(children(pid));
        next += 1;
    }
    (pids.into_iter())
        .filter_map(|pid| i32::try_from(pid).ok())
        .collect()
}

/// Why `target`'s game can't be found by its bridge: it has none.
#[cfg(any(target_os = "linux", windows))]
fn unbridged(target: &Target) -> Option<String> {
    let none = target.bridge.is_none();
    none.then(|| {
        format!(
            "{} has no bridge, so its window can't be found",
            target.name
        )
    })
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
mod imp {
    use anyhow::Result;
    use zootr_services::config::Target;

    use crate::live::Unsupported;

    pub fn refused(_: Option<&Target>) -> Option<String> {
        Some("The game's window can't be found on this system yet".into())
    }

    pub fn pids(_: &Target) -> Result<Vec<i32>> {
        Err(Unsupported.into())
    }

    pub fn on_screen(_: &[i32]) -> Result<Option<super::OnScreen>> {
        Err(Unsupported.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_in_pixels_is_half_as_big_at_twice_the_scale() {
        let frame = |x, y, width, height| Frame {
            x,
            y,
            width,
            height,
        };
        let pixels = frame(640.0, 438.0, 2560.0, 1440.0);
        assert_eq!(pixels.shrunk(2.0), frame(320.0, 219.0, 1280.0, 720.0));
        assert_eq!(pixels.shrunk(1.0), pixels);
    }

    /// A window with no title bar or borders.
    fn listed(pid: i32, window: Window) -> Listed {
        Listed {
            pid,
            window,
            outer: window.frame,
        }
    }

    #[test]
    fn the_picture_is_the_largest_window_and_its_strip_covers_it_once_shown() {
        // As a fullscreen game lists them, its strip above the screen.
        let window = |id, y, height| Window {
            id,
            frame: Frame {
                x: 0.0,
                y,
                width: 3440.0,
                height,
            },
        };
        let game = |window| listed(7, window);
        let hidden = game(window(1, -32.0, 32.0));
        let picture = game(window(2, 0.0, 1440.0));
        let found = find(vec![hidden, picture], &[7]).unwrap();
        assert_eq!(found.game.id, 2);
        assert!(found.above.is_empty(), "the hidden strip covers nothing");
        let shown = game(window(1, 0.0, 32.0));
        let found = find(vec![shown, picture], &[7]).unwrap();
        assert_eq!((found.game.id, found.above), (2, vec![shown.window.frame]));
        assert!(find(vec![], &[7]).is_none());
    }

    #[test]
    fn what_covers_the_game_is_what_overlaps_it_in_front() {
        let at = |id, x, y| Window {
            id,
            frame: Frame {
                x,
                y,
                width: 400.0,
                height: 300.0,
            },
        };
        let game = Window {
            id: 1,
            frame: Frame {
                x: 0.0,
                y: 0.0,
                width: 1280.0,
                height: 720.0,
            },
        };
        let windows = vec![
            listed(3, at(10, 1000.0, 600.0)),
            listed(3, at(11, 2000.0, 0.0)),
            listed(7, game),
            listed(4, at(12, 100.0, 100.0)),
        ];
        let found = find(windows, &[7]).unwrap();
        // Off to the side, or behind it, doesn't count.
        assert_eq!(found.above, vec![at(10, 1000.0, 600.0).frame]);
        assert_eq!(found.outer, game.frame);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn no_process_has_no_window() {
        assert!(main_window(&[]).unwrap().is_none());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn this_test_has_no_window_either() {
        // A test runner owns no on-screen window, so its pid finds none,
        // and the list read itself works.
        let me = std::process::id() as i32;
        assert!(main_window(&[me]).unwrap().is_none());
    }
}
