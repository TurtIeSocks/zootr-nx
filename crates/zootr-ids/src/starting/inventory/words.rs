//! The words `--start` and a saved start inventory name items by, one per
//! grid actor, and the upgrade an old start's words get before a dump is
//! open.

use anyhow::{Context, Result, bail, ensure};

use super::{
    ARSENAL, BASE_HEARTS, CONTAINERS, HEARTS, MAX_PIECES, NONE, PER_HEART, RUPEE_WORD, Start,
    chest_item,
};
use crate::grid::{self, Section};
use crate::known::ItemName;
use crate::npcs;
use crate::vocab::Item;

/// Grid sections a new game can't start holding: too much of the game
/// reads the stones and medallions as quest progress.
pub const BARRED: [Section; 2] = [Section::Stones, Section::Medallions];

/// `--start`'s `WORD[=N]`: a word it takes, and how many, 1 unless said.
pub fn parse(arg: &str) -> Result<(String, i32)> {
    if arg == NONE {
        return Ok((NONE.into(), 0));
    }
    let (word, n) = match arg.split_once('=') {
        Some((w, n)) => (w, n.parse().with_context(|| format!("{n} isn't a count"))?),
        None => (arg, 1),
    };
    Start::default().add_word(word, n)?;
    Ok((word.to_owned(), n))
}

/// Every word `--start` takes, as its help lists them.
pub fn word_list() -> Vec<String> {
    let items = Item::all_slots().filter(|(_, a)| !barred(a));
    let all = items
        .map(|(item, _)| item.word())
        .chain([HEARTS, RUPEE_WORD, NONE, ARSENAL])
        .map(str::to_owned);
    let lines = crate::progressive::NAMED.iter().map(|l| l.word());
    all.chain(lines).collect()
}

/// What to pass instead of `word`, a start's word for a count or a
/// whole start that no give grants.
pub fn ungiven(word: &str) -> Option<&'static str> {
    match word {
        HEARTS => Some("a heart count, not an item: write Link's life in `defaults`"),
        RUPEE_WORD => Some("a count, not an item: write the rupees in `defaults`"),
        NONE => Some("a start of nothing, not an item: leave it out"),
        ARSENAL => Some("a start's whole kit, not an item: give its items by name"),
        _ => None,
    }
}

/// What a give's word names, by any name `find` of kind item lists.
pub enum Given<'a> {
    /// A progressive line, by its id or word.
    Line(&'static crate::progressive::Line),
    /// A start's word: the pouch actor it stands for.
    Pouch(&'static ItemName),
    /// A word that is no item.
    Instead(NotAnItem<'a>),
    /// Any other name, an actor's as it is.
    Actor(&'a str),
}

/// A give word that is no item, and what to pass instead ([`ungiven`]):
/// the one wording of that refusal.
pub struct NotAnItem<'a> {
    pub word: &'a str,
    pub instead: &'static str,
}

impl std::fmt::Display for NotAnItem<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} is {}", self.word, self.instead)
    }
}

/// What `word` names as a give.
pub fn given(word: &str) -> Given<'_> {
    let line = crate::progressive::by_id(word).or_else(|| crate::progressive::by_word(word));
    if let Some(line) = line {
        return Given::Line(line);
    }
    if let Some(instead) = ungiven(word) {
        return Given::Instead(NotAnItem { word, instead });
    }
    match Item::from_word(word).and_then(Item::slot) {
        Some(actor) => Given::Pouch(actor),
        None => Given::Actor(word),
    }
}

/// A new game's give for each of `words`: the chest items the seed takes, as
/// a start grants them, a line's id levelled by its repeats. Fails on a word
/// that is no item.
pub fn seed_gives(words: &[String]) -> Result<Vec<String>> {
    let actors = (words.iter())
        .map(|word| match given(word) {
            Given::Line(line) => Ok(line.id()),
            Given::Pouch(actor) => Ok(chest_item(actor).get().to_owned()),
            Given::Instead(miss) => bail!("{miss}"),
            Given::Actor(actor) => Ok(actor.to_owned()),
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(crate::progressive::leveled(&actors))
}

/// [`word_list`] as one line.
pub fn words() -> String {
    word_list().join(", ")
}

/// Whether grid actor `a` is a stone or medallion, which no new game
/// starts with.
pub(super) fn barred(a: &ItemName) -> bool {
    grid::section(a).is_some_and(|s| BARRED.contains(&s))
}

/// The item `word` names, for a new game to start with. Fails on a word
/// `--start` doesn't take.
pub fn startable(word: &str) -> Result<Item> {
    let starts = |i: &Item| i.slot().is_some_and(|a| !barred(a));
    Item::from_word(word).filter(starts).with_context(|| {
        let all = words();
        let near = crate::nearest::offer(word, all.split(", "));
        format!("a new game can't start with {word}. `--start` takes {all}{near}")
    })
}

/// The grid actor `word` names, none for a heart or rupee count. Fails on
/// a word `--start` doesn't take.
pub(super) fn actor_of(word: &str) -> Result<Option<&'static ItemName>> {
    match word {
        HEARTS | RUPEE_WORD => Ok(None),
        _ => Ok(startable(word)?.slot()),
    }
}

/// The word for the pouch actor `actor`. Fails on an actor with none.
pub fn item_of(actor: &ItemName) -> Result<Item> {
    Item::from_slot(actor).with_context(|| format!("{actor} has no word"))
}

/// Fails on a count `word` can't start with: heart containers and pieces
/// up to what the game hides, anything else up to any count, none below 0.
pub(super) fn check_count(word: &str, n: i32) -> Result<()> {
    let max = match (word, Item::from_word(word)) {
        (HEARTS, _) => Some(CONTAINERS),
        (_, Some(Item::HeartPieces)) => Some(MAX_PIECES),
        _ => None,
    };
    match max {
        Some(max) => ensure!(
            (0..=max).contains(&n),
            "a new game starts with 0 to {max} {word}, not {n}"
        ),
        None => ensure!(n >= 0, "a new game can't start with {n} {word}"),
    }
    Ok(())
}

/// Brings a saved starting inventory up to date: the stones and
/// medallions it may hold, which no new game starts with now, are dropped.
/// A soul split up since becomes each of those it was split into.
/// A heart count past [`CONTAINERS`] is from when the word counted every
/// heart, and becomes the containers and pieces that make as many.
pub fn upgrade(start: &mut serde_json::Value) {
    let Some(words) = start.as_object_mut() else {
        return;
    };
    words.retain(|w, _| !(Item::from_word(w).and_then(Item::slot)).is_some_and(barred));
    for (old, new) in npcs::split_up() {
        if let Some(n) = words.remove(old) {
            for item in new {
                words.entry(item.word()).or_insert_with(|| n.clone());
            }
        }
    }
    let old = words.get(HEARTS).and_then(serde_json::Value::as_i64);
    if let Some(hearts) = old.filter(|&h| h > i64::from(CONTAINERS)) {
        let past = hearts - i64::from(BASE_HEARTS);
        let containers = past.min(CONTAINERS.into());
        let pieces = (past - containers).saturating_mul(PER_HEART.into());
        let word = Item::HeartPieces.word();
        let held = words.get(word).and_then(serde_json::Value::as_i64);
        let pieces = held.unwrap_or(0).max(pieces).clamp(0, MAX_PIECES.into());
        words.insert(HEARTS.into(), containers.into());
        words.insert(word.into(), pieces.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_grid_actor_has_one_word_and_every_word_one_actor() {
        for h in grid::held() {
            let n = Item::all_slots().filter(|(_, a)| *a == h.actor).count();
            assert_eq!(n, 1, "{:?}", h.actor);
        }
        let grid: Vec<_> = grid::held().into_iter().map(|h| h.actor).collect();
        for (item, a) in Item::all_slots() {
            assert!(grid.contains(&a), "{item}");
        }
    }

    #[test]
    fn every_listed_word_is_one_a_start_takes() {
        needs_names!();
        let listed = word_list();
        assert_eq!(listed.join(", "), words(), "the help lists the same");
        for word in &listed {
            assert!(parse(word).is_ok(), "{word}");
        }
        for word in [NONE, ARSENAL, HEARTS, RUPEE_WORD] {
            assert!(listed.iter().any(|w| w == word), "{word}");
        }
    }

    #[test]
    fn no_new_game_starts_with_a_stone_or_medallion() {
        for item in [
            Item::KokiriEmerald,
            Item::ForestMedallion,
            Item::LightMedallion,
        ] {
            let w = item.word();
            assert!(parse(w).is_err(), "{w}");
            assert!(Start::counted(&[(item, 1)]).check().is_err(), "{w}");
            assert!(!words().split(", ").any(|k| k == w), "{w}");
        }
        let mut old = serde_json::json!({ "goron-ruby": 1, "spirit-medallion": 1, "hookshot": 1 });
        upgrade(&mut old);
        assert_eq!(old, serde_json::json!({ "hookshot": 1 }));
    }

    #[test]
    fn a_soul_split_up_since_is_each_it_was_split_into() {
        for (old, new) in npcs::split_up() {
            let mut start = serde_json::json!({ old: 1, "hookshot": 1 });
            upgrade(&mut start);
            let mut want = serde_json::json!({ "hookshot": 1 });
            for item in new {
                want[item.word()] = 1.into();
            }
            assert_eq!(start, want, "{old}");
        }
    }

    #[test]
    fn an_old_heart_count_becomes_containers_and_pieces() {
        let up = |old: serde_json::Value| {
            let mut v = old;
            upgrade(&mut v);
            v
        };
        let twenty = serde_json::json!({ "heart-containers": 8, "heart-pieces": 36 });
        assert_eq!(up(serde_json::json!({ "heart-containers": 20 })), twenty);
        let twelve = serde_json::json!({ "heart-containers": 8, "heart-pieces": 4 });
        assert_eq!(up(serde_json::json!({ "heart-containers": 12 })), twelve);
        let nine = serde_json::json!({ "heart-containers": 6, "heart-pieces": 0 });
        assert_eq!(up(serde_json::json!({ "heart-containers": 9 })), nine);
        let ten = serde_json::json!({ "heart-containers": 7, "heart-pieces": 0 });
        assert_eq!(up(serde_json::json!({ "heart-containers": 10 })), ten);
        let eleven = serde_json::json!({ "heart-containers": 8, "heart-pieces": 0 });
        assert_eq!(up(serde_json::json!({ "heart-containers": 11 })), eleven);
        let held = serde_json::json!({ "heart-containers": 9, "heart-pieces": 3 });
        assert_eq!(
            up(held),
            serde_json::json!({ "heart-containers": 6, "heart-pieces": 3 })
        );
        let huge = serde_json::json!({ "heart-containers": i64::MAX, "heart-pieces": -5 });
        assert_eq!(up(huge), twenty);
        let now = serde_json::json!({ "heart-containers": 5 });
        assert_eq!(up(now.clone()), now);
    }
}
