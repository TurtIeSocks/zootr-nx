//! `probe music`: the stretches of the story that change an area's music, and
//! what each does to the tracks that ask about it.

use anyhow::{Context, Result};
use ounce_formats::{Byml, Fields};
use ounce_romfs::Romfs;
use roead::sarc::Sarc;

use zootr_cosmetics::audio::TABLE;
use zootr_edits::boot_pack;
use zootr_edits::story_mutes::{STRETCHES, switches};
use zootr_game::gamedata::GameData;
use zootr_game::known::BOOTUP;

/// What a condition's instruction starts with: whether two others are equal or
/// aren't, a property every track shares, and a number.
const EQUAL: u8 = 6;
const DIFFERENT: u8 = 7;
const LOAD_SHARED: u8 = 9;
const NUMBER: u8 = 11;

/// What a stretch does to a track that asks about it.
#[derive(Clone, Copy, PartialEq)]
enum Does {
    /// It can't start.
    Stops,
    /// It starts only then.
    Starts,
    /// It plays on, another way.
    Changes,
}

/// Prints each stretch: what starts it, what ends it, and what it does to the
/// tracks whose conditions read it.
pub fn music(romfs: &Romfs) -> Result<()> {
    let gd = GameData::named(romfs)?;
    let table = Byml::from_binary(&romfs.read(TABLE)?)?;
    let shared = (table
        .look("GlobalProperty")
        .context("no shared properties")?)
    .as_array()?;
    let tracks = table.look("BGM").context("no tracks")?.as_map()?;
    for (i, range) in ranges(romfs)?.iter().enumerate() {
        let property = switches(range).context("a range with no property")?;
        let at = (shared.iter()).position(|p| number(p, "NameHash") == Some(property));
        let span = range
            .look("SequenceRange")
            .context("a range with no span")?;
        let end = |key: &str| -> Result<String> {
            let Some(hash) = number(span, key) else {
                return Ok("-".into());
            };
            Ok(match gd.expr_of(hash)? {
                Some(expr) => format!("{} [{expr}]", gd.name(hash)),
                None => gd.name(hash),
            })
        };
        println!("{i}: from {}", end("BeginGameDataHash")?);
        println!("   until {}", end("EndGameDataHash")?);
        let done: Vec<_> = (tracks.iter())
            .filter_map(|(name, track)| Some((name.as_str(), does(track, at?)?)))
            .collect();
        for (what, word) in [
            (Does::Stops, "stops"),
            (Does::Starts, "starts"),
            (Does::Changes, "changes"),
        ] {
            let names: Vec<_> = (done.iter())
                .filter(|(_, does)| *does == what)
                .map(|(name, _)| *name)
                .collect();
            if !names.is_empty() {
                println!("   {word} {}", names.join(" "));
            }
        }
    }
    Ok(())
}

/// The ranges of the general music settings.
fn ranges(romfs: &Romfs) -> Result<Vec<Byml>> {
    let rel = (romfs.files(BOOTUP)?.into_iter().next()).context("no boot pack")?;
    let (_, settings) = boot_pack::table(&Sarc::new(romfs.read(&rel)?)?, STRETCHES)?;
    let doc = Byml::from_binary(&settings)?;
    let ranges = doc.look(STRETCHES.get()).context("no ranges")?;
    Ok(ranges.as_array()?.to_vec())
}

fn number(map: &Byml, key: &str) -> Option<u32> {
    match map.look(key)? {
        Byml::U32(n) => Some(*n),
        Byml::I32(n) => Some(*n as u32),
        _ => None,
    }
}

/// What `track` does while the shared property at `at` is on, or nothing when
/// it never asks. Its own start decides, else a step inside it.
fn does(track: &Byml, at: usize) -> Option<Does> {
    if let Some(Byml::BinaryData(start)) = track.look("StartConditionBin")
        && let Some(on) = wants(start, at)
    {
        return Some(if on { Does::Starts } else { Does::Stops });
    }
    reads(track, at).then_some(Does::Changes)
}

/// Whether any condition of `track` reads the shared property at `at`.
fn reads(track: &Byml, at: usize) -> bool {
    match track {
        Byml::Map(m) => (m.iter()).any(|(key, v)| match v {
            Byml::BinaryData(b) if key.ends_with("ConditionBin") => wants(b, at).is_some(),
            v => reads(v, at),
        }),
        Byml::Array(a) => a.iter().any(|v| reads(v, at)),
        _ => false,
    }
}

/// Whether a condition wants the shared property at `at` on, or nothing when it
/// doesn't compare it. Its code starts where its fifth byte says, four bytes an
/// instruction. A comparison names its two sides by their place in the code,
/// and a number lies as far past its instruction as that one says.
fn wants(condition: &[u8], at: usize) -> Option<bool> {
    let code = condition.get(*condition.get(4)? as usize..)?;
    let instructions = code.as_chunks::<4>().0;
    let far = |lo: u8, hi: u8| u16::from_le_bytes([lo, hi]) as usize;
    instructions.iter().find_map(|&[op, left, right, _]| {
        if op != EQUAL && op != DIFFERENT {
            return None;
        }
        let &[LOAD_SHARED, _, lo, hi] = instructions.get(left as usize)? else {
            return None;
        };
        let &[NUMBER, _, to_lo, to_hi] = instructions.get(right as usize)? else {
            return None;
        };
        let value = code.get(right as usize * 4 + far(to_lo, to_hi)..)?;
        let on = f32::from_le_bytes(*value.first_chunk()?) != 0.0;
        (far(lo, hi) == at).then_some(on == (op == EQUAL))
    })
}
