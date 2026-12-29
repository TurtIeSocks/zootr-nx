//! What a seed writes for scrubs outside the flow: the placement fields that
//! point each spot at its entry, and the seller lines the sales show.

use std::collections::{BTreeSet, HashMap};

use anyhow::Result;
use ounce_formats::Byml;
use ounce_formats::vec3::flat;

use super::edits::{edits, plain};
use super::{ACTOR, ATTACKED, HEART, ITEM, LIKE, NEUTRAL, PRICED, SOLD_OUT, TALK, TEXT};
use super::{Branch, Scrub};
use crate::checks::{self, Dropped, GYAML, TRANSLATE};
use crate::gifts::levels;
use crate::known::{ItemName, actor};
use crate::rsdb::Events;
use crate::settings::Scrubs;
use crate::text::Lines;

/// The entry point `s` runs when talked to, while it sells `item`, and the
/// event of the same name that runs it.
pub(super) fn sells(s: &Scrub, item: &ItemName) -> String {
    format!("{ACTOR}_Sells_{}_{item}", s.hash())
}

/// The edited spots whose talk is their own entry: all but the riddle one,
/// which keeps its vanilla sold flag.
fn own(
    drops: &HashMap<u64, Dropped>,
    which: Scrubs,
) -> impl Iterator<Item = (&'static Scrub, &ItemName)> {
    edits(drops, which).filter(|(s, _)| s.branch != Branch::Secret)
}

/// The Bools the spots' entries set once Link buys, one per spot.
pub fn flags(drops: &HashMap<u64, Dropped>, which: Scrubs) -> Vec<String> {
    own(drops, which).map(|(s, _)| s.flag()).collect()
}

/// Each placement of a spot with its Bool, so a sold spot is gone in
/// every copy, as a vanilla sold scrub is.
pub fn gone(drops: &HashMap<u64, Dropped>, which: Scrubs) -> Vec<(u64, String)> {
    own(drops, which)
        .flat_map(|(s, _)| s.hashes().map(move |h| (h, s.flag())))
        .collect()
}

/// Whether a scrub at `p` and a leaf, or another scrub, at `q` share a spot.
pub fn together(p: [f32; 3], q: [f32; 3]) -> bool {
    flat(p, q) < 0.5 && (p[1] - q[1]).abs() < 0.5
}

/// Each leaf in `root` a placement in `gone` stands in, with that
/// placement's Bool: a vanilla sold scrub takes its leaf with it.
pub fn leaves(root: &Byml, gone: &[(u64, String)]) -> Result<Vec<(u64, String)>> {
    let all = checks::actors(root)?;
    let at = |a: &Byml, gyaml: &str| {
        let is = checks::str_field(a, GYAML) == Some(gyaml);
        is.then(|| checks::vec3(a, TRANSLATE)).flatten()
    };
    let scrubs: Vec<_> = all
        .iter()
        .filter_map(|a| {
            let (_, flag) = gone.iter().find(|g| Some(g.0) == checks::hash_of(a))?;
            Some((at(a, actor::ENEMY_SCRUB_BUSINESS)?, flag))
        })
        .collect();
    Ok(all
        .iter()
        .filter_map(|a| {
            let p = at(a, actor::ENEMY_SCRUB_BUSINESS_LEAF)?;
            let (_, flag) = scrubs.iter().find(|(q, _)| together(p, *q))?;
            Some((checks::hash_of(a)?, (*flag).clone()))
        })
        .collect())
}

/// The label of the line selling `item`.
fn line(item: &str) -> String {
    format!("{ACTOR}_Check_{item}")
}

/// The `SellerMessageId` of a sale of `item`.
pub(super) fn seller(item: &str) -> String {
    format!("{}:{}", *TEXT, line(item))
}

/// The seller lines the edited scrubs need, one per item and per step a
/// sale of it can give by what Link owns.
pub fn lines<'a>(
    drops: &'a HashMap<u64, Dropped>,
    which: Scrubs,
    seed: crate::progressive::Lines,
) -> Lines<'a> {
    let mut new = Vec::new();
    let mut add = |item: &'a ItemName| {
        if new.iter().all(|&(_, i)| i != item) {
            new.push((line(item), item));
        }
    };
    for (_, item) in edits(drops, which) {
        add(item);
        for step in levels::steps(item, seed) {
            add(step);
        }
    }
    Lines {
        file: &TEXT,
        like: (PRICED, HEART),
        fallback: NEUTRAL,
        new,
    }
}

/// The label of vanilla line `like` naming `item` instead.
pub(super) fn naming(like: &str, item: &ItemName) -> String {
    format!("{like}_{item}")
}

/// The riddle scrub's sold-out lines, naming what it was dealt instead of
/// the heart piece.
pub fn sold_out(drops: &HashMap<u64, Dropped>, which: Scrubs) -> Vec<Lines<'_>> {
    let riddle =
        edits(drops, which).filter(|(s, item)| s.branch == Branch::Secret && *item != HEART);
    riddle
        .flat_map(|(_, item)| {
            SOLD_OUT.iter().map(move |like| Lines {
                file: &TEXT,
                like: (like, HEART),
                fallback: like,
                new: vec![(naming(like, item), item)],
            })
        })
        .collect()
}

/// Placement fields, as `HASH.PATH=VALUE`: each edited scrub's item, and
/// the entry a repeat spot or a plain sale runs.
///
/// A plain sale leaves the placement's own item alone, since the talk reads
/// it before anything else and the game doesn't know these items as stock.
pub fn fields(drops: &HashMap<u64, Dropped>, which: Scrubs) -> Vec<String> {
    let mut out = Vec::new();
    for (s, item) in own(drops, which) {
        let entry = sells(s, item);
        let stock = if plain(item) { s.item } else { item };
        for h in s.hashes() {
            out.push(format!("{h}.Dynamic.{ITEM}={stock}"));
            out.push(format!("{h}.Dynamic.{TALK}={entry}"));
            if s.attacked {
                out.push(format!("{h}.Dynamic.{ATTACKED}={entry}"));
            }
        }
    }
    out
}

/// Event rows for every talk the edited scrubs run, without which the game
/// starts nothing when one is talked to.
pub fn events(drops: &HashMap<u64, Dropped>, which: Scrubs, events: &mut Events) -> Result<()> {
    let talks: BTreeSet<String> = own(drops, which).map(|(s, i)| sells(s, i)).collect();
    talks.iter().try_for_each(|t| events.copy(t, LIKE))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::known::{area, item};
    use crate::scrubs::SCRUBS;
    use crate::text::fixture::{fell_back, in_each_language, in_english, split};

    /// The hammer sold by the scrub at `at` in [`SCRUBS`].
    fn hammer_at(at: usize) -> HashMap<u64, Dropped> {
        HashMap::from([(SCRUBS[at].hash(), Dropped::from(item::HAMMER))])
    }

    /// In every language `lines`' line naming the hammer keeps its vanilla
    /// line's tags, or is its fallback. In English it reads as the vanilla
    /// line with the Piece of Heart swapped out.
    fn names_the_hammer(lines: &Lines) {
        let romfs = dev_dump().unwrap();
        let (label, _) = lines.new.iter().find(|(_, i)| *i == item::HAMMER).unwrap();
        let languages = in_each_language(&romfs, lines);
        assert_eq!(languages.len(), 16);
        for (rel, msbt) in &languages {
            let line = |label: &str| msbt.get(label).unwrap().unwrap();
            let (new, like) = (line(label), line(lines.like.0));
            let ((new_text, new_tags), (old_text, old_tags)) = (split(&new), split(&like));
            assert!(new == line(lines.fallback) || new_tags == old_tags, "{rel}");
            if rel.contains("USen") {
                assert!(old_text.contains("Piece of Heart"));
                let named = old_text.replace("Piece of Heart", "Megaton Hammer");
                assert_eq!(new_text, named);
                assert!(!new_tags.is_empty() && new_tags == old_tags);
            }
        }
    }

    #[test]
    fn a_sale_names_the_hammer_in_every_language() {
        if dev_dump().is_none() {
            return;
        }
        names_the_hammer(&lines(&hammer_at(0), Scrubs::All, Default::default()));
    }

    #[test]
    fn only_a_language_without_item_names_falls_back() {
        let Some(romfs) = dev_dump() else { return };
        let drops = hammer_at(0);
        let lines = lines(&drops, Scrubs::All, Default::default());
        // Polish item names are empty in this file.
        let polish = lines.new.iter().map(|(l, _)| format!("EUpl {l}"));
        assert_eq!(fell_back(&romfs, &lines), polish.collect::<Vec<_>>());
    }

    #[test]
    fn the_riddle_scrub_says_a_fairy_bought_what_it_was_dealt() {
        if dev_dump().is_none() {
            return;
        }
        let is_riddle = |s: &Scrub| s.area == area::HYRULE_FIELD && s.name == "heart piece";
        let drops = hammer_at(SCRUBS.iter().position(is_riddle).unwrap());
        let lines = sold_out(&drops, Scrubs::All);
        assert_eq!(lines.len(), 3);
        lines.iter().for_each(names_the_hammer);
    }

    #[test]
    fn a_key_copy_is_sold_by_its_dungeons_name() {
        use crate::keys::{self, KeyModes};
        let Some(romfs) = dev_dump() else { return };
        let copy = keys::boss_copy(crate::dungeon::Dungeon::ForestTemple);
        let drops = HashMap::from([(SCRUBS[0].hash(), Dropped::from(copy))]);
        let lines = lines(&drops, Scrubs::All, Default::default());
        let modes = KeyModes::fixed(crate::settings::DungeonKeys::Anywhere);
        let copies = [crate::key_tints::captions(&modes, true.into(), false)];
        let said = in_english(&romfs, &copies, std::slice::from_ref(&lines), lines.file);
        // The copy's own name, not the line naming no item.
        let text = said(&line(copy.get()));
        assert!(text.contains("Forest Temple"), "{text}");
    }

    #[test]
    fn a_silver_rupee_is_sold_by_its_puzzle_s_name() {
        use crate::settings::{NewGame, SilverModes, SilverRupees};
        use crate::silver::{english_name, rupee};
        let Some(romfs) = dev_dump() else { return };
        let copy = rupee(2);
        let drops = HashMap::from([(SCRUBS[0].hash(), Dropped::from(copy))]);
        let lines = lines(&drops, Scrubs::All, Default::default());
        let modes = SilverModes::of(&NewGame {
            silver_rupees: SilverRupees::Shuffled,
            ..NewGame::default()
        });
        let copies = [crate::silver_items::captions(&modes).unwrap()];
        let said = in_english(&romfs, &copies, std::slice::from_ref(&lines), lines.file);
        let text = said(&line(copy.get())).replace('\n', " ");
        assert!(text.contains(&english_name(&copy).unwrap()), "{text}");
    }
}
