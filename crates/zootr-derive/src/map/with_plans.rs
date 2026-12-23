//! The map tracker's data with the floor plans in: what the game draws,
//! and what [`sketch`] draws where the game draws nothing.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::Result;
use ounce_romfs::Romfs;

use super::sketch;
use zootr_seed::generate::Spot;
use zootr_seed::map::art;
use zootr_seed::map::pins::{self, Floors, Pin};

/// Every map's floors: the dungeons' and each plan's.
pub fn floors(romfs: &Romfs, game: &Path) -> Result<HashMap<String, Floors>> {
    let mut all = pins::dungeon_floors(romfs, game)?;
    all.extend(sketch::floors(romfs, game)?);
    Ok(all)
}

/// [`pins::pins_on`] every map's [`floors`].
pub fn pins(romfs: &Romfs, game: &Path, spots: &[Spot]) -> Result<Vec<Pin>> {
    pins::pins_on(romfs, &floors(romfs, game)?, spots)
}

/// [`art::baked`], the plans' pictures among them, drawn again whenever
/// what they draw changes.
pub fn baked(romfs: &Romfs, game: &Path) -> Result<PathBuf> {
    let dir = art::baked(romfs, game, |dir| sketch::bake(romfs, game, dir))?;
    sketch::bake(romfs, game, &dir)?;
    Ok(dir)
}
