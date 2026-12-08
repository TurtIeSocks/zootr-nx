//! The zootr window: Tauri commands over the `zootr` library.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{Context, anyhow, bail};
use baked::Icons;
use generating::{Generating, Place};
use live_tab::Live;
use ounce_formats::Romfs;
use serde::Serialize;
use specta::Type;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};
use tauri_specta::{collect_commands, collect_events};
use zootr::build;
use zootr::config::{Config, Target};
use zootr::gamedata::GameData;
use zootr::generate::plando::PlandoOptions;
use zootr::generate::{self, Door, RoundEvent, Spot, Start};
use zootr::history::{self, History, Label, Summary, View};
use zootr::inventory;
use zootr::platform;
use zootr::progress::{self, Run};
use zootr::settings::favorites::{self, BuiltIn};
use zootr::settings::{SettingDef, Settings};
use zootr::share;
use zootr_live::recorder;

mod app_log;
mod archipelago;
mod audio;
mod baked;
mod checks;
mod colors;
mod dev_panel;
mod editor;
mod generating;
mod items;
mod live_tab;
mod map;
mod map_dev;
mod pop_out;
mod report;
mod rescue;
mod runs;
mod save_editor;
mod targets;
mod timeline;
mod ui;
mod update;

/// Where the bindings are written, from this crate's folder.
const BINDINGS: &str = "../src/bindings.ts";

/// Errors reach the UI as the whole chain on one line.
type Res<T> = Result<T, String>;

/// What a player reads of `e`. The log gets its whole chain.
fn text(e: anyhow::Error) -> String {
    log::error!("{e:#}");
    zootr::plain::shown(&e)
}

#[derive(Serialize, Type)]
struct TargetStatus {
    name: String,
    app: bool,
    mod_dir: bool,
    running: bool,
    /// For a game that bakes the hook patch in at build time, whether its
    /// build has the installed one.
    #[serde(skip_serializing_if = "Option::is_none")]
    build: Option<Build>,
    /// What to warn when its mod folder holds another seed than the
    /// installed one.
    #[serde(skip_serializing_if = "Option::is_none")]
    foreign: Option<String>,
    /// Its last run crashed, so its next start runs without the hook.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    hook_off: bool,
}

#[derive(Serialize, Type)]
struct Build {
    status: build::Status,
    /// What the user is told, when the build isn't current.
    text: Option<String>,
    /// The target has a rebuild command.
    command: bool,
}

impl Build {
    fn of(target: &Target) -> Option<Build> {
        let status = build::status(target)?;
        Some(Build {
            text: status.text(&target.name),
            status,
            command: target
                .rebuild
                .as_ref()
                .is_some_and(|r| !r.command.is_empty()),
        })
    }
}

#[derive(Serialize, Type)]
struct Status {
    /// The game dump's path exists. Save already extracted it.
    game: bool,
    targets: Vec<TargetStatus>,
}

/// Polled, so off the main thread: it probes processes and user paths.
#[tauri::command]
#[specta::specta]
async fn status() -> Res<Status> {
    blocking(|| {
        let config = Config::load()?;
        let history = History::load().ok();
        let targets = config.targets.iter().map(|t| {
            let running = t.running();
            TargetStatus {
                name: t.name.clone(),
                app: t.app.exists(),
                mod_dir: t.mod_dir.is_dir(),
                running,
                build: Build::of(t),
                foreign: history.as_ref().and_then(|h| h.foreign_mod(t)),
                hook_off: !running && t.hook_held_off(),
            }
        });
        Ok(Status {
            game: config.game.is_some_and(|g| g.exists()),
            targets: targets.collect(),
        })
    })
    .await
}

#[tauri::command]
#[specta::specta]
fn schema() -> Vec<SettingDef> {
    zootr::settings::shown()
}

/// The favorites that come with the app, as the Favorites list shows them.
#[tauri::command]
#[specta::specta]
fn built_in_favorites() -> Vec<BuiltIn> {
    favorites::built_in()
}

#[tauri::command]
#[specta::specta]
fn config() -> Res<Config> {
    Config::load().map_err(text)
}

/// What the mod at `path` holds, for the Mods list, or `None` if the
/// folder is gone.
#[tauri::command]
#[specta::specta]
async fn mod_files(path: PathBuf) -> Res<Option<zootr::overlay::Listing>> {
    blocking(move || zootr::overlay::list(&path)).await
}

/// Refuse a changed test setup whose quest step names a quest or step the
/// game doesn't have, saying which. Setups already saved aren't read
/// again, and without a game dump there is nothing to check against.
fn check_steps(old: &Config, config: &Config) -> anyhow::Result<()> {
    let tests = |c: &'_ Config| {
        let saved = c
            .saved_tests
            .iter()
            .map(|(n, t)| (Some(n.clone()), t.clone()));
        std::iter::once((None, c.test.clone()))
            .chain(saved)
            .collect::<Vec<_>>()
    };
    let before = tests(old);
    let changed: Vec<_> = tests(config)
        .into_iter()
        .filter(|t| !t.1.progress.is_empty() && !before.contains(t))
        .collect();
    if changed.is_empty() || config.game.is_none() {
        return Ok(());
    }
    let gd = GameData::load(&romfs(config)?)?;
    for (name, setup) in changed {
        zootr::steps::parse_all(&gd, &setup.progress).with_context(|| match name {
            Some(name) => format!("the saved setup {name}"),
            None => "the test setup".to_owned(),
        })?;
    }
    Ok(())
}

/// Saves the config, and says which targets' mod folders it moved out of
/// the game's mods root.
#[tauri::command]
#[specta::specta]
async fn set_config(app: AppHandle, config: Config) -> Res<Vec<String>> {
    blocking(move || {
        // A new dump is extracted now, so a bad file fails at Save and the
        // first Generate doesn't wait on it. A dump already cached is reused.
        let old = Config::load()?;
        // The UI's config never carries the tracker's options, and its
        // settings are current.
        let mut config = Config {
            tracker: old.tracker.clone(),
            settings_version: zootr::settings::SettingsVersion::CURRENT,
            ..config
        };
        favorites::check(&config.favorites)?;
        let mut notes = config.fix_mods_roots();
        notes.extend(zootr::settings::fit_bottles(&mut config.draft.settings)?);
        if let Some(game) = config
            .game
            .as_ref()
            .filter(|&g| old.game.as_ref() != Some(g))
        {
            zootr::game::prepare(game, None, &Run::silent())?;
        }
        check_steps(&old, &config)?;
        config.save()?;
        app_log::set_level(config.dev_tools);
        if game_art(&old) != game_art(&config) || old.game != config.game {
            app.state::<items::Items>().emit(&app);
        }
        Ok(notes)
    })
    .await
}

/// The game files from the config's dump.
fn romfs(config: &Config) -> anyhow::Result<Romfs> {
    let game = config.game.as_ref().context("Set the game dump first")?;
    zootr::game::prepare(game, None, &Run::silent())
}

/// What `slot` holds, loaded into it by `load` the first time. Kept until
/// the app closes, so a changed dump takes a restart.
fn cached<T>(
    slot: &Mutex<Option<Arc<T>>>,
    load: impl FnOnce() -> anyhow::Result<T>,
) -> anyhow::Result<Arc<T>> {
    let mut slot = slot.lock().unwrap();
    if let Some(kept) = &*slot {
        return Ok(kept.clone());
    }
    let loaded = Arc::new(load()?);
    *slot = Some(loaded.clone());
    Ok(loaded)
}

/// The `zootr shuffle` command that Generate stands for, with the current
/// settings and test setup.
#[tauri::command]
#[specta::specta]
fn shuffle_command() -> Res<String> {
    let config = Config::load().map_err(text)?;
    let line = zootr_cli::cli::shuffle_command(&config.draft.settings, &config.extras());
    let colors = zootr::colors::args(&config.draft.colors).into_iter();
    let line = colors.fold(line, |line, c| format!("{line} --color {c}"));
    let audio = zootr::audio::args(&config.draft.audio).into_iter();
    Ok(audio.fold(line, |line, (f, v)| format!("{line} --{f} {v}")))
}

/// Run `f` off the UI thread.
async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
) -> Res<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())?
        .map_err(text)
}

/// Generate a seed with the current settings and test setup, and install
/// it when `install`, else only add it to History. A blank seed is random.
/// A share code brings its own settings and extras.
#[tauri::command]
#[specta::specta]
async fn generate(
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
struct SharedBuild {
    settings: Settings,
    /// How many checks its plando pins.
    pins: usize,
    test: zootr::config::TestSetup,
}

/// Reads a share code's settings and extras without generating a seed.
#[tauri::command]
#[specta::specta]
fn share_settings(code: String) -> Res<SharedBuild> {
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
async fn generate_ap(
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
    let built = (app.state::<Generating>()).build(steps, seed, &settings, &extras, place);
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

/// What the plando draft can pick from with the current settings, and why
/// the deal refuses it, if it does.
#[tauri::command]
#[specta::specta]
async fn plando_options() -> Res<PlandoOptions> {
    blocking(move || {
        let config = Config::load()?;
        generate::plando::options(
            &romfs(&config)?,
            &config.draft.settings,
            &config.draft.place,
        )
    })
    .await
}

/// Reinstall a history entry from its seed and settings.
#[tauri::command]
#[specta::specta]
async fn install(app: AppHandle, id: u32, steps: Channel<progress::StepEvent>) -> Res<()> {
    blocking(move || reinstall(&app, steps, id, false)).await
}

/// Reinstall the installed seed in the Colors and Audio drafts: the same
/// shuffle, painted and scored again. Its history entry keeps them.
#[tauri::command]
#[specta::specta]
async fn apply_cosmetics(app: AppHandle, steps: Channel<progress::StepEvent>) -> Res<()> {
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
    let built = (app.state::<Generating>()).build(steps, seed, &settings, &extras, place);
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
async fn rebuild(app: AppHandle, name: String, steps: Channel<progress::StepEvent>) -> Res<()> {
    blocking(move || app.state::<Generating>().rebuild(steps, &name)).await
}

/// Take the mod off every target so the game runs vanilla.
#[tauri::command]
#[specta::specta]
async fn uninstall(app: AppHandle) -> Res<()> {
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

#[tauri::command]
#[specta::specta]
async fn history() -> Res<View> {
    blocking(history::view).await
}

/// Change history and save it, giving what the change gave.
fn edit_history<T>(f: impl FnOnce(&mut History) -> anyhow::Result<T>) -> Res<T> {
    // Tick times write from the watcher's thread while commands write
    // marks: one at a time, or one's save drops the other's change.
    static EDITING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = EDITING.lock().unwrap_or_else(|e| e.into_inner());
    let mut history = History::load().map_err(text)?;
    let done = f(&mut history).map_err(text)?;
    history.save().map_err(text)?;
    Ok(done)
}

/// Delete seeds, starred ones too: how many it kept for being installed.
#[tauri::command]
#[specta::specta]
fn delete_seeds(ids: Vec<u32>) -> Res<u32> {
    edit_history(|h| Ok(h.remove(&ids)? as u32))
}

/// Star seeds so trimming and Clear pass them by, or unstar them.
#[tauri::command]
#[specta::specta]
fn star_seeds(ids: Vec<u32>, starred: bool) -> Res<()> {
    edit_history(|h| h.star(&ids, starred))
}

/// Name a seed and note what it's for.
#[tauri::command]
#[specta::specta]
fn label_seed(id: u32, label: Label) -> Res<()> {
    edit_history(|h| h.relabel(id, label))
}

/// Delete every seed but the installed and starred ones.
#[tauri::command]
#[specta::specta]
fn clear_history() -> Res<()> {
    edit_history(|h| {
        h.clear();
        Ok(())
    })
}

/// A seed's spots with their logic, and the checks logic can't show a way into.
#[derive(Serialize, Type)]
struct Spoiler {
    spots: Vec<Spot>,
    events: Vec<RoundEvent>,
    unprovable: Vec<String>,
    start: Start,
    entrances: Vec<Door>,
}

#[tauri::command]
#[specta::specta]
fn spoiler(id: u32) -> Res<Spoiler> {
    let history = History::load().map_err(text)?;
    let report = history.report(id).map_err(text)?;
    Ok(Spoiler {
        spots: report.spots,
        events: report.events,
        unprovable: report.unprovable,
        start: report.start,
        entrances: report.entrances,
    })
}

#[tauri::command]
#[specta::specta]
fn play(target: String) -> Res<()> {
    let config = Config::load().map_err(text)?;
    let Some(t) = config.targets.iter().find(|t| t.name == target) else {
        return Err(format!("No target named {target}"));
    };
    let args = t.launch_args(config.game.as_deref()).map_err(text)?;
    let env = t.launch_env().map_err(text)?;
    t.claim_settings().map_err(text)?;
    platform::open_game(&t.app, &args, &env, t.control.as_deref())
        .map_err(|e| format!("Couldn't open {}: {e:#}", t.app.display()))?;
    let t = t.clone();
    zootr::turn::plays(config.turn.clone(), move || t.running());
    Ok(())
}

/// Serves `<icon>.png` from the icons built out of the dump, at
/// `zootr-icon://localhost/<icon>.png`.
const ICONS: &str = "zootr-icon";

/// Whether the icons come from the dump: game assets on, and a dump set.
fn game_art(config: &Config) -> bool {
    config.game_assets && config.game.is_some()
}

/// The dump to read icons from, refused while game assets are off.
fn icon_dump(config: &Config) -> anyhow::Result<PathBuf> {
    if !config.game_assets {
        bail!("Turn on game assets in Settings first");
    }
    config.game.clone().context("Set the game dump first")
}

/// A file served to the UI as `mime`, or a 404 that the log says why of.
fn served(
    body: anyhow::Result<Vec<u8>>,
    mime: &str,
    uri: &tauri::http::Uri,
) -> tauri::http::Response<Vec<u8>> {
    let response = match body {
        // Any origin: the page fetches songs and masks with icons, and a
        // fetch or a CSS mask, unlike an <img>, is held to CORS against the
        // page's own scheme.
        Ok(body) => tauri::http::Response::builder()
            .header(tauri::http::header::CONTENT_TYPE, mime)
            .header(tauri::http::header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
            .body(body),
        Err(e) => {
            log::debug!("Nothing for {uri}: {e:#}");
            tauri::http::Response::builder().status(404).body(vec![])
        }
    };
    response.expect("a plain response")
}

/// Resolves once the icons are built, so the grid can say it's waiting.
#[tauri::command]
#[specta::specta]
async fn items_icons(app: AppHandle) -> Res<()> {
    blocking(move || app.state::<Icons>().folder().map(|_| ())).await
}

/// Show a session log in the system's file browser.
#[tauri::command]
#[specta::specta]
fn reveal_log(path: PathBuf) -> Res<()> {
    if !path.starts_with(recorder::logs().map_err(text)?) {
        return Err(format!("{} isn't a session log", path.display()));
    }
    platform::reveal(&path).map_err(|_| format!("Couldn't show {}", path.display()))
}

/// Show the seed history's folder in the system's file browser.
#[tauri::command]
#[specta::specta]
fn reveal_history() -> Res<()> {
    let dir = History::folder().map_err(text)?;
    platform::reveal(&dir).map_err(|_| format!("Couldn't show {}", dir.display()))
}

/// Move a history this build can't read aside, so the app starts a new
/// one. Gives where it went.
#[tauri::command]
#[specta::specta]
async fn history_set_aside() -> Res<PathBuf> {
    blocking(History::set_aside).await
}

fn commands() -> tauri_specta::Builder<tauri::Wry> {
    tauri_specta::Builder::new()
        .commands(collect_commands![
            status,
            update::build_info,
            schema,
            built_in_favorites,
            config,
            mod_files,
            set_config,
            generate,
            share_settings,
            generate_ap,
            install,
            rebuild,
            generating::stop_generate,
            uninstall,
            history,
            delete_seeds,
            star_seeds,
            label_seed,
            clear_history,
            spoiler,
            play,
            targets::import_target,
            targets::export_target,
            targets::save_target,
            targets::read_target_file,
            targets::turn_hook_on,
            shuffle_command,
            plando_options,
            colors::colors_catalog,
            colors::colors_draw,
            colors::colors_follow,
            apply_cosmetics,
            audio::audio_catalog,
            save_editor::save_slots,
            save_editor::save_presets,
            save_editor::save_items,
            save_editor::save_click,
            save_editor::start_items,
            save_editor::start_arsenal,
            save_editor::start_click,
            save_editor::save_stage,
            save_editor::save_flags,
            save_editor::save_write,
            live_tab::live_state,
            live_tab::live_label,
            live_tab::live_mark,
            live_tab::live_mute,
            reveal_log,
            reveal_history,
            report::report_name,
            report::report_save,
            history_set_aside,
            runs::runs,
            runs::run_create,
            runs::run_update,
            runs::run_delete,
            runs::run_draft,
            runs::run_save_draft,
            app_log::app_log_state,
            app_log::app_log_write,
            checks::checks_state,
            checks::checks_mark,
            checks::checks_pick,
            checks::checks_read_stone,
            checks::checks_details,
            timeline::timeline,
            items::items_state,
            items::items_options,
            items_icons,
            items::items_pop_out,
            map::map_state,
            map::plando_pins,
            map::map_here,
            map::map_unseen,
            map::map_pop_out,
            map::minimap_pop_out,
            map::dev_warp_check,
            map_dev::dev_logic,
            map_dev::dev_check_card,
            map_dev::dev_check_sets,
            map_dev::dev_open,
            map_dev::dev_override_check,
            map_dev::dev_override_link,
            map_dev::parts::dev_map_parts,
            map_dev::parts::dev_warp_part,
            pop_out::dev_pop_out,
            pop_out::pop_out_shape,
            pop_out::pop_out_reopen,
            pop_out::pop_out_typing,
            pop_out::pop_out_menu,
            pop_out::overlay_arrange,
            pop_out::overlay_arranging,
            pop_out::overlay_put_down,
            pop_out::overlay_spot,
            pop_out::drawer::minimap_drawer,
            pop_out::drawer::drawer_card,
            pop_out::drawer::drawer_fit,
            pop_out::drawer::drawer_shut,
            pop_out::dock_refused,
            archipelago::ap_state,
            archipelago::ap_connect,
            archipelago::ap_disconnect,
            archipelago::apworld_bundled,
            archipelago::save_apworld,
            dev_panel::game_options,
            dev_panel::dev_state,
            dev_panel::game_clock,
            dev_panel::dev_teleport,
            dev_panel::dev_actors,
            dev_panel::dev_warp,
            dev_panel::dev_nearby,
            dev_panel::dev_link,
            dev_panel::dev_hide,
            dev_panel::dev_age,
            dev_panel::dev_time,
            dev_panel::dev_give,
            dev_panel::dev_step,
            dev_panel::dev_value,
            dev_panel::dev_set,
            dev_panel::dev_switches,
            dev_panel::dev_apply,
            dev_panel::dev_goals,
            ui::ui_load,
            ui::ui_save,
        ])
        .events(collect_events![
            live_tab::LiveEvent,
            app_log::AppLogEvent,
            checks::ChecksEvent,
            checks::DoorsEvent,
            checks::RoomHintsEvent,
            checks::StandingEvent,
            checks::StoneReadEvent,
            items::ItemsEvent,
            timeline::VisitEvent,
            archipelago::ApEvent,
            ui::UiShared,
            pop_out::GameFrame,
            pop_out::Arranging,
            pop_out::Hovered,
            pop_out::DrawerCard,
            pop_out::PadPressed
        ])
        .constant("TRACKER_COLUMNS", inventory::COLUMNS)
        .constant("FLOAT_BAR", pop_out::BAR)
        .constant("TRACKER_MAX_GAP", inventory::MAX_GAP)
        .constant("STEPS", progress::names())
        // Only setting values (JSON numbers) and small counts reach this: the
        // u64 seeds and hashes go over as strings.
        .dangerously_cast_bigints_to_number()
        // One TS type per Rust type: the UI sends back what it was given.
        .disable_serde_phases()
}

/// Write `src/bindings.ts`, the commands and their types in TypeScript.
pub fn export_bindings(path: impl AsRef<Path>) -> Result<(), specta_typescript::Error> {
    // One generated file for every command: the size guard has nothing to split.
    let header = "// file-size-guard: generated by tauri-specta, one file for every command";
    commands().export(
        specta_typescript::Typescript::default().header(header),
        path,
    )
}

pub fn run() -> tauri::Result<()> {
    let config = Config::load();
    app_log::install(config.as_ref().is_ok_and(|c| c.dev_tools));
    app_log::header(&config);
    #[cfg(debug_assertions)]
    if let Err(e) = export_bindings(Path::new(env!("CARGO_MANIFEST_DIR")).join(BINDINGS)) {
        log::warn!("Couldn't write the bindings: {e}");
    }
    let builder = commands();
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build());
    #[cfg(target_os = "macos")]
    let app = app.plugin(tauri_nspanel::init());
    app.invoke_handler(builder.invoke_handler())
        .register_asynchronous_uri_scheme_protocol(colors::SCHEME, |ctx, request, responder| {
            let app = ctx.app_handle().clone();
            std::thread::spawn(move || {
                let uri = request.uri();
                let body = app
                    .state::<colors::ColorPreviews>()
                    .serve(uri.path(), uri.query().unwrap_or_default());
                let mime = body.as_ref().map_or("image/png", |(_, mime)| *mime);
                responder.respond(served(body.map(|(body, _)| body), mime, uri));
            });
        })
        .register_asynchronous_uri_scheme_protocol(ICONS, |ctx, request, responder| {
            let app = ctx.app_handle().clone();
            std::thread::spawn(move || {
                let png = (app.state::<Icons>()).read(request.uri().path().trim_start_matches('/'));
                responder.respond(served(png, "image/png", request.uri()));
            });
        })
        .register_asynchronous_uri_scheme_protocol(map::SCHEME, |ctx, request, responder| {
            let app = ctx.app_handle().clone();
            std::thread::spawn(move || {
                let png = (app.state::<map::Pictures>())
                    .read(request.uri().path().trim_start_matches('/'));
                responder.respond(served(png, "image/png", request.uri()));
            });
        })
        .register_asynchronous_uri_scheme_protocol(audio::SCHEME, |_, request, responder| {
            std::thread::spawn(move || {
                let wav = audio::serve(request.uri().path());
                responder.respond(served(wav, "audio/wav", request.uri()));
            });
        })
        .on_menu_event(|app, event| pop_out::menu_picked(app, event.id().as_ref()))
        .setup(move |app| {
            builder.mount_events(app);
            app_log::attach(app.handle());
            app.manage(archipelago::Ap::default());
            app.manage(checks::Checks::default());
            app.manage(items::Items::default());
            app.manage(Generating::default());
            app.manage(save_editor::Layout::default());
            app.manage(rescue::Rescues::default());
            app.manage(Icons::default());
            app.manage(map::Pictures::default());
            app.manage(map::Maps::default());
            app.manage(map_dev::DevLogics::default());
            app.manage(colors::ColorPreviews::default());
            app.manage(dev_panel::Places::default());
            app.manage(ui::UiFile::default());
            app.manage(pop_out::Placed::default());
            app.manage(pop_out::Drawer::default());
            app.manage(pop_out::Kept::default());
            pop_out::install_menu(app.handle())?;
            pop_out::close_with_main(app.handle());
            pop_out::reopen_kept(app.handle());
            // Built now, so the Items and Map tabs rarely wait on a new dump.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                if let Err(e) = handle.state::<Icons>().folder() {
                    log::debug!("Icons not built at startup: {e:#}");
                }
                if let Err(e) = handle.state::<map::Maps>().warm(&handle) {
                    log::debug!("Map not read at startup: {e:#}");
                }
            });
            app.manage(Live::new(app.handle().clone()));
            Ok(app.state::<Live>().watch(app.handle())?)
        })
        .run(update::context())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    #[test]
    fn an_error_logs_its_whole_chain() {
        app_log::install_bare();
        let shown = text(anyhow!("the FakeFile is gone").context("reading the FakeSave"));
        assert_eq!(shown, "reading the FakeSave: the FakeFile is gone");
        let lines = serde_json::to_value(app_log::app_log_state()).unwrap();
        let mut logged = lines["lines"].as_array().unwrap().iter();
        assert!(logged.any(
            |l| l["text"] == "reading the FakeSave: the FakeFile is gone" && l["level"] == "error"
        ));
    }

    #[test]
    fn a_cached_value_loads_once_and_a_failed_load_keeps_nothing() {
        let slot = Mutex::default();
        assert!(cached(&slot, || Err::<u8, _>(anyhow!("no FakeDump"))).is_err());
        assert!(slot.lock().unwrap().is_none());
        assert_eq!(*cached(&slot, || Ok(1)).unwrap(), 1);
        assert_eq!(*cached(&slot, || Ok(2)).unwrap(), 1);
    }

    #[test]
    fn a_changed_setup_with_a_bad_quest_step_is_refused_when_saved() {
        let dump = Path::new("../../dump/oot.nup");
        let setup = |line: &str| zootr::config::TestSetup {
            progress: vec![line.into()],
            ..Default::default()
        };
        let old = Config::default();
        let with = |test: zootr::config::TestSetup| Config {
            game: dump.exists().then(|| dump.to_path_buf()),
            test,
            ..Default::default()
        };
        // Nothing to read, or nothing new: nothing is checked.
        let good = with(setup("SageOfSpirit=Step02"));
        check_steps(&old, &good).unwrap();
        check_steps(&good, &good).unwrap();
        check_steps(&old, &Config::default()).unwrap();
        if !dump.exists() {
            return;
        }
        let bad = with(setup("SageOfSpirit=Step99"));
        let err = format!("{:#}", check_steps(&old, &bad).unwrap_err());
        assert!(
            err.contains("the test setup") && err.contains("Step99"),
            "{err}"
        );
        check_steps(&bad, &bad).unwrap();
        let saved = Config {
            saved_tests: BTreeMap::from([("Card".into(), setup("Nope=Step02"))]),
            ..with(Default::default())
        };
        let err = format!("{:#}", check_steps(&old, &saved).unwrap_err());
        assert!(
            err.contains("the saved setup Card") && err.contains("isn't a quest"),
            "{err}"
        );
    }

    #[test]
    fn icons_come_from_the_dump_only_with_game_assets_on() {
        let dump = PathBuf::from("oot.nup");
        let config = |game_assets, game: Option<&PathBuf>| Config {
            game_assets,
            game: game.cloned(),
            ..Default::default()
        };
        let off = config(false, Some(&dump));
        assert!(!game_art(&off));
        let err = format!("{:#}", icon_dump(&off).unwrap_err());
        assert!(err.contains("game assets"), "{err}");
        let no_dump = config(true, None);
        assert!(!game_art(&no_dump));
        assert!(icon_dump(&no_dump).is_err());
        let on = config(true, Some(&dump));
        assert!(game_art(&on));
        assert_eq!(icon_dump(&on).unwrap(), dump);
    }

    /// The page fetches songs from another scheme, so a response without
    /// this header fails as "Load failed".
    #[test]
    fn a_served_file_allows_any_origin() {
        let uri = "zootr-audio://localhost/fake-track.wav".parse().unwrap();
        let ok = served(Ok(vec![1]), "audio/wav", &uri);
        assert_eq!(ok.headers()["access-control-allow-origin"], "*");
    }

    /// Keeps the checked-in bindings in step with the commands.
    #[test]
    fn bindings_are_current() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(BINDINGS);
        let before = std::fs::read_to_string(&path).unwrap_or_default();
        export_bindings(&path).unwrap();
        assert_eq!(
            before,
            std::fs::read_to_string(&path).unwrap(),
            "bindings were stale; rerun"
        );
    }
}
