//! A switch's short name, for showing and typing a rule (hand-owned
//! places spec, C2 and A6): `switch:room-b-cleared` for the `[[flag]]`
//! named "Inside The Deku Tree Room B Cleared". Files keep `flag:#hash`.

use std::collections::BTreeMap;

use anyhow::{Result, bail};

use super::Book;
use super::rooms::tree::Place;

/// The word a switch is shown by.
const SWITCH: &str = "switch:";
/// The word a file names a flag by its hash with.
const FLAG: &str = "flag:#";

/// A place's switches, each way.
#[derive(Debug, Default)]
pub struct Switches {
    names: BTreeMap<u32, String>,
}

impl Switches {
    /// The switches of `place`, or of every place.
    pub fn of(book: &Book, place: Option<&Place>) -> Self {
        let mut by_place: BTreeMap<&str, (&str, BTreeMap<u32, &str>)> = BTreeMap::new();
        for r in &book.rooms {
            let Some(p) = book.places.iter().find(|p| p.holds(&r.node)) else {
                continue;
            };
            if place.is_some_and(|w| w.folder != p.folder) {
                continue;
            }
            let (_, flags) = by_place
                .entry(&p.folder)
                .or_insert((&p.name, BTreeMap::new()));
            flags.extend(r.file.flag.iter().map(|f| (f.hash, f.name.as_str())));
        }
        let mut names = BTreeMap::new();
        for (place, flags) in by_place.values() {
            names.extend(short(place, flags));
        }
        Self { names }
    }

    /// Each switch's hash and short name.
    pub fn names(&self) -> impl Iterator<Item = (u32, &str)> {
        self.names.iter().map(|(&h, n)| (h, n.as_str()))
    }

    /// `rule` with each `flag:#hash` of a switch shown by its name.
    pub fn show(&self, rule: &str) -> String {
        let mut out = String::new();
        let mut rest = rule;
        while let Some(at) = rest.find(FLAG) {
            out.push_str(&rest[..at]);
            let after = &rest[at + FLAG.len()..];
            let digits = after
                .find(|c: char| !c.is_ascii_hexdigit())
                .unwrap_or(after.len());
            let hash = u32::from_str_radix(&after[..digits], 16).ok();
            match hash.and_then(|h| self.names.get(&h)) {
                Some(name) => out.push_str(&format!("{SWITCH}{name}")),
                None => out.push_str(&rest[at..at + FLAG.len() + digits]),
            }
            rest = &after[digits..];
        }
        out + rest
    }

    /// `rule` as a file keeps it: each `switch:name` back to `flag:#hash`.
    pub fn store(&self, rule: &str) -> Result<String> {
        let mut out = String::new();
        let mut rest = rule;
        while let Some(at) = rest.find(SWITCH) {
            out.push_str(&rest[..at]);
            let after = &rest[at + SWITCH.len()..];
            let len = (after.find(|c: char| !(c.is_ascii_alphanumeric() || c == '-')))
                .unwrap_or(after.len());
            let name = &after[..len];
            let Some((hash, _)) = self.names.iter().find(|(_, n)| *n == name) else {
                bail!("no switch named {name}");
            };
            out.push_str(&format!("{FLAG}{hash:08x}"));
            rest = &after[len..];
        }
        Ok(out + rest)
    }
}

/// Each flag of the place `place` by its short name: its name's words
/// in lowercase, joined by `-`, past the place's own name ("Inside The
/// Deku Tree"), or where no name holds that, past the words every name
/// opens with. Two that come out alike take their hash's first four
/// digits.
fn short(place: &str, flags: &BTreeMap<u32, &str>) -> BTreeMap<u32, String> {
    let own = slug_words(place);
    let past_own = |w: &[String]| {
        (w.windows(own.len().max(1)))
            .position(|s| s == own.as_slice())
            .map(|at| at + own.len())
            .filter(|&end| end < w.len())
    };
    let words: BTreeMap<u32, Vec<String>> =
        (flags.iter()).map(|(&h, n)| (h, slug_words(n))).collect();
    let named = !own.is_empty() && words.values().any(|w| past_own(w).is_some());
    let shared = match words.len() {
        _ if named => 0,
        0 | 1 => 0,
        _ => {
            let first = words.values().next().unwrap();
            (0..first.len())
                .take_while(|&i| words.values().all(|w| w.len() > i + 1 && w[i] == first[i]))
                .count()
        }
    };
    let names: BTreeMap<u32, String> = (words.iter())
        .map(|(&h, w)| {
            let from = if named {
                past_own(w).unwrap_or(0)
            } else {
                shared
            };
            (h, w[from..].join("-"))
        })
        .collect();
    (names.iter())
        .map(|(&h, n)| {
            let alike = names.values().filter(|o| *o == n).count() > 1;
            (
                h,
                if alike {
                    format!("{n}-{:04x}", h >> 16)
                } else {
                    n.clone()
                },
            )
        })
        .collect()
}

/// `name`'s words, lowercase, letters and digits alone.
fn slug_words(name: &str) -> Vec<String> {
    (name.split(|c: char| !c.is_ascii_alphanumeric()))
        .filter(|w| !w.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake() -> Switches {
        let flags = BTreeMap::from([
            (0x64ed_d2f3, "Fake Dungeon Room B Cleared"),
            (0xf85c_eb3f, "Fake Dungeon Room F Cleared"),
            (0x1234_5678, "Fake Dungeon Torch Lit"),
            (0xabcd_0001, "Fake Dungeon Torch Lit"),
        ]);
        Switches {
            names: short("Fake Dungeon", &flags),
        }
    }

    /// A switch is named past its place's name, or past the words every
    /// name opens with, and two names that come out alike take their
    /// hash's first digits.
    #[test]
    fn a_switch_is_named_past_its_places_words() {
        let s = fake();
        assert_eq!(s.names[&0x64ed_d2f3], "room-b-cleared");
        let other = BTreeMap::from([(1, "Fake Hall Gate Open"), (2, "Fake Hall Torch Lit")]);
        let named = short("Fake Dungeon", &other);
        assert_eq!(named[&1], "gate-open");
        assert_eq!(s.names[&0x1234_5678], "torch-lit-1234");
        assert_eq!(s.names[&0xabcd_0001], "torch-lit-abcd");
    }

    /// A rule reads with names and is kept with hashes, both ways, and a
    /// flag of no switch stays as it is.
    #[test]
    fn a_rule_reads_by_name_and_keeps_its_hashes() {
        let s = fake();
        let kept = "swim and (flag:#64edd2f3 or flag:#0badf1a6)";
        let shown = s.show(kept);
        assert_eq!(shown, "swim and (switch:room-b-cleared or flag:#0badf1a6)");
        assert_eq!(s.store(&shown).unwrap(), kept);
        assert!(s.store("switch:fake-nothing").is_err());
    }
}
