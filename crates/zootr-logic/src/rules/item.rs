//! Item words: the game's own names for item actors, and boss defeats and
//! story events, which Link holds like items.

use anyhow::{Context, Result, ensure};

use super::Need;
use crate::known::{ItemName, Name};
use crate::progressive::Lines;
use crate::vocab::{ITEM_PREFIXES, held};

/// Link holding each of `items`, once.
#[cfg(any(test, feature = "fixture"))]
pub fn holding(items: &[crate::vocab::Item]) -> super::Have {
    let mut have = super::Have::default();
    for item in items {
        have.add(item.held().expect("an item the rules know").get());
    }
    have
}

/// The six medallions, in the order the old Six Medallions program read them.
#[cfg(any(test, feature = "fixture"))]
pub const MEDALLIONS: [&ItemName; 6] = {
    use crate::known::item;
    [
        item::MEDAL_FOREST,
        item::MEDAL_FIRE,
        item::MEDAL_WATER,
        item::MEDAL_SPIRIT,
        item::MEDAL_SHADOW,
        item::MEDAL_LIGHT,
    ]
};

/// Whether `word` names an item, a boss defeat or a story event.
pub(crate) fn names(word: &str) -> bool {
    is_item(word) || held(word)
}

fn is_item(word: &str) -> bool {
    ITEM_PREFIXES.iter().any(|p| word.starts_with(p))
}

/// What `word`, which [`names`] one, needs. Only an item's line follows
/// `progressive`.
pub(super) fn word(word: &str, progressive: bool, lines: Lines) -> Result<Need> {
    item(word, progressive && is_item(word), lines)
}

/// An item's name or `name*n`. In an upgrade line, `n` counts levels from
/// the name: with progressive items any of the line's items count, without
/// them it names the level itself.
pub(crate) fn item(word: &str, progressive: bool, lines: Lines) -> Result<Need> {
    let (actor, n) = match word.split_once('*') {
        Some((actor, n)) => (actor, n.parse::<u32>().ok().filter(|&n| n > 0)),
        None => (word, Some(1)),
    };
    let n = n.with_context(|| format!("bad count in `{word}`"))?;
    // A name is its hash, so the actor is hashed once, not once a level.
    let named = ItemName(Name(crate::known::hash(actor)));
    if n == 1 && lines.held_from_start(&named) {
        return Ok(Need::Always);
    }
    let Some((line, at)) = lines.all().find_map(|l| {
        l.iter()
            .position(|&(drop, _)| *drop == named)
            .map(|i| (l, i))
    }) else {
        return Ok(Need::Items {
            actors: vec![actor.into()],
            count: n,
        });
    };
    let level = at + n as usize;
    ensure!(level <= line.len(), "`{word}` is past the end of its line");
    let (levels, count) = match progressive {
        true => (line, level),
        // Owning a higher level does everything a lower one does.
        false => (&line[level - 1..], 1),
    };
    Ok(Need::Items {
        actors: levels.iter().map(|&(drop, _)| drop.to_string()).collect(),
        count: count as u32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::item;
    use crate::rules::Have;
    use crate::world::Era;

    fn have(items: &[&str]) -> Have {
        let mut have = Have::default();
        items.iter().for_each(|i| have.add(i));
        have
    }

    #[test]
    fn line_counts_follow_progressive_items() {
        needs_names!();
        let at = |n: u32, progressive| {
            word(
                &format!("{}*{n}", item::HOOKSHOT),
                progressive,
                Lines::default(),
            )
        };
        let longshot = |progressive| at(2, progressive).unwrap();

        assert!(!longshot(true).met(&have(&[item::HOOKSHOT]), Era::Adult));
        assert!(longshot(true).met(&have(&[item::HOOKSHOT, item::LONGSHOT]), Era::Adult));
        assert!(longshot(true).met(&have(&[item::LONGSHOT, item::LONGSHOT]), Era::Adult));
        assert_eq!(
            longshot(true),
            word(item::LONGSHOT, true, Lines::default()).unwrap()
        );

        assert!(!longshot(false).met(&have(&[item::HOOKSHOT, item::HOOKSHOT]), Era::Adult));
        assert!(longshot(false).met(&have(&[item::LONGSHOT]), Era::Adult));

        assert!(at(3, true).is_err());
        assert!(at(0, true).is_err());
    }

    #[test]
    fn a_boss_defeat_is_held_like_an_item_and_other_words_are_not_items() {
        assert!(names("Beat_FakeBoss"));
        assert!(!names(crate::vocab::BEAT));
        assert!(!names("always"));
    }

    #[test]
    fn every_item_word_is_an_item() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let known: std::collections::BTreeSet<String> = crate::items::scan(&romfs)
            .unwrap()
            .into_iter()
            .map(|i| i.item)
            .chain(crate::known::ours())
            .map(|i| i.to_string())
            .collect();
        let book = crate::rules::Book::load().unwrap();
        let c = super::super::tests::ctx(true, &[]);
        let mut used = std::collections::BTreeSet::new();
        let needs: Vec<Need> = book
            .abilities
            .values()
            .chain(book.checks.values().map(|c| &c.needs))
            .chain(book.exits.iter().map(|e| &e.expr))
            .chain(book.rides.iter().map(|r| &r.expr))
            .chain(book.sources.iter().map(|s| &s.expr))
            .map(|e| book.need(e, &c).unwrap())
            .collect();
        needs.iter().for_each(|n| n.items(&mut used));
        // A key copy is the seed's own item, made as it's dealt.
        let missing: Vec<_> = used
            .iter()
            .filter(|a| !known.contains(**a) && !held(a))
            .filter(|a| !crate::keys::is_shuffled(&ItemName::of(a)))
            .collect();
        assert!(missing.is_empty(), "not items: {missing:?}");
    }
}
