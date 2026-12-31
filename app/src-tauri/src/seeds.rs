//! The seed commands: generate a seed, install one from History again,
//! restyle the installed one, rebuild a game, and take the mod off.

use std::path::PathBuf;

use anyhow::Context;
use serde::Serialize;
use specta::Type;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};
use zootr_game::progress;
use zootr_ids::settings::Settings;
use zootr_seed::generate;
use zootr_seed::generate::plando::PlandoOptions;
use zootr_seed::generate::preview::Preview;
use zootr_seed::share;
use zootr_services::config::Config;
use zootr_services::history::{History, Label, Summary};
use zootr_services::install::{Job, Place};
use zootr_services::playthroughs::Scope;

use crate::generating::Generating;
use crate::runs::changed;
use crate::{Res, blocking, text};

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
        let typed = share::typed(seed.as_deref(), &config.draft.settings, extras)?;
        // The folders are in before the styling, which deals their songs.
        let extras = typed.extras.styled(drafts, typed.seed)?;
        record(&app, steps, typed.seed, typed.settings, extras, install)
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
    test: zootr_services::config::TestSetup,
}

/// Reads a share code's settings and extras without generating a seed.
#[tauri::command]
#[specta::specta]
pub(crate) fn share_settings(code: String) -> Res<SharedBuild> {
    let shared = share::decode(&code).map_err(text)?;
    Ok(SharedBuild {
        seed: shared.seed.map(|seed| seed.to_string()),
        pins: shared.extras.place.len(),
        test: zootr_services::config::TestSetup::from_extras(&shared.extras),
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
        let ap = zootr_ap::ApSeed::read(&path)?;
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
    let job = Job {
        seed,
        settings: &settings,
        extras: &extras,
        frozen: None,
        place,
        run: None,
    };
    let built = generating.build(steps, job);
    let summary = built.and_then(|r| {
        let r = r.context("a new seed is always built")?;
        History::record(settings, extras, Label::default(), r, install)
    });
    // A stopped install that took the mod off changed it too.
    if install {
        changed(app);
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
        generate::plando::options(&config.romfs()?, &draft.settings, &draft.place)
    })
    .await
}

/// How many checks the draft of `scope` deals, how many of them the shuffle
/// moves, and how many hold something other than junk. The numbers a seed's
/// summary gives, read before it's dealt.
#[tauri::command]
#[specta::specta]
pub(crate) async fn seed_preview(scope: Scope) -> Res<Preview> {
    blocking(move || {
        let config = Config::load()?;
        let draft = crate::runs::scoped(&scope, &config)?;
        generate::preview::preview(&config.romfs()?, &draft.settings, &draft.place)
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
    let generating = app.state::<Generating>();
    let job = Job {
        seed,
        settings: &settings,
        extras: &extras,
        frozen: Some(&report),
        place: Place::Reinstall { test: false },
        run: None,
    };
    let built = generating.build(steps, job);
    // Loaded again: History may have changed during the build.
    let done = built.and_then(|_| {
        History::edit(|history| {
            history.get(id)?;
            history.install(Some(id));
            Ok(())
        })
    });
    // A stopped install that took the mod off changed it too.
    changed(app);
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
        let off = || {
            let forgot = History::edit(|history| {
                history.install(None);
                Ok(())
            });
            changed(&app);
            forgot
        };
        zootr_services::install::uninstall(&Config::load()?.targets, off)?;
        log::info!("Took the mod off every target");
        Ok(())
    })
    .await
}
