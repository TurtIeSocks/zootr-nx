//! A zone drawn on a map cut in two along a line (auto paint spec, 4): what
//! its halves would be, and the cut.

use anyhow::{Context, anyhow};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr_derive::map::ground::{self, Uncut};
use zootr_logic::rules::Book;
use zootr_logic::rules::rooms::draw::{Batch, Half, Outline};
use zootr_logic::rules::rooms::{Key, Point};
use zootr_logic::shape::{Heights, Rings};

use super::DevLogics;
use super::join::zone;
use super::outline::{DevDrawn, DevSorted, Sorters};
use super::undo::saved;
use crate::map_ground::Under;
use crate::{Res, blocking};

/// A zone and the line across it.
#[derive(Deserialize, Type)]
pub(crate) struct DevCut {
    map: String,
    /// Its room's leaf.
    leaf: String,
    /// Its key.
    zone: String,
    /// The points clicked, x and z. Its ends reach past the zone's edge.
    line: Vec<[f32; 2]>,
}

/// A half's outline, with how high each corner is.
#[derive(Serialize, Type)]
pub(crate) struct DevHalf {
    rings: Rings,
    heights: Heights,
}

/// What a cut would make of a zone.
#[derive(Default, Serialize, Type)]
pub(crate) struct DevHalves {
    /// Why the line doesn't cut it in two.
    refused: Option<String>,
    /// The bigger first, which is the zone still.
    halves: Vec<DevHalf>,
}

/// Why a line that's `uncut` is refused.
fn why(uncut: Uncut) -> String {
    match uncut {
        Uncut::Whole => "The line doesn't cross the zone".into(),
        Uncut::Pieces(n) => format!("The line cuts the zone in {n} pieces, not 2"),
        Uncut::Little => "One side has too little ground to be a zone".into(),
    }
}

impl DevCut {
    fn key(&self) -> anyhow::Result<Key> {
        self.zone.parse()
    }

    /// The zone's halves as `book` has it, and the floor they're on, or why
    /// the line makes no two.
    fn halves(
        &self,
        app: &AppHandle,
        book: &Book,
    ) -> anyhow::Result<Result<([ground::Outline; 2], String), Uncut>> {
        let key = self.key()?;
        let room = book.rooms.iter().find(|r| r.leaf == self.leaf);
        let room = room.context("the zone's room is gone")?;
        let part = room.file.part.iter().find(|p| p.key == key);
        let part = part.context("the zone is gone")?;
        let whole = zone(part).context("the zone has no outline")?;
        let under = Under::of(app, &self.map, &whole.0)?.context("no area draws this map")?;
        let floor = part.floor.clone().unwrap_or_default();
        Ok(under.cut(&whole, &self.line).map(|halves| (halves, floor)))
    }
}

/// What `cut` would make of its zone. Nothing is saved.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_halves(app: AppHandle, cut: DevCut) -> Res<DevHalves> {
    blocking(move || {
        let logic = app.state::<DevLogics>().book()?;
        Ok(match cut.halves(&app, &logic.book)? {
            Ok((halves, _)) => DevHalves {
                refused: None,
                halves: halves
                    .map(|h| DevHalf {
                        rings: h.rings,
                        heights: h.heights,
                    })
                    .into(),
            },
            Err(uncut) => DevHalves {
                refused: Some(why(uncut)),
                halves: vec![],
            },
        })
    })
    .await
}

/// Makes `cut`, on the other age's map too where the zone is of both, kept
/// to undo as one. The smaller half is a new zone named `name`.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_cut(app: AppHandle, cut: DevCut, name: String) -> Res<DevDrawn> {
    blocking(move || {
        let ((zone, sorted), edit) = saved(&app, "split", |dir| {
            let mut batch = Batch::load(dir)?;
            let halves = cut.halves(&app, batch.book()?)?;
            let (halves, floor) = halves.map_err(|uncut| anyhow!(why(uncut)))?;
            let halves = halves.map(|h| Half {
                at: Point(h.at),
                outline: Outline {
                    rings: h.rings,
                    floor: floor.clone(),
                    heights: (h.heights.into_iter())
                        .map(|ring| ring.into_iter().map(Some).collect())
                        .collect(),
                    keeps: false,
                },
            });
            let whole: Rings = halves
                .iter()
                .flat_map(|h| h.outline.rings.clone())
                .collect();
            let maps = Sorters::new(&app);
            let made = batch.cut(&cut.leaf, cut.key()?, &name, &halves, |z| {
                maps.of(&z.map, &whole)
            })?;
            batch.write(dir)?;
            Ok(made)
        })?;
        Ok(DevDrawn {
            zone: zone.to_string(),
            sorted: DevSorted::of(&app, sorted, edit)?,
        })
    })
    .await
}
