//! What a check takes, for the check panel: the words on its best way
//! there and in its own rule, and the items that meet each at each age.

use serde::Serialize;

use super::{Age, Standing};
use crate::rules::Need;
use crate::world::Era;

/// What a check takes.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Details {
    /// The steps of its best way there that need something, then its own
    /// rule. Empty when it takes nothing.
    pub steps: Vec<NeedStep>,
    /// Each age that could ever get it.
    pub ages: Vec<Age>,
}

/// One step on a check's way, or its own rule.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct NeedStep {
    /// The places it leads from and to, by name. Both `None` for the
    /// check's own rule, `to` alone for a warp.
    pub from: Option<String>,
    pub to: Option<String>,
    /// Its rule in its rule file's words.
    pub words: String,
    /// Whether Link meets it.
    pub met: bool,
    /// The item actors its rule comes down to, for the spoilers' Where.
    pub items: Vec<String>,
    /// How it reads for Link at each age it's taken at.
    pub ages: Vec<StepRead>,
}

/// A step at one age: what Link holds that meets it, or what he lacks.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct StepRead {
    pub age: Age,
    pub met: bool,
    /// The items, by game name: what he holds when met, else what he lacks.
    pub parts: Vec<String>,
    /// Whether `parts` are alternatives, any one enough. Else he needs all.
    pub any: bool,
}

impl Standing {
    /// What the check `hash` takes as of the last [`Standing::update`].
    pub fn details(&self, hash: u64) -> Details {
        let (world, words) = (&self.world, &self.words);
        let ever = |era: Era| {
            (world.locations.iter())
                .find(|l| l.hash == hash && self.ever[l.place] && world.places[l.place].1 == era)
        };
        let eras: Vec<Era> = [Era::Child, Era::Adult]
            .into_iter()
            .filter(|e| ever(*e).is_some())
            .collect();
        if eras.is_empty() {
            return Details::default();
        }
        let read = |need: &Need, eras: &[Era]| -> Vec<StepRead> {
            (eras.iter())
                .filter_map(|&era| {
                    let (met, parts, any) = words.reading(need, era, &self.have)?;
                    Some(StepRead {
                        age: Age::of(era),
                        met,
                        parts,
                        any,
                    })
                })
                .collect()
        };
        let path = world.way(&self.have, hash);
        let mut steps: Vec<NeedStep> = Vec::new();
        for &e in path.as_ref().map_or(&[][..], |(_, edges)| edges) {
            let edge = &world.edges[e];
            let era = world.places[edge.to].1;
            let Some(said) = words.said(edge.words.as_ref(), &edge.need, &[era]) else {
                continue;
            };
            // Met as its reading says: a flag Link could set reads as the
            // rule that sets it, met once he holds its items.
            let ages = read(&edge.need, &[era]);
            steps.push(NeedStep {
                from: edge.from.map(|f| words.place(&world.places[f].0)),
                to: Some(words.place(&world.places[edge.to].0)),
                words: said,
                met: ages.iter().all(|r| r.met),
                items: words.actors(&edge.need, era),
                ages,
            });
        }
        // The check's own rule, read across every age that gets it.
        let rule = words.book().check(hash).map(|c| &c.needs);
        let first = path.map_or_else(|| ever(eras[0]), |(l, _)| Some(&world.locations[l]));
        if let Some(l) = first
            && let Some(said) = words.said(rule, &l.need, &eras)
        {
            let mut items: Vec<String> = (eras.iter())
                .filter_map(|&era| Some(words.actors(&ever(era)?.need, era)))
                .flatten()
                .collect();
            items.sort();
            items.dedup();
            let ages: Vec<StepRead> = (eras.iter())
                .filter_map(|&era| read(&ever(era)?.need, &[era]).pop())
                .collect();
            steps.push(NeedStep {
                met: ages.iter().any(|r| r.met),
                words: said,
                items,
                ages,
                ..NeedStep::default()
            });
        }
        Details {
            steps,
            ages: eras.into_iter().map(Age::of).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::super::tests::*;
    use super::*;
    use crate::settings::Settings;

    /// The Deku Tree's Slingshot Chest, behind the first scrub's door.
    const SLINGSHOT_CHEST: u64 = 821372075822700622;

    /// Dodongo's Cavern's 2F Upper Lizalfos Chest: its rule the flag
    /// beating both Lizalfos sets.
    const LIZALFOS_CHEST: u64 = 850464708089653824;

    fn words(d: &Details) -> Vec<&str> {
        d.steps.iter().map(|s| s.words.as_str()).collect()
    }

    #[test]
    fn the_slingshot_chest_takes_the_scrub_and_nothing_of_its_own() {
        let Some(mut s) = standing(&Settings::new(), &[]) else {
            return;
        };
        s.update(&[], &[], &BTreeSet::new());
        let chest = s.details(SLINGSHOT_CHEST);
        let [.., step] = &chest.steps[..] else {
            panic!("{chest:?}");
        };
        assert_eq!(
            step.words, "beat-deku-scrub",
            "the scrub's door, and nothing of its own: {chest:?}"
        );
        assert!(
            step.to.as_deref().is_some_and(|t| t.contains("Slingshot")),
            "{step:?}"
        );
        assert_eq!(chest.ages, [Age::Child], "only a child gets in");
        let [read] = &step.ages[..] else {
            panic!("{step:?}");
        };
        // He starts with the Kokiri Sword and the Deku Shield: what meets it.
        assert!(read.met && step.met, "{read:?}");
        assert_eq!(
            read.parts,
            ["Deku Shield"],
            "what he holds, not every way: {read:?}"
        );
        holding_all_but(&mut s, "");
        let chest = s.details(SLINGSHOT_CHEST);
        assert!(chest.steps.iter().all(|s| s.met), "{chest:?}");
        let held = &chest.steps.last().unwrap().ages[0];
        assert!(
            held.met && !held.parts.is_empty(),
            "what he holds that meets it: {held:?}"
        );
    }

    #[test]
    fn a_flag_reads_as_its_own_rule_never_its_hash() {
        let Some(mut s) = standing(&crate::impossible::every_kind(), &[]) else {
            return;
        };
        s.update(&[], &[], &BTreeSet::new());
        let chest = s.details(LIZALFOS_CHEST);
        assert!(!chest.steps.is_empty(), "{chest:?}");
        assert!(
            words(&chest)
                .iter()
                .all(|w| !w.contains('#') && !w.contains("flag:")),
            "{chest:?}"
        );
    }

    #[test]
    fn a_check_both_ages_reach_reads_its_rule_at_each() {
        let on = Settings::from([
            (crate::settings::SKULLTULAS.into(), true.into()),
            (crate::presets::ADULT_DEKU_TREE.into(), true.into()),
        ]);
        let Some(mut s) = standing(&on, &[]) else {
            return;
        };
        s.update(&[sword()], &[], &BTreeSet::new());
        let gs = s.details(DEKU_BASEMENT_GS);
        assert_eq!(gs.ages, [Age::Child, Age::Adult], "{gs:?}");
        let own = gs.steps.last().unwrap();
        let at = |age: Age| {
            (own.ages.iter())
                .find(|r| r.age == age)
                .map(|r| r.parts.join(" "))
        };
        let (child, adult) = (
            at(Age::Child).unwrap_or_default(),
            at(Age::Adult).unwrap_or_default(),
        );
        assert!(
            child.contains("Slingshot") && adult.contains("Bow"),
            "{own:?}"
        );
    }

    #[test]
    fn an_unreached_check_names_the_steps_it_lacks() {
        let Some(mut s) = standing(&Settings::new(), &[]) else {
            return;
        };
        s.update(&[], &[], &BTreeSet::new());
        for hash in [WATER, ROCK_SCRUB, GROTTO] {
            let d = s.details(hash);
            assert!(d.steps.iter().any(|s| !s.met), "{hash}: {d:?}");
            let lacking = (d.steps.iter()).flat_map(|s| &s.ages).filter(|r| !r.met);
            assert!(lacking.clone().count() > 0, "{hash}: {d:?}");
            for r in lacking {
                assert!(!r.parts.is_empty(), "{hash}: what it lacks: {d:?}");
            }
        }
    }

    #[test]
    fn a_check_without_a_rule_reads_its_compiled_need_in_words() {
        let Some(mut s) = standing(&Settings::new(), &[]) else {
            return;
        };
        holding_all_but(&mut s, "GlassTruth");
        let chest = s.details(BOTW_BOMBABLE);
        let lacks: Vec<&NeedStep> = chest.steps.iter().filter(|s| !s.met).collect();
        assert!(!lacks.is_empty(), "{chest:?}");
        assert!(
            words(&chest).iter().all(|w| !w.contains('_')),
            "in words, not ids: {chest:?}"
        );
        // What he lacks drops what he holds: Lenses of Truth alone.
        for read in lacks.iter().flat_map(|s| s.ages.iter().filter(|r| !r.met)) {
            assert_eq!(read.parts, ["Lenses of Truth"], "{chest:?}");
        }
    }

    /// Whether `text` holds a `#` and hex digits the way a raw flag hash
    /// prints.
    fn has_hash(text: &str) -> bool {
        text.split('#')
            .skip(1)
            .any(|rest| rest.chars().take_while(char::is_ascii_hexdigit).count() >= 4)
    }

    /// Whether `text` lists what a group or a level says in one name: a
    /// Bombchu pack, a bottle's contents, a count of an upgrade line.
    fn noisy(text: &str) -> bool {
        [
            "Five Bombchus",
            "Empty Bottle or",
            "× Hookshot",
            "× Goron Bracelet",
        ]
        .iter()
        .any(|n| text.contains(n))
    }

    #[test]
    fn no_check_reads_a_raw_hash_id_or_item_group_or_leaves_out_an_age() {
        assert!(has_hash("Flag #0123abcd or Bow") && !has_hash("Slingshot or Bow"));
        let mut on = crate::impossible::every_kind();
        on.insert(crate::presets::ADULT_DEKU_TREE.into(), true.into());
        let Some(mut s) = standing(&on, &[]) else {
            return;
        };
        s.update(&[], &[], &BTreeSet::new());
        let hashes: BTreeSet<u64> = s.world.locations.iter().map(|l| l.hash).collect();
        assert!(hashes.len() > 1000, "{} checks", hashes.len());
        let mut out = Vec::new();
        for hash in hashes {
            let name = (s.words.book().check(hash)).map_or("(no rule)", |c| c.name.as_str());
            let d = s.details(hash);
            let reads = (d.steps.iter())
                .flat_map(|s| &s.ages)
                .map(|r| r.parts.join(if r.any { " or " } else { " + " }));
            let texts = (d.steps.iter())
                .flat_map(|s| [Some(&s.words), s.from.as_ref(), s.to.as_ref()])
                .flatten()
                .cloned()
                .chain(reads);
            for text in &texts.collect::<Vec<_>>() {
                if text.contains("flag:") || has_hash(text) || text.contains("Item_") || noisy(text)
                {
                    out.push(format!("{name} [{hash}]: \"{text}\""));
                }
            }
            let eras = (s.world.locations.iter())
                .filter(|l| l.hash == hash && s.ever[l.place])
                .map(|l| s.world.places[l.place].1)
                .collect::<BTreeSet<_>>();
            if eras.len() != d.ages.len() {
                out.push(format!(
                    "{name} [{hash}]: ages {:?}, reached at {eras:?}",
                    d.ages
                ));
            }
        }
        assert!(
            out.is_empty(),
            "{} offenders:\n{}",
            out.len(),
            out.join("\n")
        );
    }
}
