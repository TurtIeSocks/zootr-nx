//! Where the running game's window sits on screen, for the app's windows
//! that dock beside it. The game is found by its process, as the live reads
//! find it ([`crate::live::pids`]), and its window through the system's
//! window list. Only the Mac has one yet: elsewhere it's
//! [`Unsupported`](crate::live::Unsupported).

use std::path::Path;

use anyhow::Result;
use serde::{Deserialize, Serialize};

/// A window's frame in the desktop's coordinates: from the top left of the
/// main screen, in points on the Mac (what the app's windows are placed in,
/// as logical pixels).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Why the game's window can't be found on this system, or none when it
/// can.
pub const REFUSED: Option<&str> = if cfg!(target_os = "macos") {
    None
} else {
    Some("Docking finds the game's window on the Mac only, so far")
};

/// The running game's processes, started from `app`: what
/// [`main_window`] takes. Slower than the window read, so a watcher reads
/// it now and then.
pub fn pids(app: &Path) -> Result<Vec<i32>> {
    crate::live::pids(app)
}

/// Whether the game of `pids` was started by the harness, for an agent's
/// run: the app leaves such a game alone.
pub fn harnessed(pids: &[i32]) -> bool {
    let (name, value) = zootr_services::config::HARNESS;
    crate::live::started_with(pids, &format!("{name}={value}")).unwrap_or(false)
}

/// The running game's main window started from `app`, or None while the
/// game isn't running or has no window yet.
pub fn frame(app: &Path) -> Result<Option<Frame>> {
    Ok(main_window(&pids(app)?)?.map(|w| w.frame))
}

/// A window of the game's.
#[derive(Clone, Copy, Debug)]
pub struct Window {
    /// The system's number for it: what `screencapture -l` takes.
    pub id: u32,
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
}

/// A normal-layer window on screen, as the system lists them.
#[cfg(any(target_os = "macos", test))]
#[derive(Clone, Copy)]
struct Listed {
    pid: i32,
    window: Window,
}

/// The game's window among `listed` (front to back): the largest of `pids`'
/// windows, since in fullscreen the game also has a title strip as tall as
/// the menu bar, in front of the picture. Then what's in front of it,
/// the strip too once it slides down over the picture: hidden, it waits
/// above the screen, see-through.
#[cfg(any(target_os = "macos", test))]
fn find(listed: Vec<Listed>, pids: &[i32]) -> Option<OnScreen> {
    let area = |w: &Window| w.frame.width * w.frame.height;
    let (at, game) = listed
        .iter()
        .enumerate()
        .filter(|(_, l)| pids.contains(&l.pid))
        .max_by(|(_, a), (_, b)| area(&a.window).total_cmp(&area(&b.window)))
        .map(|(at, l)| (at, l.window))?;
    let above = listed[..at]
        .iter()
        .filter(|l| l.window.frame.overlaps(&game.frame))
        .map(|l| l.window.frame)
        .collect();
    Some(OnScreen { game, above })
}

#[cfg(target_os = "macos")]
mod imp {
    use anyhow::Result;
    use objc2_core_foundation::{
        CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGRect,
    };
    use objc2_core_graphics::{
        CGRectMakeWithDictionaryRepresentation, CGWindowListCopyWindowInfo, CGWindowListOption,
        kCGNullWindowID, kCGWindowAlpha, kCGWindowBounds, kCGWindowLayer, kCGWindowNumber,
        kCGWindowOwnerPID,
    };

    use super::{Frame, Listed, OnScreen, Window};

    type Info = CFDictionary<CFString, CFType>;

    /// The normal-layer windows that can be seen, front to back, and
    /// among them the game's ([`super::find`]).
    pub fn on_screen(pids: &[i32]) -> Result<Option<OnScreen>> {
        if pids.is_empty() {
            return Ok(None);
        }
        let option =
            CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
        let Some(list) = CGWindowListCopyWindowInfo(option, kCGNullWindowID) else {
            return Ok(None);
        };
        // SAFETY: the window list is an array of dictionaries keyed by
        // strings, as `CGWindowListCopyWindowInfo` documents.
        let list = unsafe { CFRetained::cast_unchecked::<CFArray<Info>>(list) };
        let listed = (0..list.len())
            .filter_map(|i| list.get(i))
            .filter(|w| {
                number(w, unsafe { kCGWindowLayer }) == Some(0) && alpha(w).is_none_or(|a| a > 0.0)
            })
            .filter_map(|w| {
                Some(Listed {
                    pid: number(&w, unsafe { kCGWindowOwnerPID })?,
                    window: Window {
                        id: u32::try_from(number(&w, unsafe { kCGWindowNumber })?).ok()?,
                        frame: bounds(&w)?,
                    },
                })
            })
            .collect();
        Ok(super::find(listed, pids))
    }

    fn number(info: &Info, key: &CFString) -> Option<i32> {
        info.get(key)?.downcast_ref::<CFNumber>()?.as_i32()
    }

    /// How opaque a window is drawn: some apps keep see-through ones up.
    fn alpha(info: &Info) -> Option<f64> {
        info.get(unsafe { kCGWindowAlpha })?
            .downcast_ref::<CFNumber>()?
            .as_f64()
    }

    fn bounds(info: &Info) -> Option<Frame> {
        let value = info.get(unsafe { kCGWindowBounds })?;
        let dict = value.downcast_ref::<CFDictionary>()?;
        let mut rect = CGRect::default();
        // SAFETY: a window's bounds are a rect's dictionary form.
        unsafe { CGRectMakeWithDictionaryRepresentation(Some(dict), &mut rect) }.then_some(Frame {
            x: rect.origin.x,
            y: rect.origin.y,
            width: rect.size.width,
            height: rect.size.height,
        })
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use anyhow::Result;

    pub fn on_screen(_: &[i32]) -> Result<Option<super::OnScreen>> {
        Err(crate::live::Unsupported.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let game = |window| Listed { pid: 7, window };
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
        let listed = vec![
            Listed {
                pid: 3,
                window: at(10, 1000.0, 600.0),
            },
            Listed {
                pid: 3,
                window: at(11, 2000.0, 0.0),
            },
            Listed {
                pid: 7,
                window: game,
            },
            Listed {
                pid: 4,
                window: at(12, 100.0, 100.0),
            },
        ];
        let found = find(listed, &[7]).unwrap();
        // Off to the side, or behind it, doesn't count.
        assert_eq!(found.above, vec![at(10, 1000.0, 600.0).frame]);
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
