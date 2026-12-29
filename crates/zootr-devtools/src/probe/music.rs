//! `probe music`: the stretches of the story the game keeps an area's music
//! off for, and the tracks each one silences.

use std::collections::BTreeSet;

use anyhow::{Context, Result};
use ounce_formats::{Byml, Fields};
use ounce_romfs::Romfs;
use roead::sarc::Sarc;

use zootr_cosmetics::audio::TABLE;
use zootr_edits::boot_pack;
use zootr_edits::story_mutes::STRETCHES;
use zootr_game::gamedata::GameData;
use zootr_game::known::BOOTUP;

/// What a condition's instruction starts with to load a property every track
/// shares.
const LOAD_SHARED: u8 = 9;

/// Prints each stretch: what starts it, what ends it, and the tracks whose
/// conditions read it.
pub fn music(romfs: &Romfs) -> Result<()> {
    let gd = GameData::named(romfs)?;
    let table = Byml::from_binary(&romfs.read(TABLE)?)?;
    let shared = (table
        .look("GlobalProperty")
        .context("no shared properties")?)
    .as_array()?;
    let tracks = table.look("BGM").context("no tracks")?.as_map()?;
    for (i, range) in ranges(romfs)?.iter().enumerate() {
        let property = number(range, "PropertyNameHash").context("a range with no property")?;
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
        println!("{i}: off from {}", end("BeginGameDataHash")?);
        println!("   until {}", end("EndGameDataHash")?);
        let mut silenced = BTreeSet::new();
        for (name, track) in tracks {
            if at.is_some_and(|at| reads(track, at)) {
                silenced.insert(name.as_str());
            }
        }
        println!(
            "   tracks {}",
            super::or_dash(Some(silenced.into_iter().collect::<Vec<_>>().join(" ")))
        );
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

/// Whether any condition of `track` reads the shared property at `at`.
fn reads(track: &Byml, at: usize) -> bool {
    match track {
        Byml::Map(m) => (m.iter()).any(|(key, v)| match v {
            Byml::BinaryData(b) if key.ends_with("ConditionBin") => loads(b).any(|i| i == at),
            v => reads(v, at),
        }),
        Byml::Array(a) => a.iter().any(|v| reads(v, at)),
        _ => false,
    }
}

/// The shared properties a condition loads. Its code starts where its fifth
/// byte says, four bytes an instruction.
fn loads(condition: &[u8]) -> impl Iterator<Item = usize> {
    let code = condition.get(4).map_or(0, |&at| at as usize);
    (condition
        .get(code..)
        .unwrap_or_default()
        .as_chunks()
        .0
        .iter())
    .filter(|[op, _, _, _]| *op == LOAD_SHARED)
    .map(|[_, _, lo, hi]| u16::from_le_bytes([*lo, *hi]) as usize)
}
