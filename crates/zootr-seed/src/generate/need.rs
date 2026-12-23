//! What a check needs, in the rule files' words and the check panel's.

use std::collections::BTreeSet;
use std::sync::Arc;

use anyhow::Result;
use ounce_formats::par_map;
use ounce_romfs::Romfs;

use super::{Rolled, Spot};
use crate::logic::World;
use crate::rules::{self, Book, Need};
use crate::world::Era;

/// Each of `spots` given its rule, as [`need`] finds it, and whether only
/// the child reaches it: what the check cards read. `book` is the one
/// `world` was built from.
pub(super) fn worded(
    romfs: &Romfs,
    world: &World,
    new_game: &Rolled,
    spots: &mut [Spot],
    book: &Arc<Book>,
) -> Result<()> {
    let words = rules::Words::new(romfs, book.clone(), new_game.ctx())?;
    // Each spot's rule is found and worded alone, so on every core.
    let needs = par_map(spots, |s| need(world, &words, s.hash));
    for (s, need) in spots.iter_mut().zip(needs) {
        (s.need, s.need_items, s.need_words) = need;
        s.child = world.only_child(s.hash);
    }
    Ok(())
}

/// A check's rule in the rule files' words, the items it names, and the
/// rule as the check panel says it.
type Text = (String, Vec<String>, String);

/// The rule at a check's locations, each settled at its place's age and
/// joined with "or", and the items it names. A location whose need never
/// holds there (a copy at the wrong water level) is left out while
/// another's can. In a place with water levels, a rule that isn't the
/// same at every level says the levels it holds at.
pub(super) fn need(world: &World, words: &crate::rules::Words, hash: u64) -> Text {
    let mut needs: Vec<(&Need, Era, Option<&str>)> = (world.locations.iter())
        .filter(|l| l.hash == hash)
        .map(|l| {
            let (node, era) = &world.places[l.place];
            (&l.need, *era, words.water(node).map(|(level, _)| level))
        })
        .collect();
    if needs.iter().any(|(n, era, _)| n.ever(*era)) {
        needs.retain(|(n, era, _)| n.ever(*era));
    }
    let text = |needs: &[(&Need, Era, Option<&str>)]| {
        let settled: Vec<Need> = needs.iter().map(|(n, era, _)| n.in_era(*era)).collect();
        let (text, items) = rules::texts(&settled.iter().collect::<Vec<_>>());
        let said: Vec<(&Need, Era)> = needs.iter().map(|&(n, era, _)| (n, era)).collect();
        (text, items, words.texts_for(hash, &said).0)
    };
    let levels = (world.locations.iter().filter(|l| l.hash == hash))
        .find_map(|l| words.water(&world.places[l.place].0))
        .map_or(&[][..], |(_, levels)| levels);
    // Each level's text, levels with the same text together.
    let mut by_text: Vec<(Text, Vec<&str>)> = Vec::new();
    for level in levels.iter().map(String::as_str) {
        let at: Vec<_> = needs
            .iter()
            .copied()
            .filter(|n| n.2 == Some(level))
            .collect();
        if at.is_empty() {
            continue;
        }
        let said = text(&at);
        match by_text.iter_mut().find(|(t, _)| *t == said) {
            Some((_, levels)) => levels.push(level),
            None => by_text.push((said, vec![level])),
        }
    }
    if by_text.is_empty() || (by_text.len() == 1 && by_text[0].1.len() == levels.len()) {
        return text(&needs);
    }
    let wrap = |t: &str| match t.contains(" or ") {
        true => format!("({t})"),
        false => t.to_owned(),
    };
    let (mut raw, mut items, mut said) = (vec![], BTreeSet::new(), vec![]);
    for ((text, its, words), levels) in &by_text {
        let water = levels.iter().map(|l| format!("{}{l}", rules::rooms::WATER));
        let water = water.collect::<Vec<_>>().join(" or ");
        let water = match levels.len() > 1 {
            true => format!("({water})"),
            false => water,
        };
        raw.push(match text.as_str() {
            "always" => water,
            t => format!("{} and {water}", wrap(t)),
        });
        items.extend(its.iter().cloned());
        let at = levels.iter().map(|l| rules::water_word(l));
        let at = at.collect::<Vec<_>>().join(" or ");
        said.push(match words.as_str() {
            "nothing" => at,
            w => format!("{w}, with {at}"),
        });
    }
    let raw = match raw.len() > 1 {
        true => raw.iter().map(|r| format!("({r})")).collect::<Vec<_>>(),
        false => raw,
    };
    (
        raw.join(" or "),
        items.into_iter().collect(),
        said.join("; or "),
    )
}

#[cfg(test)]
mod tests {
    use oot_api::Check;

    use super::*;
    use crate::entrances::Spawns;
    use crate::generate::Extras;
    use crate::generate::seed::{known_game, world_of};
    use crate::settings::Settings;

    /// The Water Temple's chests say the water levels their rules hold
    /// at, where those differ by level: the one behind the basement gate
    /// holds at the low and the middle water, never at the high.
    #[test]
    fn a_check_held_at_some_water_levels_says_them() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let settings = crate::settings::favorites::randomizer_and(Settings::new());
        let extras = Extras::default();
        let spawns = Spawns::default();
        let new_game = known_game(&romfs, 1, &settings, &extras, &[], &spawns).unwrap();
        let (world, words) = world_of(&romfs, &new_game).unwrap();
        let (text, items, said) = need(
            &world,
            &words,
            Check::WaterTempleB1CentralPillarChest.hash(),
        );
        assert!(text.ends_with(" and (water:low or water:middle)"), "{text}");
        assert!(items.iter().any(|i| i.contains("Hookshot")), "{items:?}");
        assert!(
            said.ends_with(", with the water at low or the water at middle"),
            "{said}"
        );
        // The Dragon Chest at the low water alone.
        let (text, _, said) = need(&world, &words, Check::WaterTemple1FDragonChest.hash());
        assert!(text.ends_with(" and water:low"), "{text}");
        assert!(said.ends_with(", with the water at low"), "{said}");
        // The Compass Chest takes the Iron Boots but at the low water.
        let (text, _, said) = need(&world, &words, Check::WaterTemple1FCompassChest.hash());
        assert!(text.contains(" and water:low) or ("), "{text}");
        assert!(
            text.ends_with(" and (water:middle or water:high))"),
            "{text}"
        );
        assert_eq!(said.matches(", with the water at").count(), 2, "{said}");
        // The Deku Tree's 2F Map Chest, outside the temple, names no water.
        let (text, _, said) = need(&world, &words, Check::DekuTree2FMapChest.hash());
        assert!(
            !text.contains("water") && !said.contains("water"),
            "{text} / {said}"
        );
        // A room's copy names its level, the start level's too.
        let temple = crate::known::map::WATER_TEMPLE.get();
        let low = words.place(&format!("{temple}#17~low"));
        assert!(low.ends_with(" (the water at low)"), "{low}");
        let high = words.place(&format!("{temple}#17"));
        assert_eq!(high.replace("high", "low"), low);
    }
}
