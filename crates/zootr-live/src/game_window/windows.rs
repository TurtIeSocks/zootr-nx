//! The game's window on Windows, from the system's own list of them, which
//! runs front to back. Every frame is in the desktop's real pixels, for an
//! app that reads each monitor's own scale, as this one does.
//!
//! The app's overlays are always-on-top windows, which show over every
//! normal one: they step aside for what covers the game
//! ([`super::OnScreen::above`]).

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::{Result, ensure};
use windows_sys::Win32::Foundation::{
    FILETIME, HWND, INVALID_HANDLE_VALUE, LPARAM, POINT, RECT, WAIT_TIMEOUT,
};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DWMWINDOWATTRIBUTE, DwmGetWindowAttribute,
};
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Pipes::GetNamedPipeServerProcessId;
use windows_sys::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    WaitForSingleObject,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_EXSTYLE, GetClientRect, GetForegroundWindow, GetWindowLongW,
    GetWindowThreadProcessId, HWND_TOPMOST, IsIconic, IsWindowVisible, SWP_ASYNCWINDOWPOS,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetForegroundWindow, SetWindowPos, WS_EX_TOPMOST,
};
use windows_sys::core::BOOL;
use zootr_game::platform::pipe;
use zootr_services::config::Target;

use super::{Frame, Listed, OnScreen, Window};

/// Who served each pipe last, asked again only once it's gone: asking is a
/// connection to the game.
static FOUND: Mutex<Option<Server>> = Mutex::new(None);

struct Server {
    pipe: PathBuf,
    process: Process,
}

/// The process serving `target`'s bridge, and those it started. None while
/// no game serves it.
pub fn pids(target: &Target) -> Result<Vec<i32>> {
    let Some(pipe) = &target.bridge else {
        return Ok(Vec::new());
    };
    let Some(server) = server(pipe) else {
        return Ok(Vec::new());
    };
    let parents = parents()?;
    Ok(super::family(Some(server), |pid| children(pid, &parents)))
}

fn server(pipe: &Path) -> Option<u32> {
    let mut found = FOUND.lock().unwrap();
    let kept = (found.as_ref()).filter(|s| s.pipe == pipe && s.process.runs());
    if let Some(kept) = kept {
        return Some(kept.process.pid);
    }
    let process = serving(pipe).and_then(Process::open);
    *found = process.map(|process| Server {
        pipe: pipe.to_path_buf(),
        process,
    });
    Some(found.as_ref()?.process.pid)
}

/// The process at the other end of the pipe at `path`.
fn serving(path: &Path) -> Option<u32> {
    let pipe = pipe::open(path).ok()?;
    let mut pid = 0;
    // SAFETY: an open pipe's handle, and room for the number it answers.
    let got = unsafe { GetNamedPipeServerProcessId(pipe.as_raw_handle(), &mut pid) };
    (got != 0).then_some(pid)
}

/// A process, held open: its number stays its own while it is.
struct Process {
    pid: u32,
    handle: OwnedHandle,
}

impl Process {
    fn open(pid: u32) -> Option<Self> {
        let access = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE;
        // SAFETY: a handle that's opened is this struct's alone to close.
        let handle = unsafe {
            let handle = OpenProcess(access, 0, pid);
            (!handle.is_null()).then(|| OwnedHandle::from_raw_handle(handle))?
        };
        Some(Self { pid, handle })
    }

    fn runs(&self) -> bool {
        // SAFETY: the handle is open, and may be waited on.
        unsafe { WaitForSingleObject(self.handle.as_raw_handle(), 0) == WAIT_TIMEOUT }
    }

    /// When it started, in the system's own count.
    fn started(&self) -> Option<u64> {
        let [mut start, mut end, mut kernel, mut user] = [FILETIME::default(); 4];
        // SAFETY: the handle is open, and each time has room.
        let got = unsafe {
            GetProcessTimes(
                self.handle.as_raw_handle(),
                &mut start,
                &mut end,
                &mut kernel,
                &mut user,
            )
        };
        let time = u64::from(start.dwHighDateTime) << 32 | u64::from(start.dwLowDateTime);
        (got != 0).then_some(time)
    }
}

/// Every process, with the number of the one that started it.
fn parents() -> Result<Vec<(u32, u32)>> {
    // SAFETY: the snapshot is closed once read, and the entry says its size.
    unsafe {
        let list = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        ensure!(
            list != INVALID_HANDLE_VALUE,
            "listing the processes: {}",
            std::io::Error::last_os_error()
        );
        let list = OwnedHandle::from_raw_handle(list);
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..std::mem::zeroed()
        };
        let mut all = Vec::new();
        let mut more = Process32FirstW(list.as_raw_handle(), &mut entry);
        while more != 0 {
            all.push((entry.th32ProcessID, entry.th32ParentProcessID));
            more = Process32NextW(list.as_raw_handle(), &mut entry);
        }
        Ok(all)
    }
}

/// The processes `pid` started, among `parents`. A process keeps the number
/// of a parent that's gone, which a later one may have been given: that one
/// started after its "child", so it isn't its parent.
fn children(pid: u32, parents: &[(u32, u32)]) -> Vec<u32> {
    let started = |pid| Process::open(pid)?.started();
    let Some(since) = started(pid) else {
        return Vec::new();
    };
    (parents.iter())
        .filter(|(child, parent)| *parent == pid && *child != pid)
        .filter(|(child, _)| started(*child).is_some_and(|at| at >= since))
        .map(|(child, _)| *child)
        .collect()
}

/// Why `target`'s game can't be found on screen, if it can't.
pub fn refused(target: Option<&Target>) -> Option<String> {
    super::unbridged(target?)
}

/// The largest window of `pids`', and the normal ones in front of it.
pub fn on_screen(pids: &[i32]) -> Result<Option<OnScreen>> {
    if pids.is_empty() {
        return Ok(None);
    }
    let listed = windows()?.into_iter().filter_map(|w| look(w, pids));
    Ok(super::find(listed.collect(), pids))
}

/// Gives window `id` the keyboard. The system refuses unless this app has
/// it ([`focused`]).
pub fn focus(id: u32) {
    // SAFETY: a window that's gone is refused.
    unsafe { SetForegroundWindow(handle(id)) };
}

/// Whether window `id` has the keyboard.
pub fn focused(id: u32) -> bool {
    // SAFETY: only reads which one has it.
    number(unsafe { GetForegroundWindow() }) == id
}

/// Puts the always-on-top window `id` in front of the `game`'s, if it's
/// behind: a game that's always on top too comes in front each time it's
/// focused.
pub fn over(id: u32, game: u32) -> Result<()> {
    let windows = windows()?;
    let at = |id| windows.iter().position(|w| number(*w) == id);
    let (Some(ours), Some(games)) = (at(id), at(game)) else {
        return Ok(());
    };
    if ours < games {
        return Ok(());
    }
    let only_order = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
    // SAFETY: a window that's gone is refused.
    let done = unsafe { SetWindowPos(handle(id), HWND_TOPMOST, 0, 0, 0, 0, only_order) };
    ensure!(done != 0, "{}", std::io::Error::last_os_error());
    Ok(())
}

/// Every window of every app, front to back, hidden ones too.
fn windows() -> Result<Vec<HWND>> {
    unsafe extern "system" fn take(window: HWND, list: LPARAM) -> BOOL {
        // SAFETY: `list` is the vector below, which outlives the call.
        unsafe { (*(list as *mut Vec<HWND>)).push(window) };
        1
    }
    let mut list: Vec<HWND> = Vec::new();
    // SAFETY: `take` runs only within this call.
    let done = unsafe { EnumWindows(Some(take), &raw mut list as LPARAM) };
    ensure!(done != 0, "{}", std::io::Error::last_os_error());
    Ok(list)
}

/// `window` as it shows, or none while it's hidden, minimized or on another
/// desktop. An always-on-top one isn't a normal window, unless it's one of
/// the game's, `pids`: fullscreen may make it one.
fn look(window: HWND, pids: &[i32]) -> Option<Listed> {
    let mut pid = 0;
    // SAFETY: each call only reads about the window, and fails once it's
    // gone.
    let (shows, topmost) = unsafe {
        GetWindowThreadProcessId(window, &mut pid);
        (
            IsWindowVisible(window) != 0 && IsIconic(window) == 0,
            GetWindowLongW(window, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0,
        )
    };
    let pid = i32::try_from(pid).ok()?;
    let cloaked: u32 = attribute(window, DWMWA_CLOAKED).unwrap_or(0);
    if !shows || cloaked != 0 || (topmost && !pids.contains(&pid)) {
        return None;
    }
    let picture = picture(window)?;
    // Without the see-through edge the system keeps round a window to
    // resize it by.
    let outer = attribute(window, DWMWA_EXTENDED_FRAME_BOUNDS).map_or(picture, |r| frame(&r));
    let listed = Listed {
        pid,
        window: Window {
            id: number(window),
            frame: picture,
        },
        outer,
    };
    (outer.area() > 0.0).then_some(listed)
}

/// What the desktop's compositor says of `window`.
fn attribute<T: Default>(window: HWND, which: DWMWINDOWATTRIBUTE) -> Option<T> {
    let mut value = T::default();
    // SAFETY: `value` is the size it's said to be.
    let got = unsafe {
        DwmGetWindowAttribute(
            window,
            which as u32,
            (&raw mut value).cast(),
            size_of::<T>() as u32,
        )
    };
    (got == 0).then_some(value)
}

/// What `window` draws in: the whole of it but its title bar and borders.
fn picture(window: HWND) -> Option<Frame> {
    let (mut size, mut at) = (RECT::default(), POINT::default());
    // SAFETY: each has room for its answer.
    let got =
        unsafe { GetClientRect(window, &mut size) != 0 && ClientToScreen(window, &mut at) != 0 };
    got.then(|| Frame {
        x: at.x.into(),
        y: at.y.into(),
        ..frame(&size)
    })
}

fn frame(rect: &RECT) -> Frame {
    Frame {
        x: rect.left.into(),
        y: rect.top.into(),
        width: (rect.right - rect.left).into(),
        height: (rect.bottom - rect.top).into(),
    }
}

/// A window's handle as a number, and back: only its low 32 bits count.
fn number(window: HWND) -> u32 {
    window as usize as u32
}

fn handle(id: u32) -> HWND {
    id as i32 as isize as HWND
}

#[cfg(test)]
mod tests {
    use std::sync::MutexGuard;

    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, SW_HIDE, SW_SHOWMINNOACTIVE, SW_SHOWNOACTIVATE, ShowWindow,
        WS_EX_NOACTIVATE, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_VISIBLE,
    };
    use windows_sys::w;

    use super::*;
    use crate::live::pipe::tests::serve;

    /// One test's windows at a time: they're all this process's.
    static DESKTOP: Mutex<()> = Mutex::new(());

    fn desktop() -> MutexGuard<'static, ()> {
        DESKTOP.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A window of this test's own, closed as it's dropped.
    struct Opened(HWND);

    impl Opened {
        fn at(x: i32, size: (i32, i32), style: u32, ex: u32) -> Self {
            // SAFETY: the system's own class, with nothing passed to it.
            let window = unsafe {
                CreateWindowExW(
                    ex | WS_EX_NOACTIVATE,
                    w!("STATIC"),
                    w!("zootr test"),
                    style | WS_VISIBLE,
                    x,
                    100,
                    size.0,
                    size.1,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null(),
                )
            };
            assert!(!window.is_null(), "{}", std::io::Error::last_os_error());
            Self(window)
        }

        fn id(&self) -> u32 {
            number(self.0)
        }

        fn show(&self, how: i32) {
            // SAFETY: the window is this test's.
            unsafe { ShowWindow(self.0, how) };
        }
    }

    impl Drop for Opened {
        fn drop(&mut self) {
            // SAFETY: the window is this test's.
            unsafe { DestroyWindow(self.0) };
        }
    }

    fn me() -> i32 {
        std::process::id() as i32
    }

    #[test]
    fn the_picture_is_inside_the_title_bar_and_borders() {
        let _one = desktop();
        let game = Opened::at(100, (640, 480), WS_OVERLAPPEDWINDOW, 0);
        let seen = on_screen(&[me()]).unwrap().unwrap();
        let (picture, outer) = (seen.game.frame, seen.outer);
        assert_eq!(seen.game.id, game.id());
        assert!(picture.y > outer.y + 10.0, "{picture:?} in {outer:?}");
        assert!(picture.x >= outer.x && picture.width <= outer.width);
        assert!(picture.height < outer.height);
        for hidden in [SW_HIDE, SW_SHOWMINNOACTIVE] {
            game.show(hidden);
            assert!(on_screen(&[me()]).unwrap().is_none(), "{hidden}");
            game.show(SW_SHOWNOACTIVATE);
            assert!(on_screen(&[me()]).unwrap().is_some());
        }
    }

    #[test]
    fn a_normal_window_in_front_covers_the_game_and_a_floating_one_doesnt() {
        let _one = desktop();
        let game = Opened::at(100, (640, 480), WS_POPUP, 0);
        let cover = Opened::at(200, (200, 100), WS_POPUP, 0);
        let seen = on_screen(&[me()]).unwrap().unwrap();
        assert_eq!(seen.game.id, game.id());
        assert_eq!(seen.outer, seen.game.frame, "it has no borders");
        let covers = look(cover.0, &[]).unwrap().outer;
        assert!(seen.above.contains(&covers), "{:?}", seen.above);
        // An overlay is no cover, but a game may be always on top too.
        let floats = Opened::at(300, (200, 100), WS_POPUP, WS_EX_TOPMOST);
        assert!(look(floats.0, &[]).is_none());
        assert!(look(floats.0, &[me()]).is_some());
    }

    #[test]
    fn an_overlay_comes_back_in_front_of_a_game_thats_always_on_top() {
        let _one = desktop();
        let overlay = Opened::at(200, (200, 100), WS_POPUP, WS_EX_TOPMOST);
        let game = Opened::at(100, (640, 480), WS_POPUP, WS_EX_TOPMOST);
        let first = || {
            let ours = [overlay.id(), game.id()];
            (windows().unwrap().into_iter().map(number)).find(|id| ours.contains(id))
        };
        assert_eq!(first(), Some(game.id()));
        over(overlay.id(), game.id()).unwrap();
        assert_eq!(first(), Some(overlay.id()));
    }

    #[test]
    fn a_game_its_launcher_listens_for_is_found() {
        let name = format!("zootr-window-launcher-{}", std::process::id());
        let _bridge = serve(&name);
        let mut game = std::process::Command::new("ping")
            .args(["-n", "60", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let target = Target {
            bridge: Some(name.into()),
            ..Target::default()
        };
        let found = pids(&target).unwrap();
        game.kill().unwrap();
        game.wait().unwrap();
        assert_eq!(found[0], me(), "who listens is first");
        assert!(found.contains(&(game.id() as i32)), "{found:?}");
        // Still known, with the pipe's one end taken.
        assert_eq!(pids(&target).unwrap()[0], me());
    }

    #[test]
    fn an_older_process_isnt_its_child() {
        let me = std::process::id();
        let (_, parent) = *(parents().unwrap().iter())
            .find(|(pid, _)| *pid == me)
            .unwrap();
        // As when the parent it names went, and its number came to `me`.
        assert!(children(me, &[(parent, me)]).is_empty());
    }

    #[test]
    fn a_target_with_no_bridge_has_no_process() {
        assert!(pids(&Target::default()).unwrap().is_empty());
        assert!(refused(Some(&Target::default())).is_some());
    }
}
