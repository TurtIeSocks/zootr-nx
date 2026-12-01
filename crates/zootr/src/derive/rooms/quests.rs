//! Placements a quest step adds or removes: the Kokiri Forest's houses lose
//! their doors once the Forest Sage wakes, its people come and go by the
//! sage quest's steps. Derive lists them per map so none goes unseen.

use std::collections::{BTreeSet, HashMap};

use anyhow::Result;
use ounce_formats::Romfs;

use super::Scope;
use crate::checks::{GYAML, actors, banc_files, hash_of, load_bancs, str_field};
use crate::rules::vocab::IMPLIES;
use crate::warp::map_of;
use crate::world::{Presence, presence_of};

/// A placement whose presence a quest step sets.
#[derive(Debug, PartialEq)]
pub struct Gated {
    pub map: String,
    pub hash: u64,
    pub actor: String,
    pub presence: Presence,
    /// The rule word that promises the step, when one does.
    pub word: Option<&'static str>,
    /// It holds a check.
    pub check: bool,
}

/// A quest step's gate on a placement, as derive pays it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Gate {
    /// The rule word that promises the step.
    pub word: &'static str,
    /// It stands until the step, rather than once it's done.
    pub negated: bool,
}

/// The gates of `gated` whose step a rule word promises, by placement.
/// A step with no word stays in the report only.
pub(super) fn gates(gated: &[Gated]) -> HashMap<u64, Gate> {
    (gated.iter())
        .filter_map(|g| {
            let gate = Gate {
                word: g.word?,
                negated: g.presence.negated,
            };
            Some((g.hash, gate))
        })
        .collect()
}

/// The quest and step a presence flag names: the forest sage's
/// "is completed" flag is its quest at `Complete`, its "is after step 8"
/// flag past `Step08`.
fn quest_step(flag: &str) -> Option<(&str, &str)> {
    let stem = flag.strip_suffix("_Exp")?;
    if let Some(quest) = stem.strip_suffix("_IsCompleted") {
        return Some((quest, "Complete"));
    }
    let (quest, step) = stem.split_once("_IsAfter_")?;
    step.starts_with("Step").then_some((quest, step))
}

/// The word that promises `flag`'s step: one at that step, or one at the
/// quest's end, which is past every step.
fn word_for(flag: &str) -> Option<&'static str> {
    let (quest, step) = quest_step(flag)?;
    (IMPLIES.iter())
        .filter(|(_, flow, _)| flow.get() == quest)
        .find(|(_, _, at)| *at == step || *at == "Complete")
        .map(|(word, ..)| *word)
}

/// Every quest-gated placement in `scope`'s maps, in map order.
pub fn gated(romfs: &Romfs, scope: &Scope) -> Result<Vec<Gated>> {
    let maps: BTreeSet<&str> = scope.maps.iter().map(|(m, _)| m.as_str()).collect();
    let mut checks: BTreeSet<u64> = crate::checks::all(romfs)?.iter().map(|c| c.hash).collect();
    checks.extend(crate::pickups::every(romfs)?.iter().map(|c| c.hash));
    let mut out = vec![];
    let own = |rel: &String| maps.contains(map_of(rel));
    let own = banc_files(romfs)?.into_iter().filter(own).collect();
    for (rel, doc) in load_bancs(romfs, own) {
        let (map, doc) = (map_of(&rel), doc?);
        for a in actors(&doc.root)? {
            let Some(presence) = presence_of(a).filter(|p| quest_step(&p.flag).is_some()) else {
                continue;
            };
            let hash = hash_of(a).unwrap_or_default();
            out.push(Gated {
                map: map.to_owned(),
                hash,
                actor: str_field(a, GYAML).unwrap_or_default().to_owned(),
                word: word_for(&presence.flag),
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
    use super::*;

    #[test]
    fn a_flag_names_its_quest_and_step() {
        assert_eq!(
            quest_step("FakeSage_IsCompleted_Exp"),
            Some(("FakeSage", "Complete"))
        );
        assert_eq!(
            quest_step("FakeSage_IsAfter_Step08_Exp"),
            Some(("FakeSage", "Step08"))
        );
        assert_eq!(quest_step("FakeSage_IsAfter_Ready_Exp"), None);
        assert_eq!(quest_step("FakeAge_IsChild"), None);
    }

    #[test]
    fn the_forest_sage_waking_is_beating_phantom_ganon() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let scope = Scope::of(&romfs, "kokiri-forest").unwrap();
        let gated = gated(&romfs, &scope).unwrap();
        let woken: Vec<_> = (gated.iter())
            .filter(|g| g.word == Some("beat:phantom-ganon"))
            .collect();
        let gone = woken.iter().filter(|g| g.presence.negated).count();
        assert!(gone >= 4, "{gated:#?}");
    }
}
