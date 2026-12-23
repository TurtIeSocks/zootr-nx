//! Keeps the app out of sight and away from the keyboard.
//!
//! Tauri, its window library, the panel plugin and our own code all show
//! windows and bring the app forward, each its own way, so AppKit's own
//! methods are replaced once for the whole process. Off screen isn't enough
//! alone: a window that can take the keyboard takes it with another app
//! still in front, and what the maintainer types goes to it.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use anyhow::{Context, Result};
use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, NSObjectProtocol, Sel};
use objc2::{ClassType, MainThreadMarker, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSEvent, NSEventType, NSMenu, NSPasteboard,
    NSPasteboardNameGeneral, NSWindow, NSWindowCollectionBehavior, NSWindowOrderingMode,
};
use objc2_foundation::{NSPoint, NSRect, NSString};
use objc2_web_kit::WKWebView;
use tauri::{AppHandle, Manager};
use zootr_devtools::app::wire::{State, Window};
use zootr_game::doors;

/// Farther left than any screen.
const AWAY: f64 = -20_000.0;

static TOOK_KEY: AtomicUsize = AtomicUsize::new(0);
static STRAYS: AtomicUsize = AtomicUsize::new(0);
/// When our last shortcut was pressed, as bits. WebKit hands the app one
/// the page didn't use.
static SHORTCUT: AtomicU64 = AtomicU64::new(0);

/// AppKit's own code for a method replaced here.
struct Own(OnceLock<Imp>);

impl Own {
    const fn new() -> Self {
        Self(OnceLock::new())
    }

    /// # Safety
    ///
    /// `F` is the method's own function pointer type.
    unsafe fn get<F: Copy>(&self) -> F {
        const { assert!(size_of::<F>() == size_of::<Imp>()) };
        let imp = self.0.get().expect("set when it was replaced");
        // SAFETY: both are function pointers, and the caller vouches for `F`.
        unsafe { std::mem::transmute_copy(imp) }
    }
}

static ORDER: Own = Own::new();
static ALPHA: Own = Own::new();
static IGNORES: Own = Own::new();
static BEHAVIOR: Own = Own::new();
static ORIGIN: Own = Own::new();
static TOP_LEFT: Own = Own::new();
static FRAME: Own = Own::new();
static POLICY: Own = Own::new();
static SEND: Own = Own::new();

static CLIPBOARD: Own = Own::new();

type ClipboardNamed = unsafe extern "C-unwind" fn(&AnyClass, Sel, &NSString) -> *mut NSPasteboard;
type Order = unsafe extern "C-unwind" fn(&NSWindow, Sel, NSWindowOrderingMode, isize);
type SetAlpha = unsafe extern "C-unwind" fn(&NSWindow, Sel, f64);
type SetIgnores = unsafe extern "C-unwind" fn(&NSWindow, Sel, Bool);
type SetBehavior = unsafe extern "C-unwind" fn(&NSWindow, Sel, NSWindowCollectionBehavior);
type SetPoint = unsafe extern "C-unwind" fn(&NSWindow, Sel, NSPoint);
type SetFrame = unsafe extern "C-unwind" fn(&NSWindow, Sel, NSRect, Bool);
type SetPolicy = unsafe extern "C-unwind" fn(&NSApplication, Sel, isize) -> Bool;
type Send = unsafe extern "C-unwind" fn(&NSApplication, Sel, &NSEvent);

/// Replaces AppKit's ways to show a window, focus it and activate the app.
/// Called before anything makes the application or a window.
pub(super) fn hide() -> Result<()> {
    /// A function as the pointer the runtime keeps.
    macro_rules! imp {
        ($f:expr, $ty:ty) => {
            // SAFETY: only ever called back through its own type.
            unsafe { std::mem::transmute::<$ty, Imp>($f as $ty) }
        };
    }
    type Plain = extern "C-unwind" fn(&AnyObject, Sel);
    type Says = extern "C-unwind" fn(&AnyObject, Sel) -> Bool;
    type PopUp = extern "C-unwind" fn(&NSMenu, Sel) -> Bool;
    type Fits = extern "C-unwind" fn(&AnyObject, Sel, NSRect) -> NSRect;
    let window = NSWindow::class();
    let app = NSApplication::class();
    let swaps = [
        // Shown means drawn, clear and behind everything, off the screens.
        (window, sel!(orderFront:), imp!(show, Plain), None),
        (window, sel!(orderBack:), imp!(show, Plain), None),
        (window, sel!(orderFrontRegardless), imp!(show, Plain), None),
        (window, sel!(makeKeyAndOrderFront:), imp!(show, Plain), None),
        (
            window,
            sel!(orderWindow:relativeTo:),
            imp!(order, Order),
            Some(&ORDER),
        ),
        (
            window,
            sel!(setAlphaValue:),
            imp!(alpha, SetAlpha),
            Some(&ALPHA),
        ),
        (
            window,
            sel!(setIgnoresMouseEvents:),
            imp!(ignores, SetIgnores),
            Some(&IGNORES),
        ),
        (
            window,
            sel!(setCollectionBehavior:),
            imp!(behavior, SetBehavior),
            Some(&BEHAVIOR),
        ),
        (
            window,
            sel!(setFrameOrigin:),
            imp!(origin, SetPoint),
            Some(&ORIGIN),
        ),
        (
            window,
            sel!(setFrameTopLeftPoint:),
            imp!(top_left, SetPoint),
            Some(&TOP_LEFT),
        ),
        (
            window,
            sel!(setFrame:display:),
            imp!(frame, SetFrame),
            Some(&FRAME),
        ),
        // AppKit pulls a window with a title bar back onto a screen.
        (
            window,
            sel!(constrainFrameRect:toScreen:),
            imp!(as_is, Fits),
            None,
        ),
        // The page thinks it has focus, and the keyboard never goes there.
        (window, sel!(isKeyWindow), imp!(yes, Says), None),
        (window, sel!(isMainWindow), imp!(yes, Says), None),
        (window, sel!(canBecomeKeyWindow), imp!(no, Says), None),
        (window, sel!(canBecomeMainWindow), imp!(no, Says), None),
        (window, sel!(makeKeyWindow), imp!(nothing, Plain), None),
        (window, sel!(makeMainWindow), imp!(nothing, Plain), None),
        (window, sel!(becomeKeyWindow), imp!(took_key, Plain), None),
        (app, sel!(activate), imp!(nothing, Plain), None),
        (
            app,
            sel!(activateIgnoringOtherApps:),
            imp!(nothing, Plain),
            None,
        ),
        (app, sel!(requestUserAttention:), imp!(no, Says), None),
        (
            app,
            sel!(setActivationPolicy:),
            imp!(policy, SetPolicy),
            Some(&POLICY),
        ),
        (app, sel!(sendEvent:), imp!(send, Send), Some(&SEND)),
        // A menu opens on the real screen, and holds the app until it closes.
        (
            NSMenu::class(),
            sel!(popUpMenuPositioningItem:atLocation:inView:),
            imp!(pop_up, PopUp),
            None,
        ),
    ];
    // The app has a clipboard of its own. These are the class's methods.
    let clipboard = NSPasteboard::class().metaclass();
    type Shared = extern "C-unwind" fn(&AnyClass, Sel) -> *mut NSPasteboard;
    replace(
        clipboard,
        sel!(generalPasteboard),
        imp!(own_clipboard, Shared),
        None,
    )?;
    replace(
        clipboard,
        sel!(pasteboardWithName:),
        imp!(clipboard_named, ClipboardNamed),
        Some(&CLIPBOARD),
    )?;
    for (class, name, new, own) in swaps {
        replace(class, name, new, own)?;
    }
    Ok(())
}

fn replace(class: &AnyClass, name: Sel, new: Imp, own: Option<&Own>) -> Result<()> {
    let method = class
        .instance_method(name)
        .with_context(|| format!("AppKit has no {name:?}"))?;
    if let Some(own) = own {
        _ = own.0.set(method.implementation());
    }
    // SAFETY: each `new` above takes what its method takes, or fewer
    // arguments, which the calling convention lets it leave unread.
    unsafe { method.set_implementation(new) };
    Ok(())
}

extern "C-unwind" fn nothing(_: &AnyObject, _: Sel) {}

extern "C-unwind" fn own_clipboard(class: &AnyClass, _: Sel) -> *mut NSPasteboard {
    let name = format!("zootr-hands-{}", std::process::id());
    // SAFETY: AppKit's own code, with its own types.
    unsafe {
        CLIPBOARD.get::<ClipboardNamed>()(
            class,
            sel!(pasteboardWithName:),
            &NSString::from_str(&name),
        )
    }
}

/// The page asks for the shared clipboard by its name.
unsafe extern "C-unwind" fn clipboard_named(
    class: &AnyClass,
    name: Sel,
    which: &NSString,
) -> *mut NSPasteboard {
    // SAFETY: AppKit's own constant, and its own code for any other name.
    unsafe {
        if which == NSPasteboardNameGeneral {
            return own_clipboard(class, name);
        }
        CLIPBOARD.get::<ClipboardNamed>()(class, name, which)
    }
}

extern "C-unwind" fn pop_up(menu: &NSMenu, _: Sel) -> Bool {
    let items: Vec<_> = (menu.itemArray().iter())
        .filter(|i| !i.isSeparatorItem())
        .map(|i| i.title().to_string())
        .collect();
    doors::noted("menu", items.join(", "));
    Bool::NO
}

extern "C-unwind" fn yes(_: &AnyObject, _: Sel) -> Bool {
    Bool::YES
}

extern "C-unwind" fn no(_: &AnyObject, _: Sel) -> Bool {
    Bool::NO
}

extern "C-unwind" fn as_is(_: &AnyObject, _: Sel, frame: NSRect) -> NSRect {
    frame
}

extern "C-unwind" fn took_key(_: &AnyObject, _: Sel) {
    TOOK_KEY.fetch_add(1, Ordering::Relaxed);
}

extern "C-unwind" fn show(window: &AnyObject, _: Sel) {
    let window = window
        .downcast_ref::<NSWindow>()
        .expect("a window's method");
    // SAFETY: AppKit calls this on the main thread, with its own types.
    unsafe {
        ALPHA.get::<SetAlpha>()(window, sel!(setAlphaValue:), 0.0);
        IGNORES.get::<SetIgnores>()(window, sel!(setIgnoresMouseEvents:), Bool::YES);
        behavior(
            window,
            sel!(setCollectionBehavior:),
            NSWindowCollectionBehavior::empty(),
        );
        origin(window, sel!(setFrameOrigin:), window.frame().origin);
        let below = NSWindowOrderingMode::Below;
        ORDER.get::<Order>()(window, sel!(orderWindow:relativeTo:), below, 0);
    }
}

unsafe extern "C-unwind" fn order(
    window: &NSWindow,
    name: Sel,
    place: NSWindowOrderingMode,
    other: isize,
) {
    if place == NSWindowOrderingMode::Out {
        // SAFETY: AppKit's own method, given what it was called with.
        unsafe { ORDER.get::<Order>()(window, name, place, other) };
    } else {
        show(window, name);
    }
}

unsafe extern "C-unwind" fn alpha(window: &NSWindow, name: Sel, _: f64) {
    // SAFETY: as `order`.
    unsafe { ALPHA.get::<SetAlpha>()(window, name, 0.0) };
}

unsafe extern "C-unwind" fn ignores(window: &NSWindow, name: Sel, _: Bool) {
    // SAFETY: as `order`.
    unsafe { IGNORES.get::<SetIgnores>()(window, name, Bool::YES) };
}

unsafe extern "C-unwind" fn behavior(window: &NSWindow, name: Sel, _: NSWindowCollectionBehavior) {
    let hidden = NSWindowCollectionBehavior::Stationary | NSWindowCollectionBehavior::IgnoresCycle;
    // SAFETY: as `order`.
    unsafe { BEHAVIOR.get::<SetBehavior>()(window, name, hidden) };
}

unsafe extern "C-unwind" fn origin(window: &NSWindow, name: Sel, at: NSPoint) {
    // SAFETY: as `order`.
    unsafe { ORIGIN.get::<SetPoint>()(window, name, away(at)) };
}

unsafe extern "C-unwind" fn top_left(window: &NSWindow, name: Sel, at: NSPoint) {
    // SAFETY: as `order`.
    unsafe { TOP_LEFT.get::<SetPoint>()(window, name, away(at)) };
}

unsafe extern "C-unwind" fn frame(window: &NSWindow, name: Sel, to: NSRect, display: Bool) {
    let to = NSRect::new(away(to.origin), to.size);
    // SAFETY: as `order`.
    unsafe { FRAME.get::<SetFrame>()(window, name, to, display) };
}

unsafe extern "C-unwind" fn policy(app: &NSApplication, name: Sel, _: isize) -> Bool {
    // macOS never activates a prohibited app, nor puts it in the Dock.
    let prohibited = NSApplicationActivationPolicy::Prohibited.0;
    // SAFETY: as `order`.
    unsafe { POLICY.get::<SetPolicy>()(app, name, prohibited) }
}

/// Notes that `event` is a shortcut of ours.
pub(super) fn sent(event: &NSEvent) {
    SHORTCUT.store(event.timestamp().to_bits(), Ordering::Relaxed);
}

unsafe extern "C-unwind" fn send(app: &NSApplication, name: Sel, event: &NSEvent) {
    // Ours goes to the page itself, so input here is someone else's.
    let strays = [
        NSEventType::KeyDown,
        NSEventType::LeftMouseDown,
        NSEventType::RightMouseDown,
        NSEventType::OtherMouseDown,
        NSEventType::ScrollWheel,
    ];
    if strays.contains(&event.r#type()) {
        let ours = event.timestamp().to_bits() == SHORTCUT.load(Ordering::Relaxed);
        STRAYS.fetch_add(usize::from(!ours), Ordering::Relaxed);
        return;
    }
    // SAFETY: as `order`.
    unsafe { SEND.get::<Send>()(app, name, event) };
}

/// `at`, moved off every screen, or as it is when it's off them already.
fn away(at: NSPoint) -> NSPoint {
    let x = if at.x > AWAY / 2.0 { at.x + AWAY } else { at.x };
    NSPoint::new(x, at.y)
}

/// Keeps a page drawing with its window out of sight, and silent.
pub(super) fn ready(page: &WKWebView) {
    let occlusion = sel!(_setWindowOcclusionDetectionEnabled:);
    if page.respondsToSelector(occlusion) {
        // SAFETY: WebKit's own setter, which takes one BOOL.
        let () = unsafe { msg_send![page, _setWindowOcclusionDetectionEnabled: false] };
        // The window was up first, so WebKit already took the page for
        // covered. Hidden and back, it looks again.
        page.setHidden(true);
        page.setHidden(false);
    }
    // Hiding it dropped the focus it has within its own window.
    if let Some(window) = page.window() {
        window.makeFirstResponder(Some(page));
    }
    if page.respondsToSelector(sel!(_setPageMuted:)) {
        const SOUND: usize = 1;
        // SAFETY: WebKit's own setter, which takes one set of flags.
        let () = unsafe { msg_send![page, _setPageMuted: SOUND] };
    }
}

pub(super) fn state(app: &AppHandle) -> Result<State> {
    let main = MainThreadMarker::new().context("off the main thread")?;
    let ours = NSApplication::sharedApplication(main);
    let mut windows = Vec::new();
    for (label, window) in app.webview_windows() {
        let Ok(window) = window.ns_window() else {
            // It's closing.
            continue;
        };
        // SAFETY: a window's `ns_window` is its live NSWindow.
        let window = unsafe { &*window.cast::<NSWindow>() };
        let shown = window.isVisible();
        windows.push(Window {
            label,
            shown,
            in_sight: shown && (window.alphaValue() > 0.0 || window.screen().is_some()),
        });
    }
    windows.sort_by(|a, b| a.label.cmp(&b.label));
    Ok(State {
        active: ours.isActive(),
        has_key: ours.keyWindow().is_some(),
        took_key: TOOK_KEY.load(Ordering::Relaxed),
        strays: STRAYS.load(Ordering::Relaxed),
        windows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_moves_off_the_screens_once() {
        let left_screen = away(NSPoint::new(-3000.0, 40.0));
        assert_eq!((left_screen.x, left_screen.y), (-23_000.0, 40.0));
        assert_eq!(away(left_screen).x, left_screen.x);
    }
}
