//! The checks no age can ever get, each with its reason, reviewed by
//! hand: `impossible = "reason"` on the check's own `[[check]]` in its
//! place's `checks.toml`. Logic holding every item in the pool reaches no
//! copy of them, and each reason says why that's the game and not a gap
//! in the logic. Generation leaves one out of the shuffle with its own
//! item only when it's listed and logic, holding every item, reaches no
//! copy of it (`fill::impossible`), so a gap in logic never pins an item,
//! and the tracker shows none (needs-n-items spec, maintainer 2026-12-01).
//!
//! `gap = "why"` marks an unreached check that is a gap in logic still to
//! fix, which the maintainer doesn't hold impossible: logic should reach
//! it. Such checks stay shuffled, and [`marks`] gives both. The test
//! fails on an unreachable check neither marks, on a listed one logic
//! reaches, and on a gap logic now reaches, so a fix takes its `gap` out.
//!
//! An entry with only the hash and one of the two (and the check's name,
//! where it's written) leaves the check's rule to the room layer or its
//! other entry.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use anyhow::{Context, Result, ensure};
use serde::Deserialize;

use crate::check_names::holds_names;
use crate::rules::data::{Lines, Origin};
#[cfg(any(test, feature = "fixture"))]
use crate::settings::{Beans, Frogs, Scrubs, Setting};

/// What this module reads of a checks file.
#[derive(Deserialize)]
struct Table {
    #[serde(default)]
    check: Vec<toml::Spanned<Note>>,
}

#[derive(Deserialize)]
struct Note {
    hash: u64,
    impossible: Option<String>,
    gap: Option<String>,
}

/// One marked check: its hash and why.
#[derive(Debug)]
struct Entry {
    hash: u64,
    /// Why no age gets it, in the game's terms, or what logic lacks.
    why: String,
    origin: Origin,
}

/// Both lists: the impossible checks and the gaps.
struct Lists {
    impossible: Vec<Entry>,
    gaps: Vec<Entry>,
}

/// A check marked `impossible` or `gap`, as dev mode's map shows it.
#[derive(Clone, Debug)]
pub struct Mark {
    /// Marked impossible, else a gap.
    pub impossible: bool,
    pub why: String,
    pub origin: Origin,
}

/// Each check `tree`'s checks files mark, by hash: [`listed`]'s list and
/// the gaps, read from any data tree (a worktree's on disk).
pub fn marks(tree: &[(&str, &str)]) -> Result<BTreeMap<u64, Mark>> {
    let lists = load(tree)?;
    let both = (lists.impossible.into_iter().map(|e| (e, true)))
        .chain(lists.gaps.into_iter().map(|e| (e, false)));
    Ok(both
        .map(|(e, impossible)| {
            let mark = Mark {
                impossible,
                why: e.why,
                origin: e.origin,
            };
            (e.hash, mark)
        })
        .collect())
}

static LISTS: LazyLock<Lists> =
    LazyLock::new(|| load(crate::rules::data::tree()).expect("the impossible checks and gaps"));

/// Each `impossible` and `gap` of the checks files of yours under
/// `areas/` in `tree`. A check marked twice, both ways or without a why
/// is refused.
fn load(tree: &[(&str, &str)]) -> Result<Lists> {
    let mut lists = Lists {
        impossible: vec![],
        gaps: vec![],
    };
    let mut seen: BTreeMap<u64, Origin> = BTreeMap::new();
    let files = tree.iter().filter(|(p, _)| holds_names(p));
    for (path, text) in files {
        let table: Table = toml::from_str(text).with_context(|| path.to_string())?;
        let lines = Lines::new(path, text);
        for spanned in table.check {
            let (note, origin) = lines.take(spanned);
            for (why, list) in [
                (note.impossible, &mut lists.impossible),
                (note.gap, &mut lists.gaps),
            ] {
                let Some(why) = why else { continue };
                ensure!(
                    !why.trim().is_empty(),
                    "{origin}: check {} gives no why",
                    note.hash
                );
                if let Some(other) = seen.insert(note.hash, origin.clone()) {
                    anyhow::bail!(
                        "check {} is marked twice, at {other} and {origin}",
                        note.hash
                    );
                }
                list.push(Entry {
                    hash: note.hash,
                    why,
                    origin: origin.clone(),
                });
            }
        }
    }
    Ok(lists)
}

/// Every check kind a setting deals, on: the seed the list is checked
/// against.
#[cfg(any(test, feature = "fixture"))]
pub fn every_kind() -> crate::settings::Settings {
    const KINDS: &[Setting] = &[
        Setting::BossHearts,
        Setting::ButterflyFairies,
        Setting::Chests,
        Setting::Cows,
        Setting::Crates,
        Setting::DaySkulltulas,
        Setting::EnemyDropsMiniBosses,
        Setting::EnemyDropsSmall,
        Setting::EnemyDropsTough,
        Setting::Fishsanity,
        Setting::Freestanding,
        Setting::GoldSkulltulas,
        Setting::Grass,
        Setting::TallGrass,
        Setting::FieldGrass,
        Setting::Bushes,
        Setting::Trees,
        Setting::Hives,
        Setting::HundredTokenReward,
        Setting::LooseItems,
        Setting::MasterSwordShuffle,
        Setting::Merchants,
        Setting::NpcGifts,
        Setting::Pots,
        Setting::Rocks,
        Setting::RunningRace,
        Setting::Shopsanity,
        Setting::Signs,
        Setting::Songs,
        Setting::TradeChain,
    ];
    // Each kind of fairy has a switch of its own: see [`FAIRIES`].
    let mut settings: crate::settings::Settings = (KINDS.iter())
        .map(|&id| (id, true.into()))
        .chain((crate::settings::FAIRIES.iter()).map(|&id| (id, true.into())))
        .collect();
    settings.set(Setting::Beans, Beans::Shuffled);
    settings.set(Setting::Frogs, Frogs::All);
    settings.set(Setting::Scrubs, Scrubs::All);
    settings
}

/// Whether the check `hash` is listed as impossible.
pub fn listed(hash: u64) -> bool {
    LISTS.impossible.iter().any(|e| e.hash == hash)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lists_read() {
        assert!(!LISTS.impossible.is_empty() && !LISTS.gaps.is_empty());
    }

    /// A checks file of a fake place holding `text`.
    fn one(text: &str) -> Result<Lists> {
        load(&[("areas/fake-hill/checks.toml", text)])
    }

    #[test]
    fn a_check_marked_twice_both_ways_or_without_a_why_is_refused() {
        let impossible = "[[check]]\nhash = 1\nname = \"Fake\"\nimpossible = \"x\"\n";
        let gap = "[[check]]\nhash = 1\nname = \"Fake\"\ngap = \"x\"\n";
        let got = one(&format!("{impossible}{gap}")).err().unwrap();
        assert!(
            format!("{got:#}")
                .contains("at areas/fake-hill/checks.toml:1 and areas/fake-hill/checks.toml:5"),
            "{got:#}"
        );
        assert!(one(&impossible.repeat(2)).is_err());
        assert!(one("[[check]]\nhash = 1\nimpossible = \" \"\n").is_err());
        let lists = one(&format!("{impossible}[[check]]\nhash = 2\ngap = \"y\"\n")).unwrap();
        assert_eq!((lists.impossible.len(), lists.gaps.len()), (1, 1));
        // A derived file holds no marks.
        assert!(
            (load(&[("areas/fake-hill/checks.derived.toml", impossible)])
                .unwrap()
                .impossible)
                .is_empty()
        );
    }

    #[test]
    fn marks_say_which_way_why_and_where() {
        let text = "[[check]]\nhash = 1\nimpossible = \"x\"\n\n[[check]]\nhash = 2\ngap = \"y\"\n";
        let marks = marks(&[("areas/fake-hill/checks.toml", text)]).unwrap();
        let one = &marks[&1];
        assert!(one.impossible);
        assert_eq!(one.why, "x");
        assert_eq!(one.origin.to_string(), "areas/fake-hill/checks.toml:1");
        assert!(!marks[&2].impossible);
        assert_eq!(marks[&2].origin.line, 5);
    }
}
