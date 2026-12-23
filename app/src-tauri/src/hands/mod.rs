//! Lets an agent use the app with nobody at the Mac noticing: `zootr app`
//! opens it with `ZOOTR_HANDS` naming a folder, and asks it things through
//! a socket there. Every window stays out of sight ([`hidden`]), and input
//! goes straight to the page ([`input`]), never through the system.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, anyhow, bail};
use objc2_web_kit::WKWebView;
use serde_json::{Value, json};
use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Context, Manager, RunEvent, WebviewWindow, Wry};
use zootr_devtools::app::wire::{Answer, Ask, PORT, SOCKET, What};
use zootr_game::doors;

mod hidden;
mod input;
mod stand_ins;

pub(crate) use stand_ins::stand_in;

#[cfg(not(debug_assertions))]
compile_error!("a release build has no hands");

/// With no command for this long, whoever opened the app has forgotten it.
const IDLE: Duration = Duration::from_secs(15 * 60);

/// For a page to answer.
const PAGE: Duration = Duration::from_secs(15);

static FOLDER: LazyLock<Option<PathBuf>> = LazyLock::new(doors::shut);

/// Whether an agent opened this app.
pub(crate) fn on() -> bool {
    FOLDER.is_some()
}

/// Hides the app before it makes its first window, and points it at its own
/// dev server.
pub(crate) fn hide(context: &mut Context) -> Result<()> {
    hidden::hide()?;
    let config = context.config_mut();
    for window in &mut config.app.windows {
        window.focusable = false;
    }
    if let Ok(port) = std::env::var(PORT) {
        config.build.dev_url = Some(format!("http://localhost:{port}").parse()?);
    }
    Ok(())
}

/// Readies each page as it's made, and answers the socket.
pub(crate) fn plugin() -> TauriPlugin<Wry> {
    tauri::plugin::Builder::new("hands")
        .on_webview_ready(|webview| {
            let readied = webview.with_webview(|page| {
                // SAFETY: on the Mac `inner` is the window's live WKWebView.
                hidden::ready(unsafe { &*page.inner().cast::<WKWebView>() });
            });
            if let Err(e) = readied {
                log::warn!("a page isn't ready for hands: {e}");
            }
        })
        .on_event(|app, event| {
            // Its main window is made by now.
            if let RunEvent::Ready = event
                && let Err(e) = listen(app.clone())
            {
                log::error!("no hands: {e:#}");
                app.exit(1);
            }
        })
        .build()
}

fn listen(app: AppHandle) -> Result<()> {
    let folder = FOLDER.as_ref().context("no folder for the socket")?;
    let path = folder.join(SOCKET);
    // One a crash left behind. A live one is refused by `zootr app start`.
    _ = std::fs::remove_file(&path);
    let socket = UnixListener::bind(&path).with_context(|| path.display().to_string())?;
    let last = Arc::new(Mutex::new(Instant::now()));
    let (idle, seen) = (app.clone(), last.clone());
    std::thread::spawn(move || {
        while seen.lock().unwrap().elapsed() < IDLE {
            std::thread::sleep(Duration::from_secs(5));
        }
        log::info!("no command in {IDLE:?}: quitting");
        idle.exit(0);
    });
    std::thread::spawn(move || {
        for stream in socket.incoming().flatten() {
            *last.lock().unwrap() = Instant::now();
            let app = app.clone();
            std::thread::spawn(move || {
                if let Err(e) = serve(&app, stream) {
                    log::debug!("hands: {e:#}");
                }
            });
        }
    });
    Ok(())
}

fn serve(app: &AppHandle, mut stream: UnixStream) -> Result<()> {
    let mut line = String::new();
    BufReader::new(&stream).read_line(&mut line)?;
    if line.is_empty() {
        // Only asking whether the app is up.
        return Ok(());
    }
    let ask: Ask = serde_json::from_str(&line)?;
    let quits = matches!(ask.what, What::Quit);
    let answer: Answer = answer(app, ask).map_err(|e| format!("{e:#}"));
    let mut line = serde_json::to_vec(&answer)?;
    line.push(b'\n');
    stream.write_all(&line)?;
    if quits {
        app.exit(0);
    }
    Ok(())
}

fn answer(app: &AppHandle, ask: Ask) -> Result<Value> {
    let page = || {
        let window = app.get_webview_window(&ask.window).with_context(|| {
            let open: Vec<_> = app.webview_windows().into_keys().collect();
            format!("no {} window is open, only {}", ask.window, open.join(", "))
        })?;
        Ok::<_, anyhow::Error>(Page(window))
    };
    match ask.what {
        What::Quit => Ok(Value::Null),
        What::State => {
            let (done, state) = channel();
            let handle = app.clone();
            app.run_on_main_thread(move || _ = done.send(hidden::state(&handle)))?;
            Ok(serde_json::to_value(state.recv_timeout(PAGE)??)?)
        }
        What::Answer(path) => {
            stand_ins::answer(path);
            Ok(Value::Null)
        }
        What::Eval(js) => page()?.eval(&js),
        What::Shot(to) => page()?.shot(to),
        What::Hover(at) => page()?.act(|p| input::hover(p, at)),
        What::Click(at) => page()?.act(|p| input::click(p, at)),
        What::Drag { from, to } => page()?.act(|p| input::drag(p, from, to)),
        What::Scroll { at, by } => page()?.act(|p| input::scroll(p, at, by)),
        What::Type(text) => page()?.act(|p| input::keys(p, &text)),
    }
}

/// One window's page.
struct Page(WebviewWindow);

impl Page {
    /// Runs `f` with the web view on the main thread, and waits for what it
    /// sends back.
    fn with<T: Send + 'static>(
        &self,
        f: impl FnOnce(&WKWebView, Box<dyn Fn(Result<T>) + Send>) + Send + 'static,
    ) -> Result<T> {
        let (done, answer) = channel();
        self.0.with_webview(move |page| {
            // SAFETY: on the Mac `inner` is the window's live WKWebView, and
            // Tauri runs this on the main thread.
            let page = unsafe { &*page.inner().cast::<WKWebView>() };
            f(page, Box::new(move |t| _ = done.send(t)));
        })?;
        answer.recv_timeout(PAGE).map_err(|e| match e {
            RecvTimeoutError::Timeout => anyhow!("the page didn't answer in {PAGE:?}"),
            RecvTimeoutError::Disconnected => anyhow!("the window closed"),
        })?
    }

    /// `f` on the main thread, done when it returns.
    fn now<T: Send + 'static>(
        &self,
        f: impl FnOnce(&WKWebView) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        self.with(move |page, done| done(f(page)))
    }

    fn eval(&self, js: &str) -> Result<Value> {
        let js = format!("return JSON.stringify(await ({js})) ?? 'null'");
        let text = self.with(move |page, done| input::run(page, &js, done))?;
        Ok(serde_json::from_str(&text)?)
    }

    fn shot(&self, to: PathBuf) -> Result<Value> {
        let png = self.with(input::shot)?;
        std::fs::write(&to, png).with_context(|| to.display().to_string())?;
        Ok(json!(to))
    }

    /// Does `act`, and answers once the page has been still for a moment.
    fn act(&self, act: impl FnOnce(&Self) -> Result<()>) -> Result<Value> {
        act(self)?;
        let still = self.eval(include_str!("still.js"))?;
        Ok(json!({ "still": still }))
    }

    /// Refuses a place whose click opens a menu or a panel of the system's,
    /// which would open on the real screen.
    fn refuse_native(&self, element: &str) -> Result<()> {
        let native = "e?.closest('select, input[type=color], input[type=file]')?.tagName ?? null";
        let found = self.eval(&format!("(e => {native})({element})"))?;
        if let Some(tag) = found.as_str() {
            bail!("that opens the system's own menu for a <{tag}>: set its value with `eval`");
        }
        Ok(())
    }
}
