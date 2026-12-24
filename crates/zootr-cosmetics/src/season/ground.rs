//! The ground: which of the game's ground textures lies at each point of a
//! terrain.

use anyhow::{Context, Result, ensure};
use ounce_formats::{par_map, terrain};
use ounce_romfs::ModBuilder;

use super::{Look, Mods};
use crate::known::{actor, area, field};

/// The ground texture that is snow.
pub(super) const SNOW: u8 = 73;
/// The one that is fallen leaves.
pub(super) const LITTER: u8 = 75;
/// The ones that are grass, leaves or soil. The rest stay: a road's dirt
/// (10), cliffs (3), mossy rock (30), stone and sand.
const SOFT: [u8; 20] = [
    0, 1, 2, 6, 7, 11, 12, 20, 24, 26, 27, 28, 47, 48, 55, 67, 72, 75, 80, 84,
];

/// The terrains a season changes. Death Mountain, the desert, the dungeons and
/// those already in ice aren't among them.
pub(super) fn places() -> Vec<String> {
    let mut places = [
        field::GRAVEYARD_01,
        actor::GRAVEYARD_02.name(),
        actor::GRAVEYARD_03.name(),
        field::HRL_CASTLE_01,
        field::HYRULE_FIELD_02,
        field::KAKARIKO_VILLAGE_01,
        actor::KAKARIKO_VILLAGE_02.name(),
        field::KOKIRI_FOREST_01,
        field::LOST_WOOD_01,
        field::SACRED_FOREST_01,
        area::ZORA_FOUNTAIN.name(),
        area::ZORA_RIVER.name(),
    ]
    .map(|name| name.get().to_owned())
    .to_vec();
    // The forest's second terrain, which the dump names nowhere but here.
    places.push(format!("{}_sub", field::KOKIRI_FOREST_01.get()));
    places
}

/// The ground texture where `layer` lies, with `over` laid on what's soft.
pub(super) fn laid(layer: u8, over: u8) -> u8 {
    if SOFT.contains(&layer) { over } else { layer }
}

pub(super) fn write(builder: &mut ModBuilder, mods: &mut Mods, look: &Look) -> Result<()> {
    let romfs = builder.romfs();
    let mut tiles = Vec::new();
    for place in places() {
        let folder = format!("TerrainArc/{place}");
        let mut files = romfs.files(&folder)?;
        files.retain(|f| f.ends_with(".mate"));
        ensure!(!files.is_empty(), "no ground in {folder}");
        files.retain(|f| !mods.have(f, &folder));
        tiles.append(&mut files);
    }
    let read = |tile: &String| terrain::relayer(&builder.read(tile)?, |l| laid(l, look.ground));
    let done = par_map(&tiles, |tile| read(tile).with_context(|| tile.clone()));
    for (tile, data) in tiles.iter().zip(done) {
        if let Some(data) = data? {
            builder.write(tile, &data)?;
        }
    }
    Ok(())
}
