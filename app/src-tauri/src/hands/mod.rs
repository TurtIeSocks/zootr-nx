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
use tauri::{AppHandle, Context, LogicalSize, Manager, RunEvent, WebviewWindow, Wry};
use zootr_devtools::app::wire::{Answer, Ask, At, PORT, SOCKET, Target, What};
use zootr_game::doors;

mod hidden;
mod input;
mod keys;
mod stand_ins;

pub(crate) use stand_ins::stand_in;

#[cfg(not(debug_assertions))]
compile_error!("a release build has no hands");

/// With no command for this long, whoever opened the app has forgotten it.
const IDLE: Duration = Duration::from_secs(15 * 60);

/// For a page to answer.
const PAGE: Duration = Duration::from_secs(15);

/// Waits until the page stops changing, or two seconds. True if it did.
const STILL: &str = include_str!("still.js");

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
        .js_init_script(include_str!("console.js"))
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
        What::See => page()?.hands("see()"),
        What::Shot { to, of } => page()?.shot(to, of),
        What::Hover(target) => page()?.act(|p| input::hover(p, p.at(target, false)?)),
        What::Click(target) => page()?.act(|p| input::click(p, p.at(target, true)?)),
        What::Drag { from, to } => page()?.act(|p| {
            let from = p.at(from, true)?;
            input::drag(p, from, p.at(to, false)?)
        }),
        What::Scroll { at, by } => page()?.act(|p| input::scroll(p, p.at(at, false)?, by)),
        What::Type(text) => page()?.act(|p| input::write(p, &text)),
        What::Key(key) => page()?.act(|p| input::press(p, keys::Key::named(&key)?)),
        What::Pick { target, value } => page()?.act(|p| p.pick(&target, &value)),
        What::Wait(text) => page()?.hands(&format!("wait({})", json!(text))),
        What::Console => page()?.eval("window.__zootrConsole ?? []"),
        What::Size { width, height } => {
            let page = page()?;
            page.0.set_size(LogicalSize::new(width, height))?;
            page.act(|_| Ok(()))?;
            page.eval("[innerWidth, innerHeight]")
        }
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

    /// Asks the page's own finder ([`page.js`](self)).
    fn hands(&self, js: &str) -> Result<Value> {
        self.eval(&format!("({}).{js}", include_str!("page.js").trim_end()))
    }

    /// Where `target` is. One to `press` has to be enabled.
    fn at(&self, target: Target, press: bool) -> Result<At> {
        match target {
            Target::At(at) => Ok(at),
            Target::Named(name) => {
                let at = self.hands(&format!("point({}, {press})", json!(name)))?;
                Ok(serde_json::from_value(at)?)
            }
        }
    }

    fn pick(&self, target: &str, value: &str) -> Result<()> {
        let closed = self.hands(&format!("pick({}, {})", json!(target), json!(value)))?;
        let Some(mark) = closed.as_str() else {
            return Ok(());
        };
        input::click(self, self.at(Target::Named(mark.into()), true)?)?;
        self.eval(STILL)?;
        match self.hands(&format!("option({})", json!(value))) {
            Ok(at) => input::click(self, serde_json::from_value(at)?),
            Err(e) => {
                self.act(|p| input::press(p, keys::Key::named("escape")?))?;
                Err(e)
            }
        }
    }

    fn shot(&self, to: PathBuf, of: Option<Target>) -> Result<Value> {
        let of = match of {
            None => None,
            Some(Target::At(_)) => bail!("a picture is of a name or a mark, not a place"),
            Some(Target::Named(name)) => {
                let rect = self.hands(&format!("rect({})", json!(name)))?;
                Some(serde_json::from_value::<[f64; 4]>(rect)?)
            }
        };
        let png = self.with(move |page, done| input::shot(page, of, done))?;
        std::fs::write(&to, png).with_context(|| to.display().to_string())?;
        Ok(json!(to))
    }

    /// Does `act`, and answers once the page has been still for a moment.
    fn act(&self, act: impl FnOnce(&Self) -> Result<()>) -> Result<Value> {
        act(self)?;
        let still = self.eval(STILL)?;
        Ok(json!({ "still": still }))
    }

    /// Refuses a place whose click opens a menu or a panel of the system's,
    /// which would open on the real screen.
    fn refuse_native(&self, element: &str) -> Result<()> {
        let native = "e?.closest('select, input[type=color], input[type=file]')?.tagName ?? null";
        let found = self.eval(&format!("(e => {native})({element})"))?;
        if let Some(tag) = found.as_str() {
            bail!("that opens the system's own menu for a <{tag}>: use `zootr app pick`");
        }
        Ok(())
    }
}
