//! `probe loudness`: how loud the game's music streams are, by pool.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;
use ounce_romfs::Romfs;

use super::or_dash;
use zootr_cosmetics::audio::STREAMS;
use zootr_cosmetics::audio::custom::level::{Loudness, of_stream, pool_of, summed};

/// Prints each stream under `prefix` with its loudness and pool, then each
/// pool's median RMS and loudest peak.
pub fn loudness(romfs: &Romfs, game: &Path, prefix: &str) -> Result<()> {
    let mut pools = BTreeMap::<_, Vec<Loudness>>::new();
    for (path, data) in zootr_game::game::search(romfs, game, &format!("{STREAMS}{prefix}"))? {
        let Some(name) = (path.strip_prefix(STREAMS)).and_then(|p| p.strip_suffix(".bwav")) else {
            continue;
        };
        let l = of_stream(&data)?;
        let pool = pool_of(name);
        let shown = or_dash(pool.map(|p| format!("{p:?}").to_lowercase()));
        println!("{:7.1} {:6.1}  {shown:<8} {name}", l.rms, l.peak);
        if let Some(pool) = pool {
            pools.entry(pool).or_default().push(l);
        }
    }
    for (pool, heard) in pools {
        let (n, l) = (heard.len(), summed(heard));
        println!(
            "{pool:?}: {n} songs, median RMS {:.1} dB, peak {:.1} dB",
            l.rms, l.peak
        );
    }
    Ok(())
}
