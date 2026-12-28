//! Zones drawn on a map joined into one of them (auto paint spec, 3): what
//! that would do, and the join.

use anyhow::{Context, ensure};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr_derive::map::ground::{Level, Zone};
use zootr_logic::rules::rooms::draw::{Batch, joinable, links_between, zone_name};
use zootr_logic::rules::rooms::{Key, Part, Room};
use zootr_logic::rules::{ALWAYS, Book};
use zootr_logic::shape::{Corners, Rings};

use super::DevLogics;
use super::outline::{DevOutline, DevSorted, Sorters};
use super::undo::saved;
use crate::map_ground::Under;
use crate::{Res, blocking};

/// The zones picked to join.
#[derive(Deserialize, Type)]
pub(crate) struct DevPicked {
    map: String,
    /// Each one's room by its leaf, and its key.
    zones: Vec<(String, String)>,
}

/// What joining the zones picked would do.
#[derive(Default, Serialize, Type)]
pub(crate) struct DevJoins {
    /// Why they can't be joined.
    refused: Option<String>,
    /// The one logic names, whose name stays.
    kept: Option<String>,
    /// How many links between them go.
    links: u32,
    /// The rule of each of those that asks for anything.
    asks: Vec<String>,
}

/// The zones picked, where they lie.
struct Lying<'b> {
    room: &'b Room,
    keys: Vec<Key>,
    floor: String,
    zones: Vec<Zone>,
    /// The map's others on their floor.
    others: Vec<Zone>,
    ground: Under,
}

/// Part `p`'s outline, on its own floor.
pub(super) fn zone(p: &Part) -> Option<Zone> {
    let corners = Corners::of(&p.outline, &p.corner_heights())?;
    Some((p.outline.clone(), Level::Corners(corners)))
}

impl DevPicked {
    fn keys(&self) -> anyhow::Result<Vec<(String, Key)>> {
        (self.zones.iter())
            .map(|(leaf, key)| Ok((leaf.clone(), key.parse()?)))
            .collect()
    }

    /// Where they lie in `book`. Refused, with why, where they can't be one
    /// zone: with the one logic names.
    fn lying<'b>(
        &self,
        app: &AppHandle,
        book: &'b Book,
    ) -> anyhow::Result<(Lying<'b>, Option<Key>)> {
        let picked = self.keys()?;
        let kept = joinable(book, &picked)?;
        let leaf = &picked[0].0;
        let room = (book.rooms.iter().find(|r| r.leaf == *leaf)).context("their room is gone")?;
        let keys: Vec<Key> = picked.into_iter().map(|p| p.1).collect();
        let part = |key: &Key| room.file.part.iter().find(|p| p.key == *key);
        let parts: Vec<&Part> = keys.iter().filter_map(part).collect();
        let floor = parts[0].floor.clone().unwrap_or_default();
        let zones: Vec<Zone> = parts.iter().filter_map(|p| zone(p)).collect();
        ensure!(zones.len() == keys.len(), "one of them has no outline");
        let ours = |r: &Room, p: &Part| r.leaf == room.leaf && keys.contains(&p.key);
        let others = (book.rooms.iter().filter(|r| r.node == self.map))
            .flat_map(|r| r.file.part.iter().filter(move |p| !ours(r, p)))
            .filter(|p| p.floor.as_deref() == Some(&floor))
            .filter_map(zone)
            .collect();
        let rings: Rings = zones.iter().flat_map(|z| z.0.iter().cloned()).collect();
        let ground = Under::of(app, &self.map, &rings)?.context("no area draws this map")?;
        if let Some([high, low]) = ground.stacked(&zones) {
            let [high, low] = [high, low].map(|i| zone_name(room, keys[i]));
            anyhow::bail!("{high} lies over {low}: a zone has one floor at a spot");
        }
        let lying = Lying {
            room,
            keys,
            floor,
            zones,
            others,
            ground,
        };
        Ok((lying, kept))
    }
}

/// What joining `picked` would do. Nothing is saved.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_joins(app: AppHandle, picked: DevPicked) -> Res<DevJoins> {
    blocking(move || {
        let logic = app.state::<DevLogics>().book()?;
        let (lying, kept) = match picked.lying(&app, &logic.book) {
            Ok(lying) => lying,
            Err(e) => {
                return Ok(DevJoins {
                    refused: Some(e.to_string()),
                    ..DevJoins::default()
                });
            }
        };
        let rules: Vec<&str> = links_between(lying.room, &lying.keys)
            .map(|l| l.needs.as_str())
            .collect();
        Ok(DevJoins {
            refused: None,
            kept: kept.map(|key| key.to_string()),
            links: rules.len() as u32,
            asks: (rules.into_iter().filter(|needs| *needs != ALWAYS))
                .map(str::to_owned)
                .collect(),
        })
    })
    .await
}

/// Joins `picked` into `keep`, one of them, with the slivers up to `wide` m
/// across between them, on the other age's map too where they're of both,
/// kept to undo as one.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_join(
    app: AppHandle,
    picked: DevPicked,
    keep: String,
    wide: f32,
) -> Res<DevSorted> {
    blocking(move || {
        let keep = keep.parse()?;
        let (sorted, edit) = saved(&app, "join", |dir| {
            let mut batch = Batch::load(dir)?;
            let (lying, _) = picked.lying(&app, batch.book()?)?;
            let made = (lying.ground)
                .joined(lying.zones, &lying.others, wide)
                .context("too little ground to outline")?;
            let heights = made.heights.into_iter();
            let outline = DevOutline {
                map: picked.map.clone(),
                leaf: lying.room.leaf.clone(),
                rings: made.rings,
                floor: lying.floor,
                heights: heights.map(|r| r.into_iter().map(Some).collect()).collect(),
            };
            batch.join(&picked.keys()?, keep)?;
            let sorted = outline.save(&Sorters::new(&app), &mut batch, keep)?;
            batch.write(dir)?;
            Ok(sorted)
        })?;
        DevSorted::of(&app, sorted, edit)
    })
    .await
}
