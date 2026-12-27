//! `zootr logic clear` and `zootr logic zone`: the dev map's Clear and its
//! drawn zone, from the command line (draw the logic spec, parts 5 and 6).

use std::path::Path;

use anyhow::{Context, Result};
use ounce_romfs::Romfs;
use serde::Deserialize;

use zootr_logic::rules::rooms::Point;
use zootr_logic::rules::rooms::draw::{self, OnMap, Outline, Stands, Thing};
use zootr_logic::shape::Rings;

/// Clears `maps` in the logic folder `dir`, all or none, and says what
/// each one loses.
pub(super) fn clear(romfs: &Romfs, maps: &[String], dir: &Path) -> Result<()> {
    let (_, book) = draw::load(dir)?;
    for map in maps {
        let c = draw::clears(&book, map)?;
        println!(
            "{map}: {} zones ({} drawn by hand) and {} links inside a room ({} reviewed) go",
            c.zones, c.drawn, c.links, c.reviewed
        );
    }
    zootr_seed::cleared::clear(romfs, dir, maps)
}

/// A zone's outline as `zootr probe parts MAP --rings` prints it.
#[derive(Deserialize)]
struct Drawn {
    /// The zone's spot.
    at: [f32; 3],
    floor: String,
    rings: Rings,
}

/// A map nobody read: it knows no floor and nothing that stands on one.
struct Unread;

impl OnMap for Unread {
    fn stands(&self, _: Thing) -> Option<Stands> {
        None
    }

    fn floors(&self, _: [f32; 2]) -> Vec<f32> {
        vec![]
    }

    fn label(&self, _: f32) -> Option<String> {
        None
    }
}

/// Draws a zone named `name` on the room at `leaf` in `dir`, outlined as
/// the file `outline` says, and with `both` on the other age's map too, as
/// one zone of both ages. Every step lands or none does. Nothing is sorted
/// into it, and each corner is as high as the zone's spot. Prints each
/// zone's room and key.
pub(super) fn zone(leaf: &str, name: &str, outline: &Path, both: bool, dir: &Path) -> Result<()> {
    let text = std::fs::read_to_string(outline)
        .with_context(|| format!("reading {}", outline.display()))?;
    let Drawn { at, floor, rings } = serde_json::from_str(&text)
        .with_context(|| format!("{} isn't an outline", outline.display()))?;
    let outline = Outline {
        rings,
        floor,
        heights: vec![],
        keeps: false,
    };
    let (zones, _) = draw::recorded(dir, |dir| {
        let key = draw::add_zone(dir, leaf, name, Point(at))?;
        draw::outline_zone(dir, leaf, key, &outline, &Unread)?;
        let mut zones = vec![(leaf.to_string(), key)];
        if both {
            let (there, outline) = draw::share_zone(dir, leaf, key)?;
            draw::outline_zone(dir, &there.leaf, there.key, &outline, &Unread)?;
            zones.push((there.leaf, there.key));
        }
        Ok(zones)
    })?;
    for (leaf, key) in zones {
        println!("{leaf} zone {key}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use zootr_game::known::map;
    use zootr_game::needs_names;
    use zootr_logic::rules::data;
    use zootr_logic::rules::rooms::write::deku_scratch;

    use super::*;

    const CHILD: &str = "areas/hyrule-field/map-child";
    const ADULT: &str = "areas/hyrule-field/map-adult";

    /// A file in `dir` holding a square outline with `corners` corners.
    fn outline(dir: &Path, corners: usize) -> std::path::PathBuf {
        let ring = [[0.0, 0.0], [8.0, 0.0], [8.0, 8.0], [0.0, 8.0]];
        let drawn = serde_json::json!({
            "at": [4.0, 100.0, 4.0],
            "floor": "1F",
            "rings": [ring[..corners]],
        });
        let file = dir.join("outline.json");
        std::fs::write(&file, drawn.to_string()).unwrap();
        file
    }

    /// The zones named `name` in the room at `leaf` of `dir`, each with
    /// whether it has an outline and a match on the other age's map.
    fn named(dir: &Path, leaf: &str, name: &str) -> Vec<(bool, bool)> {
        let (_, book) = draw::load(dir).unwrap();
        let room = book.rooms.iter().find(|r| r.leaf == leaf).unwrap();
        let names = room.file.part_name.iter().filter(|n| n.name == name);
        let keys: Vec<_> = names.map(|n| n.part).collect();
        (room.file.part.iter())
            .filter(|p| keys.contains(&p.key))
            .map(|p| (!p.outline.is_empty(), p.other_age.is_some()))
            .collect()
    }

    #[test]
    fn a_zone_is_drawn_on_one_map_or_on_both() {
        needs_names!();
        let dir = deku_scratch("cli-zone", &[]);
        let file = outline(&dir, 4);
        zone(CHILD, "Alone", &file, false, &dir).unwrap();
        assert_eq!(named(&dir, CHILD, "Alone"), [(true, false)]);
        assert!(named(&dir, ADULT, "Alone").is_empty());
        zone(CHILD, "Shared", &file, true, &dir).unwrap();
        assert_eq!(named(&dir, CHILD, "Shared"), [(true, true)]);
        assert_eq!(named(&dir, ADULT, "Shared"), [(true, true)]);
    }

    /// An outline too small to draw leaves no zone behind.
    #[test]
    fn a_zone_that_cant_be_outlined_isnt_added() {
        needs_names!();
        let dir = deku_scratch("cli-zone-refused", &[]);
        let before = data::read(&dir).unwrap();
        let err = zone(CHILD, "Thin", &outline(&dir, 2), false, &dir).unwrap_err();
        assert!(err.to_string().contains("three corners"), "{err}");
        assert!(data::read(&dir).unwrap() == before);
    }

    /// Clearing takes a map's zones away.
    #[test]
    fn a_map_is_cleared() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        needs_names!();
        let dir = deku_scratch("cli-clear", &[]);
        let before = data::read(&dir).unwrap();
        clear(&romfs, &[map::HYRULE_FIELD_CHILD.to_string()], &dir).unwrap();
        assert!(data::read(&dir).unwrap() != before);
    }
}
