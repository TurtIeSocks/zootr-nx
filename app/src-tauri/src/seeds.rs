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
use crate::{Res, archipelago, blocking, colors, items, romfs, text};

/// Generate a seed with the current settings and test setup, and install
/// it when `install`, else only add it to History. A blank seed is random.
/// A share code brings its own settings and extras.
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
        let overlays = extras.overlays.clone();
        let (seed, settings, extras) = match seed.as_deref().map(str::trim) {
            Some(code) if share::is_code(code) => {
                let shared = share::decode(code)?;
                (shared.seed, shared.settings, shared.extras)
            }
            None | Some("") => (generate::time_seed(), config.draft.settings, extras),
            Some(s) => (
                s.parse().map_err(|_| anyhow!("A seed is a whole number"))?,
                config.draft.settings,
                extras,
            ),
        };
        // A share code leaves colors, music and mods out: the seed takes
        // this machine's.
        let extras = generate::Extras {
            overlays,
            ..extras.styled(drafts, seed)?
        };
        record(&app, steps, seed, settings, extras, install)
    })
    .await
}

/// What a share code builds with, read without building it.
#[derive(Serialize, Type)]
pub(crate) struct SharedBuild {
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
fn record(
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
    let built = (app.state::<Generating>()).build(steps, seed, &settings, &extras, place, None);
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

/// Reinstall a history entry from its seed and settings.
#[tauri::command]
#[specta::specta]
pub(crate) async fn install(
    app: AppHandle,
    id: u32,
    steps: Channel<progress::StepEvent>,
) -> Res<()> {
    blocking(move || reinstall(&app, steps, id, false)).await
}

/// Reinstall the installed seed in the Colors and Audio drafts: the same
/// shuffle, painted and scored again. Its history entry keeps them.
#[tauri::command]
#[specta::specta]
pub(crate) async fn apply_cosmetics(
    app: AppHandle,
    steps: Channel<progress::StepEvent>,
) -> Res<()> {
    blocking(move || reinstall(&app, steps, colors::installed()?, true)).await
}

/// Install history entry `id` again, in the drafts' cosmetics when
/// `restyle`.
fn reinstall(
    app: &AppHandle,
    steps: Channel<progress::StepEvent>,
    id: u32,
    restyle: bool,
) -> anyhow::Result<()> {
    let entry = History::load()?.get(id)?.clone();
    let (seed, settings, mut extras) = (entry.brief.seed, entry.settings, entry.extras);
    if restyle {
        extras = extras.styled(Config::load()?.drafts(), seed)?;
    }
    // A restyle changes the extras, so only a plain reinstall can find the
    // seed in place already.
    let place = if restyle {
        Place::Install
    } else {
        Place::Reinstall
    };
    let built = (app.state::<Generating>()).build(steps, seed, &settings, &extras, place, None);
    // Loaded again: History may have changed during the build.
    let done = built.and_then(|_| {
        let mut history = History::load()?;
        history.get(id)?;
        if restyle {
            history.restyle(id, extras.colors, extras.audio, extras.drafts)?;
        }
        history.install(Some(id));
        history.save()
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
        generate::uninstall(&Config::load()?.targets)?;
        let mut history = History::load()?;
        history.install(None);
        history.save()?;
        log::info!("Took the mod off every target");
        app.state::<archipelago::Ap>().reset(&app);
        app.state::<items::Items>().emit(&app);
        Ok(())
    })
    .await
}
