//! How loud a song is, and the gain that brings it to the game's own
//! loudness: its RMS to the target's, its peak held under the target's.

use crate::audio::{LOUDNESS, Pool, TRACKS, Via};

/// A song's loudness, in dB from full scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loudness {
    /// The RMS of every sample, both channels together.
    pub rms: f32,
    /// The loudest sample.
    pub peak: f32,
}

/// The loudness of `channels`, samples in -1..1.
pub fn measure(channels: &[Vec<f32>]) -> Loudness {
    let (mut sum, mut n, mut peak) = (0.0f64, 0usize, 0.0f32);
    for s in channels.iter().flatten() {
        sum += f64::from(*s) * f64::from(*s);
        n += 1;
        peak = peak.max(s.abs());
    }
    Loudness {
        rms: db((sum / n.max(1) as f64).sqrt() as f32),
        peak: db(peak),
    }
}

/// The gain that brings a song of loudness `of` to `to`'s RMS, lowered
/// where that would lift its peak past `to`'s peak.
pub fn gain(of: Loudness, to: Loudness) -> f32 {
    let lift = (to.rms - of.rms).min(to.peak - of.peak);
    10f32.powf(lift / 20.0)
}

/// The loudness of `stream`, a BWAV.
pub fn of_stream(stream: &[u8]) -> anyhow::Result<Loudness> {
    let channels: Vec<Vec<f32>> = (ounce_formats::bwav::decode(stream)?.into_iter())
        .map(|c| c.into_iter().map(|s| f32::from(s) / 32768.0).collect())
        .collect();
    Ok(measure(&channels))
}

/// The music pool whose track plays stream `name` as its song.
pub fn pool_of(name: &str) -> Option<Pool> {
    (TRACKS.iter())
        .find(|t| t.via == Via::Table && t.song == Some(name))
        .map(|t| t.pool)
}

/// A pool's loudness from its songs': the median RMS and the loudest peak.
pub fn summed(mut heard: Vec<Loudness>) -> Loudness {
    heard.sort_by(|a, b| a.rms.total_cmp(&b.rms));
    Loudness {
        rms: heard[heard.len() / 2].rms,
        peak: heard.iter().map(|h| h.peak).fold(f32::MIN, f32::max),
    }
}

/// What a song in `pools` is levelled to: the quietest of their
/// loudnesses, so it's never louder than a pool it plays in.
pub fn target(pools: &[Pool]) -> Loudness {
    (LOUDNESS.iter())
        .filter(|(pool, _)| pools.contains(pool))
        .map(|&(_, l)| l)
        .reduce(|a, b| Loudness {
            rms: a.rms.min(b.rms),
            peak: a.peak.min(b.peak),
        })
        .unwrap_or(LOUDNESS[0].1)
}

/// `x` in dB from full scale, silence at -120.
fn db(x: f32) -> f32 {
    20.0 * x.max(1e-6).log10()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(amp: f32) -> Vec<f32> {
        (0..48_000)
            .map(|i| amp * (i as f32 * 440.0 * std::f32::consts::TAU / 48_000.0).sin())
            .collect()
    }

    #[test]
    fn a_song_in_two_pools_takes_the_quieter() {
        let [(_, area), (_, battle)] = [LOUDNESS[0], LOUDNESS[1]];
        let both = target(&[Pool::Area, Pool::Battle]);
        assert_eq!(both.rms, area.rms.min(battle.rms));
        assert_eq!(both.peak, area.peak.min(battle.peak));
    }

    /// The catalog's loudness is the dump's: each pool's songs measured
    /// again, as `probe loudness` does.
    #[test]
    fn the_catalogs_loudness_is_the_dumps() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let game = std::path::Path::new(crate::game::DEV_DUMP);
        let mut heard = std::collections::BTreeMap::<Pool, Vec<Loudness>>::new();
        for (path, data) in crate::game::search(&romfs, game, crate::audio::STREAMS).unwrap() {
            let name = &path[crate::audio::STREAMS.len()..path.len() - ".bwav".len()];
            if let Some(pool) = pool_of(name) {
                heard
                    .entry(pool)
                    .or_default()
                    .push(of_stream(&data).unwrap());
            }
        }
        let measured: Vec<_> = heard.into_iter().map(|(p, h)| (p, summed(h))).collect();
        for ((pool, want), (got_pool, got)) in LOUDNESS.iter().zip(&measured) {
            assert_eq!(pool, got_pool);
            assert!((want.rms - got.rms).abs() < 0.05, "{pool:?}: {got:?}");
            assert!((want.peak - got.peak).abs() < 0.05, "{pool:?}: {got:?}");
        }
        assert_eq!(LOUDNESS.len(), measured.len());
    }

    #[test]
    fn a_sine_measures_its_rms_and_peak() {
        let l = measure(&[sine(0.5), sine(0.5)]);
        assert!((l.peak - db(0.5)).abs() < 0.01, "{l:?}");
        assert!((l.rms - db(0.5 / 2f32.sqrt())).abs() < 0.01, "{l:?}");
        assert_eq!(measure(&[vec![0.0; 10]]).rms, -120.0);
    }

    #[test]
    fn the_gain_meets_the_rms_unless_the_peak_would_pass() {
        let quiet = measure(&[sine(0.1)]);
        let to = Loudness {
            rms: quiet.rms + 6.0,
            peak: 0.0,
        };
        assert!((gain(quiet, to) - 10f32.powf(0.3)).abs() < 1e-3);
        // A peak only 3 dB under the target's: the gain stops there.
        let to = Loudness {
            rms: quiet.rms + 12.0,
            peak: quiet.peak + 3.0,
        };
        assert!((gain(quiet, to) - 10f32.powf(3.0 / 20.0)).abs() < 1e-3);
    }
}
