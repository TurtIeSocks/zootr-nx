//! The Steam Deck's game mode shows no window but the game's and one drawn
//! over it, so there the overlays share that one: a see-through window as
//! big as the screen, on Steam's display ([`overlay_display`]). Each
//! overlay's page is moved there out of its own window, which stays hidden
//! and still answers for the page's name, size and closing. No click
//! reaches it.

use std::cell::RefCell;
use std::collections::HashMap;
use std::collections::hash_map::Entry;

use gtk::prelude::*;
use gtk::{cairo, gdk};
use tauri::{AppHandle, Manager, WebviewWindow};
use zootr_live::game_window::{Frame, overlay_display};

use super::Seat;

thread_local! {
    /// The main thread's: GTK's widgets are its alone.
    static STAGE: RefCell<Option<Stage>> = const { RefCell::new(None) };
}

struct Stage {
    window: gtk::Window,
    floor: gtk::Fixed,
    /// The pages on it, by label.
    pages: HashMap<String, Page>,
}

struct Page {
    page: gtk::Box,
    /// The window it's from.
    home: gtk::ApplicationWindow,
    at: (i32, i32),
}

/// Whether the overlays share one window here.
pub(in crate::pop_out) fn staged() -> bool {
    overlay_display().is_some()
}

/// Shows the overlays in `seats`, and no other, on a screen of `screen`'s
/// size. Doesn't wait for the main thread.
pub(in crate::pop_out) fn seat(app: &AppHandle, screen: Option<Frame>, seats: Vec<Seat>) {
    let on_main = app.clone();
    let asked = app.run_on_main_thread(move || {
        if let Err(e) = STAGE.with_borrow_mut(|s| draw(s, &on_main, screen, &seats)) {
            log::warn!("Couldn't show the overlays in game mode: {e}");
        }
    });
    if let Err(e) = asked {
        log::warn!("Couldn't reach the main thread for the overlays: {e}");
    }
}

/// Takes `label`'s page off the stage: its window closed.
pub(super) fn forget(label: &str) {
    STAGE.with_borrow_mut(|stage| {
        if let Some(stage) = stage
            && let Some(Page { page, .. }) = stage.pages.remove(label)
        {
            stage.floor.remove(&page);
            stage.show();
        }
    });
}

fn draw(
    stage: &mut Option<Stage>,
    app: &AppHandle,
    screen: Option<Frame>,
    seats: &[Seat],
) -> tauri::Result<()> {
    if stage.is_none() && seats.is_empty() {
        return Ok(());
    }
    let stage = match stage {
        Some(stage) => stage,
        None => stage.insert(Stage::build()?),
    };
    if let Some(screen) = screen {
        let size = (screen.width as i32, screen.height as i32);
        if stage.window.size() != size {
            stage.window.resize(size.0, size.1);
        }
    }
    for (label, Page { page, .. }) in &stage.pages {
        if !seats.iter().any(|s| s.label == *label) {
            page.hide();
        }
    }
    for seat in seats {
        if let Some(window) = app.get_webview_window(&seat.label) {
            stage.place(&window, seat)?;
        }
    }
    stage.show();
    Ok(())
}

impl Stage {
    fn build() -> tauri::Result<Self> {
        let display = overlay_display()
            .and_then(gdk::Display::open)
            .ok_or_else(|| anyhow::anyhow!("Steam's display didn't open"))?;
        let screen = display.default_screen();
        let window = gtk::Window::new(gtk::WindowType::Toplevel);
        window.set_screen(&screen);
        window.set_title("zootr-nx overlays");
        window.set_decorated(false);
        window.set_accept_focus(false);
        window.set_app_paintable(true);
        window.set_visual(screen.rgba_visual().as_ref());
        window.input_shape_combine_region(Some(&cairo::Region::create()));
        let floor = gtk::Fixed::new();
        floor.show();
        window.add(&floor);
        window.realize();
        // Before it shows: gamescope reads what kind of window it is then.
        say(&window, "GAMESCOPE_EXTERNAL_OVERLAY", 1);
        Ok(Self {
            window,
            floor,
            pages: HashMap::new(),
        })
    }

    /// Puts `window`'s page where `seat` says, moving it in if it isn't
    /// here yet.
    fn place(&mut self, window: &WebviewWindow, seat: &Seat) -> tauri::Result<()> {
        let Page { page, home, at } = match self.pages.entry(seat.label.clone()) {
            Entry::Occupied(here) => here.into_mut(),
            Entry::Vacant(new) => {
                let (home, page) = (window.gtk_window()?, window.default_vbox()?);
                home.remove(&page);
                self.floor.put(&page, 0, 0);
                page.show_all();
                new.insert(Page {
                    page,
                    home,
                    at: (0, 0),
                })
            }
        };
        // Its page sizes its own window, hidden as it is.
        let own = home.size();
        let own = seat.fits.then_some((own.0.into(), own.1.into()));
        let to = (seat.on).frame_in(&seat.game.0, &seat.game.1, own);
        let whole = |v: f64| v.round() as i32;
        let size = (whole(to.width), whole(to.height));
        if page.size_request() != size {
            page.set_size_request(size.0, size.1);
        }
        let to = (whole(to.x), whole(to.y));
        if *at != to {
            self.floor.move_(page, to.0, to.1);
            *at = to;
        }
        page.show();
        Ok(())
    }

    /// Shows the window while any page on it shows. After that it's left
    /// see-through and not hidden: gamescope keeps drawing a hidden one as
    /// it last was, and passes over a see-through one, for Steam's own
    /// performance overlay to take its place.
    fn show(&self) {
        // Not `is_visible`, which asks about the window too.
        let any = self.pages.values().any(|p| p.page.get_visible());
        let opacity = if any { u32::MAX } else { 0 };
        say(&self.window, "_NET_WM_WINDOW_OPACITY", opacity);
        if any {
            self.window.show();
        }
    }
}

/// Sets `window`'s X11 property `name` to the number `value`.
fn say(window: &gtk::Window, name: &str, value: u32) {
    if let Some(window) = window.window() {
        gdk::property_change(
            &window,
            &gdk::Atom::intern(name),
            &gdk::Atom::intern("CARDINAL"),
            32,
            gdk::PropMode::Replace,
            gdk::ChangeData::ULongs(&[value.into()]),
        );
    }
}
