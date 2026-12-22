//! Which flag ticks each spot: a chest's opened flag, a gift's or scrub's
//! Bool, a placement's own key, or a Bool the seed or hook sets.

use std::collections::HashMap;

use anyhow::Result;
use oot_api::Check;
use ounce_formats::murmur3;

use crate::gamedata::GameData;
use crate::generate::Spot;
use crate::gifts::{GIFTS, How};
use crate::known::{actor, flag};
use crate::{cows, goron_pot, keys, picked, scrubs, trap_chests};

/// Struct whose members are named by a chest's placement hash in decimal
/// and hold its opened flag.
pub(crate) const CHESTS: u32 = 0xce0c4dfe;

/// Each chest's opened flag, a Bool known only by its hash, by the chest's
/// placement hash.
pub(crate) fn chest_flags(gd: &GameData) -> Result<impl Fn(u64) -> Option<u32>> {
    let chests: HashMap<u32, u32> = gd.members(CHESTS)?.into_iter().collect();
    Ok(move |hash: u64| chests.get(&murmur3(hash.to_string().as_bytes())).copied())
}

/// What's set once a spot is checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Flag {
    /// A Bool, by its hash.
    Bool(u32),
    /// A per-placement flag, by its key: the placement's hash.
    Key(u64),
}

impl std::fmt::Display for Flag {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Self::Bool(hash) => write!(f, "#{hash:08x}"),
            Self::Key(hash) => write!(f, "key {hash}"),
        }
    }
}

/// The Treasure Chest Game's final prize chest, in the Market.
const CHEST_GAME_PRIZE: Check = Check::MarketTreasureChestGameReward;

/// The Bool a minigame prize's own opened flag never sets, which its
/// clear flag does: the chest game's prize chest stays unopened to its
/// flag, and the win's last event sets the game's clear flag.
fn prize_flag(hash: u64) -> Option<String> {
    (hash == CHEST_GAME_PRIZE).then(|| flag::MINIGAME_CHOICE_TREASURE_IS_CLEAR.to_string())
}

/// What's set once `spot` is checked, given each chest's opened flag
/// (`chests`). None for a spot with no known flag.
pub(super) fn at(gd: &GameData, chests: &impl Fn(u64) -> Option<u32>, spot: &Spot) -> Option<Flag> {
    let named = |f: String| Flag::Bool(murmur3(f.as_bytes()));
    // A gift or scrub at the spot decides, even when it names no flag.
    if let Some(g) = GIFTS.iter().find(|g| g.hash() == spot.hash) {
        if matches!(g.how, How::Opening) {
            return Some(started());
        }
        return g.found().map(named);
    }
    if let Some(s) = scrubs::at(spot.hash) {
        return s.sold().map(named);
    }
    let name = (cows::flag_at(spot.hash))
        .or_else(|| crate::fish::flag_at(&spot.holder, spot.hash))
        .or_else(|| crate::signs::flag_at(&spot.holder, spot.hash))
        .or_else(|| crate::fairies::flag_at(&spot.holder, spot.hash))
        .or_else(|| goron_pot::flag_at(spot.hash))
        .or_else(|| crate::carpenters::keys::got(&spot.vanilla, &spot.item))
        .or_else(|| picked::flag_at(spot))
        .or_else(|| prize_flag(spot.hash))
        .or_else(|| keys::loose_taken(spot.hash).map(str::to_owned))
        .or_else(|| trap_chests::opened_at(spot.hash))
        .or_else(|| crate::dream::flag_at(spot.hash));
    if let Some(name) = name {
        return Some(named(name));
    }
    // A silver rupee spot's copy takes its rupee's key under its own
    // hash in the seed's GameData, which the dump's lacks.
    let silver = spot.holder == actor::OBJ_RUPEE_TOKEN_SILVER.get();
    let key = (gd.has_key(spot.hash) || silver).then_some(Flag::Key(spot.hash));
    chests(spot.hash).map(Flag::Bool).or(key)
}

/// What's set once a new game's opening is over, which checks every spot
/// given at the start: their scenes never play, so their own flags stay
/// off. The opening has Link talk to Navi right before its grants and its
/// autosave, so the title screen and a half-made game read false.
pub(super) fn started() -> Flag {
    let talked = format!("{}.{}", flag::HAVE_TALKED, actor::NPC_NAVI);
    Flag::Bool(murmur3(talked.as_bytes()))
}

/// The keys of a boulder's seats (`pickups::seats`), which check it too.
/// A shield Link already has is taken without its get, so neither the
/// hook's flag nor the stand-in's taken Bool is set, but its key is
/// (Mac, 2026-11-25).
pub(super) fn seat_keys<'a>(
    gd: &'a GameData,
    spot: &'a Spot,
) -> impl Iterator<Item = (u64, Flag)> + 'a {
    let seated = crate::pickups::seats::places(&spot.holder);
    (0..)
        .map(move |k| crate::pickups::seats::seat(spot.hash, k))
        .take_while(move |&h| seated && gd.has_key(h))
        .map(move |h| (spot.hash, Flag::Key(h)))
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeSet, HashSet};

    use super::super::Tracker;
    use super::super::tests::{MIDO, bool_, spot};
    use super::*;
    use crate::game::dev_dump;
    use crate::gifts;
    use crate::settings::{
        BEANS_SHUFFLED, BEGGAR, FISHERMANS_HAT, FROGS_ALL, MASTER_SWORD, MERCHANTS, NPC_GIFTS,
        TRADE_CHAIN,
    };

    #[test]
    fn the_chest_games_prize_ticks_by_the_games_clear_flag() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let t = Tracker::new(&gd, &[spot(CHEST_GAME_PRIZE.hash()), spot(1)]).unwrap();
        let clear = flag::MINIGAME_CHOICE_TREASURE_IS_CLEAR;
        assert_eq!(
            t.flags.get(&CHEST_GAME_PRIZE.hash()),
            Some(&Flag::Bool(murmur3(clear.get().as_bytes())))
        );
        assert!(!t.flags.contains_key(&1));
    }

    #[test]
    fn chests_and_gifts_map_to_flags() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let mut spots: Vec<Spot> = MIDO.iter().map(|&(h, _)| spot(h)).collect();
        spots.extend(GIFTS.iter().map(|g| spot(g.hash())));
        let t = Tracker::new(&gd, &spots).unwrap();
        for (h, f) in MIDO {
            assert_eq!(t.flags[&h], Flag::Bool(f));
        }
        let on = [
            MERCHANTS,
            BEANS_SHUFFLED,
            NPC_GIFTS,
            TRADE_CHAIN,
            MASTER_SWORD,
            BEGGAR,
            FISHERMANS_HAT,
            FROGS_ALL,
        ]
        .map(String::from)
        .into();
        let added = gifts::flags(&on);
        for (g, found) in GIFTS.iter().filter_map(|g| Some((g, g.found()?))) {
            let f = t.flags[&g.hash()];
            assert_eq!(f, Flag::Bool(murmur3(found.as_bytes())), "{}", g.giver);
            if !added.contains(&found) {
                assert_eq!(gd.table(&found), Some("Bool"), "{}", g.flow);
                // An unsaved Bool clears on the next map load (#1432).
                let slot = gd.save_slot(murmur3(found.as_bytes()));
                assert_ne!(slot, Some(-1), "{} marks itself with {found}", g.giver);
            }
        }
        for own in &added {
            let gift = GIFTS.iter().filter(|g| g.found().as_ref() == Some(own));
            assert_eq!(gift.count(), 1, "{own} is one gift's");
        }
    }

    #[test]
    fn cows_map_to_their_own_flags() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let hash = Check::KFLinksHouseCow.hash();
        let t = Tracker::new(&gd, &[spot(hash)]).unwrap();
        let flag = cows::flag_at(hash).unwrap();
        assert_eq!(t.flag(hash), Some(Flag::Bool(murmur3(flag.as_bytes()))));
    }

    #[test]
    fn a_pot_ticks_once_its_drop_is_picked_up() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        // Kokiri Forest's rock, whose own key resets with its area.
        let hash = Check::KFRockCircleChildRock4.hash();
        let rock = Spot {
            holder: actor::OBJ_LIFT_ROCK_A_01.to_string(),
            ..spot(hash)
        };
        let t = Tracker::new(&gd, &[rock]).unwrap();
        let flag = picked::flag(hash);
        assert_eq!(t.flag(hash), Some(Flag::Bool(murmur3(flag.as_bytes()))));
    }

    #[test]
    fn a_pot_ticks_on_any_stand_in_taken_without_the_hook() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let taken = [
            "Rando_Taken_Obj_RandoStep_001_0",
            "Rando_Taken_Obj_RandoStep_001_1",
        ];
        let pot = Spot {
            taken: taken.map(String::from).to_vec(),
            ..spot(7)
        };
        let mut t = Tracker::new(&gd, &[pot]).unwrap();
        let second = murmur3(taken[1].as_bytes());
        assert!(t.flags().any(|f| f == Flag::Bool(second)));
        let flips = t.change(&bool_(second, "false -> true"));
        assert_eq!(flips.checked, [7]);
        let flips = t.change(&bool_(second, "true -> false"));
        assert_eq!(flips.unchecked, [7]);
    }

    #[test]
    fn checks_given_at_the_start_tick_once_the_opening_ends() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let met = [
            crate::settings::MET_ZELDA,
            NPC_GIFTS,
            crate::settings::SONGS,
        ];
        let given = gifts::pocket(&met.map(String::from).into());
        let kept = MIDO[0].0;
        let mut spots: Vec<Spot> = (given.iter())
            .map(|&h| Spot {
                given: true,
                ..spot(h)
            })
            .collect();
        spots.push(spot(kept));
        let mut t = Tracker::new(&gd, &spots).unwrap();
        assert!(t.load(|_| false).checked.is_empty(), "the title screen");
        let Flag::Bool(talked) = started() else {
            unreachable!()
        };
        let flips = t.change(&bool_(talked, "false -> true"));
        assert_eq!(BTreeSet::from_iter(flips.checked), given);
        assert!(!t.checked().contains(&kept));
        // Each keeps a flag of its own, which the tab names it by.
        let own: HashSet<_> = given.iter().map(|&h| t.flag(h).unwrap()).collect();
        assert_eq!(own.len(), given.len());
    }

    #[test]
    fn the_opening_sets_the_started_flag_before_its_autosave() {
        use crate::flows;
        use crate::known::field;
        let Some(romfs) = dev_dump() else { return };
        let opening = flows::load(&romfs, crate::starting::OPENING);
        let opening = opening.unwrap().unwrap();
        let next = |e: u16| match opening.events[e as usize].kind {
            ounce_formats::EventKind::Action { next, .. } => next.unwrap(),
            _ => unreachable!(),
        };
        let talked = (actor::NPC_NAVI, field::EVENT_TRIGGER_SET_HAVE_TALKED);
        let talked = flows::only(&opening, talked).unwrap();
        // The camera's message, then the save.
        let save = flows::only(&opening, crate::starting::AUTOSAVE).unwrap();
        assert_eq!(next(next(talked)), save);
        let gd = GameData::load(&romfs).unwrap();
        let Flag::Bool(flag) = started() else {
            unreachable!()
        };
        assert_eq!(gd.kind(flag), Some("Bool"));
    }

    #[test]
    fn a_boulder_ticks_once_its_seat_is_taken_without_the_get() {
        let Some(romfs) = dev_dump() else { return };
        let boulder = &crate::pickups::BOULDERS.checks(&romfs).unwrap()[0];
        let seat = crate::pickups::seats::seat(boulder.hash, 0);
        let gd = GameData::load(&romfs).unwrap().with_key(seat);
        let spot = Spot {
            holder: boulder.holder.clone(),
            ..spot(boulder.hash)
        };
        let mut t = Tracker::new(&gd, &[spot]).unwrap();
        assert!(t.flags().any(|f| f == Flag::Key(seat)));
        let flips = t.load(|f| f == Flag::Key(seat));
        assert_eq!(flips.checked, [boulder.hash]);
    }

    #[test]
    fn a_shop_slot_ticks_once_it_sells() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let slot = &crate::shops::slots(&romfs).unwrap()[0];
        let shelf = Spot {
            holder: "Kokiri Shop 1".into(),
            ..spot(slot.hash())
        };
        let t = Tracker::new(&gd, &[shelf]).unwrap();
        let flag = crate::shops::sold::flag(slot);
        assert_eq!(
            t.flag(slot.hash()),
            Some(Flag::Bool(murmur3(flag.as_bytes())))
        );
    }

    #[test]
    fn a_skulltula_keeping_its_token_ticks_by_its_key() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let s = &crate::pickups::SKULLTULAS.checks(&romfs).unwrap()[0];
        let token = Spot {
            holder: s.holder.clone(),
            vanilla: s.item.clone(),
            item: s.item.clone(),
            ..spot(s.hash)
        };
        let t = Tracker::new(&gd, &[token]).unwrap();
        assert_eq!(t.flag(s.hash), Some(Flag::Key(s.hash)));
    }

    #[test]
    fn scrubs_map_to_their_sold_flags() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        for s in &scrubs::SCRUBS {
            for item in [s.item.to_string(), crate::foreign::actor(1)] {
                let spot = Spot {
                    item: item.clone(),
                    ..spot(s.hash())
                };
                let t = Tracker::new(&gd, &[spot]).unwrap();
                let sold = s.sold().unwrap();
                assert_eq!(
                    t.flag(s.hash()),
                    Some(Flag::Bool(murmur3(sold.as_bytes()))),
                    "{sold}"
                );
                if !sold.starts_with("Rando_") {
                    assert_eq!(gd.table(&sold), Some("Bool"), "{sold}");
                }
            }
        }
    }
}
