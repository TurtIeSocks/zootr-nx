//! `zootr app check`: every kind of input on a real instance, with the Mac
//! watched throughout. CI has no desktop to keep, so it's run by hand.

use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};

use super::instance::Instance;
use super::wire::{At, Mark, Target, What};

/// Something to use each kind of input on, over whatever page is up.
const BENCH: &str = include_str!("bench.js");
/// Things with names, and some that can't be used.
const NAMED: &str = include_str!("named.js");

pub(super) fn check() -> Result<()> {
    let app = Instance::named("check")?;
    app.forget_pid();
    let over = AtomicBool::new(false);
    let looks = AtomicUsize::new(0);
    std::thread::scope(|s| {
        let watch = s.spawn(|| watch(&app, &over, &looks));
        let used = app.start(true).and_then(|()| use_it(&app));
        over.store(true, Ordering::Relaxed);
        let kept = watch.join().expect("the watch doesn't panic");
        let stopped = app.stop();
        // Killed, it fails everything after: say that first.
        kept.and(used).and(stopped)
    })?;
    println!(
        "it never came forward or took a key, looked at {} times",
        looks.into_inner()
    );
    Ok(())
}

/// Looks from outside the app, as fast as the system answers, whether it's
/// in front, and ends it if it is.
fn watch(app: &Instance, over: &AtomicBool, looks: &AtomicUsize) -> Result<()> {
    let mut ours = None;
    while !over.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(50));
        if ours.is_none() {
            ours = app.pid();
            continue;
        }
        let front = front()?;
        if front == ours {
            app.kill()?;
            bail!("the app came to the front, so it was killed");
        }
        looks.fetch_add(1, Ordering::Relaxed);
    }
    Ok(())
}

/// The process in front, as the system has it.
fn front() -> Result<Option<u32>> {
    let ask = |args: &[&str]| -> Result<String> {
        let out = Command::new("lsappinfo").args(args).output()?;
        Ok(String::from_utf8(out.stdout)?)
    };
    let front = ask(&["front"])?;
    let pid = ask(&["info", "-only", "pid", front.trim()])?;
    let digits = pid.rsplit('=').next().unwrap_or_default();
    Ok(digits.trim().parse().ok())
}

fn use_it(app: &Instance) -> Result<()> {
    on_page(app, "main")?;
    named(app).context("things by their names")?;
    doors(app).context("its doors")?;
    // Each mode is a window of its own kind: one with a title bar, then a
    // floating panel, which asks for the keyboard while a field has focus.
    for mode in ["window", "floating"] {
        pop_out(app, mode).with_context(|| format!("the pop out as a {mode}"))?;
    }
    let state = app.state()?;
    println!("{}", serde_json::to_string(&state)?);
    ensure!(!state.active, "it became the active app");
    ensure!(
        !state.has_key && state.took_key == 0,
        "it took the keyboard"
    );
    ensure!(
        state.strays == 0,
        "it was sent {} keys or clicks",
        state.strays
    );
    for w in &state.windows {
        ensure!(!w.in_sight, "{} could be seen", w.label);
    }
    Ok(())
}

/// Uses things by the names they show, and is refused where it should be.
fn named(app: &Instance) -> Result<()> {
    let ask = |what| app.ask("main", what);
    let name = |name: &str| Target::Named(name.into());
    let pick = |target: &str, value: &str| What::Pick {
        target: target.into(),
        value: value.into(),
    };
    ask(What::Eval(NAMED.into()))?;
    ask(What::Wait("Bench twin".into()))?;
    let marks: Vec<Mark> = serde_json::from_value(ask(What::See)?)?;
    let twin = marks.iter().rfind(|m| m.name == "Bench twin");
    let twin = twin.context("`see` left out a button")?;
    for (what, why) in [
        (What::Click(name("Bench twin")), "2 things are named"),
        (What::Click(name("Bench off")), "is disabled"),
        (What::Click(name("Bench under")), "is covered by"),
        (What::Click(name("Bench none")), "nothing on the page"),
        (What::Click(name("Bench list")), "zootr app pick"),
        (pick("Bench list", "Third"), "only First, Second"),
    ] {
        let said = ask(what).err().map(|e| e.to_string());
        let said = said.with_context(|| format!("it did what {why:?} should stop"))?;
        ensure!(said.contains(why), "{said:?} doesn't say {why:?}");
    }
    ask(What::Click(name(&twin.at)))?;
    ask(What::Click(name("Bench far")))?;
    ask(pick("Bench list", "Second"))?;
    ask(pick("Bench color", "#12ab34"))?;
    ask(What::Eval("(bench.field.focus(), null)".into()))?;
    ask(What::Type("old".into()))?;
    let copied = copies()?;
    for key in ["cmd+a", "cmd+c"] {
        ask(What::Key(key.into()))?;
    }
    ask(What::Type("New 1!".into()))?;
    ask(What::Key("cmd+v".into()))?;
    ask(What::Key("Enter".into()))?;
    ensure!(copies()? == copied, "it changed the Mac's clipboard");
    let got = ask(What::Eval("[bench.said, bench.field.value]".into()))?;
    let want = json!([
        [
            "Bench twin",
            "Bench far",
            "b",
            "#12ab34",
            "true a",
            "true c",
            "true v",
            "false Enter",
            "New 1!old"
        ],
        "New 1!old"
    ]);
    ensure!(got == want, "the page got {got}, not {want}");
    let console = ask(What::Console)?.to_string();
    ensure!(
        console.contains("the bench is up"),
        "its console: {console}"
    );
    ask(What::Eval(
        "(bench.root.remove(), delete window.bench, null)".into(),
    ))?;
    println!("names: each found, or refused with its reason");
    Ok(())
}

/// How often the Mac's clipboard has changed. What's on it isn't read.
fn copies() -> Result<String> {
    let count = "ObjC.import('AppKit'); $.NSPasteboard.generalPasteboard.changeCount";
    let out = Command::new("osascript")
        .args(["-l", "JavaScript", "-e", count])
        .output()?;
    ensure!(out.status.success(), "the clipboard's count can't be read");
    Ok(String::from_utf8(out.stdout)?)
}

fn pop_out(app: &Instance, mode: &str) -> Result<()> {
    let eval = |window: &str, js: String| app.ask(window, What::Eval(js));
    let call = "window.__TAURI_INTERNALS__.invoke";
    app.keep_ui(&json!({ "dev": { "state": { "pop": { "mode": mode } } } }))?;
    eval("main", format!("{call}('dev_pop_out').then(() => null)"))?;
    app.drawn("dev")?;
    on_page(app, "dev")?;
    let menu = "import('/src/features/window-frame/mode-menu.ts').then(m => m.openModeMenu())";
    eval("dev", format!("{menu}.then(() => null)"))?;
    logged(app, "not opened, menu:")?;
    eval(
        "dev",
        format!("{call}('pop_out_typing', {{ typing: true }})"),
    )?;
    eval("dev", "new Promise(r => setTimeout(r, 300, null))".into())?;
    ensure!(
        app.state()?
            .windows
            .iter()
            .any(|w| w.label == "dev" && w.shown),
        "it isn't shown"
    );
    eval(
        "main",
        format!("{call}('plugin:window|close', {{ label: 'dev' }})"),
    )?;
    for _ in 0..50 {
        if app.state()?.windows.iter().all(|w| w.label != "dev") {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    bail!("it didn't close")
}

/// Asks for each thing that would open outside the app.
fn doors(app: &Instance) -> Result<()> {
    let call = |what: &str, with: Value| {
        let js = format!("window.__TAURI_INTERNALS__.invoke('{what}', {with})");
        app.ask("main", What::Eval(js))
    };
    let refused = |what: &str, with: Value| {
        let Err(e) = call(what, with) else {
            bail!("{what} wasn't refused");
        };
        ensure!(e.to_string().contains("`zootr app`"), "{what}: {e}");
        Ok(())
    };
    let open = || call("plugin:dialog|open", json!({ "options": {} }));
    ensure!(open()?.is_null(), "a dialog with no answer isn't cancelled");
    app.ask("main", What::Answer("/fake/picked".into()))?;
    ensure!(open()? == "/fake/picked", "a dialog lost its answer");
    ensure!(open()?.is_null(), "an answer was given twice");
    let link = "https://example.com/fake";
    call("plugin:opener|open_url", json!({ "url": link }))?;
    logged(app, &format!("not opened, link: {link}"))?;
    call("reveal_history", json!({}))?;
    logged(app, "not opened, file browser:")?;
    ensure!(
        call("plugin:updater|check", json!({}))?.is_null(),
        "it found an update"
    );
    refused("plugin:process|restart", json!({}))?;
    // A target set up here, as the welcome steps would.
    let mut config = call("config", json!({}))?;
    config["targets"] = json!([{
        "name": "Fake",
        "app": "/Applications/Fake.app",
        "mod_dir": "/fake/mods/zootr",
    }]);
    call("set_config", json!({ "config": config }))?;
    let kept = call("config", json!({}))?;
    let kept = kept["targets"][0]["app"].as_str().unwrap_or_default();
    ensure!(app.holds(kept), "a target points at {kept}");
    refused("play", json!({ "target": "Fake" }))?;
    println!("doors: every one stayed shut");
    Ok(())
}

fn logged(app: &Instance, line: &str) -> Result<()> {
    ensure!(app.log()?.contains(line), "the log has no {line:?}");
    Ok(())
}

/// Each kind of input on `window`'s page, checked from the page's side.
fn on_page(app: &Instance, window: &str) -> Result<()> {
    let ask = |what| app.ask(window, what);
    let read = |what: &str| ask(What::Eval(format!("window.bench.{what}")));
    let is = |what: &str, want: Value| {
        let got = read(what)?;
        ensure!(got == want, "{window}: {what} is {got}, not {want}");
        Ok(())
    };
    let button = At { x: 60.0, y: 30.0 };
    let field = At { x: 60.0, y: 90.0 };
    let list = At { x: 60.0, y: 160.0 };
    ask(What::Eval(BENCH.into()))?;
    is("focused()", json!(true))?;
    ask(What::Hover(button.into()))?;
    is("hovered()", json!(true))?;
    ask(What::Click(button.into()))?;
    is("clicks", json!(["pointerdown", "pointerup", "click"]))?;
    ask(What::Click(field.into()))?;
    ask(What::Type("Fake 7".into()))?;
    is("typed()", json!("Fake 7"))?;
    ask(What::Scroll {
        at: list.into(),
        by: 120,
    })?;
    is("scrolled() > 60", json!(true))?;
    ask(What::Drag {
        from: button.into(),
        to: list.into(),
    })?;
    is("dragged", json!([[60, 30], [60, 160]]))?;
    let before = read("frames")?.as_f64().context("no frame count")?;
    std::thread::sleep(Duration::from_secs(1));
    let frames = read("frames")?.as_f64().context("no frame count")? - before;
    ensure!(
        frames > 20.0,
        "{window}: it drew {frames} frames in a second"
    );
    let to = app.new_shot()?;
    app.ask(
        window,
        What::Shot {
            to: to.clone(),
            of: None,
        },
    )?;
    println!(
        "{window}: every input reached it, {frames} frames a second, {}",
        to.display()
    );
    ask(What::Eval("window.bench.gone()".into()))?;
    Ok(())
}
