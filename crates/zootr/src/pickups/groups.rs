//! A logic module making a holder appear or watching it runs only the
//! holder: a copy of it (a step's, or its picked twin) would spawn as a plain
//! placement, outside the module. A quiet-watched holder's copy gets a
//! duplicate of each `AiGroup` naming the holder, the copy's hash in the
//! holder's place, so the module runs the copy as it runs the holder
//! (research: upgrades off chests, watched holders). The copy names its own
//! clone of each sensor `Area` the group names: an `Area` two instances of
//! a module share can stop the map loading (research: Fire Temple crate
//! freeze). The copy and its areas join the lists of what comes and goes
//! together the holder is in, as [`super::nodes`]'s do: left out, two ferns
//! one group names hung Link by them in Kokiri Forest (Mac, 2026-12-22).

use std::collections::BTreeSet;

use anyhow::Result;
use ounce_formats::Byml;

use super::nodes::stand_together;
use crate::checks::copy_hash;
use crate::checks::{self, GYAML, hash_of, str_field};
use crate::known::{actor, field};
use crate::shows::copy_in;

const HASH: &str = "Hash";
pub(super) const REFERENCES: &str = "References";
pub(super) const REFERENCE: &str = "Reference";

/// Duplicate each of `root`'s `AiGroups` naming a holder, once per copy in
/// `copies` (copy by the holder it copies), each with its own clones of the
/// group's `Area`s. Whether `root`, a map's doc, gained any.
pub fn copy(root: &mut Byml, copies: &[(u64, u64)]) -> Result<bool> {
    let areas: BTreeSet<u64> = (checks::actors(root)?.iter())
        .filter(|a| str_field(a, GYAML) == Some(actor::AREA.get()))
        .filter_map(hash_of)
        .collect();
    let Some(Byml::Array(groups)) = root.as_mut_map()?.get_mut(field::AI_GROUPS.get()) else {
        return Ok(false);
    };
    let mut added = Vec::new();
    // Each area cloned, by its clone.
    let mut clones = BTreeSet::new();
    for (of, copy) in copies {
        for group in groups.iter().filter(|g| names(g, *of)) {
            let mut dup = group.clone();
            let map = dup.as_mut_map()?;
            let hash = map.get(HASH).and_then(|h| h.as_int::<u64>().ok());
            map.insert(
                HASH.into(),
                Byml::U64(copy_hash(hash.unwrap_or(0) ^ copy, 1)),
            );
            if let Some(Byml::Array(refs)) = map.get_mut(REFERENCES) {
                for r in refs.iter_mut() {
                    let to = match reference(r) {
                        Some(h) if h == *of => *copy,
                        Some(h) if areas.contains(&h) => {
                            let clone = copy_hash(h ^ copy, 1);
                            clones.insert((h, clone));
                            clone
                        }
                        _ => continue,
                    };
                    r.as_mut_map()?.insert(REFERENCE.into(), Byml::U64(to));
                }
            }
            added.push(dup);
        }
    }
    let grew = !added.is_empty();
    groups.extend(added);
    let clones: Vec<_> = clones.into_iter().collect();
    copy_in(root, &clones)?;
    for (of, copy) in clones.iter().chain(copies) {
        stand_together(root, *of, *copy)?;
    }
    Ok(grew)
}

/// Whether `group` names placement `hash` among its references.
pub(crate) fn names(group: &Byml, hash: u64) -> bool {
    let refs = group
        .as_map()
        .ok()
        .and_then(|g| g.get(REFERENCES)?.as_array().ok());
    refs.is_some_and(|refs| refs.iter().any(|r| reference(r) == Some(hash)))
}

/// The actor hash a group's reference `r` names.
pub(super) fn reference(r: &Byml) -> Option<u64> {
    r.as_map().ok()?.get(REFERENCE)?.as_int().ok()
}

#[cfg(test)]
mod tests {
    use oot_api::Check;

    use super::*;
    use crate::checks;
    use crate::game::dev_dump;

    /// A pot in Ganon's Castle's first room, made once the barriers show.
    const LATE_POT: u64 = Check::GanonsCastleBarrierPot3.hash();

    /// A Shadow Temple pot a room's module watches through 2 sensor areas.
    const POT: u64 = Check::ShadowTempleB4AfterBoatUpperPot2.hash();

    /// The map of `kind`'s check `hash`.
    fn doc(romfs: &ounce_romfs::Romfs, kind: &crate::pickups::Kind, hash: u64) -> Byml {
        let checks = kind.checks(romfs).unwrap();
        let check = checks.iter().find(|c| c.hash == hash).unwrap();
        checks::load_banc(romfs, &check.file).unwrap().root
    }

    /// The hashes `group` refers to, in order.
    fn refs(group: &Byml) -> Vec<u64> {
        let refs = group.as_map().unwrap()[REFERENCES].as_array().unwrap();
        refs.iter().filter_map(reference).collect()
    }

    /// `root`'s placements by hash.
    fn placed(root: &Byml) -> std::collections::HashMap<u64, &Byml> {
        let actors = checks::actors(root).unwrap().iter();
        actors.filter_map(|a| Some((hash_of(a)?, a))).collect()
    }

    fn naming(root: &Byml, hash: u64) -> Vec<Byml> {
        let groups = root.as_map().unwrap()[field::AI_GROUPS.get()]
            .as_array()
            .unwrap();
        groups.iter().filter(|g| names(g, hash)).cloned().collect()
    }

    #[test]
    fn a_copy_of_a_watched_holder_gets_its_own_group() {
        let Some(romfs) = dev_dump() else { return };
        let mut root = doc(&romfs, &crate::pickups::POTS, LATE_POT);
        let [vanilla] = &naming(&root, LATE_POT)[..] else {
            panic!("one group names the pot");
        };
        let copy = copy_hash(LATE_POT, 1);
        assert!(super::copy(&mut root, &[(LATE_POT, copy)]).unwrap());

        // The holder's group stays, and the copy's is the same group with
        // the copy in the holder's place, under a hash of its own.
        assert_eq!(&naming(&root, LATE_POT)[..], std::slice::from_ref(vanilla));
        let [dup] = &naming(&root, copy)[..] else {
            panic!("one group names the copy");
        };
        let field = |g: &Byml, k: &str| g.as_map().unwrap()[k].clone();
        assert_eq!(field(dup, "Logic"), field(vanilla, "Logic"));
        assert_ne!(field(dup, HASH), field(vanilla, HASH));
        let swapped: Vec<u64> = refs(vanilla)
            .into_iter()
            .map(|r| if r == LATE_POT { copy } else { r })
            .collect();
        assert_eq!(refs(dup), swapped);
    }

    #[test]
    fn each_copy_watches_through_its_own_areas() {
        let Some(romfs) = dev_dump() else { return };
        let mut root = doc(&romfs, &crate::pickups::POTS, POT);
        let [vanilla] = &naming(&root, POT)[..] else {
            panic!("one group names the pot");
        };
        let before = placed(&root).len();
        let copies = [1, 2].map(|k| (POT, copy_hash(POT, k)));
        assert!(super::copy(&mut root, &copies).unwrap());

        assert_eq!(&naming(&root, POT)[..], std::slice::from_ref(vanilla));
        let placed = placed(&root);
        let area =
            |h: &u64| placed.get(h).and_then(|a| str_field(a, GYAML)) == Some(actor::AREA.get());
        let areas: Vec<u64> = refs(vanilla).into_iter().filter(area).collect();
        assert_eq!(areas.len(), 2);
        let mut seen = BTreeSet::new();
        for (_, copy) in copies {
            let [dup] = &naming(&root, copy)[..] else {
                panic!("one group names the copy");
            };
            let theirs: Vec<u64> = refs(dup).into_iter().filter(area).collect();
            assert_eq!(theirs.len(), areas.len());
            for (mine, clone) in areas.iter().zip(&theirs) {
                assert!(seen.insert(*clone), "a clone shared between copies");
                assert!(!areas.contains(clone), "a copy names the holder's area");
                // The same sensor, in the same place.
                let at = |h: &u64| checks::vec3(placed[h], "Translate");
                assert_eq!(at(mine), at(clone));
            }
            // Its other references stay shared.
            let others = |g: &Byml| refs(g).into_iter().filter(|h| !area(h)).count();
            assert_eq!(others(dup), others(vanilla));
        }
        assert_eq!(placed.len(), before + 2 * areas.len());
    }

    /// Left out of the lists, the copies of two ferns one group names hung
    /// Link by them.
    #[test]
    fn a_copy_and_its_areas_come_and_go_with_the_holders_group() {
        let Some(romfs) = dev_dump() else { return };
        let fern = Check::KFWeedingYardChildBush3.hash();
        for (kind, holder) in [
            (&crate::pickups::BUSHES, fern),
            (&crate::pickups::POTS, POT),
        ] {
            let mut root = doc(&romfs, kind, holder);
            let twin = copy_hash(holder, 1);
            assert!(super::copy(&mut root, &[(holder, twin)]).unwrap());
            let [dup] = &naming(&root, twin)[..] else {
                panic!("one group names the copy");
            };
            let mut listed = 0;
            for key in [field::SIMULTANEOUS_GROUPS, field::FAR_DELETE_GROUPS] {
                for list in root.as_map().unwrap()[key.get()].as_array().unwrap() {
                    let list: Vec<u64> = (list.as_array().unwrap().iter())
                        .map(|h| h.as_int().unwrap())
                        .collect();
                    if list.contains(&holder) {
                        assert!(list.is_sorted());
                        assert!(refs(dup).iter().all(|h| list.contains(h)), "{holder}");
                        listed += 1;
                    }
                }
            }
            assert!(listed > 0, "{holder}");
        }
    }

    #[test]
    fn a_holder_no_group_names_gets_none() {
        let Some(romfs) = dev_dump() else { return };
        let mut root = doc(&romfs, &crate::pickups::POTS, LATE_POT);
        assert!(!copy(&mut root, &[(1, 2)]).unwrap());
    }
}
