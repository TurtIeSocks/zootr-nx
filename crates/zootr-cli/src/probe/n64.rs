//! `probe n64`: the audio in the player's N64 ROM of the game.

use std::path::Path;

use anyhow::{Context, Result};
use zootr::audio::n64::Rom;

/// The output rate a tuning of 1 plays at.
const OUTPUT_RATE: f32 = 32_000.0;

/// Prints the ROM's build, each font's contents and each sequence's size
/// and fonts. With `sample` (`FONT:INSTRUMENT`), writes that instrument's
/// normal sample to `out` as a WAV instead, at the rate its tuning gives.
pub fn n64(rom: &Path, sample: Option<&str>, out: &Path) -> Result<()> {
    let rom = Rom::open(rom)?;
    if let Some(pick) = sample {
        return write(&rom, pick, out);
    }
    println!("build {}", rom.build);
    for i in 0..rom.fonts() {
        match rom.font(i) {
            Ok(f) => println!(
                "font {i}: {} instruments, {} drums, {} effects",
                f.instruments.iter().flatten().count(),
                f.drums.iter().flatten().count(),
                f.effects.iter().flatten().count(),
            ),
            Err(e) => println!("font {i}: {e:#}"),
        }
    }
    for i in 0..rom.sequences() {
        let size = rom.sequence(i).map_or(0, <[u8]>::len);
        println!(
            "sequence {i}: {size} bytes, fonts {:?}",
            rom.sequence_fonts(i)
        );
    }
    Ok(())
}

fn write(rom: &Rom, pick: &str, out: &Path) -> Result<()> {
    let (font, inst) = pick
        .split_once(':')
        .context("--sample is FONT:INSTRUMENT")?;
    let (font, inst): (usize, usize) = (font.parse()?, inst.parse()?);
    let tuned = rom.font(font)?.instruments.into_iter().nth(inst).flatten();
    let tuned = tuned
        .with_context(|| format!("font {font} has no instrument {inst}"))?
        .normal;
    let mut pcm = rom.decode(&tuned.sample)?;
    pcm.truncate(tuned.sample.looped.end as usize);
    let rate = (tuned.tuning * OUTPUT_RATE).round() as u32;
    std::fs::write(out, ounce_formats::bwav::wav(&[pcm.clone(), pcm], rate))?;
    println!(
        "{}: {rate} Hz, loop {:?}",
        out.display(),
        tuned.sample.looped
    );
    Ok(())
}
