//! Where the 2D map can't show a zone's own floor.

use tauri::{AppHandle, Manager};
use zootr_logic::shape::Rings;
use zootr_seed::map::shown::Shown;

use super::drape::{MapShape, meant};
use super::{drawing, floors, ground};
use crate::map::Maps;
use crate::{Res, blocking};

/// Where another floor lies over `shape` on map `map` on a new file, on the
/// picture of its own floor in a dungeon.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_covered(app: AppHandle, map: String, shape: MapShape) -> Res<Rings> {
    blocking(move || {
        let drawn = app.state::<Maps>().drawn(&app)?.2;
        let Some((area, child)) = drawing(&drawn.areas, &map, &shape.rings) else {
            return Ok(vec![]);
        };
        let state = Shown::new_file(child);
        let level = meant(&app, &area.name, child)?(&shape.on, &shape.rings);
        let floors = floors(&app, &area.name, child)?;
        let top = |y: f32| {
            let band = floors.as_ref().and_then(|f| f.band(&f.at(y)));
            band.map_or(f32::MAX, |b| b[1])
        };
        let ground = ground(&app, &area.name, &state)?;
        Ok(ground.covered(&shape.rings, &level, top, &state))
    })
    .await
}
