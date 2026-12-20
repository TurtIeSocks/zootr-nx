//! `zootr logic sets`: each check of a place with its smallest item sets
//! (hand-owned places spec, gate 3's `logic-looser`).

use std::path::Path;

use anyhow::Result;
use ounce_formats::Romfs;
use serde_json::{Map, Value, json};

use crate::rules::{Book, data};

pub(super) fn run(romfs: &Romfs, place: &str, dir: &Path) -> Result<()> {
    let book = Book::from_tree(&data::pairs(&data::read(dir)?))?;
    let mut out = Map::new();
    for (hash, eras) in crate::logic::moving::sets(romfs, &book, place)? {
        let name = book.check(hash).map_or("", |c| c.name.as_str());
        let mut check = Map::from_iter([("name".to_owned(), json!(name))]);
        for (era, sets) in eras {
            let sets: Vec<Vec<String>> = (sets.into_iter())
                .map(|s| {
                    (s.into_iter())
                        .map(|(item, n)| format!("{item}*{n}"))
                        .collect()
                })
                .collect();
            check.insert(format!("{era:?}").to_lowercase(), json!(sets));
        }
        out.insert(hash.to_string(), Value::Object(check));
    }
    println!("{}", serde_json::to_string_pretty(&out)?);
    Ok(())
}
