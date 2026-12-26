//! The page's last section: the entries a place's own files hold and no
//! room draws. They're its gifts, songs, cows and trades, its sources, its
//! exits, rides and inside rule, and its silver rupee puzzles. None of
//! these can hold a `guess` or a `why`, so none is marked unreviewed, and
//! each one's why is its comment.

use std::fmt::Write;

use anyhow::Result;

use zootr_ids::vocab::place_word;
use zootr_logic::holders::silver::PUZZLES;
use zootr_logic::rules::Origin;
use zootr_logic::rules::rooms::Place;

use super::{Count, Said};
use crate::audits::{is_own, own_checks};

impl Said<'_> {
    /// The place's own entries, or nothing where it has none.
    pub(super) fn own(&self, out: &mut String, count: &mut Count, place: &Place) -> Result<()> {
        let mut checks: Vec<_> = own_checks(self.book, place).collect();
        checks.sort_by_key(|(_, c)| (&c.origin.path, c.origin.line));
        count.own = checks.len();
        let checks = (checks.into_iter())
            .map(|(hash, c)| {
                let at = c
                    .places
                    .iter()
                    .map(|(node, era)| spot(node, &[Some(&era.to_string()), c.region.as_deref()]));
                Ok(vec![
                    self.name(hash, ""),
                    at.collect::<Vec<_>>().join(", "),
                    self.needs(hash, &c.written)?,
                    self.why(&c.origin, c.quest_gate_ok.as_deref()),
                ])
            })
            .collect::<Result<_>>()?;

        let sources = (self.book.sources.iter())
            .filter(|s| is_own(&s.origin, place))
            .map(|s| {
                vec![
                    s.name.clone(),
                    spot(&s.place, &[Some(&s.era), s.region.as_deref()]),
                    self.switches.show(&s.needs),
                    self.why(&s.origin, None),
                ]
            })
            .collect();

        // An exit written from a folder is one rule for each map below it.
        let exits = (self.book.exits)
            .chunk_by(|a, b| a.origin == b.origin)
            .filter(|maps| is_own(&maps[0].origin, place))
            .map(|maps| {
                let e = &maps[0];
                let from: Vec<&str> = maps.iter().map(|m| place_word(&m.from)).collect();
                vec![
                    from.join(", "),
                    spot(&e.to, &[]),
                    self.switches.show(&e.needs),
                    self.why(&e.origin, e.quest_gate_ok.as_deref()),
                ]
            })
            .collect();

        let rides = (self.book.rides.iter())
            .filter(|r| is_own(&r.origin, place))
            .map(|r| {
                vec![
                    spot(&r.from, &[r.region.as_deref(), r.leaves.as_deref()]),
                    spot(&r.to, &[Some(&r.lands)]),
                    self.switches.show(&r.needs),
                    self.why(&r.origin, None),
                ]
            })
            .collect();

        let insides = (self.book.insides.iter())
            .filter(|i| is_own(&i.origin, place))
            .map(|i| {
                vec![
                    spot(&i.place, &[]),
                    self.switches.show(&i.needs),
                    self.why(&i.origin, None),
                ]
            })
            .collect();

        let puzzles = (PUZZLES.iter())
            .filter(|p| place.rooms.as_deref() == Some(p.map.get()))
            .map(|p| {
                let rooms = p.rooms.iter().map(|r| format!("room {r}"));
                let checks = p.checks.iter().map(|&c| self.name(c, ""));
                let behind: Vec<String> = rooms.chain(checks).collect();
                vec![
                    p.name.clone(),
                    format!("silver:{}", p.slug),
                    behind.join(", "),
                    self.puzzle_why(&place.origin.path, p.counter),
                ]
            })
            .collect();

        let mut tables = String::new();
        table(&mut tables, &["Check", "At", "Needs", "Why"], checks)?;
        table(&mut tables, &["Source", "At", "Needs", "Why"], sources)?;
        table(&mut tables, &["Exit from", "To", "Needs", "Why"], exits)?;
        table(&mut tables, &["Ride from", "To", "Needs", "Why"], rides)?;
        table(&mut tables, &["Inside", "Needs", "Why"], insides)?;
        table(
            &mut tables,
            &["Silver puzzle", "Word", "Behind it", "Why"],
            puzzles,
        )?;
        if !tables.is_empty() {
            write!(out, "\n## The place's own entries\n{tables}")?;
        }
        Ok(())
    }

    /// The comment of the entry at `origin`, then why its quest gate is
    /// always met, where it says.
    fn why(&self, origin: &Origin, gate: Option<&str>) -> String {
        let line = (origin.line as usize).saturating_sub(1);
        let said = [self.comment(&origin.path, |at, _| at == line)];
        let said = said
            .into_iter()
            .chain(gate.map(|g| format!("Quest gate: {g}.")));
        said.filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ")
    }

    /// The comment of the puzzle that `counter` counts, in the place file
    /// `path`.
    fn puzzle_why(&self, path: &str, counter: u64) -> String {
        let counter = format!("counter = {counter}");
        self.comment(path, |_, line| line.trim() == counter)
    }

    /// The comment of the entry holding the first line of the file `path`
    /// that `is` picks.
    fn comment(&self, path: &str, is: impl Fn(usize, &str) -> bool) -> String {
        let Some((_, text)) = self.tree.iter().find(|(p, _)| *p == path) else {
            return String::new();
        };
        let lines: Vec<&str> = text.lines().collect();
        let at = (lines.iter().enumerate()).position(|(i, l)| is(i, l));
        at.map_or(String::new(), |at| comment(&lines, at))
    }
}

/// The comment lines right above the entry that holds line `at`, and those
/// among its keys, as one line.
fn comment(lines: &[&str], at: usize) -> String {
    let blank = |l: &&str| l.trim().is_empty();
    let from = lines[..at].iter().rposition(blank).map_or(0, |b| b + 1);
    let to = (lines[at..].iter().position(blank)).map_or(lines.len(), |b| at + b);
    let said: Vec<&str> = (lines[from..to].iter())
        .filter_map(|l| l.strip_prefix('#'))
        .map(str::trim)
        .collect();
    said.join(" ").trim().replace('|', "\\|")
}

/// The place `node` as a rule file spells it, then what of `more` there is.
fn spot(node: &str, more: &[Option<&str>]) -> String {
    let more = more.iter().flatten().copied();
    let said: Vec<&str> = std::iter::once(place_word(node)).chain(more).collect();
    said.join(", ")
}

/// A table of `rows` under `head`, or nothing without a row.
fn table(out: &mut String, head: &[&str], rows: Vec<Vec<String>>) -> Result<()> {
    if rows.is_empty() {
        return Ok(());
    }
    writeln!(out, "\n| {} |", head.join(" | "))?;
    writeln!(out, "|{}", "---|".repeat(head.len()))?;
    for row in rows {
        writeln!(out, "| {} |", row.join(" | "))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An entry's comment is what stands right above it and among its
    /// keys: never the file's heading, nor the next entry's.
    #[test]
    fn an_entrys_comment_is_its_own() {
        let text = "# A heading.\n\n# The gate,\n# shut.\n[[check]]\nhash = 1\n# By a | b.\nname = \"Fake\"\n\n# The next.\n[[check]]\nhash = 2\n";
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(comment(&lines, 4), "The gate, shut. By a \\| b.");
        assert_eq!(comment(&lines, 11), "The next.");
        assert_eq!(comment(&["# A heading.", "", "[[check]]"], 2), "");
    }

    #[test]
    fn a_table_with_no_rows_isnt_there() {
        let mut out = String::new();
        table(&mut out, &["Inside", "Needs"], vec![]).unwrap();
        assert_eq!(out, "");
    }
}
