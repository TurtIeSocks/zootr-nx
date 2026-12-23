//! The seed commands: generate a seed, install one from History again,
//! restyle the installed one, rebuild a game, and take the mod off.

use std::path::PathBuf;

use anyhow::{Context, anyhow};
use serde::Serialize;
use specta::Type;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};
use zootr::config::Config;
use zootr::generate;
use zootr::generate::plando::PlandoOptions;
use zootr::history::{History, Label, Summary};
use zootr::playthroughs::Scope;
use zootr::progress;
use zootr::settings::Settings;
use zootr::share;

use crate::generating::{Generating, Place};
use crate::{Res, archipelago, blocking, items, romfs, text};

/// Generate a seed with the current settings and test setup, and install
/// it when `install`, else only add it to History. A blank seed is random.
/// A share code brings its own settings and extras, and its seed unless
/// it names none.
#[tauri::command]
#[specta::specta]
pub(crate) async fn generate(
    app: AppHandle,
    seed: Option<String>,
    install: bool,
    steps: Channel<progress::StepEvent>,
) -> Res<Summary> {
    blocking(move || {
        let config = Config::load()?;
        let (extras, drafts) = (config.extras(), config.drafts());
        let (overlays, music_folders, n64_rom) = (
            extras.overlays.clone(),
            extras.music_folders.clone(),
            extras.n64_rom.clone(),
        );
        let (seed, settings, extras) = match seed.as_deref().map(str::trim) {
            Some(code) if share::is_code(code) => {
                let shared = share::decode(code)?;
                let seed = shared.seed.unwrap_or_else(zootr::rng::time_seed);
                (seed, shared.settings, shared.extras)
            }
            None | Some("") => (zootr::rng::time_seed(), config.draft.settings, extras),
            Some(s) => (
                s.parse().map_err(|_| anyhow!("A seed is a whole number"))?,
                config.draft.settings,
                extras,
            ),
        };
        // A share code leaves colors, music and mods out: the seed takes
        // this machine's. The folders before the styling, which deals
        // their songs.
        let extras = generate::Extras {
            overlays,
            music_folders,
            n64_rom,
            ..extras
        }
        .styled(drafts, seed)?;
        record(&app, steps, seed, settings, extras, install)
    })
    .await
}

/// What a share code builds with, read without building it.
#[derive(Serialize, Type)]
pub(crate) struct SharedBuild {
    /// Its seed, as text: none when it shares only the settings.
    seed: Option<String>,
    settings: Settings,
    /// How many checks its plando pins.
    pins: usize,
    test: zootr::config::TestSetup,
}

/// Reads a share code's settings and extras without generating a seed.
#[tauri::command]
#[specta::specta]
pub(crate) fn share_settings(code: String) -> Res<SharedBuild> {
    let shared = share::decode(&code).map_err(text)?;
    Ok(SharedBuild {
        seed: shared.seed.map(|seed| seed.to_string()),
        pins: shared.extras.place.len(),
        test: zootr::config::TestSetup::from_extras(&shared.extras),
        settings: shared.settings,
    })
}

/// Install one slot of an Archipelago multiworld from its `.apznx`. The
/// file brings its own settings, placements and seed.
#[tauri::command]
#[specta::specta]
pub(crate) async fn generate_ap(
    app: AppHandle,
    path: PathBuf,
    steps: Channel<progress::StepEvent>,
) -> Res<Summary> {
    blocking(move || {
        let ap = zootr::ap::ApSeed::read(&path)?;
        let (seed, settings) = (ap.seed, ap.full_settings());
        record(&app, steps, seed, settings, generate::Extras::ap(ap), true)
    })
    .await
}

/// Install a new seed and add it to the history.
pub(crate) fn record(
    app: &AppHandle,
    steps: Channel<progress::StepEvent>,
    seed: u64,
    settings: Settings,
    extras: generate::Extras,
    install: bool,
) -> anyhow::Result<Summary> {
    let place = if install {
        Place::Install
    } else {
        Place::Nowhere
    };
    let generating = app.state::<Generating>();
    let built = generating.build(steps, seed, &settings, &extras, None, place, None);
    let summary = built.and_then(|r| {
        let r = r.context("a new seed is always built")?;
        History::record(settings, extras, Label::default(), r, install)
    });
    // A stopped install that took the mod off changed it too.
    if install {
        app.state::<archipelago::Ap>().reset(app);
        app.state::<items::Items>().emit(app);
    }
    summary
}

/// What the plando draft of `scope` can pick from with its settings, and
/// why the deal refuses it, if it does.
#[tauri::command]
#[specta::specta]
pub(crate) async fn plando_options(scope: Scope) -> Res<PlandoOptions> {
    blocking(move || {
        let config = Config::load()?;
        let draft = crate::runs::scoped(&scope, &config)?;
        generate::plando::options(&romfs(&config)?, &draft.settings, &draft.place)
    })
    .await
}

/// Reinstall a history entry from its stored report, every placement
/// pinned.
#[tauri::command]
#[specta::specta]
pub(crate) async fn install(
    app: AppHandle,
    id: u32,
    steps: Channel<progress::StepEvent>,
) -> Res<()> {
    blocking(move || reinstall(&app, steps, id)).await
}

/// Install history entry `id` again.
fn reinstall(app: &AppHandle, steps: Channel<progress::StepEvent>, id: u32) -> anyhow::Result<()> {
    let history = History::load()?;
    let entry = history.get(id)?.clone();
    let report = || history.report(id);
    let (seed, settings, extras) = (entry.brief.seed, entry.settings, entry.extras);
    let place = Place::Reinstall { test: false };
    let generating = app.state::<Generating>();
    let built = generating.build(steps, seed, &settings, &extras, Some(&report), place, None);
    // Loaded again: History may have changed during the build.
    let done = built.and_then(|_| {
        History::edit(|history| {
            history.get(id)?;
            history.install(Some(id));
            Ok(())
        })
    });
    // A stopped install that took the mod off changed it too.
    app.state::<archipelago::Ap>().reset(app);
    app.state::<items::Items>().emit(app);
    done
}

/// Rebuild a target's game, its output each a detail of the rebuilding
/// step sent to `steps`. Fails unless the build has the installed hook
/// patch afterwards. Stop Generate stops it too.
#[tauri::command]
#[specta::specta]
pub(crate) async fn rebuild(
    app: AppHandle,
    name: String,
    steps: Channel<progress::StepEvent>,
) -> Res<()> {
    blocking(move || app.state::<Generating>().rebuild(steps, &name)).await
}

/// Take the mod off every target so the game runs vanilla.
#[tauri::command]
#[specta::specta]
pub(crate) async fn uninstall(app: AppHandle) -> Res<()> {
    blocking(move || {
        zootr::install::uninstall(&Config::load()?.targets)?;
        History::edit(|history| {
            history.install(None);
            Ok(())
        })?;
        log::info!("Took the mod off every target");
        app.state::<archipelago::Ap>().reset(&app);
        app.state::<items::Items>().emit(&app);
        Ok(())
    })
    .await
}
