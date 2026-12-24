//! `zootr probe where`: the verdict `dev where` gives on a spot, offline,
//! and the waters over and under it.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;
use clap::Subcommand;
use ounce_romfs::Romfs;

use super::args::{map_name, point};
use zootr_derive::nav::bounds::Reader;
use zootr_derive::nav::kept;
use zootr_game::known::MapName;
use zootr_game::placed;
use zootr_logic::rules::Have;

#[derive(Subcommand)]
pub enum Probe {
    /// What `dev where` says of Link standing at each point, holding
    /// nothing, and each water whose box covers it.
    Where {
        /// A map, by its Banc param name.
        #[arg(value_parser = map_name)]
        map: MapName,
        /// Where he stands: X,Y,Z.
        #[arg(long, required = true, value_parser = point, allow_hyphen_values = true)]
        at: Vec<[f32; 3]>,
        /// A flag that's set, for the waters that show by one: any others
        /// count as not set.
        #[arg(long)]
        flag: Vec<String>,
    },
}

pub(super) fn run(romfs: &Romfs, game: &Path, probe: Probe) -> Result<()> {
    let Probe::Where { map, at, flag } = probe;
    let flags: BTreeMap<_, _> = flag.into_iter().map(|f| (f, true)).collect();
    let child = map.ends_with(placed::CHILD);
    let reader = Reader::new(romfs.clone(), game)?;
    let level = kept::floored(romfs, game, &map, child, flags)?;
    for at in at {
        let judged = reader.judged(&level, &Have::default(), at)?;
        println!("{judged}");
        for w in level.waters.iter().filter(|w| w.covers(at[0], at[2])) {
            println!(
                "  water: surface {:.1}, {:.1} deep, Link in it: {}",
                w.surface,
                w.depth,
                w.holds(at)
            );
        }
    }
    Ok(())
}
