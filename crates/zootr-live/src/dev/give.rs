//! Giving items: what one give does, the game's grants and the stock
//! written after them, and the dungeon key counter a key adds to.

use std::fmt;

use anyhow::{Context, Result, ensure};
use serde::Serialize;

use crate::gamedata::GameData;
use crate::{inventory, keys, starting};

/// One thing giving an item does.
#[derive(Debug, PartialEq)]
pub(super) enum Grant {
    /// The game's grant of an actor, equipped or not.
    Game(String, bool),
    /// The stock written over the count the grant left, for more than one.
    Stock(u32, i32),
}

/// What giving one item does: its grants, and whether each gives the
/// level Link needs next, as a chest's progressive item does.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Gift {
    pub grants: Vec<Grant>,
    pub level: bool,
}

/// How giving `count` of `word` runs, by any name `find` of kind item lists.
pub(super) fn gift(gd: &GameData, word: &str, count: i32) -> Result<Gift> {
    let actor = match starting::given(word) {
        starting::Given::Line(line) => {
            ensure!(count >= 1, "a count is 1 or more");
            let grants = (0..count).flat_map(|_| grants(line.top())).collect();
            return Ok(Gift {
                grants,
                level: true,
            });
        }
        starting::Given::Instead(miss) => {
            let (item, instead) = (word.into(), Some(miss.instead));
            let closest = Vec::new();
            return Err(Ungiven {
                item,
                closest,
                instead,
            }
            .into());
        }
        starting::Given::Pouch(actor) => starting::chest_item(actor).get(),
        starting::Given::Actor(actor) => actor,
    };
    Ok(Gift {
        grants: plan_give(gd, actor, count)?,
        level: false,
    })
}

/// A give of what isn't an item Link can be given, with the names
/// nearest it, or what to pass instead.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Ungiven {
    pub item: String,
    pub closest: Vec<String>,
    pub instead: Option<&'static str>,
}

impl fmt::Display for Ungiven {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let item = &self.item;
        if let Some(instead) = self.instead {
            return write!(
                f,
                "{}",
                starting::NotAnItem {
                    word: item,
                    instead
                }
            );
        }
        write!(
            f,
            "{item} isn't an item Link can be given. `zootr items` lists them"
        )?;
        match self.closest.as_slice() {
            [] => Ok(()),
            closest => write!(f, ". Nearest: {}", closest.join(", ")),
        }
    }
}

impl std::error::Error for Ungiven {}

/// What giving `count` of `actor` does, in order: the game's grant of it and
/// of what comes with it, then its stock if there's more than one. A grant
/// adds one, so the stock is set after it.
pub(super) fn plan_give(gd: &GameData, actor: &str, count: i32) -> Result<Vec<Grant>> {
    ensure!(count >= 1, "a count is 1 or more");
    let stock = inventory::stock(gd, actor)?;
    // Swords and shields have neither, and the starting inventory's items
    // are known to grant.
    let item = stock.is_some()
        || inventory::has_flag(gd, actor)
        || starting::WORDS
            .iter()
            .any(|(_, a)| starting::chest_item(a).get() == actor);
    if !item {
        let items = crate::find::listed(gd);
        let closest = crate::find::ranked(actor, items.iter().map(String::as_str));
        let closest = closest.into_iter().filter(|&n| n != actor);
        return Err(Ungiven {
            item: actor.into(),
            closest: closest.take(CLOSEST).map(str::to_owned).collect(),
            instead: None,
        }
        .into());
    }
    let mut jobs = grants(actor);
    if count > 1 {
        let stock =
            stock.with_context(|| format!("{actor} has no count, only one can be given"))?;
        jobs.push(Grant::Stock(stock, count));
    }
    Ok(jobs)
}

/// The save's record of a dungeon key: a boss key's Bool or the small key
/// counter, by its GameData name.
#[derive(Debug, PartialEq)]
pub(super) enum KeyCounter {
    Boss(String),
    Small(String),
}

/// What a given `actor` should add to in `map`: a dungeon key, given in
/// the dungeon it opens. The dev branch's grant puts the key in the pouch
/// but credits no dungeon, so Ganon's Castle's boss door stayed shut after
/// a `give` (2026-11-30). A key given outside a dungeon has nothing to add
/// to, like one from a chest there.
pub(super) fn key_counter(map: &str, actor: &str) -> Option<KeyCounter> {
    let n = keys::dungeon_in(map)?;
    let name = keys::dungeon(n).name;
    if actor == keys::BOSS.get() && keys::has_boss(n) {
        Some(KeyCounter::Boss(keys::boss_flag(name)))
    } else if actor == keys::SMALL.get() {
        Some(KeyCounter::Small(keys::small_flag(name)))
    } else {
        None
    }
}

/// The game's grants of `actor` and of what comes with it.
pub(super) fn grants(actor: &str) -> Vec<Grant> {
    (starting::granted(actor, 1).into_iter())
        .map(|g| Grant::Game(g.actor, g.equip))
        .collect()
}

/// How many of the names nearest a bad item a refusal offers.
const CLOSEST: usize = 5;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::{flag, flow, item};

    #[test]
    fn a_key_given_in_its_dungeon_is_counted_there() {
        needs_names!();
        let (boss, small) = (keys::BOSS.get(), keys::SMALL.get());
        let ganon = flag::INSIDE_GANON_CASTLE.get();
        assert_eq!(
            key_counter(ganon, boss),
            Some(KeyCounter::Boss(keys::boss_flag(flag::INSIDE_GANON_CASTLE)))
        );
        assert_eq!(
            key_counter(ganon, small),
            Some(KeyCounter::Small(keys::small_flag(
                flag::INSIDE_GANON_CASTLE
            )))
        );
        // Bottom of the Well has no boss door, the field no counter, and
        // anything else isn't a key.
        assert_eq!(key_counter(flow::BOTTOM_OF_THE_WELL.get(), boss), None);
        assert_eq!(key_counter("FakeField_Adult", small), None);
        assert_eq!(key_counter(ganon, item::HOOKSHOT.get()), None);
    }

    fn gd() -> Option<GameData> {
        let romfs = crate::game::dev_dump()?;
        Some(GameData::load(&romfs).unwrap())
    }

    fn game(actor: &str, equip: bool) -> Grant {
        Grant::Game(actor.into(), equip)
    }

    #[test]
    fn giving_one_is_the_games_grant_and_giving_more_tops_up_the_stock() {
        let Some(gd) = gd() else { return };
        let stock = inventory::stock(&gd, item::BOOMERANG).unwrap().unwrap();
        assert_eq!(
            plan_give(&gd, item::BOOMERANG, 1).unwrap(),
            [game(item::BOOMERANG, false)]
        );
        assert_eq!(
            plan_give(&gd, item::BOOMERANG, 5).unwrap(),
            [game(item::BOOMERANG, false), Grant::Stock(stock, 5)]
        );
        assert!(plan_give(&gd, item::BOOMERANG, 0).is_err());
    }

    #[test]
    fn a_song_is_granted_rather_than_refused() {
        let Some(gd) = gd() else { return };
        assert_eq!(
            plan_give(&gd, item::MELODY_SUN_SONG, 1).unwrap(),
            [game(item::MELODY_SUN_SONG, false)]
        );
        let err = plan_give(&gd, item::MELODY_SUN_SONG, 2).unwrap_err();
        assert!(err.to_string().contains("no count"), "{err}");
        let err = plan_give(&gd, "Item_A", 1).unwrap_err();
        assert!(err.to_string().contains("isn't an item"), "{err}");
    }

    #[test]
    fn a_start_word_gives_the_item_it_stands_for_and_a_line_its_next_level() {
        let gd = inventory::givable(GameData::default(), &[]);
        let (_, bombs) = starting::WORDS.iter().find(|(w, _)| *w == "bombs").unwrap();
        let given = gift(&gd, "bombs", 1).unwrap();
        assert!(!given.level && !given.grants.is_empty(), "{given:?}");
        assert_eq!(given.grants, grants(starting::chest_item(bombs).get()));
        let line = &crate::progressive::NAMED[0];
        for name in [line.word(), line.id()] {
            let given = gift(&gd, &name, 1).unwrap();
            assert_eq!((given.grants, given.level), (grants(line.top()), true));
        }
    }

    #[test]
    fn a_listed_word_no_give_grants_says_what_to_pass_and_is_never_its_own_closest() {
        let gd = inventory::givable(GameData::default(), &[]);
        let listed = crate::find::listed(&gd);
        for word in ["rupees", "heart-containers", "none", "arsenal"] {
            assert!(listed.iter().any(|l| l == word), "find lists {word}");
            let err = gift(&gd, word, 1).unwrap_err();
            let ungiven = err.downcast_ref::<Ungiven>().unwrap();
            assert!(
                ungiven.instead.is_some() && ungiven.closest.is_empty(),
                "{err}"
            );
            assert!(!err.to_string().contains("isn't an item"), "{err}");
        }
        let err = plan_give(&gd, "bomb-bag", 1).unwrap_err();
        let ungiven = err.downcast_ref::<Ungiven>().unwrap();
        assert!(!ungiven.closest.contains(&"bomb-bag".to_owned()), "{err}");
        assert!(!ungiven.closest.is_empty(), "{err}");
    }

    #[test]
    fn gear_is_equipped_and_a_companion_comes_with_its_item() {
        let Some(gd) = gd() else { return };
        assert_eq!(
            plan_give(&gd, item::SWORD_KOKIRI, 1).unwrap(),
            [game(item::SWORD_KOKIRI, true)]
        );
        assert_eq!(
            plan_give(&gd, item::RANGE_SLING_SHOT, 1).unwrap(),
            [
                game(item::RANGE_SLING_SHOT, false),
                game(item::BULLET_BAG_SMALL, false)
            ]
        );
    }
}
