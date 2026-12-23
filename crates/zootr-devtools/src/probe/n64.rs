//! `probe n64`: the audio in the player's N64 ROM of the game.

use std::path::Path;

use anyhow::{Context, Result};
use zootr_cosmetics::audio::n64::{Rom, synth};

/// The output rate a tuning of 1 plays at.
const OUTPUT_RATE: f32 = 32_000.0;

/// The longest render: ten minutes of updates.
const LONGEST: u32 = 60 * 600;

/// Prints the ROM's build, each font's contents and each sequence's size
/// and fonts. With `sample` (`FONT:INSTRUMENT`), writes that instrument's
/// normal sample to `out` as a WAV instead, at the rate its tuning gives.
/// With `render`, writes that sequence as the console plays it.
pub fn n64(rom: &Path, sample: Option<&str>, render: Option<usize>, out: &Path) -> Result<()> {
    let rom = Rom::open(rom)?;
    if let Some(pick) = sample {
        return write(&rom, pick, out);
    }
    if let Some(seq) = render {
        return write_render(&rom, seq, out);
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

fn write_render(rom: &Rom, seq: usize, out: &Path) -> Result<()> {
    let render = synth::render(rom, rom.song(seq)?, LONGEST)?;
    let rate = zootr_cosmetics::audio::n64::driver::RATE;
    let wav = ounce_formats::bwav::wav(&[render.left.clone(), render.right], rate);
    std::fs::write(out, wav)?;
    let seconds = render.left.len() as f32 / rate as f32;
    match render.length.looped {
        Some((start, end)) => println!(
            "{}: {seconds:.1} s, loops from sample {start} to {end}",
            out.display()
        ),
        None => println!("{}: {seconds:.1} s, no loop", out.display()),
    }
    for odd in &render.odd {
        println!("not modelled: {odd}");
    }
    Ok(())
}
