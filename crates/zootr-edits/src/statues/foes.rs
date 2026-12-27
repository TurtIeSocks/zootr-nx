//! The enemies who wait for their souls (enemy souls spec), found by kind
//! wherever the maps place one.

use anyhow::{Context, Result};
use ounce_formats::Byml;

use super::{Person, Spot, place_of, waits};
use crate::checks::{self, hash_of, str_field};
use crate::foes::{self, SETTINGS};
use crate::known::ours::name;
use crate::known::{ActorName, actor, area};
use crate::settings::NewGame;
use crate::world::presence_of;

/// Where each is placed, whatever brings the enemy itself in.
const HERE: &[Spot] = &[Spot::first(&[])];

/// Who has no statue. Nothing waits on the hands buried around Dead Hand.
/// The thieves come only as their scene calls them ([`super::thieves`]).
const AWAY: [&ActorName; 5] = [
    actor::ENEMY_DEAD_HAND_HAND,
    actor::ENEMY_MIDDLE_BOSS_GERUDO_THIEF,
    actor::ENEMY_MIDDLE_BOSS_GERUDO_THIEF_02,
    actor::ENEMY_MIDDLE_BOSS_GERUDO_THIEF_03,
    actor::ENEMY_MIDDLE_BOSS_GERUDO_THIEF_04,
];

/// Who hangs in the air: a statue with a body would fall.
pub(super) const FLYING: [&ActorName; 4] = [
    actor::ENEMY_POE_JOELLE,
    actor::ENEMY_POE_BETH,
    actor::ENEMY_POE_AMY,
    actor::ENEMY_MIDDLE_BOSS_POE_MEG,
];

/// Whether `new_game` has any enemy wait. Nabooru's Iron Knuckle does for
/// hers.
pub(super) fn wait(new_game: &NewGame) -> bool {
    SETTINGS.iter().any(|&s| new_game.on.has(s)) || waits(new_game, name::SOUL_NABOORU)
}

/// `placed`, of the Banc `rel`, if it's an enemy who waits in `new_game`.
/// The Dream World's never do.
pub(super) fn find(rel: &str, placed: &Byml, new_game: &NewGame) -> Result<Option<Person>> {
    let kind = str_field(placed, checks::GYAML);
    let Some((kind, soul)) = kind.and_then(|k| Some((k, foes::soul_of(k)?.actor))) else {
        return Ok(None);
    };
    if !waits(new_game, soul) || rel.split('/').any(|dir| *dir == **area::DREAM_WORLD) {
        return Ok(None);
    }
    let stands = match AWAY.iter().any(|a| ***a == *kind) {
        true => &[],
        false => HERE,
    };
    Ok(Some(Person {
        hash: hash_of(placed).context("an enemy with no hash")?,
        soul,
        stands,
        actor: kind.to_owned(),
        own: presence_of(placed),
        spots: stands
            .iter()
            .map(|_| place_of(placed))
            .collect::<Result<_>>()?,
    }))
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::game::dev_dump;
    use crate::settings::Words;

    #[test]
    fn every_enemy_with_a_soul_waits_for_it_outside_the_dream_world() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let new_game = NewGame {
            on: Words::of(SETTINGS),
            ..Default::default()
        };
        let found = super::super::find(&romfs, &new_game).unwrap();
        let met: HashSet<&str> = found.iter().map(|p| &*p.actor).collect();
        for kind in foes::FOES.iter().flat_map(|f| f.kinds) {
            assert!(met.contains(kind.get()), "{kind} is placed nowhere");
        }
        let nabooru = actor::ENEMY_MIDDLE_BOSS_IRON_KNUCKLE_NABOORU.get();
        assert!(!met.contains(nabooru), "she waits for the people's switch");
        for (rel, doc) in checks::bancs(&romfs).unwrap() {
            let doc = doc.unwrap();
            let dream = rel.contains(area::DREAM_WORLD.get());
            let hashes = checks::actors(&doc.root)
                .unwrap()
                .iter()
                .filter_map(hash_of);
            let here = hashes
                .filter(|h| found.iter().any(|p| p.hash == *h))
                .count();
            assert!(!dream || here == 0, "{rel}");
        }
    }
}
