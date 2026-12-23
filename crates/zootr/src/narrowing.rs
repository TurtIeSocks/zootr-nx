//! What the shuffle may deal, and where: the checks it leaves out and the
//! items a check refuses, each with its reason. The shuffle only asks
//! whether there's a reason. The ledger reports which, numbered as in the
//! EIE spec's list of narrowings.

use crate::checks::ItemCheck;
use crate::gifts::levels;
use crate::known::{Name, actor, item};
use crate::settings::{MapsCompasses, NewGame};
use crate::{cows, dampe, gifts, keys, map_copies, pickups, scrubs, shops};
use oot_api::Holds;

/// One narrowing from the EIE spec's list: #1, #4 and #8.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Narrowing {
    /// A key copy at a holder whose get the hook can't credit.
    Uncredited,
    /// The holder can't ask the pouch which level of a line, or which ammo,
    /// to give.
    AsksPouch,
    /// A minigame's own event picks what it gives.
    Minigame,
}

impl Narrowing {
    /// Its number in the EIE spec's list.
    pub fn number(self) -> u8 {
        match self {
            Self::Uncredited => 1,
            Self::AsksPouch => 4,
            Self::Minigame => 8,
        }
    }
}

/// Why a check stays out of the shuffle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LeftOut {
    /// A narrowing: debt, by the EIE spec.
    Narrowed(Narrowing),
    /// Not a chest or a gift, so no holder the shuffle deals.
    NotAHolder,
    /// A map, compass or key that its setting keeps where it is.
    Setting,
    /// The maintainer's call, written in a spec.
    Maintainer,
}

/// The game's maps and compasses, which move as their dungeon's copies
/// (`map_copies`).
pub(crate) const MAPS_COMPASSES: [&Name; 2] = [item::DUNGEON_MAP, item::DUNGEON_COMPASS];

/// Where `new_game` deals maps and compasses, as copies. On a vanilla seed
/// each stays in the chest that held it, and a seed with its chests kept
/// reads so already ([`NewGame::maps`]).
pub(crate) fn maps_move(new_game: &NewGame) -> MapsCompasses {
    match new_game.vanilla {
        true => MapsCompasses::Vanilla,
        false => new_game.maps,
    }
}

/// What `shuffleable` lets in beyond the plain chests.
#[derive(Clone, Copy)]
pub(crate) struct Let {
    /// Maps and compasses: where they are, and where a copy may land.
    pub(crate) maps: MapsCompasses,
    /// The chests of small keys moved.
    pub(crate) keys: bool,
    /// Ganon's Castle's boss key chest moved: with the small keys, or once
    /// a goal gives the key.
    pub(crate) ganon: bool,
    /// The chests of the temples' boss keys moved.
    pub(crate) bosses: bool,
}

impl Let {
    pub(crate) fn of(new_game: &NewGame) -> Self {
        Self {
            maps: maps_move(new_game),
            keys: new_game.keys.moved(),
            ganon: new_game.keys.moved() || new_game.ganons_boss_key.preset().is_some(),
            bosses: new_game.boss_keys.moved(),
        }
    }
}

/// Whether the shuffle may deal `c`: true when [`left_out`] finds no reason
/// to keep it vanilla.
pub(crate) fn shuffleable(c: &ItemCheck, open: Let) -> bool {
    left_out(c, open).is_none()
}

/// Why `c` stays out of the shuffle, if it does.
pub(crate) fn left_out(c: &ItemCheck, open: Let) -> Option<LeftOut> {
    // Not the Treasure Chest Game's shop chests, but its prize.
    if !(crate::checks::is_chest(&c.holder) || gifts::is_gift(c)) {
        return Some(LeftOut::NotAHolder);
    }
    // Keys moved around can soft-lock, since logic doesn't count them.
    // Keys Link starts with aren't moved: their chests bring a rupee.
    let moves =
        open.maps.moved() && MAPS_COMPASSES.iter().any(|d| **d == *c.item) || key_moves(c, open);
    if c.item.starts_with("Item_Dungeon_") && !moves {
        return Some(LeftOut::Setting);
    }
    if dampe::REPEAT_CHESTS.holds(c.hash) || pickups::seats::OVER_GROTTOS.holds(c.hash) {
        return Some(LeftOut::Maintainer);
    }
    // Minigame events pick the outcome themselves, bar the prize chests.
    let minigame = c
        .get_event
        .as_deref()
        .is_some_and(|e| e.starts_with("MiniGame_"));
    (minigame && !gifts::is_prize(c)).then_some(LeftOut::Narrowed(Narrowing::Minigame))
}

/// Whether `c` holds its own item on every seed: the maintainer's call,
/// written in a spec. Unlike [`left_out`] it stays a check — on the map, the
/// tracker and the spoiler, and a giver in the AP export — and only its item
/// leaves the pool (`shuffle::Dealer::pool`). Bonooru's song, which the game
/// grants at one node on his adult path and nowhere a check could stand
/// (issue #1402, EIE row 26).
pub(crate) fn stays_vanilla(c: &ItemCheck) -> bool {
    gifts::of(c).is_some_and(|g| g.flow == actor::NPC_BONOORU)
}

/// Whether `c` holds a dungeon key its setting moves: a small key with
/// `keys`, a temple's boss key with `boss-keys`, and Ganon's Castle's with
/// `keys` or its goal.
fn key_moves(c: &ItemCheck, open: Let) -> bool {
    match &*c.item {
        i if i == keys::SMALL => open.keys,
        i if i == keys::BOSS && keys::boss_chest_with_smalls(&c.area) => open.ganon,
        i if i == keys::BOSS => open.bosses,
        _ => false,
    }
}

/// Whether `item` asks on `check`, which a gift can't answer unless it
/// asks the pouch first. Nothing asks of an NPC gift, a scrub, a cow, a fish or a sign:
/// each puts the pouch questions in front of its grant (`gifts::levels`).
/// A prize chest is a chest to the hook, which gives a line's level there
/// and swaps a Red Rupee copy for ammo (`ammo::line`). A shop slot shows
/// each step on a shelf of its own (`shops::steps`), and a pickup in a
/// placement of its own (`pickups::steps`). The Goron pot has a stand-in
/// per step, and the hook holds Link's (`goron_pot`).
pub(crate) fn asks_at(check: &ItemCheck, item: &str, progressive: bool) -> bool {
    let picks = gifts::of(check).is_some()
        || scrubs::of(check).is_some()
        || cows::is_cow(check)
        || crate::fish::is_fish(check)
        || crate::signs::is_sign(check)
        || crate::fairies::is_fairy(check)
        || shops::is_shop(check)
        || gifts::is_prize(check)
        || pickups::is_pickup(check)
        || crate::goron_pot::is_pot(check);
    !picks && levels::asks(item, crate::progressive::Lines::widest(progressive))
}

/// Whether `check` may hold `item`: a gift can't hold one that asks. A
/// key copy goes in any chest or gift
/// (NPC, shop, scrub, cow, prize chest or pickup), whose gets the hook
/// credits as Link gets them (the pouch add, or the pickup window). Each
/// kind was proven live (stage 1 of the every-item-everywhere spec).
pub(crate) fn allowed(check: &ItemCheck, item: &str, progressive: bool) -> bool {
    refusal(check, item, progressive).is_none()
}

/// Why `check` may not hold `item`, if it may not.
pub fn refusal(check: &ItemCheck, item: &str, progressive: bool) -> Option<Narrowing> {
    let gift = gifts::is_gift(check);
    if gift && asks_at(check, item, progressive) {
        return Some(Narrowing::AsksPouch);
    }
    let credited = gift || crate::checks::is_chest(&check.holder);
    (!credited && keys::is_shuffled(item)).then_some(Narrowing::Uncredited)
}

/// The dungeons a map or compass may be dealt inside: the ten with a map and
/// compass (`map_copies::DUNGEONS`), plus the two key dungeons with neither,
/// the Gerudo Training Ground and Ganon's Castle.
pub(crate) fn is_dungeon(area: &str) -> bool {
    map_copies::DUNGEONS.iter().any(|d| **d == *area) || keys::dungeon_in(area).is_some()
}

/// Where the maps-compasses pick lets map and compass copy `item` land. True
/// for every other item, and for either under the picks that deal none.
pub(crate) fn lands(check: &ItemCheck, item: &str, open: Let) -> bool {
    if !map_copies::is_copy(item) {
        return true;
    }
    match open.maps {
        MapsCompasses::OwnDungeon => map_copies::dungeon(item).is_some_and(|d| **d == *check.area),
        MapsCompasses::AnyDungeon => is_dungeon(&check.area),
        MapsCompasses::Overworld => !is_dungeon(&check.area),
        _ => true,
    }
}

/// Whether `check` may hold `item`: what its holder can give it, and where
/// the maps-compasses pick lets a map or compass land. A region the player
/// picked is the every-item-everywhere spec's setting exception, so it never
/// enters [`refusal`]'s debt.
pub(crate) fn holds(check: &ItemCheck, item: &str, progressive: bool, open: Let) -> bool {
    allowed(check, item, progressive) && lands(check, item, open)
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::known::{actor, flag};
    use crate::{ammo, progressive};

    pub(crate) fn chest(hash: u64, item: &str) -> ItemCheck {
        ItemCheck {
            file: "Banc/Area/Map.bcett.byml.zs".into(),
            area: "Area".into(),
            hash,
            holder: actor::OBJ_T_BOX_A_02.to_string(),
            item: item.into(),
            filler: None,
            get_event: None,
            substitute: None,
            presence: None,
            watched: crate::checks::Watched::No,
            room: None,
        }
    }

    /// Nothing beyond plain chests.
    pub(crate) fn no() -> Let {
        Let {
            maps: MapsCompasses::Vanilla,
            keys: false,
            ganon: false,
            bosses: false,
        }
    }

    /// What a map or compass may be dealt inside: the twelve dungeons the two
    /// tables cover together, and nothing else.
    #[test]
    fn a_dungeon_is_one_of_the_twelve_maps_and_compasses_know() {
        needs_names!();
        for d in map_copies::DUNGEONS {
            assert!(is_dungeon(d), "{d}");
        }
        for d in keys::DUNGEONS {
            assert!(is_dungeon(d.name), "{}", d.name);
        }
        for area in [
            flag::KOKIRI_FOREST,
            flag::KAKARIKO_VILLAGE,
            flag::GERUDO_FORTRESS,
        ] {
            assert!(!is_dungeon(area), "{area}");
        }
    }

    /// Where each pick lets a map or compass copy land. No pick limits any
    /// other item.
    #[test]
    fn the_maps_pick_limits_where_a_copy_lands_and_nothing_else() {
        needs_names!();
        let copy = (map_copies::copies())
            .find(|c| map_copies::dungeon(c) == Some(flag::FOREST_TEMPLE))
            .unwrap();
        let at = |area: &Name| ItemCheck {
            area: area.get().into(),
            ..chest(1, &copy)
        };
        let open = |maps| Let { maps, ..no() };
        let (forest, castle, wood) = (
            at(flag::FOREST_TEMPLE),
            at(flag::INSIDE_GANON_CASTLE),
            at(flag::KOKIRI_FOREST),
        );
        for maps in [
            MapsCompasses::Vanilla,
            MapsCompasses::Start,
            MapsCompasses::Anywhere,
        ] {
            for check in [&forest, &castle, &wood] {
                assert!(lands(check, &copy, open(maps)), "{maps:?} {:?}", check.area);
            }
        }
        let own = open(MapsCompasses::OwnDungeon);
        assert!(lands(&forest, &copy, own));
        assert!(!lands(&castle, &copy, own));
        assert!(!lands(&wood, &copy, own));
        let any = open(MapsCompasses::AnyDungeon);
        assert!(lands(&castle, &copy, any));
        assert!(!lands(&wood, &copy, any));
        let out = open(MapsCompasses::Overworld);
        assert!(lands(&wood, &copy, out));
        assert!(!lands(&forest, &copy, out));
        for maps in [
            MapsCompasses::OwnDungeon,
            MapsCompasses::AnyDungeon,
            MapsCompasses::Overworld,
        ] {
            for check in [&forest, &castle, &wood] {
                assert!(lands(check, item::HOOKSHOT, open(maps)), "{maps:?}");
            }
        }
        // A gift in a dungeon can give a copy, so only the region keeps it
        // out.
        let gift = ItemCheck {
            hash: gifts::GIFTS[0].hash(),
            ..forest.clone()
        };
        assert!(allowed(&gift, &copy, false));
        assert!(!holds(&gift, &copy, false, out));
        assert!(holds(&gift, &copy, false, any));
    }

    #[test]
    fn a_cow_holds_a_line_item_and_ammo() {
        needs_names!();
        let cow = ItemCheck {
            holder: cows::HOLDER.into(),
            ..chest(1, "Item_A")
        };
        assert!(allowed(&cow, item::HOOKSHOT, true));
        assert!(allowed(&cow, item::BOMB_BUNDLE_SMALL, true));
    }

    /// The hook levels a prize chest's line as it does any chest's, and
    /// swaps its Red Rupee copy for ammo.
    #[test]
    fn a_prize_chest_holds_every_line_level_and_ammo() {
        needs_names!();
        for hash in gifts::PRIZE_CHESTS {
            let prize = ItemCheck {
                hash,
                ..chest(1, "Item_A")
            };
            for line in progressive::LINES {
                for &(level, _) in line.iter() {
                    assert!(allowed(&prize, level, true), "{level}");
                }
            }
            for (ammo, _) in ammo::NEEDS {
                assert!(allowed(&prize, ammo, true), "{ammo}");
                assert!(allowed(&prize, ammo, false), "{ammo}");
            }
        }
    }

    #[test]
    fn a_scrub_holds_every_lines_first_level_and_ammo() {
        needs_names!();
        let scrub = &crate::scrubs::checks()[0];
        for on in [false, true] {
            for line in progressive::LINES {
                assert!(allowed(scrub, line[0].0, on), "{}", line[0].0);
            }
            for (ammo, _) in ammo::NEEDS {
                assert!(allowed(scrub, ammo, on), "{ammo}");
            }
        }
    }

    #[test]
    fn a_shop_slot_holds_every_line_level_and_ammo() {
        needs_names!();
        let slot = ItemCheck {
            file: shops::FILE.into(),
            ..chest(1, "Item_A")
        };
        for on in [false, true] {
            for line in progressive::LINES {
                for &(level, _) in line.iter() {
                    assert!(allowed(&slot, level, on), "{level}");
                }
            }
            for (ammo, _) in ammo::NEEDS {
                assert!(allowed(&slot, ammo, on), "{ammo}");
            }
        }
    }

    #[test]
    fn a_pickup_holds_every_line_level_and_ammo_even_one_logic_watches() {
        needs_names!();
        let pot = ItemCheck {
            holder: actor::OBJ_POT_A_01.to_string(),
            ..chest(1, "Item_A")
        };
        let watched = ItemCheck {
            watched: crate::checks::Watched::Loud,
            ..pot.clone()
        };
        for on in [false, true] {
            for line in progressive::LINES {
                for &(level, _) in line.iter() {
                    assert!(allowed(&pot, level, on), "{level}");
                    assert!(allowed(&watched, level, on), "{level}");
                }
            }
            for (ammo, _) in ammo::NEEDS {
                assert!(allowed(&pot, ammo, on), "{ammo}");
                assert!(allowed(&watched, ammo, on), "{ammo}");
            }
        }
        assert!(allowed(&watched, item::HOOKSHOT, true));
    }

    /// A silver rupee or pouch goes wherever a key copy does.
    #[test]
    fn key_and_silver_copies_go_in_chests_and_every_gift() {
        needs_names!();
        let copies = [
            crate::key_tints::ring(1),
            crate::silver::rupee(1),
            crate::silver::pouch(1),
        ];
        for ring in &copies {
            let pot = ItemCheck {
                holder: actor::OBJ_POT_A_01.to_string(),
                ..chest(1, "Item_A")
            };
            let other = ItemCheck {
                holder: "Obj_P".into(),
                ..chest(1, "Item_A")
            };
            let saria = ItemCheck {
                hash: gifts::GIFTS[0].hash(),
                ..chest(1, "Item_A")
            };
            assert!(allowed(&chest(1, "Item_A"), ring, false));
            assert!(allowed(&saria, ring, false));
            assert!(allowed(&pot, ring, false));
            let prize = ItemCheck {
                hash: gifts::PRIZE_CHESTS[0],
                ..chest(1, "Item_A")
            };
            let cow = ItemCheck {
                holder: cows::HOLDER.to_string(),
                ..chest(1, "Item_A")
            };
            assert!(allowed(&prize, ring, false));
            assert!(allowed(&cow, ring, false));
            assert!(!allowed(&other, ring, false));
            assert!(allowed(&other, "Item_A", false));
            assert_eq!(refusal(&other, ring, false), Some(Narrowing::Uncredited));
        }
    }

    #[test]
    fn each_left_out_check_says_why() {
        needs_names!();
        let why = |c: &ItemCheck| left_out(c, no());
        let pot = ItemCheck {
            holder: actor::OBJ_POT_A_01.to_string(),
            ..chest(1, "Item_A")
        };
        let other = ItemCheck {
            holder: "Obj_P".into(),
            ..chest(1, "Item_A")
        };
        let game = ItemCheck {
            get_event: Some(flag::MINI_GAME_DAMPE_RACE_OPEN_GOAL_T_BOX.to_string()),
            ..chest(2, "Item_A")
        };
        assert_eq!(why(&chest(1, "Item_A")), None);
        assert_eq!(why(&pot), None);
        assert_eq!(why(&other), Some(LeftOut::NotAHolder));
        assert_eq!(
            why(&chest(1, item::DUNGEON_MAP.get())),
            Some(LeftOut::Setting)
        );
        // Nothing reads the Business Scrub Seed, so its chests are dealt.
        assert_eq!(why(&chest(1, item::SCRUB_BUSINESS_SEED.get())), None);
        assert_eq!(why(&game), Some(LeftOut::Narrowed(Narrowing::Minigame)));
        for placed in dampe::REPEAT_CHESTS
            .into_iter()
            .chain(pickups::seats::OVER_GROTTOS)
        {
            let repeat = ItemCheck {
                hash: placed.hash(),
                ..game.clone()
            };
            assert_eq!(why(&repeat), Some(LeftOut::Maintainer));
        }
    }

    /// Each key chest is dealt by its own setting: a small key's by Keys,
    /// a temple's boss key's by Boss Keys, Ganon's Castle's by Keys.
    #[test]
    fn each_key_chest_moves_with_its_own_setting() {
        needs_names!();
        let in_area = |area: &crate::known::Name, item: &crate::known::Name| ItemCheck {
            area: area.to_string(),
            ..chest(1, item.get())
        };
        let small = in_area(flag::FOREST_TEMPLE, item::DUNGEON_SMALL_KEY);
        let temple = in_area(flag::FOREST_TEMPLE, item::DUNGEON_BOSS_KEY);
        let castle = in_area(flag::INSIDE_GANON_CASTLE, item::DUNGEON_BOSS_KEY);
        let dealt = |keys, bosses| {
            let open = Let {
                keys,
                ganon: keys,
                bosses,
                ..no()
            };
            [&small, &temple, &castle].map(|c| shuffleable(c, open))
        };
        assert_eq!(dealt(false, false), [false, false, false]);
        assert_eq!(dealt(true, false), [true, false, true]);
        assert_eq!(dealt(false, true), [false, true, false]);
        assert_eq!(dealt(true, true), [true, true, true]);
    }

    #[test]
    fn only_the_three_prize_chests_of_the_minigames_are_dealt() {
        let minigame = |hash, holder: &str| ItemCheck {
            holder: holder.into(),
            get_event: Some(flag::MINI_GAME_DAMPE_RACE_OPEN_GOAL_T_BOX.to_string()),
            ..chest(hash, "Item_A")
        };
        for hash in gifts::PRIZE_CHESTS {
            assert!(shuffleable(
                &minigame(hash, actor::OBJ_HRL_CITY_SHOP_T_BOX_A_02),
                no()
            ));
        }
        assert!(!shuffleable(&minigame(3, actor::OBJ_T_BOX_A_02), no()));
        assert!(!shuffleable(
            &minigame(4, actor::OBJ_HRL_CITY_SHOP_T_BOX_A_02),
            no()
        ));
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let checks = crate::checks::scan(&romfs).unwrap();
        let games = |c: &&ItemCheck| {
            c.get_event
                .as_deref()
                .is_some_and(|e| e.starts_with("MiniGame_"))
        };
        let dealt: BTreeSet<u64> = (checks.iter().filter(games))
            .filter(|c| shuffleable(c, no()))
            .map(|c| c.hash)
            .collect();
        assert_eq!(dealt, BTreeSet::from(gifts::PRIZE_CHESTS));
    }

    #[test]
    fn every_vanilla_substitute_chest_is_shuffleable() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let checks = crate::checks::scan(&romfs).unwrap();
        let owned: std::collections::BTreeSet<_> = checks
            .iter()
            .filter(|c| c.substitute.is_some())
            .inspect(|c| assert!(shuffleable(c, no()), "{} {}", c.file, c.hash))
            .map(|c| c.hash)
            .collect();
        assert_eq!(owned.len(), 8);
    }
}
