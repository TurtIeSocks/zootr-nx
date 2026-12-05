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
use super::{MINIMAP, Placed, dock};
use crate::Res;

/// The drawer's window.
const DRAWER: &str = "drawer";

/// The check the drawer shows, if any, and the minimap's edge it opens
/// from.
#[derive(Clone, Debug, PartialEq, Serialize, Type)]
pub(crate) struct DrawerCard {
    hash: Option<String>,
    side: Edge,
}

impl tauri_specta::Event for DrawerCard {
    const NAME: &'static str = "drawer-card";
}

/// What the drawer shows, and how wide it is.
pub(crate) struct Drawer(Mutex<(DrawerCard, f64)>);

impl Default for Drawer {
    fn default() -> Self {
        Self(Mutex::new(Self::SHUT))
    }
}

impl Drawer {
    /// Showing nothing.
    const SHUT: (DrawerCard, f64) = (
        DrawerCard {
            hash: None,
            side: Edge::Start,
        },
        0.0,
    );
}

/// Shows `hash`'s card in the minimap's drawer, `width` wide, or with none
/// slides the drawer shut. Async, since the first call builds its window.
#[tauri::command]
#[specta::specta]
pub(crate) async fn minimap_drawer(
    app: AppHandle,
    drawer: State<'_, Drawer>,
    placed: State<'_, Placed>,
    hash: Option<String>,
    width: f64,
) -> Res<()> {
    let window = match (&hash, app.get_webview_window(DRAWER)) {
        (Some(_), None) => Some(build(&app)?),
        (_, window) => window,
    };
    let card = {
        let mut shown = drawer.0.lock().unwrap();
        shown.0.hash = hash;
        shown.1 = width;
        if shown.0.hash.is_some()
            && let Some(window) = &window
            && let Some(side) = place(&app, &placed, window, width)
        {
            shown.0.side = side;
            window.show().map_err(|e| e.to_string())?;
        }
        shown.0.clone()
    };
    card.emit(&app).map_err(|e| e.to_string())
}

/// What the drawer shows now: its page asks once it's up.
#[tauri::command]
#[specta::specta]
pub(crate) fn drawer_card(drawer: State<'_, Drawer>) -> DrawerCard {
    drawer.0.lock().unwrap().0.clone()
}

/// Hides the drawer once its card has slid shut, unless another was
/// picked meanwhile.
#[tauri::command]
#[specta::specta]
pub(crate) fn drawer_shut(app: AppHandle, drawer: State<'_, Drawer>) -> Res<()> {
    let empty = drawer.0.lock().unwrap().0.hash.is_none();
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
    let (open, width) = {
        let shown = app.state::<Drawer>();
        let shown = shown.0.lock().unwrap();
        (shown.0.hash.is_some(), shown.1)
    };
    let showing = window.is_visible().unwrap_or(false);
    // Shut, it's left to slide away: its page hides it after.
    let done = match (up, open) {
        (true, true) => {
            place(app, &app.state::<Placed>(), &window, width);
            if showing { Ok(()) } else { window.show() }
        }
        (false, _) if showing => window.hide(),
        _ => Ok(()),
    };
    if let Err(e) = done {
        log::warn!("Couldn't keep the drawer by the minimap: {e}");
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

/// Moves `window` beside the minimap, `width` wide, and says which side.
fn place(app: &AppHandle, placed: &Placed, window: &WebviewWindow, width: f64) -> Option<Edge> {
    let minimap = dock::logical_frame(&app.get_webview_window(MINIMAP)?)?;
    let (side, to) = beside(&minimap, placed.game().as_ref(), width);
    let now = dock::logical_frame(window);
    let off = |a: f64, b: f64| (a - b).abs() > 1.0;
    if now.is_none_or(|n| off(n.x, to.x) || off(n.y, to.y))
        && let Err(e) = window.set_position(LogicalPosition::new(to.x, to.y))
    {
        log::warn!("Couldn't move the drawer: {e}");
    }
    if now.is_none_or(|n| off(n.width, to.width) || off(n.height, to.height))
        && let Err(e) = window.set_size(LogicalSize::new(to.width, to.height))
    {
        log::warn!("Couldn't size the drawer: {e}");
    }
    Some(side)
}

/// The drawer for `minimap`, `width` wide and as tall as it: on its left
/// (start) when it's right of the `game`'s middle, else on its right. With
/// no game, on its left, where a minimap usually leaves room.
fn beside(minimap: &Frame, game: Option<&Frame>, width: f64) -> (Edge, Frame) {
    let right_of_middle =
        game.is_none_or(|g| minimap.x + minimap.width / 2.0 > g.x + g.width / 2.0);
    let side = if right_of_middle {
        Edge::Start
    } else {
        Edge::End
    };
    let x = match side {
        Edge::Start => minimap.x - width,
        Edge::End => minimap.x + minimap.width,
    };
    let frame = Frame {
        x,
        y: minimap.y,
        width,
        height: minimap.height,
    };
    (side, frame)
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
    fn the_drawer_opens_toward_the_games_middle() {
        let bottom_right = Frame {
            x: 1300.0,
            y: 600.0,
            width: 280.0,
            height: 280.0,
        };
        let (side, at) = beside(&bottom_right, Some(&GAME), 400.0);
        assert_eq!(side, Edge::Start);
        assert_eq!(
            (at.x, at.y, at.width, at.height),
            (900.0, 600.0, 400.0, 280.0)
        );
        let top_left = Frame {
            x: 20.0,
            ..bottom_right
        };
        let (side, at) = beside(&top_left, Some(&GAME), 400.0);
        assert_eq!((side, at.x), (Edge::End, 300.0));
        assert_eq!(beside(&top_left, None, 400.0).0, Edge::Start);
    }
}
