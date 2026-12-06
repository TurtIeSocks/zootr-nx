//! What a check lacks, for the Checks tab's details: its rule's unmet
//! parts where Link reaches it, or the ways in when he reaches none of its
//! places.

use std::collections::{BTreeSet, HashMap};

use serde::Serialize;

use super::Standing;
use crate::ledger::{WayIn, place_name};
use crate::logic::Edge;
use crate::rules::{Need, Term};
use crate::world::Era;

/// What a check lacks: its rule's unmet parts where Link reaches it, or
/// the ways in when he reaches none of its places.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Details {
    /// The check's rule in its rule file's words, each `and` part a term.
    /// Empty when the book has no rule for it.
    pub needs: Vec<Term>,
    /// What the rule lacks where Link reaches it. Empty when nothing's
    /// lacking or he reaches none of its places.
    pub missing: Vec<Term>,
    pub ways_in: Vec<WayIn>,
}

impl Standing {
    /// What the check `hash` lacks as of the last [`Standing::update`].
    pub fn details(&self, hash: u64) -> Details {
        let seen = self.world.seen(&self.have);
        let copies: Vec<(Era, usize)> = (self.world.locations.iter())
            .filter(|l| l.hash == hash)
            .map(|l| (self.world.places[l.place].1, l.place))
            .collect();
        // The rule reads at each age Link could ever get it at, the lack at
        // each he reaches it at; failing those, its first copy's.
        let eras = |keep: &dyn Fn(usize) -> bool| {
            let mut eras: Vec<Era> = (copies.iter().filter(|(_, p)| keep(*p)))
                .map(|(e, _)| *e)
                .collect();
            eras.sort();
            eras.dedup();
            if eras.is_empty() {
                eras.extend(copies.first().map(|(e, _)| *e));
            }
            eras
        };
        let (ever, seen_eras) = (eras(&|p| self.ever[p]), eras(&|p| seen[p]));
        if ever.is_empty() {
            return Details::default();
        }
        let needs = (self.words.needs(hash, &self.have, &ever)).unwrap_or_default();
        let unmet: Vec<(Need, Era)> = (self.world.locations.iter())
            .filter(|l| l.hash == hash && seen[l.place])
            .map(|l| {
                let era = self.world.places[l.place].1;
                (l.need.unmet(&self.have, era), era)
            })
            .collect();
        if unmet.is_empty() {
            let ways = (self.ways.iter())
                .map(|(n, w)| (n.as_str(), w.clone()))
                .collect();
            let mut ways_in = self.links_in(hash, &seen);
            if ways_in.is_empty() {
                ways_in = crate::ledger::ways_in(&self.world, &ways, hash);
            }
            return Details {
                needs,
                ways_in,
                ..Details::default()
            };
        }
        if unmet.iter().any(|(n, _)| *n == Need::Always) {
            return Details {
                needs,
                ..Details::default()
            };
        }
        let missing = (self.words.missing(hash, &self.have, &seen_eras))
            .filter(|m| !m.is_empty())
            .unwrap_or_else(|| {
                let unmet: Vec<(&Need, Era)> = unmet.iter().map(|(n, e)| (n, *e)).collect();
                let (text, items) = self.words.texts(&unmet);
                vec![Term {
                    text,
                    items,
                    ..Term::default()
                }]
            });
        Details {
            needs,
            missing,
            ways_in: vec![],
        }
    }

    /// The links in the check `hash`'s map that Link must open next on
    /// his way to it: from a place he reaches into one that leads on to the
    /// check, needing what he doesn't hold. A live area's part has no way
    /// in in the rule files, only its map's links.
    fn links_in(&self, hash: u64, seen: &[bool]) -> Vec<WayIn> {
        let places = &self.world.places;
        let map = |p: usize| places[p].0.split('#').next();
        let mut behind: BTreeSet<usize> = (self.world.locations.iter())
            .filter(|l| l.hash == hash)
            .map(|l| l.place)
            .collect();
        let mut into: HashMap<usize, Vec<&Edge>> = HashMap::new();
        for e in &self.world.edges {
            into.entry(e.to).or_default().push(e);
        }
        let mut todo: Vec<usize> = behind.iter().copied().collect();
        while let Some(p) = todo.pop() {
            for f in (into.get(&p).into_iter().flatten()).filter_map(|e| e.from) {
                if !seen[f] && map(f) == map(p) && behind.insert(f) {
                    todo.push(f);
                }
            }
        }
        let mut out: Vec<WayIn> = Vec::new();
        for &p in &behind {
            for e in into.get(&p).into_iter().flatten() {
                let Some(from) = e.from.filter(|f| seen[*f] && map(*f) == map(p)) else {
                    continue;
                };
                let (to, era) = &places[p];
                if e.need.met(&self.have, *era) {
                    continue;
                }
                let way = WayIn {
                    from: Some(place_name(&places[from].0)),
                    to: place_name(to),
                    needs: self.words.texts(&[(&e.need, *era)]).0,
                };
                if !out.contains(&way) {
                    out.push(way);
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;
    use crate::settings::Settings;

    #[test]
    fn a_reached_check_says_what_it_lacks() {
        let Some(mut s) = standing(&Settings::new(), &[]) else {
            return;
        };
        holding_all_but(&mut s, "");
        let held = s.details(GROTTO);
        assert!(
            held.missing.is_empty() && held.ways_in.is_empty(),
            "{held:?}"
        );
        assert!(held.needs.iter().all(|t| t.met), "{held:?}");
        s.load(|_| None);
        s.update(&[], &[], &BTreeSet::new());
        assert!(needs(&s, GROTTO).is_some(), "{:?}", s.status(GROTTO, false));
        let lacks = s.details(GROTTO);
        assert!(
            (lacks.ways_in.iter()).any(|w| w.needs.contains("Explosives")),
            "its part's link in, the cover unblown: {lacks:?}"
        );
        let saria = s.details(SARIA);
        assert!(!saria.missing.is_empty(), "the Deku Tree beaten");
        assert!(
            (saria.needs.iter()).any(|t| !t.met),
            "its rule in a live map, unmet: {saria:?}"
        );
        assert!(
            (saria.missing.iter()).all(|t| !t.text.to_lowercase().contains("never")),
            "a copy no item opens drops out: {saria:?}"
        );
    }

    #[test]
    fn a_rule_in_words_drops_the_age_and_opens_abilities_in_missing() {
        let Some(mut s) = standing(&Settings::new(), &[]) else {
            return;
        };
        holding_all_but(&mut s, "GlassTruth");
        s.update(&[], &[], &BTreeSet::new());
        let chest = s.details(BOTW_BOMBABLE);
        let texts: Vec<&str> = chest.needs.iter().map(|t| t.text.as_str()).collect();
        assert!(
            !texts.contains(&"Child"),
            "a child map settles the age: {texts:?}"
        );
        assert!((chest.needs.iter()).any(|t| !t.met), "{chest:?}");
        let lens = crate::known::item::GLASS_TRUTH.as_ref();
        assert!(
            (chest.missing.iter()).any(|t| t.items == [lens] && t.more.is_none()),
            "the lens word opens to its item: {chest:?}"
        );
        assert!(
            (chest.missing.iter().chain(&chest.needs)).all(|t| !t.text.contains('_')),
            "in words, not ids: {chest:?}"
        );
        holding_all_but(&mut s, "");
        s.update(&[], &[], &BTreeSet::new());
        let chest = s.details(BOTW_BOMBABLE);
        assert!((chest.needs.iter()).all(|t| t.met), "{chest:?}");
    }

    #[test]
    fn an_or_reads_without_a_level_a_lower_one_covers() {
        let on = [crate::settings::GRASS, crate::settings::SHUFFLE_LIFT];
        let Some(s) = standing(&Settings::from(on.map(|k| (k.into(), true.into()))), &[]) else {
            return;
        };
        // An adult Kokiri Forest grass tuft: `break-grass`.
        let m = (s.details(4350448546553475237).needs.into_iter()).filter_map(|t| t.more);
        let m = m.collect::<Vec<_>>().join(" ");
        assert!(m.contains("Hookshot") && !m.contains("Longshot"), "{m}");
    }

    #[test]
    fn a_check_without_a_rule_reads_in_ability_words() {
        let keys = Settings::from([(crate::settings::KEYS.into(), "singles".into())]);
        let Some(s) = standing(&keys, &[]) else {
            return;
        };
        let needs: Vec<(&Need, Era)> = (s.world.locations.iter())
            .filter(|l| l.hash == BOTW_BOMBABLE)
            .map(|l| (&l.need, s.world.places[l.place].1))
            .collect();
        let (text, items) = s.words.texts(&needs);
        assert_eq!(text, "Lens", "{items:?}");
        let lens = crate::known::item::GLASS_TRUTH.as_ref();
        assert!(
            items.iter().any(|i| i == lens),
            "its items still link: {items:?}"
        );
        let missing = s.details(BOTW_BOMBABLE).missing;
        assert!(
            (missing.iter()).all(|t| !t.text.contains('_')),
            "in words, not ids: {missing:?}"
        );
    }

    /// Dodongo's Cavern's 2F Upper Lizalfos Chest: its rule the flag
    /// beating both Lizalfos sets.
    const LIZALFOS_CHEST: u64 = 850464708089653824;

    #[test]
    fn a_flag_reads_as_its_own_rule_never_its_hash() {
        let Some(mut s) = standing(&crate::impossible::every_kind(), &[]) else {
            return;
        };
        s.update(&[], &[], &BTreeSet::new());
        let chest = s.details(LIZALFOS_CHEST);
        let texts: Vec<&str> = (chest.needs.iter().chain(&chest.missing))
            .map(|t| t.text.as_str())
            .collect();
        assert!(texts.iter().all(|t| !t.contains('#')), "{texts:?}");
        assert!(
            (chest.needs.iter()).any(|t| t.text.contains("Kill") && !t.items.is_empty()),
            "the flag's own rule, its items listed: {chest:?}"
        );
        // A compiled need naming every room flag reads it the same way.
        let flags: Vec<Need> = (s.words.book().rooms.iter())
            .flat_map(|r| &r.file.flag)
            .map(|f| Need::Flag(format!("#{:08x}", f.hash)))
            .collect();
        assert!(!flags.is_empty());
        for flag in &flags {
            let (text, _) = s.words.texts(&[(flag, Era::Child), (flag, Era::Adult)]);
            assert!(
                !text.contains('#') && !text.contains("flag:"),
                "{flag}: {text}"
            );
        }
    }

    #[test]
    fn a_check_both_ages_reach_reads_both_ages_ways() {
        let read = |adult_deku: bool| {
            let on = Settings::from([
                (crate::settings::SKULLTULAS.into(), true.into()),
                (crate::presets::ADULT_DEKU_TREE.into(), adult_deku.into()),
            ]);
            let mut s = standing(&on, &[])?;
            s.update(&[sword()], &[], &BTreeSet::new());
            let needs = s.details(DEKU_BASEMENT_GS).needs;
            Some(needs.into_iter().map(|t| t.text).collect::<Vec<_>>())
        };
        let Some(both) = read(true) else {
            return;
        };
        assert!(
            both.iter()
                .any(|t| t.contains("Slingshot") && t.contains("Bow")),
            "the child's slingshot and the adult's bow: {both:?}"
        );
        let child = read(false).unwrap();
        assert!(
            child.iter().all(|t| !t.contains("Bow")),
            "no adult gets in without the setting: {child:?}"
        );
    }

    /// Every check's text the Checks tab can print with Link holding
    /// nothing: its rule, what it lacks and the ways in. Each one that
    /// reads wrong is named by check, place and why.
    fn needs_text_offenders(adult_deku: bool) -> Option<Vec<String>> {
        let mut on = crate::impossible::every_kind();
        on.insert(crate::presets::ADULT_DEKU_TREE.into(), adult_deku.into());
        let mut s = standing(&on, &[])?;
        s.update(&[], &[], &BTreeSet::new());
        let hashes: BTreeSet<u64> = s.world.locations.iter().map(|l| l.hash).collect();
        assert!(hashes.len() > 1000, "{} checks", hashes.len());
        let items_of = |terms: &[Term]| -> BTreeSet<String> {
            (terms.iter())
                .flat_map(|t| t.items.iter().cloned())
                .collect()
        };
        let mut out = Vec::new();
        for hash in hashes {
            let name = (s.words.book().check(hash)).map_or("(no rule)", |c| c.name.as_str());
            let place = (s.world.locations.iter())
                .find(|l| l.hash == hash)
                .map_or("", |l| s.world.places[l.place].0.as_str());
            let who = format!("{name} [{hash}] in {place}");
            let details = s.details(hash);
            let texts = (details.needs.iter().chain(&details.missing))
                .flat_map(|t| [Some(&t.text), t.more.as_ref()])
                .flatten()
                .chain(details.ways_in.iter().map(|w| &w.needs));
            for text in texts {
                if text.contains("flag:") || has_hash(text) {
                    out.push(format!("{who}: raw flag in \"{text}\""));
                }
            }
            // The eras Link could ever get the check at: its text reads
            // each one's rule, not just the first copy's.
            let mut eras: Vec<Era> = (s.world.locations.iter())
                .filter(|l| l.hash == hash && s.ever[l.place])
                .map(|l| s.world.places[l.place].1)
                .collect();
            eras.sort();
            eras.dedup();
            let shown = items_of(&details.needs);
            for era in &eras {
                let own = s.words.needs(hash, &s.have, &[*era]).unwrap_or_default();
                let own = items_of(&own);
                let lacks: Vec<&String> = own.difference(&shown).collect();
                if eras.len() > 1 && !lacks.is_empty() {
                    out.push(format!(
                        "{who}: reachable at {eras:?}, its text leaves out {era:?}'s {lacks:?}"
                    ));
                }
            }
        }
        Some(out)
    }

    /// Whether `text` holds a `#` and hex digits the way a raw flag hash
    /// prints.
    fn has_hash(text: &str) -> bool {
        text.split('#')
            .skip(1)
            .any(|rest| rest.chars().take_while(char::is_ascii_hexdigit).count() >= 4)
    }

    #[test]
    fn no_needs_text_has_a_raw_hash_or_leaves_out_an_age() {
        assert!(has_hash("Flag #0123abcd or Bow") && !has_hash("Slingshot or Bow"));
        let mut offenders = Vec::new();
        for adult_deku in [false, true] {
            let Some(found) = needs_text_offenders(adult_deku) else {
                return;
            };
            offenders.extend(
                found
                    .into_iter()
                    .map(|o| format!("adult Deku Tree {adult_deku}: {o}")),
            );
        }
        assert!(
            offenders.is_empty(),
            "{} offending checks:\n{}",
            offenders.len(),
            offenders.join("\n")
        );
    }

    #[test]
    fn an_unreached_check_gives_its_ways_in() {
        let Some(mut s) = standing(&Settings::new(), &[]) else {
            return;
        };
        s.update(&[], &[], &BTreeSet::new());
        let lacks = s.details(WATER);
        assert!(
            lacks.missing.is_empty() && !lacks.ways_in.is_empty(),
            "{lacks:?}"
        );
    }

    #[test]
    fn an_unreached_part_of_a_live_area_gives_the_link_it_lacks() {
        let Some(mut s) = standing(&Settings::new(), &[]) else {
            return;
        };
        s.update(&[], &[], &BTreeSet::new());
        let lacks = s.details(ROCK_SCRUB);
        let [way] = &lacks.ways_in[..] else {
            panic!("one link, from beside the rock: {lacks:?}");
        };
        assert_eq!(way.needs, "Explosives", "{lacks:?}");
        assert!(
            way.from
                .as_ref()
                .is_some_and(|f| f.starts_with("lost-woods"))
        );
    }
}
