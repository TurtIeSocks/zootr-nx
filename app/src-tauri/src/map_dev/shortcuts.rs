//! Dev mode's shortcuts (`zootr_live::dev::shortcut`): warps to a moment
//! of the game, listed under their area's warps beside its parts.

use anyhow::Context;
use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr_live::dev::{self, shortcut};
use zootr_seed::map::art::Area;
use zootr_services::config::Config;

use crate::map::Maps;
use crate::{Res, blocking};

/// A shortcut as the menu lists it.
#[derive(Debug, PartialEq, Serialize, Type)]
pub(crate) struct MapShortcut {
    /// The pause map's area it's listed under, by name.
    area: String,
    /// What the menu calls it, and its name for the warp.
    label: String,
}

/// Each shortcut under each of `areas` holding one of its maps.
fn listed(areas: &[Area], shortcuts: &[shortcut::Shortcut]) -> Vec<MapShortcut> {
    (shortcuts.iter())
        .flat_map(|s| {
            let holds = |a: &&Area| {
                a.maps
                    .iter()
                    .flatten()
                    .any(|m| s.maps.iter().any(|n| n.get() == m))
            };
            (areas.iter()).filter(holds).map(|a| MapShortcut {
                area: a.name.clone(),
                label: s.label.to_owned(),
            })
        })
        .collect()
}

/// Every shortcut, under its area.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_shortcuts(app: AppHandle) -> Res<Vec<MapShortcut>> {
    blocking(move || {
        let (areas, _) = app.state::<Maps>().areas(&app)?;
        Ok(listed(&areas, &shortcut::all()))
    })
    .await
}

/// Take the shortcut called `label`: Apply its setup live, saying what it
/// did.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_take_shortcut(app: AppHandle, label: String) -> Res<dev::Applied> {
    blocking(move || {
        let s =
            shortcut::named(&label).with_context(|| format!("no shortcut is called {label}"))?;
        crate::dev_panel::apply(&app, &Config::load()?, &s.setup)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_game::known::{MapName, map};
    use zootr_services::config::TestSetup;

    fn area(name: &str, maps: [Option<String>; 2]) -> Area {
        Area {
            name: name.into(),
            label: name.into(),
            maps,
            pictures: [String::new(), String::new()],
            frame: None,
            world: None,
            plan: false,
            dungeon: false,
            host: None,
            door: None,
        }
    }

    #[test]
    fn a_shortcut_is_listed_under_each_area_holding_one_of_its_maps() {
        let both = |m: &MapName| [Some(m.to_string()), Some(m.to_string())];
        let areas = [
            area("FakeField", [Some("FakeField_Child".into()), None]),
            area("FakeCastle", both(map::GANON_CASTLE)),
            area("FakeInside", both(map::INSIDE_GANON_CASTLE)),
        ];
        let shortcuts = [
            shortcut::Shortcut {
                label: "Fake escape",
                maps: &[map::GANON_CASTLE, map::INSIDE_GANON_CASTLE],
                setup: TestSetup::default(),
            },
            shortcut::Shortcut {
                label: "Nowhere",
                maps: &[map::CRUMBLING_GANON_CASTLE],
                setup: TestSetup::default(),
            },
        ];
        let under = |area: &str| MapShortcut {
            area: area.into(),
            label: "Fake escape".into(),
        };
        assert_eq!(
            listed(&areas, &shortcuts),
            [under("FakeCastle"), under("FakeInside")]
        );
    }
}
