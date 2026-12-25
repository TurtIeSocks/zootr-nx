//! The Steam Deck's game mode, where gamescope shows one window over the
//! whole screen and no window manager says where any is. It runs two X11
//! displays: Steam's, whose screen is the output, and one for the games
//! and what Steam starts, the app too. What draws over a game is a window
//! on the first alone.

use std::sync::OnceLock;

use anyhow::Result;
use x11rb::reexports::x11rb_protocol::parse_display::parse_display;

use super::linux::Desk;
use super::{Frame, OnScreen, Window};

/// Steam's display, once looked for: the app never moves to another.
static STEAMS: OnceLock<Option<String>> = OnceLock::new();

/// The X11 display whose windows can lie over the game in game mode, or
/// none outside it.
pub fn overlay_display() -> Option<&'static str> {
    let found = STEAMS.get_or_init(|| {
        steams().unwrap_or_else(|e| {
            log::debug!("Couldn't look for game mode: {e:#}");
            None
        })
    });
    found.as_deref()
}

/// The display gamescope numbers 0. It starts its own in a row, so that's
/// the nearest one at or below the app's.
fn steams() -> Result<Option<String>> {
    if Desk::open(None)?.server()?.is_none() {
        return Ok(None);
    }
    let first = |name: &String| {
        let server = Desk::open(Some(name)).and_then(|d| d.server());
        server.is_ok_and(|n| n == Some(0))
    };
    let own = parse_display(None)?.display;
    Ok((0..=own).rev().map(|n| format!(":{n}")).find(first))
}

/// The game of `pids` as the output shows it, if it's the window gamescope
/// shows, on `games`, its display. `steams` says which that is. With the
/// whole screen as its outer frame.
pub(super) fn on_screen(games: &Desk, steams: &Desk, pids: &[i32]) -> Result<Option<OnScreen>> {
    let own = said(parse_display(None)?.display);
    let (id, on) = steams.shown()?;
    // Each display numbers its windows alike, so Steam's own can have the
    // game's number.
    let Some(id) = id.filter(|_| on == Some(own)) else {
        return Ok(None);
    };
    if !games.owns(id, pids)? {
        return Ok(None);
    }
    let (Some(game), Some(screen)) = (games.size(id)?, steams.size(steams.root)?) else {
        return Ok(None);
    };
    Ok(Some(OnScreen {
        game: Window {
            id,
            frame: fitted(game, screen),
        },
        outer: screen,
        above: Vec::new(),
    }))
}

/// How gamescope says display `:n`: its name's first four bytes as one
/// number. What it says after that is noise.
fn said(n: u16) -> u32 {
    let name = format!(":{n}");
    let mut bytes = [0; 4];
    for (byte, c) in bytes.iter_mut().zip(name.bytes()) {
        *byte = c;
    }
    u32::from_le_bytes(bytes)
}

/// Where a `game` of its own size shows on `screen`: as large as fits, in
/// the middle.
fn fitted(game: Frame, screen: Frame) -> Frame {
    let scale = (screen.width / game.width).min(screen.height / game.height);
    let (width, height) = (game.width * scale, game.height * scale);
    Frame {
        x: (screen.width - width) / 2.0,
        y: (screen.height - height) / 2.0,
        width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sized(width: f64, height: f64) -> Frame {
        Frame {
            x: 0.0,
            y: 0.0,
            width,
            height,
        }
    }

    #[test]
    fn a_display_reads_as_gamescope_says_it() {
        // As 3.17.2 on the Deck said the game's and Steam's.
        assert_eq!((said(3), said(2)), (13114, 12858));
    }

    #[test]
    fn a_game_fills_the_screen_or_sits_in_its_middle() {
        let deck = sized(1280.0, 800.0);
        assert_eq!(fitted(deck, deck), deck);
        let wide = Frame {
            y: 40.0,
            ..sized(1280.0, 720.0)
        };
        assert_eq!(fitted(sized(1920.0, 1080.0), deck), wide, "scaled down");
        let tv = Frame {
            x: 96.0,
            ..sized(1728.0, 1080.0)
        };
        assert_eq!(fitted(deck, sized(1920.0, 1080.0)), tv, "scaled up");
    }
}
