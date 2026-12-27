//! The enemies who wait for their souls (enemy souls spec), found by kind
//! wherever the maps place one.

use std::collections::{BTreeSet, HashSet};

use anyhow::Result;
use ounce_formats::Byml;
use ounce_romfs::Romfs;

use super::{Person, Spot, narrow, place_of, waits};
use crate::checks::{self, hash_of, str_field};
use crate::enemies::shuffle::{Dump, EnemyMap, draw};
use crate::foes::{self, SETTINGS};
use crate::gates::creators;
use crate::known::ours::name;
use crate::known::{ActorName, actor, area};
use crate::rules::Book;
use crate::settings::NewGame;
use crate::world::presence_of;

/// Where each is placed, whatever brings the enemy itself in.
const HERE: &[Spot] = &[Spot::first(&[])];

/// Who has no statue. Nothing waits on the hands buried around Dead Hand or
/// the little Peahats in the air, and the seed puts neither anywhere else.
/// The thieves come only as their scene calls them ([`super::thieves`]).
pub(super) const AWAY: [&ActorName; 6] = [
    actor::ENEMY_PEAHAT_LARVA_INDEPENDENT,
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

/// Who comes out of hiding as Link nears: out of the ground, or off the
/// ceiling.
const HIDING: [&ActorName; 3] = [
    actor::ENEMY_WOLFOS,
    actor::ENEMY_WOLFOS_WHITE,
    actor::ENEMY_WALLMASTER,
];

fn among(kinds: &[&ActorName], kind: &str) -> bool {
    kinds.iter().any(|k| ***k == *kind)
}

/// Whether `new_game` has any enemy wait. Nabooru's Iron Knuckle does for
/// hers.
pub(super) fn wait(new_game: &NewGame) -> bool {
    SETTINGS.iter().any(|&s| new_game.on.has(s)) || waits(new_game, name::SOUL_NABOORU)
}

/// What a seed's enemies are.
pub(super) struct Foes<'a> {
    new_game: &'a NewGame,
    /// The kinds the seed moved.
    drawn: EnemyMap,
    /// Those their map's logic brings in on a cue.
    called: HashSet<u64>,
    /// Those something waits on to fall.
    waited: BTreeSet<u64>,
}

impl<'a> Foes<'a> {
    pub fn of(romfs: &Romfs, new_game: &'a NewGame) -> Result<Self> {
        let creators = creators(romfs)?;
        let (standing, called): (Vec<_>, Vec<_>) =
            (creators.iter()).partition(|c| c.gate.at_rest());
        let standing: HashSet<u64> = standing.iter().map(|c| c.hash).collect();
        let called = called.iter().map(|c| c.hash);
        Ok(Self {
            new_game,
            drawn: draw(romfs, new_game)?,
            called: called.filter(|h| !standing.contains(h)).collect(),
            waited: Book::built_in()?.waited(&*Dump::of(romfs)?),
        })
    }

    /// `placed`, of the Banc `rel`, if it's an enemy who waits. The Dream
    /// World's never do.
    pub fn find(&self, rel: &str, placed: &Byml) -> Result<Option<Person>> {
        let Some(hash) = hash_of(placed) else {
            return Ok(None);
        };
        let drawn = self.drawn.get(&hash).map(String::as_str);
        let kind = drawn.or_else(|| str_field(placed, checks::GYAML));
        let Some((kind, soul)) = kind.and_then(|k| Some((k, foes::soul_of(k)?.actor))) else {
            return Ok(None);
        };
        if !waits(self.new_game, soul) || rel.split('/').any(|dir| *dir == **area::DREAM_WORLD) {
            return Ok(None);
        }
        let stands = match self.stands(hash, kind) {
            true => HERE,
            false => &[],
        };
        Ok(Some(Person {
            hash,
            soul,
            stands,
            actor: kind.to_owned(),
            own: presence_of(placed),
            spots: stands
                .iter()
                .map(|_| place_of(placed))
                .collect::<Result<_>>()?,
            solid: !narrow::at(hash),
        }))
    }

    /// Whether the `kind` at `hash` has a statue: in plain sight on the
    /// ground, or something waits on them.
    fn stands(&self, hash: u64, kind: &str) -> bool {
        let unseen = among(&FLYING, kind) || among(&HIDING, kind) || self.called.contains(&hash);
        !among(&AWAY, kind) && (!unseen || self.waited.contains(&hash))
    }
}

#[cfg(test)]
mod tests {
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
