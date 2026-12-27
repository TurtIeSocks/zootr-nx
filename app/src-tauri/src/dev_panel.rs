//! The dev panel's commands: what it picks from, and the requests it
//! sends the running game.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::Context;
use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr_game::known::MapName;
use zootr_game::placed;
use zootr_live::dev::{self, Dev, Place};
use zootr_live::live::actors::Hidden;
use zootr_live::live::{self, Memory};
use zootr_logic::check_names;
use zootr_services::config::{Config, Target};

use crate::running::Answers;
use crate::{Live, Res, blocking, held};

/// What the dev panel, the test setup and plando pick from.
#[derive(Serialize, Type)]
pub(crate) struct GameOptions {
    /// Every arrival point, both ages, in the order the panel lists them.
    places: Vec<dev::Arrival>,
    /// Child `MAP/SPOT`s a new game can start at.
    spawns: Vec<String>,
    /// Pouch item actors.
    items: Vec<String>,
    /// GameData names, sorted.
    names: Vec<String>,
    /// Each quest and its steps, in order.
    quests: BTreeMap<String, Vec<String>>,
    /// The values and quests the Values tab offers by a plain name.
    common: dev::Common,
}

/// Every arrival point, read from each dump once.
#[derive(Default)]
pub(crate) struct Places(Mutex<Option<(PathBuf, Arc<BTreeSet<Place>>)>>);

impl Places {
    pub(crate) fn get(&self, config: &Config) -> anyhow::Result<Arc<BTreeSet<Place>>> {
        held(&self.0, config.dump(), || dev::places(&config.romfs()?))
    }
}

/// A game attached to and kept, and through which target. The panel polls
/// every second, and attaching each time read and scanned all of `main` on
/// the Mac, and dropped the values' kept places.
type Attached = Mutex<Option<(Target, Arc<Dev>)>>;

/// The panel's and the map's.
static ATTACHED: Attached = Mutex::new(None);
/// The overlays' watch's own: a connection answers one read at a time, and
/// behind the map's long ones the watch waited seconds for its few words.
static WATCHED: Attached = Mutex::new(None);
/// The 3D map's own, for the camera it turns with: read many times a second,
/// so it neither waits on the panel nor holds it up.
static TURNED: Attached = Mutex::new(None);

/// Whether the harness started each target's game, held two seconds: `ps`
/// is slow beside a memory read, and the watch asks ten times a second.
static HARNESSED: Answers = Answers::standing(Duration::from_secs(2));

/// Whether `target`'s game was started by the harness, for an agent's run.
fn harnessed(target: &Target) -> bool {
    HARNESSED.at(target, Instant::now(), |target| {
        let pids = zootr_live::game_window::pids(target).unwrap_or_default();
        zootr_live::game_window::harnessed(&pids)
    })
}

/// The running game, through the picked target: the one attached before
/// while it still answers a read, or a new attach. Refused for a game the
/// harness started: an agent's run holds it, and the app's writes (a taken
/// button, a switch, a request) would play against it.
pub(crate) fn dev_game() -> anyhow::Result<Arc<Dev>> {
    attached(&ATTACHED)
}

/// [`dev_game`], through the overlays' watch's own connection.
pub(crate) fn watched_game() -> anyhow::Result<Arc<Dev>> {
    attached(&WATCHED)
}

/// [`dev_game`], through the 3D map's own connection for the camera.
pub(crate) fn turned_game() -> anyhow::Result<Arc<Dev>> {
    attached(&TURNED)
}

fn attached(kept: &Attached) -> anyhow::Result<Arc<Dev>> {
    let config = Config::load()?;
    let target = config.target()?;
    anyhow::ensure!(
        !harnessed(&target),
        "an agent's run holds the game, so the app leaves it alone"
    );
    let mut kept = kept.lock().unwrap();
    if let Some((was, dev)) = kept.as_ref()
        && *was == target
        && dev.game().u64(dev.global()).is_ok()
    {
        return Ok(dev.clone());
    }
    *kept = None;
    let game = live::Game::attach(&target)?;
    // Its values are read by names from the dump, which nothing has opened
    // yet when the app starts beside a running game with an overlay up.
    config.romfs()?;
    let dev = Arc::new(Dev::new(game)?);
    // A save made while the app hid the game's minimap would keep it hidden
    // after the app quit or crashed.
    if !crate::pop_out::hides_minimap()
        && let Err(e) = dev.hide_minimap(false)
    {
        log::debug!("The game's minimap can't be given back: {e:#}");
    }
    *kept = Some((target, dev.clone()));
    Ok(dev)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn game_options(app: AppHandle) -> Res<GameOptions> {
    blocking(move || {
        let config = Config::load()?;
        let romfs = config.romfs()?;
        let places = app.state::<Places>().get(&config)?;
        let gd = app.state::<Live>().gamedata(&config)?;
        let mut names: Vec<String> = gd.names().map(Into::into).collect();
        names.sort_unstable();
        let quests = zootr_ids::steps::quests(&gd);
        Ok(GameOptions {
            places: dev::arrivals(&places),
            spawns: zootr_game::world::destinations(&romfs)?
                .into_iter()
                .collect(),
            items: (zootr_game::items::scan(&romfs)?.into_iter())
                .map(|i| i.item.to_string())
                .chain(zootr_ids::progressive::ids())
                .collect(),
            names,
            common: dev::common(&gd, &quests),
            quests,
        })
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_state() -> Res<dev::State> {
    blocking(|| dev_game()?.state()).await
}

/// What the game's clock reads.
#[tauri::command]
#[specta::specta]
pub(crate) async fn game_clock() -> Res<dev::clock::Clock> {
    blocking(|| dev_game()?.clock()).await
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_teleport(place: String) -> Res<String> {
    blocking(move || Ok(dev_game()?.go(&Place::parse(&place)?)?.into())).await
}

/// One placement the panel's warp lists.
#[derive(Serialize, Type)]
pub(crate) struct DevActor {
    actor: String,
    /// Its instance hash, as text: a u64 doesn't fit a JavaScript number.
    hash: String,
    /// Its own `Name`, telling it from the actor's other placements.
    label: Option<String>,
    /// The check it is, by its hand-written name, when it's a named one.
    check: Option<String>,
    /// Where the map's files place it, for sorting by distance.
    pos: [f32; 3],
}

/// The check `hash` places, by its hand-written name.
fn check_name(hash: u64) -> Option<String> {
    check_names::of(hash).map(str::to_owned)
}

/// Every placement `map` has, for the panel's warp.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_actors(map: String) -> Res<Vec<DevActor>> {
    blocking(move || {
        let placed = placed::Map::open(&Config::load()?.romfs()?, &MapName::of(&map))?.actors();
        Ok(placed
            .into_iter()
            .map(|p| DevActor {
                check: p.hash.and_then(check_name),
                hash: p.hash.unwrap_or_default().to_string(),
                actor: p.name,
                label: p.label,
                pos: p.pose.at,
            })
            .collect())
    })
    .await
}

/// Where Link stands, for sorting the map's placements by distance.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_link() -> Res<[f32; 3]> {
    blocking(|| dev_game()?.link()).await
}

/// Warp Link to `at` on the map he's in, keeping his facing.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_warp_to(at: [f32; 3]) -> Res<String> {
    blocking(move || Ok(dev_game()?.warp(at)?.into())).await
}

/// Warp Link to `spot` of a placed actor of the map he's in.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_warp(actor: String, spot: dev::stand::Spot) -> Res<String> {
    blocking(move || {
        let config = Config::load()?;
        let target = actor.parse()?;
        let warped = dev::stand::warp(&*dev_game()?, &config.romfs()?, &target, spot)?;
        Ok(warped.to_string())
    })
    .await
}

/// A live actor a placement made, for the panel's Live actors.
#[derive(Serialize, Type)]
pub(crate) struct DevNear {
    /// The placement's hash, as text: a u64 doesn't fit a JS number.
    hash: String,
    actor: String,
    /// The placement's own `Name`, when the map's files have it: an actor
    /// a seed adds has none.
    label: Option<String>,
    /// The check it is, by its hand-written name, when it's a named one.
    check: Option<String>,
    distance: f32,
    hidden: Hidden,
}

/// Placements' own `Name`s by their hash.
type Named = Arc<BTreeMap<u64, String>>;

/// The [`Named`] of the map last asked about, by the dump and the map. The
/// panel asks every two seconds.
#[derive(Default)]
pub(crate) struct Labels(Mutex<Option<((PathBuf, MapName), Named)>>);

impl Labels {
    /// The labels of `map`'s placements in `config`'s dump.
    fn get(&self, config: &Config, map: MapName) -> anyhow::Result<Named> {
        held(&self.0, (config.dump(), map), || {
            let placed = placed::Map::open(&config.romfs()?, &map)?.actors();
            Ok((placed.into_iter())
                .filter_map(|p| Some((p.hash?, p.label?)))
                .collect())
        })
    }
}

/// The live actors placements made, nearest Link first.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_nearby(app: AppHandle) -> Res<Vec<DevNear>> {
    blocking(move || {
        let dev = dev_game()?;
        let near = dev.nearby(false)?.0;
        let labels = (app.state::<Labels>()).get(&Config::load()?, dev.map()?)?;
        Ok(near
            .into_iter()
            .filter_map(|n| {
                let hash = n.hash?;
                Some(DevNear {
                    hash: hash.to_string(),
                    label: labels.get(&hash).cloned(),
                    check: check_name(hash),
                    actor: n.name,
                    distance: n.distance,
                    hidden: n.hidden,
                })
            })
            .collect())
    })
    .await
}

/// Hide the live actors of these placements, or show them again. Answers
/// the hashes that had one.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_hide(hashes: Vec<String>, on: bool) -> Res<Vec<String>> {
    blocking(move || {
        let hashes = (hashes.iter())
            .map(|h| crate::check_hash(h))
            .collect::<anyhow::Result<Vec<u64>>>()?;
        let found = dev_game()?.hide(&hashes, on)?;
        Ok(found.into_iter().map(|h| h.to_string()).collect())
    })
    .await
}

/// Switch age, and say where Link lands.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_age(app: AppHandle) -> Res<String> {
    blocking(move || {
        let config = Config::load()?;
        let places = app.state::<Places>().get(&config)?;
        let aged = dev_game()?.switch_age(&config.romfs()?, &places)?;
        Ok(aged.to_string())
    })
    .await
}

/// Set the game's clock to `hour`, 0 to 23.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_time(hour: u32) -> Res<String> {
    blocking(move || Ok(dev_game()?.set_time(hour)?.to_string())).await
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_give(app: AppHandle, item: String, count: i32) -> Res<String> {
    blocking(move || {
        let (_, gd, grid) = crate::save_editor::loaded(&app)?;
        let pouch = zootr_services::save_editor::dealt(&grid.pouch, None)?;
        let held = dev_game()?.give(&gd, &pouch, &item, count)?;
        let count = held.unwrap_or(count);
        Ok(format!(
            "gave {item} ×{count}, open the menu again to see it"
        ))
    })
    .await
}

/// Move quest `challenge` to `step` through the game's quest system, as
/// its own scenes do. Writing its saved step leaves the quest where it was.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_step(app: AppHandle, challenge: String, step: String) -> Res<String> {
    blocking(move || {
        let gd = app.state::<Live>().gamedata(&Config::load()?)?;
        dev_game()?.stepped(&gd, &challenge, &step)?;
        Ok(format!("{challenge} moved to {step}"))
    })
    .await
}

/// What a GameData name is, the values it takes, its default and what the
/// game holds now. Reads memory only, so it needs no hook.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_value(app: AppHandle, name: String) -> Res<dev::Value> {
    blocking(move || {
        let config = Config::load()?;
        let gd = app.state::<Live>().gamedata(&config)?;
        let dev = dev_game().ok();
        dev::value_shown(&gd, name.trim(), dev.as_deref().map(Dev::game))
    })
    .await
}

/// Write a GameData value, or read it when `value` is empty. Refuses a
/// value the name doesn't take. Says the value it holds after.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_set(app: AppHandle, name: String, value: String) -> Res<String> {
    blocking(move || {
        let gd = app.state::<Live>().gamedata(&Config::load()?)?;
        let value = value.trim();
        if !value.is_empty() {
            gd.info(&name)?.check(&name, value)?;
        }
        let (dev, hash) = (dev_game()?, live::hash(&name)?);
        if !value.is_empty() {
            dev.game().set(hash, value)?;
        }
        Ok(format!("{name} = {}", dev.game().get(&gd, hash)?))
    })
    .await
}

/// Turn the dev switches on or off, and say what the game holds after.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_switches(switches: dev::Switches) -> Res<dev::Switches> {
    blocking(move || {
        let dev = dev_game()?;
        dev.set_switches(switches)?;
        dev.switches()
    })
    .await
}

/// Apply a saved test setup live, saying what it did.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_apply(app: AppHandle, name: String) -> Res<dev::Applied> {
    blocking(move || {
        let config = Config::load()?;
        let setup = (config.saved_tests.get(&name))
            .with_context(|| format!("no saved test setup is named {name}"))?;
        apply(&app, &config, setup)
    })
    .await
}

/// Apply `setup` live to the game: its values, items and quest steps, then
/// the teleport and the warp beside its `near` actor.
pub(crate) fn apply(
    app: &AppHandle,
    config: &Config,
    setup: &zootr_services::config::TestSetup,
) -> anyhow::Result<dev::Applied> {
    let gd = app.state::<Live>().gamedata(config)?;
    let game = dev_game()?;
    let near = dev::near(&config.romfs()?, setup, || game.map())?;
    game.apply(&gd, setup, near)
}

/// The goals of every saved test setup that has any, read in one attach.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_goals(app: AppHandle) -> Res<BTreeMap<String, Vec<dev::Goal>>> {
    blocking(move || {
        let config = Config::load()?;
        let mut tests = config
            .saved_tests
            .iter()
            .filter(|(_, s)| !s.goals.is_empty())
            .peekable();
        if tests.peek().is_none() {
            return Ok(BTreeMap::new());
        }
        let (gd, game) = (app.state::<Live>().gamedata(&config)?, dev_game()?);
        tests
            .map(|(name, s)| Ok((name.clone(), game.goals(&gd, s)?)))
            .collect()
    })
    .await
}

#[cfg(test)]
mod tests {
    use oot_api::Check;

    use super::*;

    /// A named placement's row says its check; one that isn't a check
    /// has none.
    #[test]
    fn a_named_placement_carries_its_check() {
        assert_eq!(
            check_name(Check::LHSouthIsletChildGrass3.hash()).as_deref(),
            Some("LH South Islet Child Grass 3")
        );
        assert_eq!(check_name(1), None);
    }
}
