//! The game's window on the Mac, from the system's window list.

use anyhow::Result;
use objc2_core_foundation::{
    CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGRect,
};
use objc2_core_graphics::{
    CGRectMakeWithDictionaryRepresentation, CGWindowListCopyWindowInfo, CGWindowListOption,
    kCGNullWindowID, kCGWindowAlpha, kCGWindowBounds, kCGWindowLayer, kCGWindowNumber,
    kCGWindowOwnerPID,
};

use zootr_services::config::Target;

use super::{Frame, Listed, OnScreen, Window};

type Info = CFDictionary<CFString, CFType>;

/// The Mac's list has every window.
pub fn refused(_: Option<&Target>) -> Option<String> {
    None
}

/// The processes started from the target's app.
pub fn pids(target: &Target) -> Result<Vec<i32>> {
    crate::live::pids(&target.app)
}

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
            let frame = bounds(&w)?;
            Some(Listed {
                pid: number(&w, unsafe { kCGWindowOwnerPID })?,
                window: Window {
                    id: u32::try_from(number(&w, unsafe { kCGWindowNumber })?).ok()?,
                    frame,
                },
                outer: frame,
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
