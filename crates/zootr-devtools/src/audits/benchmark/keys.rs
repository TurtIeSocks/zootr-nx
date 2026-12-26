//! The hand key counts as the derived rules' answer key (small key
//! calculator spec, part 4): each check of a dungeon that keeps a `[keys]`
//! table (the Water Temple), its table's count against the fewest keys
//! its part's rule asks.

use std::collections::BTreeMap;

use anyhow::Result;

use super::{Verdict, table};
use crate::probe::or_dash;
use zootr_ids::vocab::place_word;
use zootr_logic::key_rooms;
use zootr_logic::rules::Book;
use zootr_seed::bare::Bare;
use zootr_seed::bare::fewest::{self, Fewest};

/// One check's key counts.
pub struct KeyRow {
    pub check: u64,
    pub name: String,
    /// The part whose rule asks its fewest, none where it needs no key.
    pub part: Option<String>,
    /// The hand table's count.
    pub hand: u32,
    pub derived: Fewest,
    pub verdict: Verdict,
}

/// Each check the derived key rules reach in a dungeon with a hand table,
/// against its hand count, by its dungeon's place word.
pub fn rows(romfs: &ounce_romfs::Romfs, book: &Book) -> Result<BTreeMap<String, Vec<KeyRow>>> {
    let bare = Bare::build(romfs, book)?;
    let checks: BTreeMap<u64, _> = bare.checks.iter().map(|c| (c.hash, c)).collect();
    let mut out: BTreeMap<String, Vec<KeyRow>> = BTreeMap::new();
    for (hash, (derived, part)) in fewest::of(&bare, book)? {
        let Some(&check) = checks.get(&hash) else {
            continue;
        };
        let Some((dungeon, hand)) =
            key_rooms::count(check).filter(|&(d, _)| key_rooms::is_tabled(d))
        else {
            continue;
        };
        let dungeon = place_word(dungeon.name().get());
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
    let dungeons = rows.iter().map(|(d, rs)| {
        let verdicts = rs.iter().map(|r| r.verdict).collect();
        (d.as_str(), verdicts)
    });
    let total = rows.values().flatten().map(|r| r.verdict).collect();
    let mut out = table("dungeon", dungeons.chain([("total", total)]));
    out.push('\n');
    for (d, rs) in rows {
        for r in rs.iter().filter(|r| r.verdict != Verdict::Match) {
            out += &format!(
                "{}\t{d}\t{}\t{}\t{}\thand: {}\tbest: {}\talone: {}\n",
                r.verdict.word(),
                r.part.as_deref().unwrap_or("-"),
                r.check,
                r.name,
                r.hand,
                or_dash(r.derived.best),
                or_dash(r.derived.alone),
            );
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The dungeon table and the rows under it, column for column.
    #[test]
    fn a_key_report_counts_each_dungeon_and_shows_what_isnt_a_match() {
        let row = |check, part: Option<&str>, hand, best, verdict| KeyRow {
            check,
            name: format!("Fake Chest {check}"),
            part: part.map(str::to_owned),
            hand,
            derived: Fewest { best, alone: None },
            verdict,
        };
        let rows = BTreeMap::from([
            (
                "fake-temple".to_owned(),
                vec![
                    row(1, Some("2b"), 1, Some(1), Verdict::Match),
                    row(2, None, 3, Some(2), Verdict::Looser),
                ],
            ),
            (
                "fake-well".to_owned(),
                vec![row(3, Some("4"), 0, None, Verdict::Stricter)],
            ),
        ]);
        assert_eq!(
            report(&rows),
            "dungeon\tmatch\tlooser\tstricter\n\
             fake-temple\t1\t1\t0\n\
             fake-well\t0\t0\t1\n\
             total\t1\t1\t1\n\n\
             looser\tfake-temple\t-\t2\tFake Chest 2\thand: 3\tbest: 2\talone: -\n\
             stricter\tfake-well\t4\t3\tFake Chest 3\thand: 0\tbest: -\talone: -\n"
        );
    }
}
