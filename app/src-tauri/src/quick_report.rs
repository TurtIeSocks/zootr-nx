//! Quick reports: two left stick clicks in play save a report of the
//! moment, a frame and the bug report's zip, and the game goes on. A frame
//! is the game's art and a zip is what an issue gets, so the frame sits
//! beside the zip and never in it.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::Context;
use serde::Serialize;
use specta::Type;
use tauri::AppHandle;
use tauri_specta::Event as _;
use zootr_live::play;
use zootr_live::quick_report::{Clicks, latest, place};
use zootr_services::config::Config;
use zootr_services::history::History;
use zootr_services::report_bundle;

use crate::dev_panel::watched_game;
use crate::{Res, report, text, timeline, tracked};

/// How often the stick's clicks are read, as the overlays' watch does.
const READ: Duration = Duration::from_millis(100);
/// How long until it looks again with quick reports off, or no game.
const REST: Duration = Duration::from_secs(2);
/// The report's page and note: nobody typed them.
const PAGE: &str = "In play";
const NOTE: &str = "A quick report, saved by two left stick clicks.";

/// A quick report was saved in `folder`, or why it wasn't.
#[derive(Clone, Serialize, Type)]
pub(crate) struct QuickReport {
    folder: Option<PathBuf>,
    error: Option<String>,
}

impl tauri_specta::Event for QuickReport {
    const NAME: &'static str = "quick-report";
}

/// Listens for the clicks for as long as the app is open.
pub(crate) fn listen(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let mut clicks = Clicks::default();
        loop {
            let on = Config::load().is_ok_and(|c| c.quick_reports);
            let read = on.then(|| watched_game().and_then(|dev| dev.stick()));
            let Some(Ok(stick)) = read else {
                clicks = Clicks::default();
                std::thread::sleep(REST);
                continue;
            };
            if clicks.read(stick.clicks, Instant::now()) {
                tell(&app, save(&app));
            }
            std::thread::sleep(READ);
        }
    });
}

/// Says how a report went, in the log and to the app's window.
fn tell(app: &AppHandle, saved: anyhow::Result<PathBuf>) {
    let said = match saved {
        Ok(folder) => {
            log::info!("Quick report saved in {}", folder.display());
            QuickReport {
                folder: Some(folder),
                error: None,
            }
        }
        Err(e) => {
            log::error!("The quick report wasn't saved: {e:#}");
            QuickReport {
                folder: None,
                error: Some(format!("{e:#}")),
            }
        }
    };
    if let Err(e) = said.emit(app) {
        log::warn!("Couldn't say how the quick report went: {e}");
    }
}

/// Saves a report of the game as it is now, the frame first: what it shows
/// may be gone in a second. A part that can't be had is told in the zip and
/// the rest still gets in.
fn save(app: &AppHandle) -> anyhow::Result<PathBuf> {
    let dev = watched_game()?;
    let mut moment = place(&dev);
    let (run, seed) = tracked::playing(app)?.unzip();
    let seed = seed.flatten();
    let folder = report_bundle::quick_folder(run.as_deref().and_then(report::run_name).as_deref())?;
    if let Err(e) = frame(&folder) {
        log::warn!("The quick report has no frame: {e:#}");
        moment.push(format!("No frame: {e:#}"));
    }
    if let Some(id) = seed {
        match History::load().and_then(|h| timeline::of(app, &h, id)) {
            Ok(timeline) => moment.extend(latest(&timeline)),
            Err(e) => moment.push(format!("The latest checks couldn't be read: {e:#}")),
        }
    }
    let mut input = report::input(app, PAGE.into(), NOTE.into(), run.as_deref())?;
    input.moment = moment;
    report_bundle::write(&input, &folder.join("report.zip"))?;
    Ok(folder)
}

/// Saves the picked target's frame in `folder`.
fn frame(folder: &Path) -> anyhow::Result<()> {
    let target = Config::load()?.target()?;
    play::frame(&target, &folder.join("frame.png"))
}

/// Show the quick reports' folder in the system's file browser.
#[tauri::command]
#[specta::specta]
pub(crate) fn reveal_quick_reports() -> Res<()> {
    let dir = report_bundle::quick_reports().map_err(text)?;
    std::fs::create_dir_all(&dir)
        .with_context(|| format!("creating {}", dir.display()))
        .map_err(text)?;
    crate::show(&dir)
}
