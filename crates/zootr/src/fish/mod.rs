//! Fishsanity: each fish of the fishing pond is a check, given once Link
//! lands it, kept or let go.
//!
//! The pond places 18 bass and a loach per era's file, 38 placements, each
//! its own check. The flow never learns which fish was landed, so the hook
//! names it: each fish is a spot, and the catch's size read sets the
//! landed fish's `Landed` Bool (`zootr-hook/src/game/fish.rs`). The catch
//! flow's gate then gives each fish landed and not yet got (`flow`).

use anyhow::{Context, Result};
use ounce_formats::murmur3;
use ounce_romfs::Romfs;
use zootr_hook::Spot;

use crate::checks::Filler;
use crate::checks::{GYAML, ItemCheck, actors, area_of, hash_of, load_bancs, str_field, vec3};
use crate::gifts;
use crate::known::{Name, actor, flag, map};
use crate::per_dump::PerDump;

mod display;
mod files;
mod flow;
pub mod look;
#[cfg(test)]
mod tests;

pub use display::Display;
pub(crate) use files::FILES;
pub use flow::give;

/// The pond's fish: its bass, and its one loach.
const BASS: &Name = actor::ANIMAL_FISH_BASS;
const LOACH: &Name = actor::ANIMAL_FISH_LOACH;
/// What a fish brings to the pool: the pond gives nothing of its own for a
/// fish, so a rupee, the cheapest junk but one.
pub const VANILLA: &Name = actor::T_BOX_RUPEE_BLUE;
pub const HOLDER: &str = "Pond Bass";
pub const LOACH_HOLDER: &str = "Pond Loach";

/// One fish, placed in one era's file.
#[derive(Clone, Debug, PartialEq)]
pub struct Fish {
    pub actor: String,
    /// The Banc file, like `Banc/<area>/<map>_Child_Static.bcett.byml.zs`.
    pub file: String,
    /// Its placement's hash, which is the check's.
    pub hash: u64,
    pub pos: [f32; 3],
}

impl Fish {
    pub fn holder(&self) -> &'static str {
        match self.actor == **LOACH {
            true => LOACH_HOLDER,
            false => HOLDER,
        }
    }

    /// The Bool the hook sets once Link lands it.
    pub fn landed(&self) -> String {
        landed(self.hash)
    }

    /// The Bool set once it gives its item.
    pub fn got(&self) -> String {
        got(self.hash)
    }

    /// Where the hook finds it: its placement, its `Landed` Bool to set.
    /// Nothing takes a fish, so no drop names it: its name is its own. A
    /// fish is caught, not broken or walked up to, so it's never known-able.
    pub fn spot(&self) -> Spot {
        Spot {
            flag: murmur3(self.landed().as_bytes()),
            name: Spot::name_hash(self.actor.as_bytes()),
            at: self.pos.map(|v| v.round() as i16),
            placed: self.hash,
            twin: 0,
            held: 0,
            far: 0,
            follows: false,
            known: 0,
            map: 0,
        }
    }
}

fn landed(hash: u64) -> String {
    format!("Rando_Fish_Landed_{hash}")
}

fn got(hash: u64) -> String {
    format!("Rando_Fish_Got_{hash}")
}

/// The Banc files the pond's fish are placed in, one per era.
fn files() -> Vec<String> {
    [map::HYRULE_FIELD_CHILD, map::HYRULE_FIELD_ADULT]
        .map(|m| format!("Banc/{}/{m}_Static.bcett.byml.zs", flag::HYRULE_FIELD))
        .into()
}

/// Every fish the pond places, by hash. Kept per dump: finding them reads
/// the pond's maps, and the export asks once a seed.
pub fn find(romfs: &Romfs) -> Result<Vec<Fish>> {
    static KEPT: PerDump<Vec<Fish>> = PerDump::new();
    KEPT.get(romfs, || read(romfs))
}

fn read(romfs: &Romfs) -> Result<Vec<Fish>> {
    let mut fish = Vec::new();
    for (file, doc) in load_bancs(romfs, files()) {
        let doc = doc?;
        for a in actors(&doc.root)? {
            let Some(actor) =
                str_field(a, GYAML).filter(|g| [BASS, LOACH].iter().any(|n| *g == n.get()))
            else {
                continue;
            };
            fish.push(Fish {
                actor: actor.to_owned(),
                file: file.clone(),
                hash: hash_of(a).context("a fish without a hash")?,
                pos: vec3(a, "Translate").unwrap_or_default(),
            });
        }
    }
    fish.sort_by_key(|f| f.hash);
    Ok(fish)
}

/// Whether `holder` is a fish's.
pub fn is_holder(holder: &str) -> bool {
    holder == HOLDER || holder == LOACH_HOLDER
}

pub fn is_fish(check: &ItemCheck) -> bool {
    is_holder(&check.holder)
}

/// One check per fish.
pub fn checks(fish: &[Fish]) -> Vec<ItemCheck> {
    fish.iter()
        .map(|f| {
            let holder = f.holder().to_owned();
            ItemCheck {
                filler: Some(Filler::Fish),
                ..gifts::check(f.file.clone(), area_of(&f.file), f.hash, holder, VANILLA)
            }
        })
        .collect()
}

/// The fish checks a new game deals: all of them with the setting on.
pub fn dealt(romfs: &Romfs, on: bool) -> Result<Vec<ItemCheck>> {
    match on {
        true => Ok(checks(&find(romfs)?)),
        false => Ok(Vec::new()),
    }
}

/// The Bools the fish add, two each.
pub fn flags(fish: &[Fish]) -> Vec<String> {
    fish.iter().flat_map(|f| [f.landed(), f.got()]).collect()
}

/// The Bool set once the fish at check `hash`, held by `holder`, gives its
/// item.
pub fn flag_at(holder: &str, hash: u64) -> Option<String> {
    is_holder(holder).then(|| got(hash))
}
