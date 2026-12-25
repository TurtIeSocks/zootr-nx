//! The minimap's drawer: the card of a check picked on the minimap overlay,
//! in a panel of its own beside it, on its side toward the game's middle.
//! On the minimap itself the card was clipped by it and covered it. The
//! page slides the card out from under the minimap's edge, and back before
//! the panel hides.

use std::sync::Mutex;

use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, State, WebviewWindow};
use tauri_specta::Event as _;
use zootr_live::game_window::Frame;

use super::overlay::Edge;
use super::{MINIMAP, Placed, dock, panel};
use crate::Res;

/// The drawer's window.
const DRAWER: &str = "drawer";

/// The check the drawer shows, if any, and where it sits by the minimap.
#[derive(Clone, Debug, PartialEq, Serialize, Type)]
pub(crate) struct DrawerCard {
    hash: Option<String>,
    /// The minimap's side it opens from: left of it (start), or right.
    side: Edge,
    /// The minimap's end it lines up with: its top (start), or bottom.
    align: Edge,
    /// The most the card may take down: the minimap's height, in logical
    /// pixels.
    room: f64,
}

impl tauri_specta::Event for DrawerCard {
    const NAME: &'static str = "drawer-card";
}

/// What the drawer shows, how wide it is, and how tall its card is (none
/// measured yet when 0).
#[derive(Clone)]
struct Shown {
    card: DrawerCard,
    width: f64,
    fit: f64,
}

/// What the drawer shows. Never held across a window call: those wait on
/// the main thread, where the drawer's commands take it.
pub(crate) struct Drawer(Mutex<Shown>);

impl Default for Drawer {
    fn default() -> Self {
        Self(Mutex::new(Self::SHUT))
    }
}

impl Drawer {
    /// Showing nothing.
    const SHUT: Shown = Shown {
        card: DrawerCard {
            hash: None,
            side: Edge::Start,
            align: Edge::End,
            room: 0.0,
        },
        width: 0.0,
        fit: 0.0,
    };

    fn now(&self) -> Shown {
        self.0.lock().unwrap().clone()
    }

    /// Changes what it shows, and says what it shows now.
    fn set(&self, change: impl FnOnce(&mut Shown)) -> Shown {
        let mut shown = self.0.lock().unwrap();
        change(&mut shown);
        shown.clone()
    }
}

/// Shows `hash`'s card in the minimap's drawer, `width` wide, or with none
/// slides the drawer shut. Async, since the first call builds its window.
#[tauri::command]
#[specta::specta]
pub(crate) async fn minimap_drawer(
    app: AppHandle,
    drawer: State<'_, Drawer>,
    hash: Option<String>,
    width: f64,
) -> Res<()> {
    let window = match (&hash, app.get_webview_window(DRAWER)) {
        (Some(_), None) => Some(build(&app)?),
        (_, window) => window,
    };
    let open = hash.is_some();
    let mut shown = drawer.set(|s| {
        // Another card is measured again.
        if s.card.hash != hash {
            s.fit = 0.0;
        }
        s.card.hash = hash;
        s.width = width;
    });
    if open && let Some(window) = &window {
        shown = settle(&app, window, &shown);
        over(&app, window);
        window.show().map_err(|e| e.to_string())?;
    }
    shown.card.emit(&app).map_err(|e| e.to_string())
}

/// Fits the drawer to its card, `height` tall: its page measures it.
#[tauri::command]
#[specta::specta]
pub(crate) async fn drawer_fit(app: AppHandle, drawer: State<'_, Drawer>, height: f64) -> Res<()> {
    let shown = drawer.set(|s| s.fit = height);
    if shown.card.hash.is_some()
        && let Some(window) = app.get_webview_window(DRAWER)
    {
        settle(&app, &window, &shown);
    }
    Ok(())
}

/// What the drawer shows now: its page asks once it's up.
#[tauri::command]
#[specta::specta]
pub(crate) fn drawer_card(drawer: State<'_, Drawer>) -> DrawerCard {
    drawer.now().card
}

/// Hides the drawer once its card has slid shut, unless another was
/// picked meanwhile.
#[tauri::command]
#[specta::specta]
pub(crate) fn drawer_shut(app: AppHandle, drawer: State<'_, Drawer>) -> Res<()> {
    let empty = drawer.now().card.hash.is_none();
    match app.get_webview_window(DRAWER) {
        Some(window) if empty => window.hide().map_err(|e| e.to_string()),
        _ => Ok(()),
    }
}

/// Keeps the open drawer beside the minimap, which the game moves, and
/// hidden while the minimap is: as an overlay, by whether it's `up`, and
/// in another mode by whether it shows.
pub(super) fn follow(app: &AppHandle, up: Option<bool>) {
    let Some(window) = app.get_webview_window(DRAWER) else {
        return;
    };
    let up = up.unwrap_or_else(|| {
        app.get_webview_window(MINIMAP)
            .is_some_and(|m| m.is_visible().unwrap_or(false))
    });
    let shown = app.state::<Drawer>().now();
    let showing = window.is_visible().unwrap_or(false);
    // Shut, it's left to slide away: its page hides it after.
    let done = match (up, shown.card.hash.is_some()) {
        (true, true) => {
            settle(app, &window, &shown);
            over(app, &window);
            if showing { Ok(()) } else { window.show() }
        }
        (false, _) if showing => window.hide(),
        _ => Ok(()),
    };
    if let Err(e) = done {
        log::warn!("Couldn't keep the drawer by the minimap: {e}");
    }
}

/// Puts the drawer's `window` over the game, as the minimap is.
fn over(app: &AppHandle, window: &WebviewWindow) {
    if let Err(e) = panel::over(window, app.state::<Placed>().game_id()) {
        log::warn!("Couldn't put the drawer over the game: {e}");
    }
}

/// Closes the drawer, as its minimap closes.
pub(super) fn close(app: &AppHandle) {
    *app.state::<Drawer>().0.lock().unwrap() = Drawer::SHUT;
    if let Some(window) = app.get_webview_window(DRAWER)
        && let Err(e) = window.close()
    {
        log::warn!("Couldn't close the drawer: {e}");
    }
}

/// Builds the drawer's panel, hidden. It has no shadow: the card draws its
/// own, and a window's is traced round whatever the page draws.
fn build(app: &AppHandle) -> Res<WebviewWindow> {
    let window = super::build(app, DRAWER, true)?;
    window.set_shadow(false).map_err(|e| e.to_string())?;
    Ok(window)
}

/// Moves the drawer's `window` beside the minimap for what's `shown`,
/// and tells its page when the side or room it has changed. Says what it
/// shows now.
fn settle(app: &AppHandle, window: &WebviewWindow, shown: &Shown) -> Shown {
    let Some(minimap) = app
        .get_webview_window(MINIMAP)
        .and_then(|m| dock::logical_frame(&m))
    else {
        return shown.clone();
    };
    let game = app.state::<Placed>().game();
    let (side, align, to) = beside(&minimap, game.as_ref(), shown.width, shown.fit);
    let now = dock::logical_frame(window);
    if now.is_none_or(|n| dock::off(n.x, to.x) || dock::off(n.y, to.y))
        && let Err(e) = window.set_position(LogicalPosition::new(to.x, to.y))
    {
        log::warn!("Couldn't move the drawer: {e}");
    }
    if now.is_none_or(|n| dock::off(n.width, to.width) || dock::off(n.height, to.height))
        && let Err(e) = window.set_size(LogicalSize::new(to.width, to.height))
    {
        log::warn!("Couldn't size the drawer: {e}");
    }
    let room = minimap.height;
    let kept = (shown.card.side, shown.card.align, shown.card.room);
    let now = app.state::<Drawer>().set(|s| {
        s.card.side = side;
        s.card.align = align;
        s.card.room = room;
    });
    if kept != (side, align, room)
        && let Err(e) = now.card.emit(app)
    {
        log::warn!("Couldn't tell the drawer where it sits: {e}");
    }
    now
}

/// The drawer for `minimap`, `width` wide and `fit` tall (its card's
/// height, or the minimap's when bigger or not measured yet). On its left
/// (start) when it's right of the `game`'s middle, else on its right, and
/// level with its bottom (end) when it's below the middle, else its top.
/// With no game, left and bottom, where a minimap usually sits.
fn beside(minimap: &Frame, game: Option<&Frame>, width: f64, fit: f64) -> (Edge, Edge, Frame) {
    let past = |at: f64, len: f64, from: f64, size: f64| at + len / 2.0 > from + size / 2.0;
    let right = game.is_none_or(|g| past(minimap.x, minimap.width, g.x, g.width));
    let low = game.is_none_or(|g| past(minimap.y, minimap.height, g.y, g.height));
    let side = if right { Edge::Start } else { Edge::End };
    let align = if low { Edge::End } else { Edge::Start };
    let height = if fit > 0.0 {
        fit.min(minimap.height)
    } else {
        minimap.height
    };
    let x = match side {
        Edge::Start => minimap.x - width,
        Edge::End => minimap.x + minimap.width,
    };
    let y = match align {
        Edge::Start => minimap.y,
        Edge::End => minimap.y + minimap.height - height,
    };
    let frame = Frame {
        x,
        y,
        width,
        height,
    };
    (side, align, frame)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAME: Frame = Frame {
        x: 0.0,
        y: 0.0,
        width: 1600.0,
        height: 900.0,
    };

    #[test]
    fn the_drawer_opens_toward_the_games_middle_and_fits_its_card() {
        let bottom_right = Frame {
            x: 1300.0,
            y: 600.0,
            width: 280.0,
            height: 280.0,
        };
        // Not measured yet, it's as tall as the minimap.
        let (side, align, at) = beside(&bottom_right, Some(&GAME), 400.0, 0.0);
        assert_eq!((side, align), (Edge::Start, Edge::End));
        assert_eq!(
            (at.x, at.y, at.width, at.height),
            (900.0, 600.0, 400.0, 280.0)
        );
        // A short card sits level with the minimap's bottom.
        let (_, _, at) = beside(&bottom_right, Some(&GAME), 400.0, 90.0);
        assert_eq!((at.y, at.height), (790.0, 90.0));
        // A tall one stops at the minimap's height.
        assert_eq!(
            beside(&bottom_right, Some(&GAME), 400.0, 900.0).2.height,
            280.0
        );
        let top_left = Frame {
            x: 20.0,
            y: 20.0,
            ..bottom_right
        };
        let (side, align, at) = beside(&top_left, Some(&GAME), 400.0, 90.0);
        assert_eq!((side, align), (Edge::End, Edge::Start));
        assert_eq!((at.x, at.y), (300.0, 20.0));
        assert_eq!(beside(&top_left, None, 400.0, 0.0).0, Edge::Start);
    }
}
