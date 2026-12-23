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
//! it. Only the test reads it, and such checks stay shuffled. The test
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

use crate::rules::data::{Lines, Origin};
use crate::rules::rooms::tree::AREAS;
#[cfg(test)]
use crate::settings::{Beans, Frogs, Setting};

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
    LazyLock::new(|| load(crate::rules::data::BUILT_IN).expect("the impossible checks and gaps"));

/// Each `impossible` and `gap` of the checks files of yours under
/// `areas/` in `tree`. A check marked twice, both ways or without a why
/// is refused.
fn load(tree: &[(&str, &str)]) -> Result<Lists> {
    let mut lists = Lists {
        impossible: vec![],
        gaps: vec![],
    };
    let mut seen: BTreeMap<u64, Origin> = BTreeMap::new();
    let files = (tree.iter()).filter(|(p, _)| p.starts_with(AREAS) && p.ends_with("/checks.toml"));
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
#[cfg(test)]
pub(crate) fn every_kind() -> crate::settings::Settings {
    const KINDS: &[Setting] = &[
        Setting::BossHearts,
        Setting::ButterflyFairies,
        Setting::Fairies,
        Setting::Chests,
        Setting::Cows,
        Setting::Crates,
        Setting::DaySkulltulas,
        Setting::Fishsanity,
        Setting::Freestanding,
        Setting::GoldSkulltulas,
        Setting::Grass,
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
        Setting::Scrubs,
        Setting::Shopsanity,
        Setting::Signs,
        Setting::Songs,
        Setting::TradeChain,
    ];
    let mut settings: crate::settings::Settings =
        (KINDS.iter()).map(|&id| (id, true.into())).collect();
    settings.set(Setting::Beans, Beans::Shuffled);
    settings.set(Setting::Frogs, Frogs::All);
    settings
}

/// Whether the check `hash` is listed as impossible.
pub fn listed(hash: u64) -> bool {
    LISTS.impossible.iter().any(|e| e.hash == hash)
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeSet, HashSet};

    use oot_api::Check;
    use ounce_romfs::Romfs;

    use super::*;
    use crate::checks::ItemCheck;
    use crate::fill;
    use crate::game::dev_dump;
    use crate::logic::{World, held};
    use crate::rules::{Book, Ctx};
    use crate::settings::NewGame;
    use crate::shuffle::{Fixed, deal};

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

    /// The checks a seed with every kind on deals, the free ones among
    /// them, and those logic holding every item reaches, with the toggles
    /// `on` too.
    fn reached(romfs: &Romfs, on: &[Setting]) -> (Vec<ItemCheck>, Vec<u64>, HashSet<u64>) {
        let mut settings = every_kind();
        settings.extend(on.iter().map(|&t| (t, true.into())));
        let settings = crate::settings::favorites::randomizer_and(settings);
        let new_game = NewGame::from_settings(&settings).unwrap();
        let checks = crate::roster::dealt(romfs, &new_game).unwrap();
        let book = Book::load().unwrap();
        let world = World::build(romfs, &book, &Ctx::unrolled(&new_game), &checks).unwrap();
        let fixed = Fixed::new();
        let deal = deal(&checks, &fixed, &new_game).unwrap();
        let start = held::start(&new_game);
        let provable = fill::provable(&world, &checks, &deal, &start);
        let free = deal.free.iter().map(|c| c.hash).collect();
        (checks, free, provable)
    }

    /// The Crater's red boulders are listed for a child without the
    /// Hammer: Both Ages' Megaton Hammer brings them back.
    #[test]
    fn the_hammer_toggle_brings_the_craters_red_boulders_back() {
        let Some(romfs) = dev_dump() else { return };
        let boulders = [
            Check::DMCNearFireTempleRedBoulder1,
            Check::DMCNearFireTempleRedBoulder3,
            Check::DMCNearFireTempleRedBoulder2,
            Check::DMCNearDekuScrubRedBoulder3,
        ]
        .map(|p| p.hash());
        assert!(boulders.iter().all(|&h| listed(h)));
        let (_, _, provable) = reached(&romfs, &[Setting::BothAgesHammer]);
        let back: Vec<u64> = boulders
            .into_iter()
            .filter(|h| provable.contains(h))
            .collect();
        assert_eq!(back, boulders);
    }

    /// The Crater's child pots by the Goron City door are listed: with
    /// Darunia's chamber shut, a child floats to them in the Hover Boots or
    /// hookshots over from the Bolero pad, and either Both Ages toggle
    /// brings them back.
    #[test]
    fn the_hover_boots_or_hookshot_toggle_brings_the_craters_child_pots_back() {
        let Some(romfs) = dev_dump() else { return };
        let pots = [Check::DMCNearGCChildPot1, Check::DMCNearGCChildPot2].map(|p| p.hash());
        assert!(pots.iter().all(|&h| listed(h)));
        for toggle in [Setting::BothAgesHoverBoots, Setting::BothAgesHookshot] {
            let (_, _, provable) = reached(&romfs, &[toggle]);
            let back: Vec<u64> = pots.into_iter().filter(|h| provable.contains(h)).collect();
            assert_eq!(back, pots, "{toggle}");
        }
    }

    /// The silver rocks only the child's Goron City and Zora's Fountain
    /// have, and the pots under one, are listed: the Silver Gauntlets'
    /// toggle or the Golden's brings each back.
    #[test]
    fn either_gauntlets_toggle_brings_the_childs_silver_rocks_back() {
        let Some(romfs) = dev_dump() else { return };
        let rocks: Vec<u64> = (LISTS.impossible.iter())
            .filter(|e| e.why.contains("Silver or Golden Gauntlets on"))
            .map(|e| e.hash)
            .collect();
        assert_eq!(rocks.len(), 23);
        for toggle in [
            Setting::BothAgesSilverGauntlets,
            Setting::BothAgesGoldenGauntlets,
        ] {
            let (_, _, provable) = reached(&romfs, &[toggle]);
            let back: Vec<u64> = (rocks.iter().copied())
                .filter(|h| provable.contains(h))
                .collect();
            assert_eq!(back, rocks, "{toggle}");
        }
    }

    #[test]
    fn the_list_is_every_check_logic_reaches_no_copy_of() {
        let Some(romfs) = dev_dump() else { return };
        let (checks, free, provable) = reached(&romfs, &[]);
        let name = |h: u64| {
            let c = checks.iter().find(|c| c.hash == h);
            let named = Book::name(h).map(str::to_owned);
            let what = c.map(|c| format!("{} {}", c.area, c.holder));
            format!("{} ({h})", named.or(what).unwrap_or_default())
        };
        let gaps = &LISTS.gaps;
        let gap = |h: u64| gaps.iter().any(|g| g.hash == h);
        let unreached: BTreeSet<String> = (free.iter().copied())
            .filter(|&h| !provable.contains(&h) && !listed(h) && !gap(h))
            .map(name)
            .collect();
        let closed: BTreeSet<String> = (gaps.iter())
            .filter(|g| provable.contains(&g.hash))
            .map(|g| name(g.hash))
            .collect();
        let reached: BTreeSet<String> = (LISTS.impossible.iter())
            .filter(|e| provable.contains(&e.hash))
            .map(|e| name(e.hash))
            .collect();
        assert!(
            unreached.is_empty(),
            "logic reaches no copy of these, in neither list: a new gap to fix, or a check to list after review:\n{}",
            unreached.into_iter().collect::<Vec<_>>().join("\n")
        );
        assert!(
            reached.is_empty(),
            "listed, but logic reaches them:\n{}",
            reached.into_iter().collect::<Vec<_>>().join("\n")
        );
        assert!(
            closed.is_empty(),
            "listed gaps logic now reaches: take their `gap` out:\n{}",
            closed.into_iter().collect::<Vec<_>>().join("\n")
        );
    }
}
