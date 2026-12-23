//! A song brought to the game's 48 kHz: a windowed sinc, its taps kept in a
//! table by the sample's phase between two input samples. Below the
//! source's rate the sinc narrows, so what the new rate can't hold is
//! filtered out first.

use std::f64::consts::PI;

/// The rate the game's streams play at.
pub const RATE: u32 = 48_000;
/// Taps each side of a sample, at the full band.
const HALF: usize = 16;
/// Phases a gap between two input samples is split into.
const PHASES: usize = 1024;

/// `samples` at `from` Hz, at [`RATE`].
pub fn resample(samples: &[f32], from: u32) -> Vec<f32> {
    if from == RATE || samples.is_empty() {
        return samples.to_vec();
    }
    let step = f64::from(from) / f64::from(RATE);
    // Under 1 when going down: the sinc widens to filter what won't fit.
    let band = (1.0 / step).min(1.0);
    let half = (HALF as f64 / band).ceil() as usize;
    let taps = table(half, band);
    let len = (samples.len() as f64 / step).floor() as usize;
    (0..len)
        .map(|n| {
            let at = n as f64 * step;
            let (whole, phase) = (at.floor() as isize, ((at.fract() * PHASES as f64) as usize));
            let row = &taps[phase * 2 * half..(phase + 1) * 2 * half];
            let first = whole - half as isize + 1;
            (row.iter().enumerate())
                .filter_map(|(k, tap)| {
                    let i = usize::try_from(first + k as isize).ok()?;
                    Some(samples.get(i)? * tap)
                })
                .sum()
        })
        .collect()
}

/// Each phase's `2 * half` taps: input sample `k` of a row lies
/// `phase - (k - half + 1)` samples from the output, in input samples.
fn table(half: usize, band: f64) -> Vec<f32> {
    let mut taps = Vec::with_capacity(PHASES * 2 * half);
    for phase in 0..PHASES {
        let frac = phase as f64 / PHASES as f64;
        for k in 0..2 * half {
            let x = frac - (k as f64 - half as f64 + 1.0);
            let sinc = match x == 0.0 {
                true => 1.0,
                false => (PI * band * x).sin() / (PI * band * x),
            };
            // A Blackman window over the taps' span.
            let w = (x / half as f64 + 1.0) / 2.0;
            let window = 0.42 - 0.5 * (2.0 * PI * w).cos() + 0.08 * (4.0 * PI * w).cos();
            taps.push((band * sinc * window.max(0.0)) as f32);
        }
    }
    taps
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(hz: f64, rate: u32, secs: f64) -> Vec<f32> {
        let n = (f64::from(rate) * secs) as usize;
        (0..n)
            .map(|i| (2.0 * PI * hz * i as f64 / f64::from(rate)).sin() as f32 * 0.5)
            .collect()
    }

    /// The error against the true sine at 48 kHz, in dB under it, away from
    /// the ends.
    fn snr(out: &[f32], hz: f64) -> f64 {
        let truth = sine(hz, RATE, out.len() as f64 / f64::from(RATE));
        let (mut signal, mut noise) = (0.0, 0.0);
        for (a, b) in out.iter().zip(&truth).skip(200).take(out.len() - 400) {
            signal += f64::from(*b).powi(2);
            noise += f64::from(a - b).powi(2);
        }
        10.0 * (signal / noise).log10()
    }

    #[test]
    fn a_sine_keeps_its_pitch_up_and_down() {
        for from in [22_050, 32_000, 44_100, 96_000] {
            let out = resample(&sine(1000.0, from, 0.5), from);
            assert!(
                (out.len() as i64 - 24_000).abs() <= 1,
                "{from}: {}",
                out.len()
            );
            let snr = snr(&out, 1000.0);
            assert!(snr > 50.0, "{from}: {snr:.1} dB");
        }
    }

    #[test]
    fn what_the_new_rate_cant_hold_is_filtered_out() {
        // 30 kHz fits at 96 kHz, not at 48: it would fold down to 18 kHz.
        let out = resample(&sine(30_000.0, 96_000, 0.25), 96_000);
        let rms = (out.iter().map(|s| s * s).sum::<f32>() / out.len() as f32).sqrt();
        assert!(rms < 0.01, "{rms}");
    }

    #[test]
    fn the_games_rate_passes_through() {
        let same = sine(440.0, RATE, 0.1);
        assert_eq!(resample(&same, RATE), same);
    }
}
