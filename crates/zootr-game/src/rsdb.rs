//! Writing RSDB tables (`RSDB/<Table>.Product.111.rstbl.byml.zs`), the
//! game's row databases. Each is a BYML array of rows keyed by `__RowId`.

use std::collections::BTreeMap;

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, BymlDoc, BymlMap, Fields};
use ounce_romfs::{ModBuilder, Romfs};
pub use zootr_raw::events::{ROW_ID, Runs, events, path, runs};

use crate::known::{Name, field};

/// Names each event's flow and entry point.
pub const EVENTS: &Name = field::EVENT_SETTING;
/// What the game knows of each event ahead of starting it: the flows it
/// calls and the events it leads to.
// Not a word of the dump's name tables.
pub const ANALYZED: &str = "GameAnalyzedEventInfo";
const ENTRY: &Name = field::ENTRY_POINT_NAME;
const TIMELINE: &Name = field::TIMELINE_FILE_NAME;
/// An event row's component list: what the event pauses, hides and
/// takes part in.
const LIST: &Name = field::EVENT_SETTING_COMPONENT_LIST;

/// A table row's id, empty where it has none.
pub fn row_id(row: &Byml) -> &str {
    row.text(ROW_ID).unwrap_or_default()
}

/// Where row `id` sits in `rows`, sorted by id.
fn position(rows: &[Byml], id: &str) -> Result<usize> {
    let at = rows.partition_point(|r| row_id(r) < id);
    let found = rows.get(at).is_some_and(|r| row_id(r) == id);
    found.then_some(at).with_context(|| format!("no row {id}"))
}

/// A copy of row `id` of table `doc`.
pub fn row(doc: &BymlDoc, id: &str) -> Result<BymlMap> {
    let rows = doc.root.as_array()?;
    Ok(rows[position(rows, id)?].as_map()?.clone())
}

/// Row `id` of `doc`, to change.
pub(crate) fn row_mut<'a>(doc: &'a mut BymlDoc, id: &str) -> Result<&'a mut BymlMap> {
    let rows = doc.root.as_mut_array()?;
    let at = position(rows, id)?;
    Ok(rows[at].as_mut_map()?)
}

/// Adds `row` as `id` in its sorted place. Errors on an id already there.
pub fn insert(doc: &mut BymlDoc, id: &str, mut row: BymlMap) -> Result<()> {
    row.insert(ROW_ID.into(), Byml::String(id.into()));
    let rows = doc.root.as_mut_array()?;
    let at = rows.partition_point(|r| row_id(r) < id);
    ensure!(
        rows.get(at).is_none_or(|r| row_id(r) != id),
        "a row {id} already"
    );
    rows.insert(at, Byml::Map(row));
    Ok(())
}

/// Any integer value, 0 for anything else.
pub fn number(b: &Byml) -> i64 {
    match b {
        Byml::I32(n) => *n as i64,
        Byml::U32(n) => *n as i64,
        Byml::I64(n) => *n,
        Byml::U64(n) => *n as i64,
        _ => 0,
    }
}

/// The `Tag` table: a bit per actor and tag, the actors in `PathList` as
/// three parts each (folder, name, suffix) sorted by their whole path, the
/// tags in `TagList`. `RankTable` counts, for each tag and each run of 32
/// actors, the actors with that tag up to the end of the run.
pub struct Tags {
    doc: BymlDoc,
    /// Each actor's path, as its three parts.
    paths: Vec<[String; 3]>,
    tags: Vec<String>,
    bits: Vec<u8>,
    added: bool,
}

/// The actors one rank entry covers.
const RANK_RUN: usize = 32;

impl Tags {
    /// The game's own tag table.
    pub fn load(romfs: &Romfs) -> Result<Self> {
        Self::parse(&romfs.read(&path(TAGS))?)
    }

    /// A tag table from its file's bytes.
    pub fn parse(data: &[u8]) -> Result<Self> {
        let doc = BymlDoc::parse(data)?;
        let root = doc.root.as_map()?;
        let strings = |key: &str| -> Result<Vec<String>> {
            let list = root.get(key).with_context(|| format!("no {key}"))?;
            list.as_array()?
                .iter()
                .map(|v| Ok(v.as_string()?.to_string()))
                .collect()
        };
        let parts = strings(field::PATH_LIST)?;
        let (paths, rest) = parts.as_chunks::<3>();
        ensure!(
            rest.is_empty(),
            "{} ends in part of a path",
            field::PATH_LIST
        );
        let paths = paths.to_vec();
        let bits = match root.get(field::BIT_TABLE.get()) {
            Some(Byml::BinaryData(b)) => b.clone(),
            _ => anyhow::bail!("no {}", field::BIT_TABLE),
        };
        let tags = strings(field::TAG_LIST)?;
        Ok(Self {
            doc,
            paths,
            tags,
            bits,
            added: false,
        })
    }

    fn row(&self, actor: &str) -> Option<usize> {
        self.paths.iter().position(|p| p[1] == actor)
    }

    fn on(&self, row: usize, tag: usize) -> bool {
        let bit = row * self.tags.len() + tag;
        self.bits[bit / 8] & (1 << (bit % 8)) != 0
    }

    /// `actor`'s tags, or `None` when the table doesn't list it.
    pub fn of(&self, actor: &str) -> Option<Vec<&str>> {
        let row = self.row(actor)?;
        Some(
            (0..self.tags.len())
                .filter(|&t| self.on(row, t))
                .map(|t| self.tags[t].as_str())
                .collect(),
        )
    }

    /// A row for `name` with `like`'s tags, in its sorted place. Nothing
    /// when the table doesn't list `like`: the copy has none either.
    pub fn copy(&mut self, name: &str, like: &str) -> Result<()> {
        let Some(from) = self.row(like) else {
            return Ok(());
        };
        let mut path = self.paths[from].clone();
        path[1] = name.into();
        let whole = |p: &[String; 3]| p.concat();
        let at = self.paths.partition_point(|p| whole(p) < whole(&path));
        ensure!(
            self.paths.get(at).is_none_or(|p| p[1] != name),
            "a tag row {name} already"
        );
        let on: Vec<bool> = (0..self.tags.len()).map(|t| self.on(from, t)).collect();
        let mut rows: Vec<Vec<bool>> = (0..self.paths.len())
            .map(|r| (0..self.tags.len()).map(|t| self.on(r, t)).collect())
            .collect();
        rows.insert(at, on);
        self.paths.insert(at, path);
        self.bits = pack(&rows, self.tags.len());
        self.added = true;
        Ok(())
    }

    /// Each tag's run counts, as `RankTable` holds them.
    fn ranks(&self) -> Vec<u32> {
        let runs = self.paths.len().div_ceil(RANK_RUN);
        let mut out = Vec::with_capacity(runs * self.tags.len());
        for tag in 0..self.tags.len() {
            let mut count = 0;
            for run in 0..runs {
                let rows = run * RANK_RUN..((run + 1) * RANK_RUN).min(self.paths.len());
                count += rows.filter(|&r| self.on(r, tag)).count() as u32;
                out.push(count);
            }
        }
        out
    }

    /// Writes the table if a row was added.
    pub fn write(&self, builder: &mut ModBuilder) -> Result<()> {
        if !self.added {
            return Ok(());
        }
        let mut doc = BymlDoc {
            root: self.doc.root.clone(),
            ..self.doc
        };
        let root = doc.root.as_mut_map()?;
        let paths = self
            .paths
            .iter()
            .flatten()
            .map(|p| Byml::String(p.as_str().into()));
        root.insert(field::PATH_LIST.get().into(), Byml::Array(paths.collect()));
        root.insert(
            field::BIT_TABLE.get().into(),
            Byml::BinaryData(self.bits.clone()),
        );
        let ranks = self.ranks().iter().flat_map(|r| r.to_le_bytes()).collect();
        root.insert(field::RANK_TABLE.get().into(), Byml::BinaryData(ranks));
        builder.write(&path(TAGS), &doc.to_binary())
    }
}

/// An analyzed event row's flows it binds, and events it goes to.
// Not words of the dump's name tables.
const SUB_FLOWS: &str = "SubFlowList";
const CHILDREN: &str = "ChildEventList";

/// Add `more` to the strings of a row's `list`.
fn also_lists(row: &mut BymlMap, list: &str, more: &[String]) {
    let mut names = strings(row.get(list));
    names.extend(more.iter().cloned());
    names.sort();
    names.dedup();
    let names = names.into_iter().map(|n| Byml::String(n.into())).collect();
    row.insert(list.into(), Byml::Array(names));
}

/// The strings of a row's list field, none when it has none.
fn strings(list: Option<&Byml>) -> Vec<String> {
    let items = list.and_then(|l| l.as_array().ok()).into_iter().flatten();
    items
        .filter_map(|i| i.as_string().ok().map(|s| s.to_string()))
        .collect()
}

/// The table of each actor's tags.
// Not a word of the dump's name tables.
const TAGS: &str = "Tag";

/// `rows` of `width` bits each, packed low bit first.
fn pack(rows: &[Vec<bool>], width: usize) -> Vec<u8> {
    let mut bits = vec![0u8; (rows.len() * width).div_ceil(8)];
    for (r, row) in rows.iter().enumerate() {
        for (t, &on) in row.iter().enumerate() {
            if on {
                let bit = r * width + t;
                bits[bit / 8] |= 1 << (bit % 8);
            }
        }
    }
    bits
}

/// The event tables. The game starts an event only when both have its row,
/// so a placement naming any other event does nothing when it's talked to.
pub struct Events {
    pub setting: BymlDoc,
    pub analyzed: BymlDoc,
    changed: bool,
}

impl Events {
    /// The game's own event tables.
    pub fn load(romfs: &Romfs) -> Result<Self> {
        let load = |table: &str| {
            let rel = path(table);
            BymlDoc::parse(&romfs.read(&rel)?).with_context(|| rel)
        };
        Ok(Self {
            setting: load(EVENTS)?,
            analyzed: load(ANALYZED)?,
            changed: false,
        })
    }

    /// Rows for event `name`, which runs the entry point of the same name
    /// and is like `like` in every other way.
    pub fn copy(&mut self, name: &str, like: &str) -> Result<()> {
        self.copy_with(name, like, |_| Ok(()), |_| Ok(()))
    }

    /// Like [`Self::copy`], but its analyzed row also binds `flows`, which
    /// a call into another flow needs (without it the event never starts),
    /// and lists `children` among the events it goes to.
    pub fn copy_binding(
        &mut self,
        name: &str,
        like: &str,
        flows: &[String],
        children: &[String],
    ) -> Result<()> {
        self.copy_with(
            name,
            like,
            |_| Ok(()),
            |row| {
                also_lists(row, SUB_FLOWS, flows);
                also_lists(row, CHILDREN, children);
                Ok(())
            },
        )
    }

    /// Like [`Self::copy`], for a timeline: event `name` plays the timeline
    /// of its own name, and `parent`, which goes to `like`, goes to it too.
    pub fn copy_timeline(&mut self, name: &str, like: &str, parent: &str) -> Result<()> {
        self.copy_with(
            name,
            like,
            |row| {
                // A timeline has no entry points.
                row.remove(ENTRY.get());
                let file = format!("Work/Event/EventFlow/{name}.evtm");
                let was = row.insert(TIMELINE.get().into(), Byml::String(file.into()));
                was.map(drop)
                    .with_context(|| format!("event {like} plays no timeline"))
            },
            |_| Ok(()),
        )?;
        let parent = row_mut(&mut self.analyzed, parent)?;
        also_lists(parent, CHILDREN, &[name.to_owned()]);
        Ok(())
    }

    /// Have the game's own `event` bind `flows` too, which a call added to
    /// its flow needs ([`Self::copy_binding`]).
    pub fn bind(&mut self, event: &str, flows: &[String]) -> Result<()> {
        also_lists(row_mut(&mut self.analyzed, event)?, SUB_FLOWS, flows);
        self.changed = true;
        Ok(())
    }

    /// The flows `event`'s analyzed row binds.
    pub fn sub_flows(&self, event: &str) -> Result<Vec<String>> {
        Ok(strings(row(&self.analyzed, event)?.get(SUB_FLOWS)))
    }

    /// Like [`Self::copy`], but run beside play as a sub event, the game's
    /// own kind for a reaction while Link keeps moving: nothing paused, the
    /// HUD kept. A full event, even one that ends at once, flickers it.
    pub fn copy_beside_play(&mut self, name: &str, like: &str) -> Result<()> {
        self.copy_with(
            name,
            like,
            |row| {
                let list = row.text(LIST);
                let list = list.with_context(|| format!("event {like} names no {LIST}"))?;
                let (dir, file) = list
                    .rsplit_once('/')
                    .context("a list path without a folder")?;
                let (_, kind) = file.split_once('.').context("a list path without a kind")?;
                let sub = format!("{dir}/{}.{kind}", field::SUB_EVENT);
                row.insert(LIST.get().into(), Byml::String(sub.into()));
                Ok(())
            },
            |_| Ok(()),
        )
    }

    fn copy_with(
        &mut self,
        name: &str,
        like: &str,
        edit: impl FnOnce(&mut ounce_formats::BymlMap) -> Result<()>,
        edit_analyzed: impl FnOnce(&mut ounce_formats::BymlMap) -> Result<()>,
    ) -> Result<()> {
        let mut setting = row(&self.setting, like)?;
        setting.insert(ENTRY.get().into(), Byml::String(name.into()));
        edit(&mut setting)?;
        insert(&mut self.setting, name, setting)?;
        let mut analyzed = row(&self.analyzed, like)?;
        edit_analyzed(&mut analyzed)?;
        insert(&mut self.analyzed, name, analyzed)?;
        self.changed = true;
        Ok(())
    }

    /// What each event runs, rows added so far included.
    pub fn runs(&self) -> BTreeMap<String, Runs> {
        runs(&self.setting)
    }

    /// Writes the tables if any event was added or changed.
    pub fn write(&self, builder: &mut ModBuilder) -> Result<()> {
        if !self.changed {
            return Ok(());
        }
        builder.write(&path(EVENTS), &self.setting.to_binary())?;
        builder.write(&path(ANALYZED), &self.analyzed.to_binary())
    }
}

#[cfg(test)]
mod tests {
    use ounce_formats::paths;

    use super::*;
    use crate::known::{actor, field, item};

    /// Each actor's path is three strings, so a list cut short is damaged.
    fn rows(ids: &[&str]) -> Vec<Byml> {
        let row = |id: &str| {
            let mut row = BymlMap::default();
            row.insert(ROW_ID.into(), Byml::String(id.into()));
            Byml::Map(row)
        };
        ids.iter().map(|id| row(id)).collect()
    }

    #[test]
    fn a_missing_row_has_no_position_to_replace() {
        let rows = rows(&["FakeA", "FakeC"]);
        assert_eq!(position(&rows, "FakeA").unwrap(), 0);
        assert_eq!(position(&rows, "FakeC").unwrap(), 1);
        // Between rows and past the end, where `replace` once overwrote
        // FakeC or indexed out of bounds.
        assert!(position(&rows, "FakeB").is_err());
        assert!(position(&rows, "FakeD").is_err());
    }

    #[test]
    fn both_row_readers_take_an_empty_entry_point_as_none() {
        needs_names!();
        let row = [
            (ROW_ID, "FakeEvent"),
            (field::FLOWCHART_FILE_NAME.get(), "Fake/FakeFlow.bfevfl"),
            (field::ENTRY_POINT_NAME.get(), ""),
        ];
        let row = row.map(|(k, v)| (k.into(), Byml::String(v.into())));
        let doc = BymlDoc {
            root: Byml::Array(vec![Byml::Map(row.into_iter().collect())]),
            endian: roead::Endian::Little,
            version: 7,
        };
        let one = crate::actors::runs(&doc, "FakeEvent").unwrap();
        assert_eq!(one, ("FakeFlow".to_owned(), None));
        assert_eq!(runs(&doc)["FakeEvent"], one);
    }

    #[test]
    fn a_tag_table_with_part_of_a_path_is_an_error() {
        needs_names!();
        let strings = |all: &[&str]| {
            let all = all.iter().map(|s| Byml::String((*s).into()));
            Byml::Array(all.collect())
        };
        let parts = ["Fake/", "FakePot", ".engine", "Fake/"];
        let root = [
            (field::PATH_LIST, strings(&parts)),
            (field::BIT_TABLE, Byml::BinaryData(Vec::new())),
            (field::TAG_LIST, strings(&[])),
        ];
        let root = root.into_iter().map(|(k, v)| (k.get().into(), v));
        let doc = BymlDoc {
            root: Byml::Map(root.collect()),
            endian: roead::Endian::Little,
            version: 7,
        };
        assert!(Tags::parse(&doc.to_binary()).is_err());
    }

    #[test]
    fn the_tag_table_reads_each_actors_tags() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let tags = Tags::load(&romfs).unwrap();
        assert_eq!(
            tags.of(item::OBJ_ARROW_FIRE),
            Some(vec![field::OBJ_FIRE_ARROW.get()])
        );
        assert_eq!(
            tags.of(item::WEAPON_SWORD_BIGGORON),
            Some(vec![field::BIGGORON_SWORD.get()])
        );
        assert_eq!(tags.of("Obj_R_000"), None);
    }

    fn shipped_ranks(tags: &Tags) -> Vec<u32> {
        let root = tags.doc.root.as_map().unwrap();
        let Some(Byml::BinaryData(raw)) = root.get(field::RANK_TABLE.get()) else {
            panic!("no ranks");
        };
        raw.as_chunks::<4>()
            .0
            .iter()
            .map(|b| u32::from_le_bytes(*b))
            .collect()
    }

    #[test]
    fn ranks_count_each_tags_actors_a_run_at_a_time_as_the_game_s_do() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let tags = Tags::load(&romfs).unwrap();
        assert_eq!(tags.ranks(), shipped_ranks(&tags));
        // Rebuilt from rows, the bits are the game's too.
        let width = tags.tags.len();
        let rows: Vec<Vec<bool>> = (0..tags.paths.len())
            .map(|r| (0..width).map(|t| tags.on(r, t)).collect())
            .collect();
        assert_eq!(pack(&rows, width), tags.bits);
    }

    #[test]
    fn a_copy_has_its_hosts_tags_in_its_sorted_place() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut tags = Tags::load(&romfs).unwrap();
        let (host, copy) = (actor::OBJ_POT_A_01.get(), "Obj_FakePot_A_01");
        let before = tags.paths.len();
        tags.copy(copy, host).unwrap();
        assert_eq!(tags.paths.len(), before + 1);
        assert_eq!(tags.of(copy), tags.of(host));
        assert!(tags.of(copy).unwrap().len() > 1);
        let whole: Vec<String> = tags.paths.iter().map(|p| p.concat()).collect();
        assert!(whole.is_sorted());
        // Every other actor keeps its tags.
        assert_eq!(
            tags.of(item::OBJ_ARROW_FIRE),
            Some(vec![field::OBJ_FIRE_ARROW.get()])
        );
        assert!(tags.copy(copy, host).is_err());
        // A host the table doesn't list leaves the copy without a row.
        tags.copy("Obj_FakeR_001", "Obj_R_000").unwrap();
        assert_eq!(tags.of("Obj_FakeR_001"), None);
    }

    /// An event copied to run beside play keeps its like's flow and every
    /// other setting, and names the list the game's own sub events do.
    #[test]
    fn an_event_beside_play_runs_as_a_sub_event() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let like = crate::known::scene::SY_BANC_CHANGE_GO.get();
        let mut events = Events::load(&romfs).unwrap();
        events.copy_beside_play("Rando_FakeEvent", like).unwrap();
        let (copy, own) = (
            row(&events.setting, "Rando_FakeEvent").unwrap(),
            row(&events.setting, like).unwrap(),
        );
        let text = |r: &ounce_formats::BymlMap, key: &Name| {
            r.get(key.get()).unwrap().as_string().unwrap().to_string()
        };
        let flow = field::FLOWCHART_FILE_NAME;
        assert_eq!(text(&copy, flow), text(&own, flow));
        let list = text(&copy, LIST);
        assert_ne!(list, text(&own, LIST));
        let stem = paths::stem(&list);
        assert_eq!(stem, field::SUB_EVENT.get());
        // The game's own sub events name the same list.
        let rows = events.setting.root.as_array().unwrap();
        let lists = rows.iter().filter_map(|r| r.look(LIST));
        assert!(
            lists
                .filter(|l| l.as_string().is_ok_and(|l| *l == list))
                .count()
                > 1
        );
        assert!(row(&events.analyzed, "Rando_FakeEvent").is_ok());
    }
}
