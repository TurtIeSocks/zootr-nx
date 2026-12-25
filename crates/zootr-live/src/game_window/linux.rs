//! The game's window on Linux, from the X11 window manager's lists: a
//! desktop on Wayland has them too, for apps that open through Xwayland. A
//! Wayland window is in none, and nothing else says where one is.
//!
//! The window manager also keeps the app's overlays over the game: one that
//! belongs to the game's window ([`belong`]) stays above it, fullscreen
//! too, and below whatever covers it.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::{Context, Result};
use x11rb::connection::Connection;
use x11rb::errors::ReplyError;
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ConnectionExt as _, EventMask, PropMode, Window as Xid,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;
use zootr_services::config::Target;

use super::{Frame, OnScreen, Window, gamescope};
use crate::live::peer;

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        _NET_ACTIVE_WINDOW,
        _NET_CLIENT_LIST_STACKING,
        _NET_CURRENT_DESKTOP,
        _NET_FRAME_EXTENTS,
        _NET_WM_DESKTOP,
        _NET_WM_PID,
        _NET_WM_STATE,
        _NET_WM_STATE_HIDDEN,
        GAMESCOPE_FOCUSED_WINDOW,
        GAMESCOPE_FOCUS_DISPLAY,
        GAMESCOPE_XWAYLAND_SERVER_ID,
    }
}

/// The game last found on each socket, asked again only once it's gone:
/// asking is a connection to the game.
static FOUND: Mutex<Option<(PathBuf, u32)>> = Mutex::new(None);

/// The process listening on `target`'s bridge, and those it started: a
/// launcher may listen for the game it runs. The target's `app` may be a
/// script that starts the game elsewhere, so it isn't looked for by path.
/// None while no game listens.
pub fn pids(target: &Target) -> Result<Vec<i32>> {
    let Some(socket) = &target.bridge else {
        return Ok(Vec::new());
    };
    let mut pids: Vec<u32> = listener(socket).into_iter().collect();
    let mut next = 0;
    while let Some(&pid) = pids.get(next) {
        pids.extend(children(pid));
        next += 1;
    }
    Ok((pids.into_iter())
        .filter_map(|pid| i32::try_from(pid).ok())
        .collect())
}

/// The processes `pid` started that still run, none once it's gone. Linux
/// lists them by the thread that started them.
fn children(pid: u32) -> Vec<u32> {
    let threads = std::fs::read_dir(format!("/proc/{pid}/task"));
    (threads.into_iter().flatten().flatten())
        .filter_map(|thread| std::fs::read_to_string(thread.path().join("children")).ok())
        .flat_map(|list| {
            list.split_whitespace()
                .filter_map(|p| p.parse().ok())
                .collect::<Vec<_>>()
        })
        .collect()
}

fn listener(socket: &Path) -> Option<u32> {
    let mut found = FOUND.lock().unwrap();
    if let Some((was, pid)) = found.as_ref()
        && was == socket
        && peer::holds(*pid, socket).unwrap_or(false)
    {
        return Some(*pid);
    }
    let pid = peer::peer(socket).ok();
    *found = pid.map(|pid| (socket.to_path_buf(), pid));
    pid
}

/// Why `target`'s game can't be found on screen, if it can't.
pub fn refused(target: Option<&Target>) -> Option<String> {
    if let Err(e) = on(|_| Ok(())) {
        log::debug!("No X11 display: {e:#}");
        return Some("Needs an X11 display, and this desktop has none".into());
    }
    let target = target?;
    if target.bridge.is_none() {
        return Some(format!(
            "{} has no bridge, so its window can't be found",
            target.name
        ));
    }
    let pids = pids(target).ok()?;
    let hidden = !pids.is_empty() && on(|d| Ok(d.of(&pids)?.is_empty())).unwrap_or(false);
    hidden.then(|| "The game opened as a Wayland window: start it with Play".into())
}

/// The largest window of `pids`' on the desktop that shows. Nothing is
/// listed as in front of it: the window manager stacks what [`belong`]s to
/// the game. In game mode it's the one window that shows, if it's theirs.
pub fn on_screen(pids: &[i32]) -> Result<Option<OnScreen>> {
    if pids.is_empty() {
        return Ok(None);
    }
    if let Some(steams) = gamescope::overlay_display() {
        let steams = Desk::open(Some(steams))?;
        return on(|desk| gamescope::on_screen(desk, &steams, pids));
    }
    on(|desk| {
        let mut found: Option<OnScreen> = None;
        for id in desk.of(pids)? {
            let Some(seen) = desk.look(id)? else {
                continue;
            };
            if found
                .as_ref()
                .is_none_or(|f| f.game.frame.area() < seen.game.frame.area())
            {
                found = Some(seen);
            }
        }
        Ok(found)
    })
}

/// Makes window `id` belong to the `game`'s window, or to none. Set before
/// it shows, the window manager keeps it over that window.
pub fn belong(id: Xid, game: Option<Xid>) -> Result<()> {
    on(|desk| {
        let owner = AtomEnum::WM_TRANSIENT_FOR;
        let done = match game {
            Some(game) => desk.conn.change_property32(
                PropMode::REPLACE,
                id,
                owner,
                AtomEnum::WINDOW,
                &[game],
            )?,
            None => desk.conn.delete_property(id, owner.into())?,
        };
        // Answered before the window is shown on the app's own connection.
        Ok(done.check()?)
    })
}

/// Asks the window manager to give window `id` the keyboard, as a taskbar
/// would: an app's own ask may be held back as stealing it.
pub fn focus(id: Xid) -> Result<()> {
    const TASKBAR: u32 = 2;
    on(|desk| {
        let ask = ClientMessageEvent::new(
            32,
            id,
            desk.atoms._NET_ACTIVE_WINDOW,
            [TASKBAR, x11rb::CURRENT_TIME, 0, 0, 0],
        );
        let to = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
        Ok(desk.conn.send_event(false, desk.root, to, ask)?.check()?)
    })
}

/// The X11 display, connected to once and kept.
pub(super) struct Desk {
    conn: RustConnection,
    pub(super) root: Xid,
    atoms: Atoms,
}

static DESK: Mutex<Option<Desk>> = Mutex::new(None);

/// `ask` of the display. One that failed is connected to again next time,
/// since a display that went away takes its connection with it.
fn on<T>(ask: impl FnOnce(&Desk) -> Result<T>) -> Result<T> {
    let mut kept = DESK.lock().unwrap();
    let desk = match kept.take() {
        Some(desk) => desk,
        None => Desk::open(None)?,
    };
    let answer = ask(&desk)?;
    *kept = Some(desk);
    Ok(answer)
}

/// A reply about a window, or none if the window went meanwhile.
fn there<T>(reply: Result<T, ReplyError>) -> Result<Option<T>> {
    match reply {
        Ok(reply) => Ok(Some(reply)),
        Err(ReplyError::X11Error(_)) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

impl Desk {
    /// Connects to the display `name`, or to the app's own.
    pub(super) fn open(name: Option<&str>) -> Result<Self> {
        let (conn, screen) = x11rb::connect(name).context("connecting to the X11 display")?;
        let root = conn.setup().roots[screen].root;
        let atoms = Atoms::new(&conn)?.reply()?;
        Ok(Self { conn, root, atoms })
    }

    /// Window `id`'s property `name`, a list of numbers: empty without it.
    fn numbers(&self, id: Xid, name: u32) -> Result<Vec<u32>> {
        let ask = self
            .conn
            .get_property(false, id, name, AtomEnum::ANY, 0, 4096)?;
        let reply = there(ask.reply())?;
        Ok(reply
            .and_then(|r| Some(r.value32()?.collect()))
            .unwrap_or_default())
    }

    /// Which of gamescope's displays this is, if it's one.
    pub(super) fn server(&self) -> Result<Option<u32>> {
        let id = self.numbers(self.root, self.atoms.GAMESCOPE_XWAYLAND_SERVER_ID)?;
        Ok(id.first().copied())
    }

    /// The window gamescope shows now, and the display it's on, as it says
    /// one. Only its first display knows.
    pub(super) fn shown(&self) -> Result<(Option<Xid>, Option<u32>)> {
        let id = self.numbers(self.root, self.atoms.GAMESCOPE_FOCUSED_WINDOW)?;
        let on = self.numbers(self.root, self.atoms.GAMESCOPE_FOCUS_DISPLAY)?;
        Ok((id.first().copied(), on.first().copied()))
    }

    /// Whether one of `pids` opened window `id`.
    pub(super) fn owns(&self, id: Xid, pids: &[i32]) -> Result<bool> {
        let pid = self.numbers(id, self.atoms._NET_WM_PID)?;
        Ok(pid.iter().any(|p| pids.iter().any(|q| *q as u32 == *p)))
    }

    /// The windows of `pids`, back to front.
    fn of(&self, pids: &[i32]) -> Result<Vec<Xid>> {
        let mut out = Vec::new();
        for id in self.windows()? {
            if self.owns(id, pids)? {
                out.push(id);
            }
        }
        Ok(out)
    }

    /// The apps' windows: as the window manager lists them, or in game mode,
    /// which has none, every window there is.
    fn windows(&self) -> Result<Vec<Xid>> {
        if self.server()?.is_some() {
            return Ok(self.conn.query_tree(self.root)?.reply()?.children);
        }
        self.numbers(self.root, self.atoms._NET_CLIENT_LIST_STACKING)
    }

    /// Window `id`'s size, or none once it's gone.
    pub(super) fn size(&self, id: Xid) -> Result<Option<Frame>> {
        let size = there(self.conn.get_geometry(id)?.reply())?;
        Ok(size.map(|s| Frame {
            x: 0.0,
            y: 0.0,
            width: s.width.into(),
            height: s.height.into(),
        }))
    }

    /// Window `id` where it is, or none while it's minimized, on another
    /// desktop or gone.
    fn look(&self, id: Xid) -> Result<Option<OnScreen>> {
        let state = self.numbers(id, self.atoms._NET_WM_STATE)?;
        let on = self.numbers(id, self.atoms._NET_WM_DESKTOP)?;
        let now = self.numbers(self.root, self.atoms._NET_CURRENT_DESKTOP)?;
        if state.contains(&self.atoms._NET_WM_STATE_HIDDEN)
            || !shows(on.first().copied(), now.first().copied())
        {
            return Ok(None);
        }
        let at = self.conn.translate_coordinates(id, self.root, 0, 0)?;
        let (Some(at), Some(size)) = (there(at.reply())?, self.size(id)?) else {
            return Ok(None);
        };
        let frame = Frame {
            x: at.dst_x.into(),
            y: at.dst_y.into(),
            ..size
        };
        let edges = self.numbers(id, self.atoms._NET_FRAME_EXTENTS)?;
        Ok(Some(OnScreen {
            game: Window { id, frame },
            outer: outer(frame, &edges),
            above: Vec::new(),
        }))
    }
}

/// Whether a window `on` a desktop shows while `now` is the one that does.
/// Either may be unsaid, and a window can be on every desktop.
fn shows(on: Option<u32>, now: Option<u32>) -> bool {
    const EVERY: u32 = u32::MAX;
    on.is_none_or(|on| on == EVERY || now.is_none_or(|now| on == now))
}

/// `frame` with its title bar and borders, `edges` as the window manager
/// says them: left, right, top, bottom.
fn outer(frame: Frame, edges: &[u32]) -> Frame {
    let &[left, right, top, bottom] = edges else {
        return frame;
    };
    let [left, right, top, bottom] = [left, right, top, bottom].map(f64::from);
    Frame {
        x: frame.x - left,
        y: frame.y - top,
        width: frame.width + left + right,
        height: frame.height + top + bottom,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_shows_on_its_own_desktop_or_on_every_one() {
        assert!(shows(Some(1), Some(1)));
        assert!(!shows(Some(0), Some(1)));
        assert!(shows(Some(u32::MAX), Some(1)));
        // A window manager without desktops says neither.
        assert!(shows(None, Some(1)));
        assert!(shows(Some(0), None));
    }

    #[test]
    fn the_title_bar_and_borders_go_round_the_picture() {
        let picture = Frame {
            x: 320.0,
            y: 219.0,
            width: 1280.0,
            height: 720.0,
        };
        let with = outer(picture, &[2, 2, 39, 4]);
        assert_eq!(
            (with.x, with.y, with.width, with.height),
            (318.0, 180.0, 1284.0, 763.0)
        );
        assert_eq!(outer(picture, &[]), picture, "none said");
    }

    #[test]
    fn a_game_its_launcher_listens_for_is_found() {
        let dir = scratch::dir("zootr-window-launcher");
        std::fs::create_dir_all(&dir).unwrap();
        let socket = dir.join("g.sock");
        let _bridge = std::os::unix::net::UnixListener::bind(&socket).unwrap();
        let mut game = std::process::Command::new("sleep")
            .arg("60")
            .spawn()
            .unwrap();
        let target = Target {
            bridge: Some(socket),
            ..Target::default()
        };
        let found = pids(&target).unwrap();
        game.kill().unwrap();
        game.wait().unwrap();
        assert_eq!(found[0], std::process::id() as i32, "who listens is first");
        assert!(found.contains(&(game.id() as i32)), "{found:?}");
    }

    #[test]
    fn a_target_with_no_bridge_has_no_process() {
        assert!(pids(&Target::default()).unwrap().is_empty());
    }
}
