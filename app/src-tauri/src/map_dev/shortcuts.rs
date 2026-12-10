//! Dev mode's shortcuts (`zootr_live::dev::shortcut`): warps to a moment
//! of the game, listed under their area's warps beside its parts.

use anyhow::Context;
use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr::config::Config;
use zootr::map::art::Area;
use zootr_live::dev::{self, shortcut};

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

/// Each shortcut whose map is one of `areas`', under that area.
fn listed(areas: &[Area], shortcuts: &[shortcut::Shortcut]) -> Vec<MapShortcut> {
    (shortcuts.iter())
        .filter_map(|s| {
            let area = (areas.iter()).find(|a| a.maps.iter().flatten().any(|m| *m == **s.map))?;
            Some(MapShortcut {
                area: area.name.clone(),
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
    use zootr::config::TestSetup;
    use zootr::known::map;

    fn area(name: &str, maps: [Option<String>; 2]) -> Area {
        Area {
            name: name.into(),
            label: name.into(),
            maps,
            pictures: [String::new(), String::new()],
            frame: None,
            world: None,
            plan: false,
        }
    }

    #[test]
    fn a_shortcut_is_listed_under_the_area_holding_its_map() {
        let castle = map::INSIDE_GANON_CASTLE.to_string();
        let areas = [
            area("FakeField", [Some("FakeField_Child".into()), None]),
            area("FakeCastle", [Some(castle.clone()), Some(castle)]),
        ];
        let shortcuts = [
            shortcut::Shortcut {
                label: "Fake escape",
                map: map::INSIDE_GANON_CASTLE,
                setup: TestSetup::default(),
            },
            shortcut::Shortcut {
                label: "Nowhere",
                map: map::CRUMBLING_GANON_CASTLE,
                setup: TestSetup::default(),
            },
        ];
        assert_eq!(
            listed(&areas, &shortcuts),
            [MapShortcut {
                area: "FakeCastle".into(),
                label: "Fake escape".into(),
            }]
        );
    }
}
