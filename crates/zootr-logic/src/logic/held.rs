//! What Link holds as logic counts it: a new game's start, and that with
//! a pool of items on top.

#[cfg(test)]
use crate::checks::ItemCheck;
use crate::gamedata::got_item;
use crate::keys::KeyModes;
use crate::rules::Have;
use crate::settings::NewGame;

/// What a new game starts with: its starting items, every dungeon key
/// copy its keys settings hold from the start, every map and compass copy
/// its maps setting holds, what presets hand over, and what their edits
/// own or set.
pub fn start(new_game: &NewGame) -> Have {
    let mut have = Have::default();
    new_game.start.owned().iter().for_each(|i| have.add(i));
    KeyModes::of(new_game)
        .started()
        .iter()
        .for_each(|k| have.add(k));
    new_game.give.iter().for_each(|i| have.add(i));
    if new_game.maps.held() {
        crate::keys::maps::copies().for_each(|c| have.add(&c));
    }
    for edit in &new_game.defaults {
        let Some((name, "true")) = edit.split_once('=') else {
            continue;
        };
        match got_item(name) {
            Some(actor) => have.add(actor),
            None => have.set(name),
        }
    }
    have
}

/// Adds every dungeon's small keys, nine of each.
pub fn every_small_key(have: &mut Have) {
    (crate::keys::SINGLES.iter()).for_each(|k| (0..9).for_each(|_| have.add(k)));
}

/// `have` plus every item in `pool`. Sources outside the pool still have
/// to be reached.
pub fn everything<'a>(have: &Have, pool: impl IntoIterator<Item = &'a str>) -> Have {
    let mut all = have.clone();
    pool.into_iter().for_each(|i| all.add(i));
    all
}

/// What a new game holds with the item of every one of `checks` on top.
#[cfg(test)]
pub(crate) fn all_of<'a>(
    new_game: &NewGame,
    checks: impl IntoIterator<Item = &'a ItemCheck>,
) -> Have {
    let pool = checks.into_iter().map(crate::keys::held);
    everything(&start(new_game), pool)
}
