//! The fishing pond's fish: 18 bass and a loach per era's file, 38
//! placements. How Link's catch gives one's item is `fish`'s.

use anyhow::{Context, Result};
use ounce_formats::murmur3;
use ounce_romfs::Romfs;
use zootr_hook::Spot;

use crate::checks::{
    self, Filler, GYAML, ItemCheck, actors, area_of, hash_of, load_bancs, str_field, vec3,
};
use crate::known::{ActorName, ItemName, actor, item, map};
use crate::per_dump::PerDump;

/// The pond's fish: its bass, and its one loach.
pub const BASS: &ActorName = actor::ANIMAL_FISH_BASS;
pub const LOACH: &ActorName = actor::ANIMAL_FISH_LOACH;
/// What a fish brings to the pool: the pond gives nothing of its own for a
/// fish, so a rupee, the cheapest junk but one.
pub const VANILLA: &ItemName = item::T_BOX_RUPEE_BLUE;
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
            flag: murmur3(self.landed()),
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
        .map(|m| format!("Banc/{}/{m}_Static.bcett.byml.zs", map::HYRULE_FIELD))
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
                ..checks::event_check(f.file.clone(), area_of(&f.file), f.hash, holder, VANILLA)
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use ounce_formats::vec3::flat;

    use super::*;
    use crate::checks::is_child;
    use crate::game::dev_dump;
    use crate::world::Era;

    /// The game's fish, or `None` without a dump.
    fn fish() -> Option<(Romfs, Vec<Fish>)> {
        let romfs = dev_dump()?;
        let fish = find(&romfs).unwrap();
        Some((romfs, fish))
    }

    fn at(actor: &ActorName, file: &str, hash: u64) -> Fish {
        Fish {
            actor: actor.get().to_owned(),
            file: file.into(),
            hash,
            pos: [1.4, -2.6, 3.5],
        }
    }

    #[test]
    fn a_fish_holder_is_told_from_others() {
        assert!(is_holder(HOLDER) && is_holder(LOACH_HOLDER));
        assert!(!is_holder("Cow") && !is_holder("Pond"));
        assert_eq!(flag_at(HOLDER, 7), Some("Rando_Fish_Got_7".into()));
        assert_eq!(flag_at("Cow", 7), None);
    }

    #[test]
    fn a_fish_spot_sets_its_landed_bool_at_its_placement() {
        let bass = at(BASS, "Banc/FakeArea/FakeMap_Child_Static.bcett.byml.zs", 9);
        let spot = bass.spot();
        assert_eq!(spot.flag, murmur3(b"Rando_Fish_Landed_9"));
        assert_eq!(spot.placed, 9);
        assert_eq!(spot.twin, 0);
        assert_eq!(spot.at, [1, -3, 4]);
        assert_eq!(flags(&[bass]), ["Rando_Fish_Landed_9", "Rando_Fish_Got_9"]);
        assert_eq!(at(LOACH, "x", 1).holder(), LOACH_HOLDER);
    }

    #[test]
    fn the_pond_places_eighteen_bass_and_a_loach_at_each_age() {
        let Some((_, fish)) = fish() else { return };
        assert_eq!(fish.len(), 38);
        for child in [true, false] {
            let age: Vec<&Fish> = fish.iter().filter(|f| is_child(&f.file) == child).collect();
            let loach = age.iter().filter(|f| f.holder() == LOACH_HOLDER).count();
            assert_eq!((age.len(), loach), (19, 1), "child {child}");
        }
        let checks = checks(&fish);
        assert!(checks.iter().all(is_fish));
        let hashes: BTreeSet<u64> = checks.iter().map(|c| c.hash).collect();
        assert_eq!(hashes.len(), 38);
    }

    /// Every fish is named, its age and kind in its name, and a child fish
    /// shares its number with the adult one in its spot.
    #[test]
    fn every_fish_is_named_by_age_and_spot() {
        let Some((_, fish)) = fish() else { return };
        let name =
            |f: &Fish| crate::check_names::of(f.hash).unwrap_or_else(|| panic!("{}", f.hash));
        for f in &fish {
            let age = if is_child(&f.file) { "Child" } else { "Adult" };
            let kind = if f.holder() == LOACH_HOLDER {
                "Loach"
            } else {
                "Bass"
            };
            assert!(
                name(f).starts_with(&format!("LH {age} Pond {kind}")),
                "{}",
                name(f)
            );
        }
        for c in fish.iter().filter(|f| is_child(&f.file)) {
            let twin = (fish.iter()).find(|a| !is_child(&a.file) && flat(a.pos, c.pos) < 0.5);
            let twin = twin.unwrap_or_else(|| panic!("no adult fish at {:?}", c.pos));
            assert_eq!(name(c).replace("Child", "Adult"), name(twin));
        }
    }

    #[test]
    fn every_fish_has_a_rule_with_the_setting_at_its_age() {
        let Some((_, fish)) = fish() else { return };
        let book = crate::rules::Book::load().unwrap();
        for f in &fish {
            let rule = book
                .check(f.hash)
                .unwrap_or_else(|| panic!("no rule for fish {}", f.hash));
            assert!(rule.optional, "fish {}", f.hash);
            let (place, era) = rule.place.clone().unwrap();
            let (want, era_want) = match is_child(&f.file) {
                true => (map::HYRULE_FIELD_CHILD.get(), Era::Child),
                false => (map::HYRULE_FIELD_ADULT.get(), Era::Adult),
            };
            assert_eq!((place.as_str(), era), (want, era_want), "fish {}", f.hash);
        }
    }
}
