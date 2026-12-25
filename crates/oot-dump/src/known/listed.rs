//! Every name a dump has, sorted into our lists by where the game keeps it.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::atomic::{AtomicUsize, Ordering};

use anyhow::{Context, Result};
use ounce_formats::{Byml, Flowchart, murmur3, paths};

use super::{DEMO, Names};
use crate::dump::{GAME_DATA, MAPS, field};
use crate::{Dump, SAVED};

/// The item table: a row an item.
const ITEMS: (&str, &str) = ("RSDB", "PouchActorInfo.Product.111.rstbl.byml.zs");
/// The event table: a row for a flow the game starts by name.
const EVENTS: (&str, &str) = ("RSDB", "EventSetting.Product.111.rstbl.byml.zs");
/// The actors' packs, and what each one's file name ends in.
const ACTORS: (&str, &str) = ("Pack/Actor", ".pack.zs");
/// The logic graphs, and what each one's file name ends in.
const MODULES: (&str, &str) = ("Logic", ".logic.module.ainb");
/// The event flows, and what each one's file name ends in.
const FLOWS: (&str, &str) = ("Event/EventFlow", ".bfevfl.zs");
/// Where the entries of the saved data are named: GameData has only the
/// hash of each.
const FLAGGED: [&str; 4] = [FLOWS.0, MAPS.0, "RSDB", MODULES.0];

/// What one file says of names.
#[derive(Default)]
struct Said {
    flags: BTreeSet<String>,
    entries: BTreeSet<String>,
}

impl Dump {
    /// Every name of the game's that fits one of our lists.
    pub fn known(&self) -> Result<Names> {
        let items = self.rows(ITEMS)?;
        let (maps, areas) = self.maps()?;
        let mut started = self.rows(EVENTS)?;
        started.extend(self.stems(FLOWS)?);

        let saved = self.saved()?;
        let mut said = Said::default();
        // A quest's step is named for its quest, which is a flow too.
        let steps = started.iter().map(|flow| format!("{SAVED}{flow}"));
        said.flags
            .extend(steps.filter(|s| saved.contains(&murmur3(s))));
        for folder in FLAGGED {
            for more in self.said(folder, &saved)? {
                said.flags.extend(more.flags);
                said.entries.extend(more.entries);
            }
        }
        // One that starts the flow it's named for says so (`flow::X.entry()`).
        let entries = said.entries.into_iter().filter(|e| !started.contains(e));
        let actors = self
            .stems(ACTORS)?
            .into_iter()
            .filter(|a| !items.contains(a));
        let (scenes, flows): (Vec<_>, _) =
            (started.iter().cloned()).partition(|n| n.starts_with(DEMO));
        Ok(Names::spelled(BTreeMap::from([
            ("actor", actors.collect()),
            ("area", areas.into_iter().collect()),
            ("entry", entries.collect()),
            ("flag", said.flags.into_iter().collect()),
            ("flow", flows),
            ("item", items.iter().cloned().collect()),
            ("map", maps.into_iter().collect()),
            ("module", self.stems(MODULES)?),
            ("scene", scenes),
        ])))
    }

    /// The names of `table`'s rows. An id is a file's path, empty for some.
    fn rows(&self, table: (&str, &str)) -> Result<BTreeSet<String>> {
        let mut names = BTreeSet::new();
        for row in self.table(table)?.as_array()? {
            names.insert(paths::stem(field(row, "__RowId")?.as_string()?).to_owned());
        }
        names.remove("");
        Ok(names)
    }

    /// The name of each file in `folder` that ends in `end`, without the
    /// version some are stamped with.
    fn stems(&self, (folder, end): (&str, &str)) -> Result<Vec<String>> {
        let files = self.nup.files(self.folder(folder)?)?;
        let named = files.iter().filter(|(path, _)| path.ends_with(end));
        Ok(named
            .map(|(path, _)| paths::stem(path).to_owned())
            .collect())
    }

    /// The maps and the areas: `Banc/<area>/<map>_<Static or Dynamic>`.
    fn maps(&self) -> Result<(BTreeSet<String>, BTreeSet<String>)> {
        let (mut maps, mut areas) = (BTreeSet::new(), BTreeSet::new());
        for (path, _) in self.nup.files(self.folder(MAPS.0)?)? {
            let Some((area, file)) = path.strip_suffix(MAPS.1).and_then(|p| p.split_once('/'))
            else {
                continue;
            };
            let map = file
                .strip_suffix("_Static")
                .or(file.strip_suffix("_Dynamic"));
            maps.insert(map.unwrap_or(file).to_owned());
            areas.insert(area.to_owned());
        }
        Ok((maps, areas))
    }

    /// The id of every entry of the saved data.
    fn saved(&self) -> Result<HashSet<u32>> {
        let data = self.table(GAME_DATA)?;
        let kinds = field(&data, "Data")?.as_map()?.values();
        let entries = kinds.filter_map(|kind| kind.as_array().ok()).flatten();
        let id = |entry: &Byml| field(entry, "Hash").ok()?.as_int().ok();
        Ok(entries.filter_map(id).collect())
    }

    /// What each file under `folder` says, `saved` telling a flag by its id.
    /// Reading them is most of a build's work, so every core takes a share.
    fn said(&self, folder: &str, saved: &HashSet<u32>) -> Result<Vec<Said>> {
        let files = self.nup.files(self.folder(folder)?)?;
        let next = AtomicUsize::new(0);
        let work = || -> Result<Said> {
            let (mut said, mut seen) = (Said::default(), HashSet::new());
            while let Some((path, file)) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                let data =
                    (self.data(*file)).with_context(|| format!("reading {folder}/{path}"))?;
                for word in words(&data).chain([paths::stem(path)]) {
                    // A flag's member is written after a dot.
                    let whole = word.split('.').next().unwrap_or(word);
                    for word in [word, whole] {
                        let id = murmur3(word);
                        if seen.insert(id) && saved.contains(&id) {
                            said.flags.insert(word.to_owned());
                        }
                    }
                }
                if path.ends_with(FLOWS.1) {
                    said.entries
                        .extend(entries(&data).with_context(|| format!("reading {path}"))?);
                }
            }
            Ok(said)
        };
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        std::thread::scope(|scope| {
            let threads: Vec<_> = (0..cores).map(|_| scope.spawn(work)).collect();
            let done = threads
                .into_iter()
                .map(|t| t.join().expect("a reader stopped"));
            done.collect()
        })
    }
}

/// The entry points of the flow in `data`, and what its events do and ask.
fn entries(data: &[u8]) -> Result<Vec<String>> {
    let Some(flow) = Flowchart::parse(data)? else {
        return Ok(Vec::new());
    };
    let points = flow.entry_points.into_iter().map(|e| e.name);
    let does = (flow.actors.into_iter()).flat_map(|a| a.actions.into_iter().chain(a.queries));
    Ok(points.chain(does).collect())
}

/// Each run of `data` that could be a name.
fn words(data: &[u8]) -> impl Iterator<Item = &str> {
    data.split(|b| !(b.is_ascii_alphanumeric() || b"._:".contains(b)))
        .filter(|word| word.len() >= 4 && word[0].is_ascii_alphabetic())
        .filter_map(|word| std::str::from_utf8(word).ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture;

    /// Each name of the made-up dump: a person's own entry point is its flow,
    /// an item's pack is an item, and two spelled alike are neither.
    #[test]
    fn a_dump_says_what_each_name_is_for() {
        let dump = Dump::open(&fixture::dump("known-listed")).unwrap();
        let names = dump.known().unwrap();
        let said = names.iter().map(|(list, ours, known)| {
            let text = known.text.as_deref().unwrap();
            assert_eq!(known.hash, crate::hash(text));
            format!("{list} {ours} {text}")
        });
        let want = [
            "actor DEMO_NPC_FAKE Dm_Npc_Fake",
            "actor NPC_FAKE Npc_Fake",
            "area FAKE_HILL FakeHill",
            "entry EVENT_ACTION_FAKE EventActionFake",
            "entry FAKE_TALK FakeTalk",
            "flag FAKE_HILL_IS_OPEN FakeHill_IsOpen",
            "flag STEP_GET_FAKE_STONE Step_Get_FakeStone",
            "flow GET_FAKE_STONE Get_FakeStone",
            "flow NPC_FAKE Npc_Fake",
            "item FAKE_BOMB Item_FakeBomb",
            "item OBJ_FAKE_SHIELD Obj_FakeShield",
            "map FAKE_HILL_ADULT FakeHill_Adult",
            "map FAKE_HILL_CHILD FakeHill_Child",
            "module FAKE_HILL_SET_12AB FakeHill_Set_12ab",
            "scene FAKE_HILL_0010 Dm_FakeHill_0010",
        ];
        assert_eq!(said.collect::<Vec<_>>(), want);
    }
}
