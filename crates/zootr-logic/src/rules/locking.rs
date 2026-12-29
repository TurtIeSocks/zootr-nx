//! The rooms that shut Link in until their enemies fall. One that waits for
//! its soul can't, so a card there tells Link to warp out, and logic asks
//! for the fight on the way through.
//!
//! The Royal Family's Tomb is one too ([`TOMB`]): it's part of the graveyard's
//! maps, with no room of its own.

use std::collections::BTreeSet;

use oot_api::{Check, Placement};
use ounce_formats::murmur3;

use super::Book;
use super::defeat::scope_of;
use crate::holders::enemies::Dump;
use crate::known::{FlagName, flag};
use crate::world::eras_of;

/// Who has to fall for a room to open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fight {
    /// The enemy of this placement, where no room flag lists the ones it
    /// waits on.
    Foe(u64),
    /// Every enemy this room flag waits on.
    Flag(&'static FlagName),
}

use Fight::{Flag, Foe};

/// The Royal Family's Tomb's, whose enemies differ by age.
pub const TOMB: Fight = Flag(flag::ROYAL_FAMILY_TOMB_ROOM00_CLEARED);

/// Each room, by the end of its leaf. The Well's Dead Hand holds two.
pub const LOCKING: [(&str, Fight); 32] = [
    (
        "deku-tree/room-01-scrub-before-slingshot",
        Flag(flag::INSIDE_THE_DEKU_TREE_ROOM_B_CLEARED),
    ),
    (
        "dodongos-cavern/room-05-lower-lizalfos-room",
        Flag(flag::GIMMICK_DEFEAT_ENEMY_OPEN_DODONGO_CAVE_01),
    ),
    (
        "dodongos-cavern/room-16-upper-lizalfos-room",
        Flag(flag::GIMMICK_DEFEAT_ENEMY_OPEN_DODONGO_CAVE_02),
    ),
    (
        "jabu-jabu/room-06-big-octo-room",
        Foe(Check::JabuB1BigOcto.hash()),
    ),
    (
        "jabu-jabu/room-09-boomerang-room",
        Flag(flag::INSIDE_JABU_JABU_BELLY_ROOM09_DOOR),
    ),
    (
        "jabu-jabu/room-12-shabom-room",
        Flag(flag::INSIDEJABUJABU_ROOM12_CLEARED),
    ),
    (
        "forest-temple/room-04-stalfos-room",
        Flag(flag::GIMMICK_DEFEAT_ENEMY_OPEN_FOREST_TEMPLE_01),
    ),
    (
        "forest-temple/room-17-bow-room",
        Flag(flag::GIMMICK_DEFEAT_ENEMY_OPEN_FOREST_TEMPLE_03),
    ),
    (
        "forest-temple/room-22-floormaster-room",
        Flag(flag::GIMMICK_DEFEAT_ENEMY_OPEN_FOREST_TEMPLE_02),
    ),
    (
        "fire-temple/room-03-lower-flare-dancer",
        Foe(Check::FireTemple1FFlareDancer.hash()),
    ),
    (
        "fire-temple/room-24-upper-flare-dancer",
        Foe(Check::FireTemple3FFlareDancer.hash()),
    ),
    (
        "water-temple/room-18-spike-pit",
        Flag(flag::WATER_TEMPLE_ROOM18_CLEARED),
    ),
    (
        "water-temple/room-22-dark-link-room",
        Foe(Check::WaterTemple3FDarkLink.hash()),
    ),
    (
        "shadow-temple/room-03-map-room",
        Flag(flag::SHADOW_TEMPLE_ROOM_B1_FC_CLEARED),
    ),
    (
        "shadow-temple/room-04-dead-hand-room",
        Foe(Check::ShadowTempleB1DeadHand.hash()),
    ),
    (
        "shadow-temple/room-07-compass-room",
        Flag(flag::SHADOW_TEMPLE_ROOM_B2_FB_CLEARED),
    ),
    (
        "shadow-temple/room-13-skull-pot-room",
        Flag(flag::SHADOW_TEMPLE_ROOM_B3_FB4_FF_DEFEAT_KEITH),
    ),
    (
        "shadow-temple/room-15-redead-alcove",
        Flag(flag::SHADOW_TEMPLE_ROOM_B3_FB4_FH_CLEARED),
    ),
    (
        "shadow-temple/room-21-invisible-floormaster-room",
        Flag(flag::SHADOW_TEMPLE_ROOM_B3_FB4_F_OPEN_COUNTER),
    ),
    (
        "spirit-temple/room-11-right-iron-knuckle",
        Flag(flag::SPIRIT_TEMPLE_ROOM12_UNLOCKED),
    ),
    (
        "spirit-temple/room-21-upper-anubis-room",
        Flag(flag::SPIRIT_TEMPLE_ROOM22_UNLOCKED_01),
    ),
    (
        "spirit-temple/room-24-left-iron-knuckle",
        Flag(flag::SPIRIT_TEMPLE_ROOM25_UNLOCKED),
    ),
    (
        "spirit-temple/room-32-nabooru-room",
        Foe(Placement::NabooruIronKnuckle.hash()),
    ),
    (
        "bottom-of-the-well/room-08-dead-hand-room",
        Foe(Check::BotWB2DeadHand.hash()),
    ),
    (
        "bottom-of-the-well/room-11-scrub-chest-room",
        Foe(Check::BotWB2DeadHand.hash()),
    ),
    (
        "ice-cavern/room-10-iron-boots-room",
        Flag(flag::ICE_CAVERN_ROOM04_UNLOCKED),
    ),
    (
        "gerudo-training-ground/room-01-stalfos-room",
        Flag(flag::GERUDO_TRAINING_GROUND_DUNGEON_ROOM01_DEFEAT_ENEMY_A),
    ),
    (
        "gerudo-training-ground/room-07-dinolfos-room",
        Flag(flag::GERUDO_TRAINING_GROUND_DUNGEON_ROOM07_DEFEAT_ENEMY),
    ),
    (
        "inside-ganons-castle/room-12-light-trial-chest-room",
        Flag(flag::INSIDE_GANON_CASTLE_DUNGEON_ROOM12_DEFEAT_ENEMY),
    ),
    (
        "inside-ganons-castle/room-20-tower-dinolfos-room",
        Flag(flag::INSIDE_GANON_CASTLE_DUNGEON_ROOM20_CLEARED),
    ),
    (
        "inside-ganons-castle/room-22-tower-stalfos-room",
        Flag(flag::INSIDE_GANON_CASTLE_DUNGEON_ROOM22_CLEARED),
    ),
    (
        "inside-ganons-castle/room-24-tower-iron-knuckle-room",
        Flag(flag::INSIDE_GANON_CASTLE_DUNGEON_ROOM24_CLEARED),
    ),
];

impl Book {
    /// The enemies of `fight` that `map` places.
    pub fn foes(&self, fight: Fight, map: &str) -> Vec<u64> {
        match fight {
            Foe(foe) => vec![foe],
            Flag(flag) => {
                let here = eras_of(map);
                let setters = self.setters(murmur3(flag.get())).into_iter();
                let here = setters.filter(|(eras, _)| eras.iter().any(|e| here.contains(e)));
                here.flat_map(|(_, foes)| foes.to_vec()).collect()
            }
        }
    }

    /// Every enemy a door, chest or check waits on to fall.
    pub fn waited(&self, dump: &Dump) -> BTreeSet<u64> {
        let files = || self.rooms.iter().map(|r| &r.file);
        let flags = files().flat_map(|f| f.flag.iter().flat_map(|f| &f.defeats));
        let words = files().flat_map(|f| f.rules().flat_map(|(rule, ..)| rule.words()));
        let named = words.filter_map(|w| scope_of(w)?.parse().ok());
        let chests = dump.chests.values().flatten();
        flags.chain(chests).copied().chain(named).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::map;
    use crate::rules::Expr;
    use crate::rules::defeat::OWN;
    use crate::rules::rooms::Link;

    #[test]
    fn the_tombs_enemies_are_its_own_age_s() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let [child, adult] =
            [map::GRAVEYARD_CHILD, map::GRAVEYARD_ADULT].map(|m| book.foes(TOMB, m.get()));
        assert_eq!((child.len(), adult.len()), (4, 4));
        assert!(child.iter().all(|f| !adult.contains(f)));
    }

    /// The enemies `needs` has to have beaten: all of an `and`'s, and those
    /// every side of an `or` shares.
    fn beaten(book: &Book, needs: &Expr) -> BTreeSet<u64> {
        let word = match needs {
            Expr::All(all) => return all.iter().flat_map(|e| beaten(book, e)).collect(),
            Expr::Any(any) => {
                let ways = any.iter().map(|e| beaten(book, e));
                let both = |a: BTreeSet<u64>, b| a.intersection(&b).copied().collect();
                return ways.reduce(both).unwrap_or_default();
            }
            Expr::Word(word) => word,
        };
        let scope = scope_of(word).or_else(|| {
            let (kind, scope) = word.split_once(':')?;
            ["flag", OWN].contains(&kind).then_some(scope)
        });
        let scope = scope.unwrap_or_default();
        let Some(hex) = scope.strip_prefix('#') else {
            return scope.parse().into_iter().collect();
        };
        let setters = book.setters(u32::from_str_radix(hex, 16).unwrap());
        setters
            .iter()
            .flat_map(|(_, foes)| *foes)
            .copied()
            .collect()
    }

    /// On the way in or on the way out: a rule that asks neither would send
    /// Link through a room its statue holds him in. He may always go back
    /// the way he came: only a chained door is one that stays open.
    #[test]
    fn every_way_through_a_locking_room_asks_for_its_fight() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let mut wrong = Vec::new();
        for (leaf, fight) in LOCKING {
            let room = book.rooms.iter().find(|r| r.leaf.ends_with(leaf));
            let room = room.unwrap_or_else(|| panic!("no {leaf}"));
            let foes = book.foes(fight, &room.node);
            assert!(!foes.is_empty(), "nobody holds {leaf}");
            let free = |l: &&Link| {
                let beaten = beaten(book, &l.expr);
                !l.off && !foes.iter().all(|f| beaten.contains(f))
            };
            let here = room.file.room;
            let beside = book.rooms.iter().filter(|r| r.node == room.node);
            let ways_in = beside.filter(|r| r.file.room != here).filter(|r| {
                let mut links = r.file.link.iter().filter(|l| l.to == here);
                links.any(|l| free(&l))
            });
            for from in ways_in {
                let out = room.file.link.iter().filter(free).map(|l| l.to);
                let on = out.filter(|&to| to != here && to != from.file.room);
                wrong.extend(on.map(|to| format!("{leaf}: from {} to {to:?}", from.leaf)));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
