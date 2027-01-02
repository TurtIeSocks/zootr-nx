//! The zootr window: Tauri commands over the crates below.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use anyhow::{Context, bail};
use baked::Icons;
use generating::Generating;
use live_tab::Live;
use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager};
use tauri_specta::{collect_commands, collect_events};
use zootr_edits::inventory;
use zootr_game::lock as lock_kept;
use zootr_game::platform;
use zootr_game::progress::{self, Run};
use zootr_ids::settings::SettingDef;
use zootr_ids::settings::favorites::{self, BuiltIn};
use zootr_seed::generate::{Door, RoundEvent, Spot, Start};
use zootr_services::config::Config;
use zootr_services::history::{self, History, View};

mod app_log;
mod archipelago;
mod audio;
mod baked;
mod bench;
mod boots;
mod checks;
mod colors;
mod dev_panel;
mod editor;
mod export;
mod generating;
mod goals;
#[cfg(all(debug_assertions, target_os = "macos"))]
mod hands;
mod items;
mod live_tab;
mod map;
mod map_dev;
mod map_ground;
mod measure;
mod pop_out;
mod quick_report;
mod report;
mod rescue;
mod run_log;
mod run_progress;
mod run_saves;
mod running;
mod runs;
mod save_editor;
mod seeds;
mod shared_answer;
mod slaying;
mod status;
mod targets;
mod timeline;
mod tracked;
mod ui;
mod update;

/// Where the bindings are written, from this crate's folder.
const BINDINGS: &str = "../src/bindings.ts";

/// Errors reach the UI as the whole chain on one line.
type Res<T> = Result<T, String>;

/// What a player reads of `e`. The log gets its whole chain.
fn text(e: anyhow::Error) -> String {
    log::error!("{e:#}");
    zootr_game::plain::shown(&e)
}

#[tauri::command]
#[specta::specta]
fn schema() -> Vec<SettingDef> {
    zootr_ap::marked()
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
async fn mod_files(path: PathBuf) -> Res<Option<zootr_content::overlay::Listing>> {
    blocking(move || zootr_content::overlay::list(&path)).await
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
        let mut config = Config {
            settings_version: zootr_ids::settings::SettingsVersion::CURRENT,
            ..config
        };
        zootr_services::config::favorites::check(&config.favorites)?;
        let mut notes = config.fix_mods_roots();
        notes.extend(zootr_ids::settings::fit_bottles(
            &mut config.draft.settings,
        )?);
        if let Some(game) = config
            .game
            .as_ref()
            .filter(|&g| old.game.as_ref() != Some(g))
        {
            zootr_game::game::prepare(game, None, &Run::silent())?;
        }
        config.check_steps(&old)?;
        // The UI's config never carries the tracker's options.
        Config::edit(|saved| {
            config.tracker = std::mem::take(&mut saved.tracker);
            *saved = config.clone();
            Ok(())
        })?;
        app_log::set_level(config.dev_tools);
        if game_art(&old) != game_art(&config) || old.game != config.game {
            app.state::<items::Items>().emit(&app);
        }
        Ok(notes)
    })
    .await
}

/// Locks `held`, a cache the app can build again. A panic while it was
/// held may have left it half changed, so a poisoned one starts over
/// from its default instead: one panic once poisoned the item grid, and
/// every read after it panicked too until the app was quit (#1769).
fn lock_fresh<T: Default>(held: &Mutex<T>) -> MutexGuard<'_, T> {
    held.lock().unwrap_or_else(|poisoned| {
        held.clear_poison();
        let mut fresh = poisoned.into_inner();
        *fresh = T::default();
        fresh
    })
}

/// The check hash `s` writes, as the pages send one: a JavaScript number
/// can't hold a u64.
fn check_hash(s: &str) -> anyhow::Result<u64> {
    s.parse().with_context(|| format!("{s} isn't a check"))
}

/// What `slot` holds for `key` (the dump it was read from, so a changed one
/// is read again), loaded into it by `load` when it holds
/// nothing or another key's.
fn held<K: PartialEq, T>(
    slot: &Mutex<Option<(K, Arc<T>)>>,
    key: K,
    load: impl FnOnce() -> anyhow::Result<T>,
) -> anyhow::Result<Arc<T>> {
    let mut slot = lock_fresh(slot);
    if let Some((had, kept)) = slot.as_ref()
        && *had == key
    {
        return Ok(kept.clone());
    }
    let loaded = Arc::new(load()?);
    *slot = Some((key, loaded.clone()));
    Ok(loaded)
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

#[tauri::command]
#[specta::specta]
async fn history() -> Res<View> {
    blocking(history::view).await
}

/// Held from a launch's check that its game isn't running until its mark
/// says it is, and across a save write's check and write, so a launch
/// never opens a save mid-write.
static GAME_GATE: Mutex<()> = Mutex::new(());

/// [`GAME_GATE`], held until dropped.
fn game_gate() -> MutexGuard<'static, ()> {
    lock_kept(&GAME_GATE)
}

/// A seed's spots with their logic, and the checks logic can't show a way into.
#[derive(Serialize, Type)]
struct Spoiler {
    spots: Vec<Spot>,
    events: Vec<RoundEvent>,
    unprovable: Vec<String>,
    start: Start,
    entrances: Vec<Door>,
    dogs: Vec<DogSpot>,
}

/// A moved dog and the area it's in.
#[derive(Serialize, Type)]
struct DogSpot {
    name: String,
    area: String,
}

#[tauri::command]
#[specta::specta]
async fn spoiler(id: u32) -> Res<Spoiler> {
    blocking(move || {
        let report = History::load()?.report(id)?;
        Ok(Spoiler {
            spots: report.spots,
            events: report.events,
            unprovable: report.unprovable,
            start: report.start.listed(),
            entrances: report.entrances,
            dogs: Vec::from_iter(report.dogs.into_iter().map(|(dog, spot)| DogSpot {
                name: dog.name(),
                area: spot.area,
            })),
        })
    })
    .await
}

#[tauri::command]
#[specta::specta]
async fn play(target: String) -> Res<()> {
    blocking(move || {
        let (opened, launching) = zootr_services::playthroughs::boot(&target, game_gate)?;
        std::thread::spawn(move || {
            zootr_services::turn::quits(|| opened.game_up());
            drop(launching);
        });
        Ok(())
    })
    .await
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
    config.chosen_dump().map(Path::to_owned)
}

/// The files of [`icon_dump`], refused as it is.
fn icon_romfs(config: &Config) -> anyhow::Result<ounce_romfs::Romfs> {
    icon_dump(config)?;
    config.romfs()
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

/// Shows `path` in the system's file browser.
fn show(path: &Path) -> Res<()> {
    platform::reveal(path).map_err(|e| format!("Couldn't show {}: {e:#}", path.display()))
}

/// Show a session log in the system's file browser.
#[tauri::command]
#[specta::specta]
fn reveal_log(path: PathBuf) -> Res<()> {
    if !path.starts_with(zootr_game::logging::logs().map_err(text)?) {
        return Err(format!("{} isn't a session log", path.display()));
    }
    show(&path)
}

/// Show the seed history's folder in the system's file browser.
#[tauri::command]
#[specta::specta]
fn reveal_history() -> Res<()> {
    let dir = History::folder().map_err(text)?;
    show(&dir)
}

/// Show a mod's folder in the system's file browser, for the Mods list.
#[tauri::command]
#[specta::specta]
fn reveal_mod(path: PathBuf) -> Res<()> {
    if !path.is_dir() {
        return Err(format!("{} isn't a folder", path.display()));
    }
    show(&path)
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
            status::status,
            update::build_info,
            update::restart,
            schema,
            built_in_favorites,
            config,
            mod_files,
            reveal_mod,
            set_config,
            seeds::generate,
            seeds::share_settings,
            seeds::generate_ap,
            seeds::install,
            seeds::rebuild,
            generating::stop_generate,
            seeds::uninstall,
            history,
            spoiler,
            play,
            targets::import_target,
            targets::export_target,
            targets::save_target,
            targets::read_target_file,
            targets::turn_hook_on,
            targets::check_target,
            targets::detect_target,
            seeds::plando_options,
            seeds::seed_preview,
            colors::colors_catalog,
            colors::colors_draw,
            colors::colors_follow,
            audio::audio_catalog,
            audio::custom_songs,
            audio::set_song_pools,
            save_editor::save_slots,
            save_editor::save_presets,
            save_editor::save_items,
            save_editor::dev_items,
            save_editor::dev_click,
            save_editor::save_click,
            save_editor::start_items,
            save_editor::start_arsenal,
            save_editor::start_click,
            save_editor::save_stage,
            save_editor::save_flags,
            save_editor::save_write,
            live_tab::live_state,
            live_tab::live_follow,
            live_tab::live_label,
            live_tab::live_mark,
            live_tab::live_mute,
            reveal_log,
            reveal_history,
            report::report_name,
            report::report_save,
            quick_report::reveal_quick_reports,
            export::export_name,
            export::export_save,
            export::share_without_seed,
            history_set_aside,
            runs::runs,
            runs::run_create,
            runs::run_update,
            runs::run_delete,
            runs::run_draft,
            runs::run_save_draft,
            runs::run_generate,
            runs::run_reroll,
            runs::run_restyle,
            runs::run_reinstall,
            runs::run_built_by,
            runs::run_launch,
            runs::run_reveal,
            run_progress::run_progress,
            boots::boots,
            boots::boot_reveal,
            run_saves::run_slots,
            run_saves::run_view_slot,
            run_saves::run_snapshots,
            run_saves::run_restore,
            app_log::app_log_state,
            app_log::app_log_write,
            run_log::run_log,
            checks::checks_state,
            checks::checks_mark,
            checks::checks_pick,
            checks::checks_read_hint,
            checks::checks_details,
            timeline::timeline,
            goals::goal_cards,
            goals::goal_text,
            goals::goal_view,
            goals::goal_click,
            items::items_state,
            items::items_options,
            items_icons,
            items::items_pop_out,
            map::map_state,
            bench::bench_shuffle,
            bench::bench_hold,
            bench::bench_install,
            bench::bench_details,
            bench::bench_opened,
            bench::bench_opened_round,
            map::plando_pins,
            map::map_game_rooms,
            map::map_game_links,
            map::map_floor_zones,
            map::map_objects,
            map_dev::link_drafts::map_link_drafts,
            map_dev::link_drafts::dev_covered_drafts,
            map_dev::link_drafts::dev_save_drafts,
            map_dev::fetch_drafts::dev_drop_fetched,
            map_ground::map_ground,
            map_ground::map_shown,
            map_ground::skins::map_skins,
            map_ground::map_floors,
            map_ground::drape::map_drape,
            map_ground::drape::map_heights,
            map_ground::paint::map_draft_outlines,
            map_ground::paint::map_drafts,
            map_ground::paint::map_drafts_stop,
            map_ground::paint::map_gaps,
            map_ground::paint::map_paint,
            map_ground::paint::map_paint_outline,
            map_ground::cover::map_covered,
            map_ground::paint::map_painted,
            map::map_hooks,
            map::map_pickups,
            map::map_here,
            map::map_camera,
            map::map_states,
            map::checks_nearby,
            map::map_unseen,
            map::map_pop_out,
            map::minimap_pop_out,
            map::dev_warp_check,
            map_dev::dev_logic,
            map_dev::watch::dev_logic_watch,
            map_dev::dev_check_card,
            map_dev::dev_check_sets,
            map_dev::dev_open,
            map_dev::dev_override_check,
            map_dev::dev_override_link,
            map_dev::clear::dev_clear_maps,
            map_dev::clear::dev_clears,
            map_dev::draw::dev_add_link,
            map_dev::draw::dev_change_link,
            map_dev::draw::dev_delete_link,
            map_dev::draw::dev_delete_zone,
            map_dev::cut::dev_cut,
            map_dev::cut::dev_halves,
            map_dev::join::dev_join,
            map_dev::join::dev_joins,
            map_dev::outline::dev_join_zones,
            map_dev::outline::dev_draw_zone,
            map_dev::outline::dev_draw_zones,
            map_dev::outline::dev_outline_zones,
            map_dev::outline::dev_share_zone,
            map_dev::draw::dev_name_switch,
            map_dev::draw::dev_review,
            map_dev::draw::dev_rule_check,
            map_dev::draw::dev_rule_words,
            map_dev::draw::dev_set_both,
            map_dev::draw::dev_set_ages,
            map_dev::draw::dev_place_link,
            map_dev::draw::dev_set_check,
            map_dev::draw::dev_set_exit_zone,
            map_dev::draw::dev_set_switch,
            map_dev::parts::dev_map_parts,
            map_dev::rooms::dev_map_outlines,
            map_dev::rooms::dev_map_rooms,
            map_dev::rooms::dev_set_checks,
            map_dev::rooms::dev_set_part_name,
            map_dev::rooms::dev_set_link,
            map_dev::parts::dev_warp_part,
            map_dev::shortcuts::dev_shortcuts,
            map_dev::shortcuts::dev_take_shortcut,
            map_dev::signs::dev_map_signs,
            map_dev::signs::dev_set_mapped,
            map_dev::undo::dev_undo,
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
            pop_out::modes_refused,
            pop_out::menu::overlays_menu,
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
            dev_panel::dev_warp_to,
            dev_panel::dev_hide,
            dev_panel::dev_age,
            dev_panel::dev_time,
            dev_panel::dev_give,
            dev_panel::dev_step,
            dev_panel::dev_value,
            dev_panel::dev_set,
            dev_panel::dev_switches,
            slaying::dev_slay,
            dev_panel::dev_apply,
            dev_panel::dev_goals,
            measure::abilities,
            measure::measured,
            measure::measure_start,
            measure::measure_stop,
            measure::measure_draw,
            measure::measure_clear,
            ui::ui_load,
            ui::ui_save,
        ])
        .events(collect_events![
            live_tab::LiveEvent,
            app_log::AppLogEvent,
            checks::ChecksEvent,
            checks::DoorsEvent,
            checks::KnownEvent,
            checks::MarkEvent,
            checks::RoomHintsEvent,
            checks::StandingEvent,
            checks::HintReadEvent,
            items::ItemsEvent,
            timeline::VisitEvent,
            quick_report::QuickReport,
            archipelago::ApEvent,
            runs::RunsChanged,
            measure::MeasureChanged,
            ui::UiShared,
            map_dev::watch::DevLogicChanged,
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
    // Before any window: on Wayland the app couldn't place its pop outs on
    // the game. GDK_BACKEND=wayland still picks it, without overlays.
    #[cfg(target_os = "linux")]
    gtk::gdk::set_allowed_backends("x11,*");
    let config = Config::load();
    app_log::install(config.as_ref().is_ok_and(|c| c.dev_tools));
    app_log::header(&config);
    #[cfg(debug_assertions)]
    if let Err(e) = export_bindings(Path::new(env!("CARGO_MANIFEST_DIR")).join(BINDINGS)) {
        log::warn!("Couldn't write the bindings: {e}");
    }
    let builder = commands();
    #[allow(unused_mut)]
    let mut context = update::context();
    let app = tauri::Builder::default();
    // A second launch of the installed app shows the first and quits, so
    // two never edit the runs at once. First, as the plugin asks. Dev
    // builds share its identifier, so they stay free to run beside it.
    #[cfg(not(debug_assertions))]
    let app = app.plugin(tauri_plugin_single_instance::init(|app, _, _| {
        show_main(app)
    }));
    let app = app
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build());
    // After the plugins it takes the place of, and before any window.
    #[cfg(all(debug_assertions, target_os = "macos"))]
    let app = if hands::on() {
        hands::hide(&mut context)?;
        hands::stand_in(app.plugin(hands::plugin()))
    } else {
        app
    };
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
                let name = request.uri().path().trim_start_matches('/');
                let (body, mime) = match name.strip_prefix(map_ground::PATH) {
                    Some(key) => (map_ground::serve(&app, key), "application/octet-stream"),
                    None => (app.state::<map::Pictures>().read(name), "image/png"),
                };
                responder.respond(served(body, mime, request.uri()));
            });
        })
        .register_asynchronous_uri_scheme_protocol(audio::SCHEME, |ctx, request, responder| {
            let app = ctx.app_handle().clone();
            std::thread::spawn(move || {
                let wav = audio::serve(&app.state::<audio::Customs>(), request.uri().path());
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
            app.manage(map_ground::Grounds::default());
            app.manage(map_ground::drape::Drapes::default());
            app.manage(map_ground::paint::Drafting::default());
            app.manage(audio::Customs::default());
            app.manage(map::Pictures::default());
            app.manage(map::Maps::default());
            app.manage(bench::Benches::default());
            app.manage(map_dev::DevLogics::default());
            app.manage(map_dev::undo::Edits::default());
            app.manage(map_dev::watch::Watched::default());
            app.manage(map_dev::rooms::KeptOutlines::default());
            app.manage(map_dev::parts::KeptParts::default());
            app.manage(colors::ColorPreviews::default());
            app.manage(dev_panel::Places::default());
            app.manage(slaying::Fight::default());
            app.manage(dev_panel::Labels::default());
            app.manage(measure::Tape::default());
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
            // A save a swap left in a target's folder goes back to its run.
            let handle = app.handle().clone();
            std::thread::spawn(move || runs::check_loans(handle));
            app.manage(Live::new(app.handle().clone()));
            quick_report::listen(app.handle());
            Ok(app.state::<Live>().watch(app.handle())?)
        })
        .build(context)?
        .run(|app, event| {
            // Before the process goes, so no enemy is left at 0.
            if let tauri::RunEvent::Exit = event {
                app.state::<slaying::Fight>().stop();
            }
        });
    Ok(())
}

/// Brings the main window to the front.
#[cfg_attr(debug_assertions, allow(dead_code))]
fn show_main(app: &AppHandle) {
    let Some(window) = app.get_webview_window(pop_out::MAIN) else {
        return;
    };
    for shown in [window.unminimize(), window.show(), window.set_focus()] {
        if let Err(e) = shown {
            log::warn!("showing the window: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use anyhow::anyhow;

    use super::*;

    #[test]
    fn a_lock_a_panic_poisoned_starts_over_and_stays_usable() {
        let held = Mutex::new(Some(7));
        let poisoned = std::thread::scope(|s| {
            s.spawn(|| {
                let _held = held.lock().unwrap();
                panic!("a FakeGrid half built");
            })
            .join()
        });
        assert!(poisoned.is_err() && held.is_poisoned());
        assert_eq!(*lock_fresh(&held), None, "what the panic left is dropped");
        *lock_fresh(&held) = Some(8);
        assert!(!held.is_poisoned());
        assert_eq!(*held.lock().unwrap(), Some(8));
    }

    /// A load that panics once must not break every read after it.
    #[test]
    fn a_keyed_cache_outlives_a_load_that_panicked() {
        let slot = Mutex::default();
        let panicked = std::thread::scope(|s| {
            s.spawn(|| {
                held(&slot, 1, || -> anyhow::Result<u8> {
                    panic!("a FakeDump torn")
                })
            })
            .join()
            .is_err()
        });
        assert!(panicked && slot.is_poisoned());
        assert_eq!(*held(&slot, 1, || Ok(7)).unwrap(), 7);
        assert_eq!(*held(&slot, 1, || Ok(8)).unwrap(), 7, "kept");
    }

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
    fn a_held_value_loads_once_a_key_and_a_failed_load_keeps_nothing() {
        let slot = Mutex::default();
        assert!(held(&slot, "old dump", || Err::<u8, _>(anyhow!("no FakeDump"))).is_err());
        assert!(slot.lock().unwrap().is_none());
        assert_eq!(*held(&slot, "old dump", || Ok(1)).unwrap(), 1);
        assert_eq!(*held(&slot, "old dump", || Ok(2)).unwrap(), 1);
        assert_eq!(*held(&slot, "new dump", || Ok(3)).unwrap(), 3);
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
