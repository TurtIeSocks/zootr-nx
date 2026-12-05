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
    imp::main_window(pids)
}

/// The window Link is in: the largest. In fullscreen the game also has a
/// title strip as tall as the menu bar, in front of the picture.
#[cfg(any(target_os = "macos", test))]
fn largest(windows: impl Iterator<Item = Window>) -> Option<Window> {
    windows.max_by(|a, b| {
        let area = |w: &Window| w.frame.width * w.frame.height;
        area(a).total_cmp(&area(b))
    })
}

#[cfg(target_os = "macos")]
mod imp {
    use anyhow::Result;
    use objc2_core_foundation::{
        CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGRect,
    };
    use objc2_core_graphics::{
        CGRectMakeWithDictionaryRepresentation, CGWindowListCopyWindowInfo, CGWindowListOption,
        kCGNullWindowID, kCGWindowBounds, kCGWindowLayer, kCGWindowNumber, kCGWindowOwnerPID,
    };

    use super::{Frame, Window};

    type Info = CFDictionary<CFString, CFType>;

    /// The game's normal-layer windows, of which [`largest`] is the one
    /// Link is in.
    pub fn main_window(pids: &[i32]) -> Result<Option<Window>> {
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
        Ok(super::largest(
            (0..list.len())
                .filter_map(|i| list.get(i))
                .filter(|w| {
                    number(w, unsafe { kCGWindowLayer }) == Some(0)
                        && number(w, unsafe { kCGWindowOwnerPID })
                            .is_some_and(|p| pids.contains(&p))
                })
                .filter_map(|w| {
                    Some(Window {
                        id: u32::try_from(number(&w, unsafe { kCGWindowNumber })?).ok()?,
                        frame: bounds(&w)?,
                    })
                }),
        ))
    }

    fn number(info: &Info, key: &CFString) -> Option<i32> {
        info.get(key)?.downcast_ref::<CFNumber>()?.as_i32()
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

    use super::Window;

    pub fn main_window(_: &[i32]) -> Result<Option<Window>> {
        Err(crate::live::Unsupported.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_is_the_largest_window_not_the_title_strip() {
        let window = |id, height| Window {
            id,
            frame: Frame {
                x: 0.0,
                y: 39.0,
                width: 1800.0,
                height,
            },
        };
        let strip = window(1, 32.0);
        let picture = window(2, 1130.0);
        let found = largest([strip, picture].into_iter()).unwrap();
        assert_eq!(found.id, 2);
        assert!(largest(std::iter::empty()).is_none());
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
