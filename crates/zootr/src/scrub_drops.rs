//! The Recovery Heart and Green Rupee under each Deku Tree scrub. Beating
//! the scrub sets the flag its placement names, and both appear on it, but
//! its talk keeps at most one: it moves the one Link can use to him and
//! deletes the other, and the flag isn't saved. So they're scrub drops,
//! not checks: no kind deals them, and logic and the tracker leave them
//! out (the maintainer's call, scrub drops spec, 2026-12-02).

use std::collections::{BTreeSet, HashSet};

use anyhow::Result;
use ounce_formats::{Byml, Romfs};

use crate::checks::{DYNAMIC, actors, banc_files, each_banc, hash_of, str_field};
use crate::known::field;
use crate::world::presence_of;

/// The flags the scrubs among `actors` set once beaten.
pub(crate) fn flags(actors: &[Byml]) -> HashSet<&str> {
    actors.iter().filter_map(flag_of).collect()
}

/// The flag `scrub` sets once beaten, if it's a scrub with drops.
fn flag_of(scrub: &Byml) -> Option<&str> {
    let dynamic = scrub.as_map().ok()?.get(DYNAMIC)?;
    str_field(dynamic, field::SCRUB_DEKU_ITEM_DROP_GAME_DATA_FLAG)
}

/// Whether `actor` appears once one of `flags` is set: a scrub's drop.
pub(crate) fn dropped(actor: &Byml, flags: &HashSet<&str>) -> bool {
    presence_of(actor).is_some_and(|p| !p.negated && flags.contains(p.flag.as_str()))
}

/// Every placement a scrub's beating makes appear, by hash.
pub fn placements(romfs: &Romfs) -> Result<BTreeSet<u64>> {
    let files: Vec<_> = (banc_files(romfs)?.into_iter())
        .filter(|f| !f.starts_with(crate::pickups::REMIX))
        .collect();
    let per_file = each_banc(romfs, &files, |_, doc| {
        let list = actors(&doc.root)?;
        let flags = flags(list);
        let dropped = list.iter().filter(|a| dropped(a, &flags));
        Ok(dropped.filter_map(hash_of).collect::<Vec<_>>())
    })?;
    Ok(per_file.into_iter().flatten().collect())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use ounce_formats::{BymlDoc, EventKind, Flowchart};

    use super::*;
    use crate::checks::load_banc;
    use crate::generate::shuffle;
    use crate::known::flow;
    use crate::progress::Run;
    use crate::settings::NewGame;
    use crate::shuffle::Fixed;

    /// What a seed wrote at `rel`, or the game's own file where it wrote
    /// none.
    fn built(romfs: &Romfs, dir: &std::path::Path, rel: &str) -> Vec<u8> {
        match dir.join("romfs").join(rel).is_file() {
            true => crate::game::read_built(romfs, dir, rel),
            false => romfs.read(rel).unwrap(),
        }
    }

    /// Every event running from `entries` and the calls they make in the
    /// same flow, each by its order of first visit, so two flows compare
    /// whatever their event numbers.
    fn shape(f: &Flowchart, entries: &[&str]) -> Vec<String> {
        let mut ids: HashMap<u16, usize> = HashMap::new();
        let mut todo: Vec<(u16, usize)> = Vec::new();
        let mut out = Vec::new();
        let main = |name: &str| {
            let entry = f.entry_points.iter().find(|ep| ep.name == name);
            entry.unwrap_or_else(|| panic!("no entry {name}")).main
        };
        let mut id = |e: Option<u16>, todo: &mut Vec<(u16, usize)>| match e {
            None => "end".to_owned(),
            Some(e) => {
                let n = ids.len();
                let n = *ids.entry(e).or_insert_with(|| {
                    todo.push((e, n));
                    n
                });
                format!("#{n}")
            }
        };
        for entry in entries {
            out.push(format!("{entry} -> {}", id(main(entry), &mut todo)));
        }
        while let Some((e, n)) = todo.pop() {
            let line = match &f.events[e as usize].kind {
                EventKind::Action {
                    next,
                    actor,
                    action,
                    params,
                } => {
                    let a = f.actor_of(*actor);
                    let did = &a.actions[*action as usize];
                    format!("{} {did} {params:?} -> {}", a.name, id(*next, &mut todo))
                }
                EventKind::Switch {
                    actor,
                    query,
                    params,
                    cases,
                } => {
                    let a = f.actor_of(*actor);
                    let asked = &a.queries[*query as usize];
                    let cases: Vec<_> = (cases.iter())
                        .map(|(v, to)| format!("{v}:{}", id(Some(*to), &mut todo)))
                        .collect();
                    format!("{} {asked}? {params:?} {cases:?}", a.name)
                }
                EventKind::Fork { join, branches } => {
                    let branches: Vec<_> =
                        (branches.iter()).map(|b| id(Some(*b), &mut todo)).collect();
                    format!("fork {branches:?} join {}", id(Some(*join), &mut todo))
                }
                EventKind::Join { next } => format!("join -> {}", id(*next, &mut todo)),
                EventKind::SubFlow {
                    next,
                    params,
                    flowchart,
                    entry_point,
                } => {
                    let into = match flowchart.is_empty() {
                        true => id(main(entry_point), &mut todo),
                        false => String::new(),
                    };
                    let next = id(*next, &mut todo);
                    format!("call {flowchart}::{entry_point} {params:?} {into} -> {next}")
                }
                EventKind::SubFlowSwitch {
                    params,
                    flowchart,
                    entry_point,
                    cases,
                } => {
                    let cases: Vec<_> = (cases.iter())
                        .map(|(v, to)| format!("{v}:{}", id(Some(*to), &mut todo)))
                        .collect();
                    format!("call? {flowchart}::{entry_point} {params:?} {cases:?}")
                }
                EventKind::Return { code } => format!("return {code}"),
            };
            out.push(format!("#{n} {line}"));
        }
        out
    }

    /// The scrubs with drops and the drops themselves, as placed in `doc`,
    /// and the talk events each scrub's beating plays.
    fn scrubs(doc: &BymlDoc) -> (Vec<String>, Vec<String>) {
        let list = actors(&doc.root).unwrap();
        let flags = flags(list);
        let placed = (list.iter())
            .filter(|a| flag_of(a).is_some() || dropped(a, &flags))
            .map(|a| format!("{a:?}"))
            .collect();
        let talks = (list.iter().filter(|a| flag_of(a).is_some()))
            .filter_map(|a| str_field(a.as_map().ok()?.get(DYNAMIC)?, field::DAMAGE_EVENT_NAME))
            .map(str::to_owned)
            .collect();
        (placed, talks)
    }

    /// A seed with every shuffle on, loose items and the Kokiri Wallet
    /// among them, and every cutscene skipped, rewrites the Deku Tree's
    /// map and the scrubs' talk flow, but writes the three Deku Tree scrubs, their heart and
    /// rupee, and the talk their beating plays exactly as the game has
    /// them: the talk still gives the one drop Link needs (scrub drops
    /// spec, Change 3).
    #[test]
    fn a_seed_leaves_the_scrubs_and_their_drops_vanilla() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let file = (banc_files(&romfs).unwrap().into_iter())
            .filter(|f| !f.starts_with(crate::pickups::REMIX))
            .find(|f| !flags(actors(&load_banc(&romfs, f).unwrap().root).unwrap()).is_empty())
            .unwrap();
        let mut settings = crate::ledger::every_shuffle();
        // The cutscene skips rewrite the talk's flow too.
        settings.insert(crate::settings::SKIP_ALL.into(), true.into());
        assert!(settings.contains_key(crate::settings::LOOSE_ITEMS));
        assert!(settings.contains_key(crate::settings::SHUFFLE_KOKIRI_WALLET));
        let new_game = NewGame::from_settings(&settings, &[]).unwrap();
        let dir = scratch::dir("scrub-drops");
        shuffle(&romfs, &dir, 7, &Fixed::new(), &new_game, &Run::silent()).unwrap();

        let name = flow::GET_STONE_OF_FOREST.get();
        let rel = crate::flows::rel(name);
        for written in [&file, &rel] {
            let at = dir.join("romfs").join(written);
            assert!(at.is_file(), "the seed rewrote {written}");
        }
        let vanilla = load_banc(&romfs, &file).unwrap();
        let seeded = BymlDoc::parse(&built(&romfs, &dir, &file)).unwrap();
        let (placed, talks) = scrubs(&vanilla);
        assert_eq!(placed.len(), 3 + 6);
        assert_eq!(talks.len(), 3);
        assert_eq!(scrubs(&seeded), (placed, talks.clone()));

        let talks: Vec<&str> = talks.iter().map(String::as_str).collect();
        let game = crate::flows::timeline(&romfs, name).unwrap();
        let seed = crate::flows::parse(name, &built(&romfs, &dir, &rel)).unwrap();
        assert_eq!(shape(&seed, &talks), shape(&game, &talks));
    }
}
