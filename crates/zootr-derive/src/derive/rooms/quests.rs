//! Placements a quest step adds or removes: the Kokiri Forest's houses lose
//! their doors once the Forest Sage wakes, its people come and go by the
//! sage quest's steps. Derive lists them per map so none goes unseen.

use std::collections::{BTreeSet, HashMap};

use anyhow::Result;
use ounce_romfs::Romfs;

use super::Scope;
use zootr_game::checks::{GYAML, actors, banc_files, hash_of, load_bancs, str_field};
use zootr_game::known::MapName;
use zootr_game::placed::map_of;
use zootr_game::world::{Presence, presence_of};
use zootr_ids::steps;
use zootr_ids::vocab::{Deed, IMPLIES};

/// A placement whose presence a quest step sets.
#[derive(Debug, PartialEq)]
pub struct Gated {
    pub map: MapName,
    pub hash: u64,
    pub actor: String,
    pub presence: Presence,
    /// What promises the step, when a rule word does.
    pub deed: Option<Deed>,
    /// It holds a check.
    pub check: bool,
}

/// A quest step's gate on a placement, as derive pays it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Gate {
    /// What promises the step.
    pub deed: Deed,
    /// It stands until the step, rather than once it's done.
    pub negated: bool,
}

/// The gates of `gated` whose step a rule word promises, by placement.
/// A step with no word stays in the report only.
pub(super) fn gates(gated: &[Gated]) -> HashMap<u64, Gate> {
    (gated.iter())
        .filter_map(|g| {
            let gate = Gate {
                deed: g.deed?,
                negated: g.presence.negated,
            };
            Some((g.hash, gate))
        })
        .collect()
}

/// The quest and step a presence flag names: the forest sage's "is after
/// step 8" flag is its quest past `Step08`, its "is completed" flag its
/// quest at its end, with no step named.
fn quest_step(flag: &str) -> Option<(&str, Option<&str>)> {
    let stem = flag.strip_suffix("_Exp")?;
    if let Some(quest) = stem.strip_suffix("_IsCompleted") {
        return Some((quest, None));
    }
    let (quest, step) = stem.split_once("_IsAfter_")?;
    step.starts_with("Step").then_some((quest, Some(step)))
}

/// The deed that promises `flag`'s step: one at that step, or one at the
/// quest's end, which is past every step.
fn deed_for(flag: &str) -> Option<Deed> {
    let (quest, step) = quest_step(flag)?;
    (IMPLIES.iter())
        .filter(|(_, at)| *steps::quest(*at) == *quest)
        .find(|(_, at)| at.is_last() || Some(at.name()) == step)
        .map(|(deed, _)| *deed)
}

/// Every quest-gated placement in `scope`'s maps, in map order.
pub fn gated(romfs: &Romfs, scope: &Scope) -> Result<Vec<Gated>> {
    let maps: BTreeSet<&str> = scope.maps.iter().map(|(m, _)| m.get()).collect();
    let mut checks: BTreeSet<u64> = zootr_logic::holders::roster::all(romfs)?
        .iter()
        .map(|c| c.hash)
        .collect();
    checks.extend(zootr_edits::pickups::every(romfs)?.iter().map(|c| c.hash));
    let mut out = vec![];
    let own = |rel: &String| maps.contains(map_of(rel));
    let own = banc_files(romfs)?.into_iter().filter(own).collect();
    for (rel, doc) in load_bancs(romfs, own) {
        let (map, doc) = (MapName::of(map_of(&rel)), doc?);
        for a in actors(&doc.root)? {
            let Some(presence) = presence_of(a).filter(|p| quest_step(&p.flag).is_some()) else {
                continue;
            };
            let hash = hash_of(a).unwrap_or_default();
            out.push(Gated {
                map,
                hash,
                actor: str_field(a, GYAML).unwrap_or_default().to_owned(),
                deed: deed_for(&presence.flag),
                presence,
                check: checks.contains(&hash),
            });
        }
    }
    out.sort_by(|a, b| (&a.map, &a.actor, a.hash).cmp(&(&b.map, &b.actor, b.hash)));
    out.dedup_by(|a, b| a.map == b.map && a.hash == b.hash);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use oot_api::Area;

    use super::*;
    use zootr_ids::vocab::Beat;

    #[test]
    fn a_flag_names_its_quest_and_step() {
        assert_eq!(
            quest_step("FakeSage_IsCompleted_Exp"),
            Some(("FakeSage", None))
        );
        assert_eq!(
            quest_step("FakeSage_IsAfter_Step08_Exp"),
            Some(("FakeSage", Some("Step08")))
        );
        assert_eq!(quest_step("FakeSage_IsAfter_Ready_Exp"), None);
        assert_eq!(quest_step("FakeAge_IsChild"), None);
    }

    #[test]
    fn the_forest_sage_waking_is_beating_phantom_ganon() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let scope = Scope::of(&romfs, Area::KokiriForest.word()).unwrap();
        let gated = gated(&romfs, &scope).unwrap();
        let woken: Vec<_> = (gated.iter())
            .filter(|g| g.deed == Some(Deed::Beat(Beat::PhantomGanon)))
            .collect();
        let gone = woken.iter().filter(|g| g.presence.negated).count();
        assert!(gone >= 4, "{gated:#?}");
    }
}
