//! Every name our source uses, for the suite's tests of them: which lists
//! hold it, and which of the dump's.

use std::collections::HashMap;
use std::path::Path;

use oot_dump::Dump;
use oot_dump::known::Names;

use super::{SHORT, dump, hash, lookup};
use crate::game::{DEV_DUMP, Release, dev_dump, dev_dump_of};

/// The workspace, from the folder tests run in.
const ROOT: &str = "../..";

/// Names the tables can't hold. Animation names, read by `probe heights`
/// from model archives that stay in the .nup: the extracted romfs never
/// holds them. And GameData names the dump spells only in parts, a struct
/// and its member: look one up in the GameData, which learns them joined.
const UNSEEN: [&str; 4] = [
    "field::POSE_COMMON",
    "field::POSE_SHOP",
    "flag::HAVE_PLAYED_EVENT_GANON_CASTLE_ADULT_FIELD_RAINBOW",
    "flag::PLAYER_STATUS_MAX_LIFE",
];

/// A name our source uses.
#[derive(Clone, Debug)]
pub struct Entry {
    /// Its module of `known`.
    pub list: String,
    /// Its constant there.
    pub ident: String,
    pub hash: u64,
}

impl Entry {
    /// `list::IDENT`, as our source writes it.
    pub fn path(&self) -> String {
        format!("{}::{}", self.list, self.ident)
    }
}

/// Each name in a list written by hand, a file of this folder.
fn by_hand() -> Vec<Entry> {
    let mut found = Vec::new();
    let folder = Path::new(ROOT).join("crates/zootr-game/src/known");
    for file in std::fs::read_dir(folder).unwrap() {
        let path = file.unwrap().path();
        let list = path.file_stem().unwrap().to_str().unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        for item in text.split("\npub const ").skip(1) {
            let item = item.split(';').next().unwrap();
            let Some((_, hex)) = item.split_once("n!(0x") else {
                continue;
            };
            let hash = u64::from_str_radix(hex.trim_end().trim_end_matches(')'), 16);
            found.push(Entry {
                list: list.to_owned(),
                ident: item.split(':').next().unwrap().to_owned(),
                hash: hash.unwrap(),
            });
        }
    }
    for list in ["drop_table", "field", "menu", "pane", "texture"] {
        assert!(found.iter().any(|e| e.list == list), "no names in {list}");
    }
    found
}

/// Every name our source uses.
pub fn all() -> Vec<Entry> {
    let root = Path::new(ROOT);
    let made = [Names::lock(root, false), Names::by_hand(root)].map(Result::unwrap);
    let made = made.iter().flat_map(|names| names.iter());
    made.map(|(list, ident, known)| Entry {
        list: list.to_owned(),
        ident: ident.to_owned(),
        hash: known.hash,
    })
    .chain(by_hand())
    .collect()
}

/// The names our source uses that `release` lacks, but for [`UNSEEN`]. `None`
/// without the dump.
pub fn lost(release: Release) -> Option<Vec<String>> {
    let romfs = dev_dump_of(release)?;
    let tiers = match release {
        // As a seed looks them up.
        Release::V111 => None,
        Release::V100 => Some([0, 1].map(|tier| dump::load(&romfs, tier).unwrap())),
    };
    let has = |h: u64| match &tiers {
        None => lookup(h).is_some(),
        Some(tiers) => {
            SHORT.iter().any(|s| hash(s) == h) || tiers.iter().any(|t| t.contains_key(&h))
        }
    };
    let lost = all().into_iter().filter(|e| !has(e.hash));
    let mut lost: Vec<String> = lost.map(|e| e.path()).collect();
    lost.retain(|name| !UNSEEN.contains(&name.as_str()));
    Some(lost)
}

/// The names written by hand in `field` that fit lists of the game's, with
/// those lists. `None` without the dump.
pub fn misfiled() -> Option<Vec<(String, Vec<String>)>> {
    dev_dump()?;
    let dump = Dump::open(Path::new(DEV_DUMP)).unwrap();
    let mut fits: HashMap<u64, Vec<String>> = HashMap::new();
    for (list, _, known) in dump.known().unwrap().iter() {
        let text = known.text.as_deref().unwrap();
        // A field can be spelled like an entry point, as a boss is: only
        // what an event does is told apart.
        if list != "entry" || text.starts_with("Event") {
            fits.entry(known.hash).or_default().push(list.to_owned());
        }
    }
    // The wind's menu row is only spelled like a flow.
    let fields = (by_hand().into_iter()).filter(|e| e.list == "field" && e.ident != "FARORE_WIND");
    let wrong = fields.filter_map(|e| Some((e.path(), fits.remove(&e.hash)?)));
    Some(wrong.collect())
}
