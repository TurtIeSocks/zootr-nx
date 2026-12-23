//! The hand key counts as the derived rules' answer key (small key
//! calculator spec, part 4): each check a dungeon's derived key rules
//! reach, its `[keys]` table's count against the fewest keys its part's
//! rule asks.

use std::collections::BTreeMap;

use anyhow::Result;

use super::Verdict;
use zootr_ids::vocab::place_word;
use zootr_logic::rules::Book;
use zootr_seed::bare::Bare;
use zootr_seed::bare::fewest::{self, Fewest};

/// One check's key counts.
pub struct KeyRow {
    pub check: u64,
    pub name: String,
    /// The part whose rule asks its fewest, none where it needs no key.
    pub part: Option<String>,
    /// The hand table's count, 0 outside a dungeon's maps.
    pub hand: u32,
    pub derived: Fewest,
    pub verdict: Verdict,
}

/// Each check the derived key rules reach against its hand count, by its
/// dungeon's place word.
pub fn rows(romfs: &ounce_romfs::Romfs, book: &Book) -> Result<BTreeMap<String, Vec<KeyRow>>> {
    let bare = Bare::build(romfs, book)?;
    let checks: BTreeMap<u64, _> = bare.checks.iter().map(|c| (c.hash, c)).collect();
    let mut out: BTreeMap<String, Vec<KeyRow>> = BTreeMap::new();
    for (hash, (derived, part)) in fewest::of(&bare, book) {
        let Some(&check) = checks.get(&hash) else {
            continue;
        };
        let (node, hand) = (zootr_logic::key_rooms::count(check))
            .map_or((check.area.as_str(), 0), |(d, k)| (d.name().get(), k));
        let dungeon = place_word(node);
        let verdict = match derived.best {
            Some(k) if k == hand => Verdict::Match,
            Some(k) if k < hand => Verdict::Looser,
            _ => Verdict::Stricter,
        };
        out.entry(dungeon.to_owned()).or_default().push(KeyRow {
            check: hash,
            name: zootr_logic::check_names::of(hash).unwrap_or("").to_owned(),
            part: part.map(String::from),
            hand,
            derived,
            verdict,
        });
    }
    Ok(out)
}

/// The rows as `zootr logic benchmark --keys` prints them: each
/// dungeon's verdicts, then each row that isn't a match.
pub fn report(rows: &BTreeMap<String, Vec<KeyRow>>) -> String {
    let words: Vec<&str> = Verdict::ALL.iter().map(|v| v.word()).collect();
    let mut out = format!("dungeon\t{}\n", words.join("\t"));
    let count = |rs: &mut dyn Iterator<Item = &KeyRow>| -> String {
        let rs: Vec<_> = rs.collect();
        (Verdict::ALL.iter())
            .map(|v| rs.iter().filter(|r| r.verdict == *v).count().to_string())
            .collect::<Vec<_>>()
            .join("\t")
    };
    for (d, rs) in rows {
        out += &format!("{d}\t{}\n", count(&mut rs.iter()));
    }
    out += &format!("total\t{}\n\n", count(&mut rows.values().flatten()));
    let shown = |k: Option<u32>| k.map_or("-".into(), |k| k.to_string());
    for (d, rs) in rows {
        for r in rs.iter().filter(|r| r.verdict != Verdict::Match) {
            out += &format!(
                "{}\t{d}\t{}\t{}\t{}\thand: {}\tbest: {}\talone: {}\n",
                r.verdict.word(),
                r.part.as_deref().unwrap_or("-"),
                r.check,
                r.name,
                r.hand,
                shown(r.derived.best),
                shown(r.derived.alone),
            );
        }
    }
    out
}
