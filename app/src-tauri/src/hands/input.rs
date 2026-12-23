//! Input handed to the page as AppKit events made here, so the page can't
//! tell it from a person's and the system never sees it.

use std::time::Duration;

use anyhow::{Context, Result, anyhow, ensure};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol, Sel};
use objc2::{MainThreadMarker, msg_send, sel};
use objc2_app_kit::{
    NSBitmapImageFileType, NSBitmapImageRep, NSEvent, NSEventModifierFlags, NSEventType, NSImage,
    NSScreen,
};
use objc2_core_graphics::{CGEvent, CGEventField, CGScrollEventUnit};
use objc2_foundation::{NSDictionary, NSError, NSPoint, NSProcessInfo, NSRect, NSSize, NSString};
use objc2_web_kit::{WKContentWorld, WKSnapshotConfiguration, WKWebView};
use zootr_devtools::app::wire::At;

use super::Page;
use super::hidden;
use super::keys::Key;

/// Between the events of one drag or scroll: about a frame.
const STEP: Duration = Duration::from_millis(16);

type Done<T> = Box<dyn Fn(Result<T>) + Send>;

/// Runs the body of an async function, which returns text.
pub(super) fn run(page: &WKWebView, body: &str, done: Done<String>) {
    let main = MainThreadMarker::from(page);
    let block = RcBlock::new(move |value: *mut AnyObject, error: *mut NSError| {
        // SAFETY: WebKit passes one or the other, alive for this call.
        let (value, error) = unsafe { (value.as_ref(), error.as_ref()) };
        done(match (value, error) {
            (_, Some(e)) => Err(anyhow!("{}", thrown(e))),
            (Some(v), None) => (v.downcast_ref::<NSString>())
                .map(ToString::to_string)
                .context("the page gave back no text"),
            (None, None) => Err(anyhow!("the page gave back nothing")),
        });
    });
    // SAFETY: no arguments are passed, so none has a wrong type.
    unsafe {
        page.callAsyncJavaScript_arguments_inFrame_inContentWorld_completionHandler(
            &NSString::from_str(body),
            None,
            None,
            &WKContentWorld::pageWorld(main),
            Some(&block),
        );
    }
}

/// What a script threw, which WebKit keeps beside its own "an error
/// occurred".
fn thrown(e: &NSError) -> String {
    let key = NSString::from_str("WKJavaScriptExceptionMessage");
    let message = e.userInfo().objectForKey(&key);
    message
        .and_then(|m| Some(m.downcast_ref::<NSString>()?.to_string()))
        .unwrap_or_else(|| e.localizedDescription().to_string())
}

/// The page as a PNG, or only `of` it: left, top, width and height.
pub(super) fn shot(page: &WKWebView, of: Option<[f64; 4]>, done: Done<Vec<u8>>) {
    let part = of.map(|[x, y, width, height]| {
        // SAFETY: on the main thread, as the marker shows.
        let part = unsafe { WKSnapshotConfiguration::new(MainThreadMarker::from(page)) };
        let rect = NSRect::new(NSPoint::new(x, y), NSSize::new(width, height));
        // SAFETY: a plain setter.
        unsafe { part.setRect(rect) };
        part
    });
    let block = RcBlock::new(move |image: *mut NSImage, error: *mut NSError| {
        // SAFETY: WebKit passes one or the other, alive for this call.
        let (image, error) = unsafe { (image.as_ref(), error.as_ref()) };
        done(match (image, error) {
            (Some(image), _) => png(image).context("the picture didn't turn into a PNG"),
            (None, Some(e)) => Err(anyhow!("{}", e.localizedDescription())),
            (None, None) => Err(anyhow!("the page gave back no picture")),
        });
    });
    // SAFETY: the block takes what WebKit passes it.
    unsafe { page.takeSnapshotWithConfiguration_completionHandler(part.as_deref(), &block) };
}

fn png(image: &NSImage) -> Option<Vec<u8>> {
    let bitmap = NSBitmapImageRep::imageRepWithData(&*image.TIFFRepresentation()?)?;
    // SAFETY: no properties are passed, so none has a wrong type.
    let png = unsafe {
        bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    };
    Some(png?.to_vec())
}

pub(super) fn hover(page: &Page, at: At) -> Result<()> {
    page.now(move |p| {
        let event = mouse(p, NSEventType::MouseMoved, at)?;
        // SAFETY: WebKit's own way to move a mouse that isn't there. It
        // takes one event.
        let () = unsafe { msg_send![p, _simulateMouseMove: &*event] };
        Ok(())
    })
}

pub(super) fn click(page: &Page, at: At) -> Result<()> {
    page.refuse_native(&format!("document.elementFromPoint({}, {})", at.x, at.y))?;
    hover(page, at)?;
    page.now(move |p| {
        p.mouseDown(&*mouse(p, NSEventType::LeftMouseDown, at)?);
        p.mouseUp(&*mouse(p, NSEventType::LeftMouseUp, at)?);
        Ok(())
    })
}

pub(super) fn drag(page: &Page, from: At, to: At) -> Result<()> {
    const STEPS: i32 = 12;
    hover(page, from)?;
    page.now(move |p| {
        p.mouseDown(&*mouse(p, NSEventType::LeftMouseDown, from)?);
        Ok(())
    })?;
    for step in 1..=STEPS {
        std::thread::sleep(STEP);
        let part = f64::from(step) / f64::from(STEPS);
        let at = At {
            x: from.x + (to.x - from.x) * part,
            y: from.y + (to.y - from.y) * part,
        };
        page.now(move |p| {
            p.mouseDragged(&*mouse(p, NSEventType::LeftMouseDragged, at)?);
            Ok(())
        })?;
    }
    page.now(move |p| {
        p.mouseUp(&*mouse(p, NSEventType::LeftMouseUp, to)?);
        Ok(())
    })
}

/// Scrolls as a trackpad does: it begins, moves and ends.
pub(super) fn scroll(page: &Page, at: At, by: i32) -> Result<()> {
    const BEGAN: i64 = 1;
    const CHANGED: i64 = 2;
    const ENDED: i64 = 4;
    let half = by / 2;
    for (phase, by) in [(BEGAN, half), (CHANGED, by - half), (ENDED, 0)] {
        page.now(move |p| {
            p.scrollWheel(&*wheel(p, at, by, phase)?);
            Ok(())
        })?;
        std::thread::sleep(STEP);
    }
    Ok(())
}

fn wheel(page: &WKWebView, at: At, by: i32, phase: i64) -> Result<Retained<NSEvent>> {
    let event = CGEvent::new_scroll_wheel_event2(None, CGScrollEventUnit::Pixel, 1, -by, 0, 0);
    let event = event.as_deref();
    CGEvent::set_integer_value_field(event, CGEventField::ScrollWheelEventIsContinuous, 1);
    CGEvent::set_integer_value_field(event, CGEventField::ScrollWheelEventScrollPhase, phase);
    // An event with no window reads its place from the first screen, down
    // from its top. WebKit takes that for a place in the window.
    let screens = NSScreen::screens(MainThreadMarker::from(page));
    let top = screens
        .firstObject()
        .context("no screen")?
        .frame()
        .size
        .height;
    let mut place = in_window(page, at);
    place.y = top - place.y;
    CGEvent::set_location(event, place);
    NSEvent::eventWithCGEvent(event.context("no scroll event")?).context("no scroll event")
}

/// Types `text` into what has focus.
pub(super) fn write(page: &Page, text: &str) -> Result<()> {
    let focused = page.eval("document.activeElement !== document.body")?;
    ensure!(focused == true, "nothing has focus: click a field first");
    for c in text.chars() {
        ensure!(!c.is_control(), "`type` takes text: use `key` for {c:?}");
        press(page, Key::typing(c))?;
    }
    Ok(())
}

/// Presses `key` and lets go.
pub(super) fn press(page: &Page, key: Key) -> Result<()> {
    page.refuse_native("document.activeElement")?;
    page.now(move |p| {
        let down = key_event(p, NSEventType::KeyDown, key)?;
        // AppKit offers a shortcut to the page first, as a shortcut.
        let shortcut = key.held.contains(NSEventModifierFlags::Command);
        if shortcut {
            hidden::sent(&down);
        }
        if !(shortcut && p.performKeyEquivalent(&down)) {
            p.keyDown(&down);
        }
        if let Some(edit) = shortcut.then(|| edit(key)).flatten() {
            // SAFETY: the page's own actions, which take a sender or none.
            unsafe { p.tryToPerform_with(edit, None) };
        }
        p.keyUp(&*key_event(p, NSEventType::KeyUp, key)?);
        Ok(())
    })
}

/// What the app's Edit menu does for a shortcut. The menu serves only the
/// active app.
fn edit(key: Key) -> Option<Sel> {
    match key.typed {
        'a' => Some(sel!(selectAll:)),
        'c' => Some(sel!(copy:)),
        'v' => Some(sel!(paste:)),
        'x' => Some(sel!(cut:)),
        _ => None,
    }
}

fn key_event(page: &WKWebView, kind: NSEventType, key: Key) -> Result<Retained<NSEvent>> {
    let text = NSString::from_str(&key.typed.to_string());
    NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
        kind,
        NSPoint::ZERO,
        key.held,
        NSProcessInfo::processInfo().systemUptime(),
        window_number(page)?,
        None,
        &text,
        &text,
        false,
        key.code,
    )
    .context("no key event")
}

fn mouse(page: &WKWebView, kind: NSEventType, at: At) -> Result<Retained<NSEvent>> {
    let pressed = matches!(
        kind,
        NSEventType::LeftMouseDown | NSEventType::LeftMouseDragged
    );
    NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
        kind,
        in_window(page, at),
        NSEventModifierFlags::empty(),
        NSProcessInfo::processInfo().systemUptime(),
        window_number(page)?,
        None,
        0,
        1,
        if pressed { 1.0 } else { 0.0 },
    )
    .context("no mouse event")
}

fn window_number(page: &WKWebView) -> Result<isize> {
    Ok(page
        .window()
        .context("the page has no window")?
        .windowNumber())
}

/// A place on the page as one in its window, which counts up from the
/// bottom.
fn in_window(page: &WKWebView, at: At) -> NSPoint {
    // Under a title bar the view reaches the window's top, and the page
    // starts below the bar.
    let bar: f64 = if page.respondsToSelector(sel!(_topContentInset)) {
        // SAFETY: WebKit's own getter, of one CGFloat.
        unsafe { msg_send![page, _topContentInset] }
    } else {
        0.0
    };
    let down = at.y + bar;
    let y = if page.isFlipped() {
        down
    } else {
        page.bounds().size.height - down
    };
    page.convertPoint_toView(NSPoint::new(at.x, y), None)
}
