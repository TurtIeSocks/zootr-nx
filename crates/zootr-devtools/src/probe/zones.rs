//! `zootr probe zones`: a map's floor zones (derive from rooms, step 3),
//! counted by room and surface, then each small one.

use std::collections::BTreeMap;

use anyhow::{Context, Result};
use ounce_romfs::Romfs;

use super::or_dash;
use super::outline::{Piece, drawn};
use zootr_derive::map::zones::{Surface, Zone, zones};
use zootr_game::checks::xyz;
use zootr_game::known::MapName;
use zootr_logic::shape::encloses;

/// The zone of `zones` under the point `at`: the one round it whose floor
/// is nearest its height, as water lies under a bridge.
fn under(zones: &[Zone], at: [f32; 3]) -> Option<usize> {
    let off = |z: &Zone| (z.heights[0] - at[1]).max(at[1] - z.heights[1]).max(0.0);
    (zones.iter().enumerate())
        .filter(|(_, z)| encloses(&z.rings, [at[0], at[2]]))
        .min_by(|a, b| off(a.1).total_cmp(&off(b.1)))
        .map(|(i, _)| i)
}

/// A floor zone as a piece of an outline.
fn piece(z: &Zone) -> Piece<'_> {
    Piece {
        rings: &z.rings,
        label: z.label,
        area: z.area,
        floor: z.floor.as_deref(),
    }
}

/// The outline round the zones under the points `at`, as `zootr logic
/// zone` reads it. The other zones keep their ground, but for small ones.
fn outline(zones: &[Zone], at: &[[f32; 3]]) -> Result<serde_json::Value> {
    let mut picked = vec![];
    for p in at {
        let found = under(zones, *p);
        picked.push(found.with_context(|| format!("no floor under {}", xyz(*p)))?);
    }
    let ours = |i: &usize| picked.contains(i);
    let all = || zones.iter().enumerate();
    let mine: Vec<Piece> = all()
        .filter(|(i, _)| ours(i))
        .map(|(_, z)| piece(z))
        .collect();
    let rest = all().filter(|(i, z)| !ours(i) && !z.small);
    drawn(&mine, &rest.map(|(_, z)| piece(z)).collect::<Vec<_>>())
}

/// Prints how many zones each room holds of each surface and their area,
/// then every zone under the small size, where it lies. With `rings`, only
/// the outline round the zones under those points, as JSON.
pub(super) fn zones_of(romfs: &Romfs, map: &MapName, rings: &[[f32; 3]]) -> Result<()> {
    let zones = zones(romfs, map)?;
    if !rings.is_empty() {
        println!("{}", outline(&zones, rings)?);
        return Ok(());
    }
    let mut counts: BTreeMap<(Option<u32>, Surface), (usize, f32)> = BTreeMap::new();
    for z in &zones {
        let c = counts.entry((z.room, z.surface)).or_default();
        c.0 += 1;
        c.1 += z.area;
    }
    println!("{map}: {} zones", zones.len());
    println!("room\tsurface\tzones\tm2");
    for ((r, s), (n, area)) in &counts {
        println!("{}\t{}\t{n}\t{area:.1}", or_dash(*r), s.name());
    }
    let small: Vec<_> = zones.iter().filter(|z| z.small).collect();
    println!("\n{} small (under 1 m2):", small.len());
    for z in small {
        println!(
            "  room {}\t{}\t{:.2} m2\tat {}",
            or_dash(z.room),
            z.surface.name(),
            z.area,
            xyz(z.label)
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A zone over a box `side` wide, its floor between `low` and `high`.
    fn zone(side: f32, low: f32, high: f32) -> Zone {
        Zone {
            room: None,
            name: None,
            surface: Surface::Ground,
            area: side * side,
            heights: [low, high],
            floor: None,
            rings: vec![vec![[0.0, 0.0], [side, 0.0], [side, side], [0.0, side]]],
            label: [side / 2.0, low, side / 2.0],
            small: false,
        }
    }

    /// Where a bridge crosses water, a point picks the floor at its height.
    #[test]
    fn a_point_picks_the_floor_at_its_height() {
        let zones = [zone(10.0, 0.0, 1.0), zone(4.0, 8.0, 9.0)];
        assert_eq!(under(&zones, [2.0, 8.5, 2.0]), Some(1));
        assert_eq!(under(&zones, [2.0, 0.5, 2.0]), Some(0));
        assert_eq!(under(&zones, [8.0, 8.5, 8.0]), Some(0));
        assert_eq!(under(&zones, [20.0, 0.0, 20.0]), None);
    }

    #[test]
    fn the_zones_under_the_points_are_outlined() {
        let zones = [zone(10.0, 0.0, 1.0), zone(4.0, 8.0, 9.0)];
        let out = outline(&zones, &[[2.0, 8.5, 2.0]]).unwrap();
        assert_eq!(out["at"], serde_json::json!([2.0, 8.0, 2.0]));
        let err = outline(&zones, &[[20.0, 0.0, 20.0]]).unwrap_err();
        assert!(err.to_string().contains("no floor under"), "{err}");
    }
}
