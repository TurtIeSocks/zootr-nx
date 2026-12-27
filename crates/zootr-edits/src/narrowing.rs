//! What the shuffle may deal, and where: the checks it leaves out and the
//! items a check refuses, each with its reason. The shuffle only asks
//! whether there's a reason. The ledger reports which, numbered as in the
//! EIE spec's list of narrowings.

use crate::checks::ItemCheck;
use crate::dungeon::Dungeon;
use crate::keys::KeyModes;
use crate::known::{AreaName, ItemName, actor, item};
use crate::logic::scope::Inside;
#[cfg(test)]
use crate::settings::{BossKeys, DungeonKeys};
use crate::settings::{MapsCompasses, NewGame};
use crate::{dampe, gifts, keys, map_copies, pickups};
use oot_api::Holds;

/// One narrowing from the EIE spec's list: #1 and #8.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Narrowing {
    /// A key copy at a holder whose get the hook can't credit.
    Uncredited,
    /// A minigame's own event picks what it gives.
    Minigame,
}

impl Narrowing {
    /// Its number in the EIE spec's list.
    pub fn number(self) -> u8 {
        match self {
            Self::Uncredited => 1,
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
pub const MAPS_COMPASSES: [&ItemName; 2] = [item::DUNGEON_MAP, item::DUNGEON_COMPASS];

/// Where `new_game` deals maps and compasses, as copies. On a vanilla seed
/// each stays in the chest that held it, and a seed with its chests kept
/// reads so already ([`NewGame::maps`]).
pub fn maps_move(new_game: &NewGame) -> MapsCompasses {
    match new_game.vanilla {
        true => MapsCompasses::Vanilla,
        false => new_game.maps,
    }
}

/// What `shuffleable` lets in beyond the plain chests.
#[derive(Clone, Copy)]
pub struct Let {
    /// Maps and compasses: where they are, and where a copy may land.
    pub maps: MapsCompasses,
    /// The chests of small keys moved.
    pub keys: bool,
    /// Ganon's Castle's boss key chest moved: with the small keys, or once
    /// a goal gives the key.
    pub ganon: bool,
    /// The chests of the temples' boss keys moved.
    pub bosses: bool,
    /// How the keys are dealt, for the copies a pick keeps in their own
    /// dungeon.
    pub modes: KeyModes,
}

impl Let {
    pub fn of(new_game: &NewGame) -> Self {
        Self {
            maps: maps_move(new_game),
            keys: new_game.keys.moved(),
            ganon: new_game.keys.moved() || new_game.ganons_boss_key.preset().is_some(),
            bosses: new_game.boss_keys.moved(),
            modes: KeyModes::of(new_game),
        }
    }

    /// Whether a pick keeps any item to a region, so a deal has to know
    /// which dungeon each check is inside.
    pub fn pins_any(&self) -> bool {
        self.maps.pinned() || self.modes.keeps_inside()
    }

    /// How far ahead of the items that may go anywhere a pick has `item`
    /// dealt, since the filler would spend its region's checks first: a
    /// key copy kept in its own dungeon ahead of a map or compass copy a
    /// region pick pins, and nothing else at all.
    pub fn pins(&self, item: &ItemName) -> u8 {
        match self.modes.pinned(item) {
            Some(_) => 2,
            None => u8::from(self.maps.pinned() && map_copies::is_copy(item)),
        }
    }
}

/// Whether the shuffle may deal `c`: true when [`left_out`] finds no reason
/// to keep it vanilla.
pub fn shuffleable(c: &ItemCheck, open: Let) -> bool {
    left_out(c, open).is_none()
}

/// Why `c` stays out of the shuffle, if it does.
pub fn left_out(c: &ItemCheck, open: Let) -> Option<LeftOut> {
    // Not the Treasure Chest Game's shop chests, but its prize.
    if !(crate::checks::is_chest(&c.holder) || gifts::is_gift(c)) {
        return Some(LeftOut::NotAHolder);
    }
    // Keys moved around can soft-lock, since logic doesn't count them.
    // Keys Link starts with aren't moved: their chests bring a rupee.
    let moves =
        open.maps.moved() && MAPS_COMPASSES.iter().any(|d| **d == c.item) || key_moves(c, open);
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
pub fn stays_vanilla(c: &ItemCheck) -> bool {
    gifts::of(c).is_some_and(|g| g.flow == actor::NPC_BONOORU.flow())
}

/// Whether `c` holds a dungeon key its setting moves: a small key with
/// `keys`, a temple's boss key with `boss-keys`, and Ganon's Castle's with
/// `keys` or its goal.
fn key_moves(c: &ItemCheck, open: Let) -> bool {
    match &c.item {
        i if i == keys::SMALL => open.keys,
        i if i == keys::BOSS && keys::boss_chest_with_smalls(&c.area) => open.ganon,
        i if i == keys::BOSS => open.bosses,
        _ => false,
    }
}

/// Whether `check` may hold `item`. Every gift asks the pouch first where
/// an item needs it (`gifts::levels`, `shops::steps`, `pickups::steps`,
/// `goron_pot`), so none refuses one for that. A key copy goes in any chest
/// or gift (NPC, shop, scrub, cow, prize chest or pickup), whose gets the
/// hook credits as Link gets them (the pouch add, or the pickup window).
/// Each kind was proven live (stage 1 of the every-item-everywhere spec).
pub fn allowed(check: &ItemCheck, item: &ItemName) -> bool {
    refusal(check, item).is_none()
}

/// Why `check` may not hold `item`, if it may not.
pub fn refusal(check: &ItemCheck, item: &ItemName) -> Option<Narrowing> {
    let credited = gifts::is_gift(check) || crate::checks::is_chest(&check.holder);
    (!credited && keys::is_shuffled(item)).then_some(Narrowing::Uncredited)
}

/// Whether a map or compass dealt in `area` is inside a dungeon: any of
/// them, the two with neither included.
pub fn is_dungeon(area: &AreaName) -> bool {
    Dungeon::ALL.iter().any(|d| d.area() == *area)
}

/// Where the picks let `item` land, `inside` saying which dungeon each
/// check is in: a key copy kept in its own dungeon there
/// ([`KeyModes::pinned`]), and a map or compass copy where the
/// maps-compasses pick says. True for every other item, and for those
/// under the picks that pin none.
pub(crate) fn lands(check: &ItemCheck, item: &ItemName, open: Let, inside: &Inside) -> bool {
    let at = inside.dungeon(check.hash);
    if let Some(own) = open.modes.pinned(item) {
        return at == Some(own);
    }
    if !map_copies::is_copy(item) {
        return true;
    }
    match open.maps {
        MapsCompasses::OwnDungeon => at.is_some() && at == map_copies::dungeon(item),
        MapsCompasses::AnyDungeon => at.is_some(),
        MapsCompasses::Overworld => at.is_none(),
        _ => true,
    }
}

/// Whether `check` may hold `item`: what its holder can give it, and where
/// a pick lets it land ([`lands`]). A region the player picked is the
/// every-item-everywhere spec's setting exception, so it never enters
/// [`refusal`]'s debt.
pub fn holds(check: &ItemCheck, item: &ItemName, open: Let, inside: &Inside) -> bool {
    allowed(check, item) && lands(check, item, open, inside)
}

#[cfg(test)]
pub(crate) mod tests {
    use crate::checks::chest;
    use std::collections::BTreeSet;

    use super::*;
    use crate::known::{AreaName, area, flow};
    use crate::{cows, scrubs, shops};

    /// Nothing beyond plain chests.
    pub(crate) fn no() -> Let {
        Let {
            maps: MapsCompasses::Vanilla,
            keys: false,
            ganon: false,
            bosses: false,
            modes: KeyModes::default(),
        }
    }

    /// What a map or compass may be dealt inside: the twelve dungeons, and
    /// nothing else.
    #[test]
    fn a_map_or_compass_may_be_dealt_inside_any_of_the_twelve_dungeons() {
        needs_names!();
        for d in Dungeon::ALL {
            assert!(is_dungeon(&d.area()), "{d}");
        }
        for area in [
            area::KOKIRI_FOREST,
            area::KAKARIKO_VILLAGE,
            area::GERUDO_FORTRESS,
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
            .find(|c| map_copies::dungeon(c) == Some(Dungeon::ForestTemple))
            .unwrap();
        let at = |hash: u64, area: &AreaName| ItemCheck {
            area: *area,
            ..chest(hash, &copy)
        };
        let open = |maps| Let { maps, ..no() };
        let (forest, castle, wood, hand) = (
            at(1, area::FOREST_TEMPLE),
            at(2, area::INSIDE_GANON_CASTLE),
            at(3, area::KOKIRI_FOREST),
            at(4, area::DESERT_COLOSSUS),
        );
        // The list says where a check is, whatever its area: a ledge only
        // the temple's exits reach is the temple's.
        let (temple, tower) = (Dungeon::ForestTemple, Dungeon::GanonsCastle);
        let gift = gifts::GIFTS[0].hash();
        let inside = &Inside::from_iter([(1, temple), (2, tower), (4, temple), (gift, temple)]);
        let lands = |c: &ItemCheck, i: &ItemName, open| lands(c, i, open, inside);
        let holds = |c: &ItemCheck, i: &ItemName, open| holds(c, i, open, inside);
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
        assert!(lands(&forest, &copy, own) && lands(&hand, &copy, own));
        assert!(!lands(&castle, &copy, own));
        assert!(!lands(&wood, &copy, own));
        let any = open(MapsCompasses::AnyDungeon);
        assert!(lands(&castle, &copy, any) && lands(&hand, &copy, any));
        assert!(!lands(&wood, &copy, any));
        let out = open(MapsCompasses::Overworld);
        assert!(lands(&wood, &copy, out));
        assert!(!lands(&forest, &copy, out) && !lands(&hand, &copy, out));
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
            hash: gift,
            ..forest.clone()
        };
        assert!(allowed(&gift, &copy));
        assert!(!holds(&gift, &copy, out));
        assert!(holds(&gift, &copy, any));
    }

    /// A key a pick keeps in its own dungeon lands only at that dungeon's
    /// checks, and is dealt ahead of a pinned map. With the pick off it
    /// lands anywhere.
    #[test]
    fn a_key_kept_inside_lands_only_at_its_dungeons_checks() {
        needs_names!();
        let (forest, water) = (Dungeon::ForestTemple, Dungeon::WaterTemple);
        let [ring, boss] = [keys::ring(forest), keys::boss_copy(forest)];
        let map = (map_copies::copies())
            .find(|c| map_copies::dungeon(c) == Some(forest))
            .unwrap();
        let inside = &Inside::from_iter([(1, forest), (2, water)]);
        let [own, other, out] = [1, 2, 3].map(|hash| chest(hash, &ring));
        let open = |smalls, bosses| Let {
            maps: MapsCompasses::OwnDungeon,
            modes: KeyModes::fixed(match smalls {
                true => DungeonKeys::OwnDungeon,
                false => DungeonKeys::Anywhere,
            })
            .with_bosses(match bosses {
                true => BossKeys::OwnDungeon,
                false => BossKeys::Anywhere,
            }),
            ..no()
        };
        let lands = |c, i, open| lands(c, i, open, inside);
        for (smalls, bosses) in [(false, false), (true, false), (false, true), (true, true)] {
            let open = open(smalls, bosses);
            for (item, kept) in [(&ring, smalls), (&boss, bosses)] {
                assert!(lands(&own, item, open));
                assert_eq!(lands(&other, item, open), !kept, "{item}");
                assert_eq!(lands(&out, item, open), !kept, "{item}");
                assert_eq!(open.pins(item), if kept { 2 } else { 0 }, "{item}");
            }
            assert_eq!(open.pins(&map), 1);
            assert_eq!(open.pins(item::HOOKSHOT), 0);
            assert!(open.pins_any());
        }
        assert!(!no().pins_any());
    }

    /// A key copy goes in a chest and in every kind of gift, and a silver
    /// rupee or pouch wherever a key copy does. A holder that's neither
    /// takes any other item.
    #[test]
    fn key_and_silver_copies_go_in_chests_and_every_gift() {
        needs_names!();
        let held = |holder: &str| ItemCheck {
            holder: holder.into(),
            ..chest(1, &ItemName::of("Item_A"))
        };
        let gift = |hash: u64| ItemCheck {
            hash,
            ..chest(1, &ItemName::of("Item_A"))
        };
        let takes = [
            chest(1, &ItemName::of("Item_A")),
            gift(gifts::GIFTS[0].hash()),
            gift(gifts::PRIZE_CHESTS[0]),
            held(actor::OBJ_POT_A_01.get()),
            held(cows::HOLDER),
            scrubs::checks()[0].clone(),
            ItemCheck {
                file: shops::FILE.into(),
                ..chest(1, &ItemName::of("Item_A"))
            },
        ];
        let other = held("Obj_P");
        for copy in [
            crate::keys::ring(Dungeon::BottomOfTheWell),
            crate::silver::rupee(1),
            crate::silver::pouch(1),
        ] {
            for check in &takes {
                assert!(allowed(check, &copy), "{copy} at {}", check.holder);
            }
            assert_eq!(refusal(&other, &copy), Some(Narrowing::Uncredited));
        }
        assert!(allowed(&other, &ItemName::of("Item_A")));
    }

    #[test]
    fn each_left_out_check_says_why() {
        needs_names!();
        let why = |c: &ItemCheck| left_out(c, no());
        let pot = ItemCheck {
            holder: actor::OBJ_POT_A_01.to_string(),
            ..chest(1, &ItemName::of("Item_A"))
        };
        let other = ItemCheck {
            holder: "Obj_P".into(),
            ..chest(1, &ItemName::of("Item_A"))
        };
        let game = ItemCheck {
            get_event: Some(flow::MINI_GAME_DAMPE_RACE_OPEN_GOAL_T_BOX.to_string()),
            ..chest(2, &ItemName::of("Item_A"))
        };
        assert_eq!(why(&chest(1, &ItemName::of("Item_A"))), None);
        assert_eq!(why(&pot), None);
        assert_eq!(why(&other), Some(LeftOut::NotAHolder));
        assert_eq!(why(&chest(1, item::DUNGEON_MAP)), Some(LeftOut::Setting));
        // Nothing reads the Business Scrub Seed, so its chests are dealt.
        assert_eq!(why(&chest(1, item::SCRUB_BUSINESS_SEED)), None);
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
        let in_area = |area: &AreaName, item: &ItemName| ItemCheck {
            area: *area,
            ..chest(1, item)
        };
        let small = in_area(area::FOREST_TEMPLE, item::DUNGEON_SMALL_KEY);
        let temple = in_area(area::FOREST_TEMPLE, item::DUNGEON_BOSS_KEY);
        let castle = in_area(area::INSIDE_GANON_CASTLE, item::DUNGEON_BOSS_KEY);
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
            get_event: Some(flow::MINI_GAME_DAMPE_RACE_OPEN_GOAL_T_BOX.to_string()),
            ..chest(hash, &ItemName::of("Item_A"))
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
