//! The enemies who wait for their souls (enemy souls spec), found by kind
//! wherever the maps place one.

use std::collections::{BTreeSet, HashSet};

use anyhow::Result;
use ounce_formats::Byml;
use ounce_romfs::Romfs;

use super::{Person, Spot, When, narrow, place_of, waits};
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
/// The thieves come only as their scene calls them ([`super::thieves`]). A
/// Deku Scrub's leaves hide it, and it has a statue of its own.
pub(super) const AWAY: [&ActorName; 8] = [
    actor::ENEMY_PEAHAT_LARVA_INDEPENDENT,
    actor::ENEMY_DEAD_HAND_HAND,
    actor::ENEMY_MIDDLE_BOSS_GERUDO_THIEF,
    actor::ENEMY_MIDDLE_BOSS_GERUDO_THIEF_02,
    actor::ENEMY_MIDDLE_BOSS_GERUDO_THIEF_03,
    actor::ENEMY_MIDDLE_BOSS_GERUDO_THIEF_04,
    actor::ENEMY_SCRUB_DEKU_LEAF,
    actor::ENEMY_SCRUB_MAD_LEAF,
];

/// Who hangs in the air: a statue with a body would fall.
pub(super) const FLYING: [&ActorName; 21] = [
    actor::ENEMY_POE_JOELLE,
    actor::ENEMY_POE_BETH,
    actor::ENEMY_POE_AMY,
    actor::ENEMY_MIDDLE_BOSS_POE_MEG,
    actor::ENEMY_POE,
    actor::ENEMY_POE_HYRULE,
    actor::ENEMY_POE_BIG,
    actor::ENEMY_KEESE,
    actor::ENEMY_KEESE_FIRE,
    actor::ENEMY_KEESE_ICE,
    actor::ENEMY_KEESE_TRUTH,
    actor::ENEMY_GUAY_FIXED,
    actor::ENEMY_BUBBLE_BLUE,
    actor::ENEMY_BUBBLE_RED,
    actor::ENEMY_BUBBLE_GREEN,
    actor::ENEMY_BUBBLE_GREEN_BIG,
    actor::ENEMY_BUBBLE_WHITE,
    actor::ENEMY_SHABOM,
    actor::ENEMY_SHABOM_ALWAYS_RESPAWN,
    actor::ENEMY_BIRI,
    actor::ENEMY_BARI,
];

/// Who clings to a wall or floats on or in water, in plain sight: a statue
/// with a body would fall or sink too (live, 2026-12-26).
pub(super) const HANGING: [&ActorName; 5] = [
    actor::ENEMY_SKULLWALLTULA,
    actor::ENEMY_SKULLTULA_GOLD,
    actor::ENEMY_TEKTITE_BLUE,
    actor::ENEMY_OCTOROK,
    actor::ENEMY_STINGER_UNDER_WATER,
];

/// Who comes out of hiding as Link nears: out of the ground, the water or
/// their leaves, or off the ceiling.
const HIDING: [&ActorName; 10] = [
    actor::ENEMY_WOLFOS,
    actor::ENEMY_WOLFOS_WHITE,
    actor::ENEMY_WALLMASTER,
    actor::ENEMY_BABY_DODONGO,
    actor::ENEMY_TAILPASARAN,
    actor::ENEMY_LEEVER_FIXED,
    actor::ENEMY_OCTOROK,
    actor::ENEMY_SCRUB_DEKU,
    actor::ENEMY_SCRUB_DEKU_BROTHERS,
    actor::ENEMY_SCRUB_MAD,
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
                .map(|_| place_of(placed).map(Some))
                .collect::<Result<_>>()?,
            when: When::default(),
            solid: !narrow::at(hash),
            mark: None,
        }))
    }

    /// Whether the `kind` at `hash` has a statue: in plain sight on the
    /// ground, or something waits on them.
    fn stands(&self, hash: u64, kind: &str) -> bool {
        let unseen = among(&FLYING, kind) || among(&HIDING, kind) || self.called.contains(&hash);
        // Each Gold Skulltula has a token, which is a check.
        let waited = *kind == **actor::ENEMY_SKULLTULA_GOLD || self.waited.contains(&hash);
        !among(&AWAY, kind) && (!unseen || waited)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::settings::Words;

    /// The enemies a map places that no enemy's soul wakes.
    const NO_SOUL: [&ActorName; 44] = [
        // Bosses, and what they bring.
        actor::ENEMY_DUNGEON_BOSS_BARINADE,
        actor::ENEMY_DUNGEON_BOSS_BONGO_BONGO,
        actor::ENEMY_DUNGEON_BOSS_BONGO_BONGO_LEFT_HAND,
        actor::ENEMY_DUNGEON_BOSS_BONGO_BONGO_RIGHT_HAND,
        actor::ENEMY_DUNGEON_BOSS_DODONGO,
        actor::ENEMY_DUNGEON_BOSS_GANON,
        actor::ENEMY_DUNGEON_BOSS_GANON_SECOND_HALF_BATTLE,
        actor::ENEMY_DUNGEON_BOSS_GANONDORF,
        actor::ENEMY_DUNGEON_BOSS_GOHMA,
        actor::ENEMY_DUNGEON_BOSS_KOTAKE,
        actor::ENEMY_DUNGEON_BOSS_KOUME,
        actor::ENEMY_DUNGEON_BOSS_MORPHA,
        actor::ENEMY_DUNGEON_BOSS_PHANTOM_GANON,
        actor::ENEMY_DUNGEON_BOSS_TWINROVA,
        actor::ENEMY_DUNGEON_BOSS_VOLVAGIA,
        actor::ENEMY_GOHMA_EGG,
        actor::ENEMY_KOTAKE_KOUME_BATTLE_MANAGER,
        // A person's soul has them.
        actor::ENEMY_SCRUB_BUSINESS,
        actor::ENEMY_SCRUB_BUSINESS_LEAF,
        actor::ENEMY_SKULL_KID,
        // Part of a scene: Flat and Sharp, the sisters' pictures, the theater's
        // watchers, who give gifts, and still props.
        actor::ENEMY_BUBBLE_GREEN_HARIBOTE,
        actor::ENEMY_DINOLFOS_HARIBOTE,
        actor::ENEMY_GHOST_PICTURE_PERFORMER_PHANTOM_GANON,
        actor::ENEMY_GHOST_PICTURE_PERFORMER_PHANTOM_GANON_HORSE,
        actor::ENEMY_GHOST_PICTURE_PERFORMER_PHANTOM_GANON_HORSE_IMITATION,
        actor::ENEMY_GHOST_PICTURE_PERFORMER_PHANTOM_GANON_IMITATION,
        actor::ENEMY_GHOST_PICTURE_PERFORMER_POE_AMY,
        actor::ENEMY_GHOST_PICTURE_PERFORMER_POE_BETH,
        actor::ENEMY_GHOST_PICTURE_PERFORMER_POE_JOELLE,
        actor::ENEMY_GHOST_PICTURE_PERFORMER_POE_MEG,
        actor::ENEMY_POE_FLAT,
        actor::ENEMY_POE_SHARP,
        actor::ENEMY_SCRUB_FOREST_STAGE,
        actor::ENEMY_SCRUB_FOREST_STAGE_ELDER,
        actor::ENEMY_SCRUB_FOREST_STAGE_ELDER_LEAF,
        actor::ENEMY_SCRUB_FOREST_STAGE_LEAF,
        actor::ENEMY_STALFOS_HARIBOTE,
        // Traps.
        actor::ENEMY_CRAZY_FLOOR_TILE,
        actor::ENEMY_FLYING_POT_ICE_CAVERN,
        actor::ENEMY_FLYING_POT_SHADOW_TEMPLE,
        actor::ENEMY_FLYING_POT_SPIRIT_TEMPLE,
        actor::ENEMY_TRICKY_DOOR,
        actor::ENEMY_TRICKY_DOOR_SPIRIT_TEMPLE,
        // Who sends the Guays, whose spawn points wait.
        actor::ENEMY_FLOCK_GUAY_MANAGER,
    ];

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

    #[test]
    fn every_enemy_kind_a_map_places_has_a_soul_or_is_known_to_have_none() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let mut left = BTreeSet::new();
        for (_, doc) in checks::bancs(&romfs).unwrap() {
            for placed in checks::actors(&doc.unwrap().root).unwrap().iter() {
                let kind = str_field(placed, checks::GYAML).unwrap_or_default();
                let shown = kind.contains("_Dictionary");
                if kind.starts_with("Enemy_") && !shown && foes::soul_of(kind).is_none() {
                    left.insert(kind.to_owned());
                }
            }
        }
        assert_eq!(left, NO_SOUL.map(|k| k.get().to_owned()).into());
    }
}
