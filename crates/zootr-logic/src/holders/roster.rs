//! The checks a seed's settings deal, and every check any of them can. A
//! kind of check is a line here: its own module lists its holders.

use anyhow::Result;
use ounce_romfs::Romfs;

use crate::checks::{self, ItemCheck};
use crate::holders::links::Links;
use crate::holders::{
    carpenters, cows, dream, fairies, fish, gifts, goron_pot, pickups, scrubs, shops, signs,
};
use crate::settings::{NewGame, Setting};

/// The checks to deal from: placed actors, then gifts, then scrubs.
/// Pickups, shops, cows, fish, signs, fairies and the Goron pot join in
/// [`dealt_of`], by setting.
pub fn all(romfs: &Romfs) -> Result<Vec<ItemCheck>> {
    // Pickups deals the placed holders it knows, like pots, by setting.
    let (mut out, rooms) = checks::scan_rooms(romfs)?;
    out.retain(|c| !pickups::is_pickup(c) && !dream::is_left(c));
    out.extend(gifts::checks());
    out.extend(scrubs::checks().into_iter().map(|c| ItemCheck {
        room: rooms.get(&c.hash).copied(),
        ..c
    }));
    Ok(out)
}

/// Every check some setting deals, of every kind.
pub fn every(romfs: &Romfs) -> Result<Vec<ItemCheck>> {
    let mut out = all(romfs)?;
    out.extend(pickups::every(romfs)?);
    out.extend(shops::checks(&shops::slots(romfs)?, shops::Counts::EVERY));
    out.extend(cows::checks(&cows::find(romfs)?));
    out.extend(fish::checks(&fish::find(romfs)?));
    out.extend(signs::checks(&signs::find(romfs)?));
    out.extend(fairies::checks(&fairies::find(romfs)?));
    out.push(goron_pot::check());
    Ok(out)
}

/// The checks `new_game`'s settings deal.
pub fn dealt(romfs: &Romfs, new_game: &NewGame) -> Result<Vec<ItemCheck>> {
    dealt_of(romfs, all(romfs)?, new_game)
}

/// [`dealt`] from what [`all`] gave, so asking for several settings reads
/// the placed actors once.
pub fn dealt_of(
    romfs: &Romfs,
    mut out: Vec<ItemCheck>,
    new_game: &NewGame,
) -> Result<Vec<ItemCheck>> {
    out.retain(|c| {
        dream::dealt(c, new_game)
            && scrubs::of(c).is_none_or(|s| s.dealt(new_game.scrubs))
            && gifts::of(c).is_none_or(|g| g.dealt(&new_game.on))
            // A Vanilla+ game's ice-trap chest is the trap, and holds nothing.
            && (new_game.randomized || c.holder != **checks::TRAP_CHEST)
    });
    if new_game.shop_slots.is_some() {
        let slots = shops::slots(romfs)?;
        let counts = shops::Counts::of(new_game);
        out.extend(shops::checks(&slots, counts));
    }
    out.retain(|c| !(new_game.fortress_keys.moved() && carpenters::is_carried(c)));
    let pickups = pickups::dealt(romfs, new_game)?;
    out.extend(pickups::variants::checks(pickups)?);
    out.retain(|c| !carpenters::freed_thief(c, new_game.gerudo_fortress));
    if new_game.on.has(Setting::Freestanding) {
        out.push(goron_pot::check());
    }
    if new_game.on.has(Setting::Cows) {
        out.extend(cows::checks(&cows::find(romfs)?));
    }
    if new_game.on.has(Setting::Fishsanity) {
        out.extend(fish::checks(&fish::find(romfs)?));
    }
    if new_game.on.has(Setting::Signs) {
        let signs = signs::checks(&signs::find(romfs)?);
        out.extend(pickups::variants::checks(signs)?);
    }
    if fairies::any_dealt(&new_game.on) {
        let all = fairies::find(romfs)?;
        out.extend(fairies::checks(fairies::dealt(&all, &new_game.on)));
    }
    Links::of(new_game).fold(out)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use anyhow::Context;
    use ounce_romfs::ActorPack;

    use super::*;
    use crate::actors::{MODEL, POUCH, Tables, component, path_of, resolved, row};
    use crate::items::Category;
    use crate::known::{ItemName, actor, item};
    use crate::progressive::Lines;
    use crate::settings::{At, DungeonRewards, GerudoFortress, Scrubs, ShopSlots, Words};

    #[test]
    fn the_boss_rush_chests_are_dealt_only_with_their_setting() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = all(&romfs).unwrap();
        // The remix checks dealt, and how many are the rest room's chests.
        let remix = |game: &NewGame| {
            let dealt = dealt_of(&romfs, all.clone(), game).unwrap();
            let remix: Vec<_> = (dealt.into_iter())
                .filter(|c| c.file.starts_with(crate::holders::pickups::REMIX))
                .collect();
            let room = crate::known::map::BOSS_RUSH_INTERVAL_ROOM.get();
            let chests = (remix.iter())
                .filter(|c| c.file.contains(room) && c.holder == actor::OBJ_T_BOX_A_01)
                .count();
            (remix.len(), chests)
        };
        let mut game = NewGame::default();
        assert_eq!(remix(&game), (0, 0));
        game.on.insert(Setting::BossRushChests);
        assert_eq!(remix(&game), (10, 10));
    }

    /// What breaks in the Dream World takes its own setting and its kind's,
    /// and the Gerudo Thief's room a fortress with a thief in it.
    #[test]
    fn dream_world_breakables_are_dealt_with_their_setting_and_kind() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = all(&romfs).unwrap();
        let count = |on: &[Setting], fortress| {
            let game = NewGame {
                on: Words::of(on.iter().map(|&s| At::On(s))),
                gerudo_fortress: fortress,
                ..Default::default()
            };
            let dealt = dealt_of(&romfs, all.clone(), &game).unwrap();
            dealt.iter().filter(|c| dream::is_check(c)).count()
        };
        use GerudoFortress::{Freed, Normal};
        use Setting::{BossRushChests, Crates, DreamBreakables, Grass, Pots};
        assert_eq!(count(&[Pots, Crates, Grass], Normal), 0);
        assert_eq!(count(&[Pots, Crates, Grass, BossRushChests], Normal), 10);
        assert_eq!(count(&[DreamBreakables], Normal), 0);
        assert_eq!(count(&[DreamBreakables, Pots], Normal), 22);
        assert_eq!(count(&[DreamBreakables, Crates], Normal), 2);
        assert_eq!(count(&[DreamBreakables, Grass], Normal), 11);
        let every = [DreamBreakables, Pots, Crates, Grass];
        assert_eq!(count(&every, Normal), 35);
        // Three pots and two crates wait on a thief.
        assert_eq!(count(&every, Freed), 30);
    }

    /// How many checks each setting adds to a game that deals none of its
    /// kind, and that it takes none away.
    #[test]
    fn each_setting_deals_its_own_checks() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = all(&romfs).unwrap();
        let hashes = |game: &NewGame| -> BTreeSet<u64> {
            let dealt = dealt_of(&romfs, all.clone(), game).unwrap();
            dealt.iter().map(|c| c.hash).collect()
        };
        let off = hashes(&NewGame::default());
        let adds = |game: NewGame| {
            let on = hashes(&game);
            assert!(off.is_subset(&on), "{game:?} takes a check away");
            on.len() - off.len()
        };
        // With the 100-token reward on, as it is unless turned off.
        let on = |setting: At| {
            adds(NewGame {
                on: Words::of([setting, At::On(Setting::HundredTokenReward)]),
                ..Default::default()
            })
        };
        let gifts = |setting: At| {
            let of = |g: &&gifts::Gift| g.setting == Some(setting);
            gifts::GIFTS.iter().filter(of).count()
        };
        // Rocks deal the boulders too, and pots the flying ones.
        let counts = [
            (Setting::BeanSproutFairies, 20),
            (Setting::BossHearts, 8),
            (Setting::Bushes, 160),
            (Setting::Cows, 8),
            (Setting::Crates, 33),
            (Setting::FairyFountainFairies, 56),
            (Setting::Fishsanity, 38),
            (Setting::Freestanding, 15),
            (Setting::GossipStoneFairies, 81),
            (Setting::GoldSkulltulas, 100),
            (Setting::Grass, 126),
            (Setting::TallGrass, 8),
            (Setting::FieldGrass, 26),
            (Setting::Hives, 21),
            (Setting::LooseFairies, 30),
            (Setting::Pots, 531),
            (Setting::Rocks, 258),
            (Setting::SongSpotFairies, 12),
            (Setting::Signs, 146),
            (Setting::Trees, 51),
        ];
        assert_eq!(counts.map(|(s, _)| (s, on(At::On(s)))), counts);
        for setting in [
            At::On(Setting::Merchants),
            At::On(Setting::Songs),
            At::On(Setting::TradeChain),
            DungeonRewards::Anywhere.at(),
        ] {
            assert_eq!(on(setting), gifts(setting), "{setting}");
            assert!(gifts(setting) > 0, "{setting}");
        }
        // The Fire Arrows and Ruto's letter lie by the lake, given by no one.
        let npc = At::On(Setting::NpcGifts);
        assert_eq!(on(npc), gifts(npc) + 2);
        let scrubs = adds(NewGame {
            scrubs: Scrubs::All,
            ..Default::default()
        });
        assert_eq!(scrubs, scrubs::SCRUBS.len());
        let shops = adds(NewGame {
            shop_slots: Some(ShopSlots::Four),
            ..Default::default()
        });
        assert_eq!(shops, 32);
    }

    /// `checks` keeps a scrub's room by its actor's name, not knowing which
    /// ones are checks.
    #[test]
    fn a_scrub_is_in_the_room_its_map_puts_it_in() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut placed = std::collections::HashMap::new();
        for (_, doc) in checks::bancs(&romfs).unwrap() {
            for actor in checks::actors(&doc.unwrap().root).unwrap() {
                let scrub = checks::hash_of(actor).filter(|h| scrubs::at(*h).is_some());
                if let (Some(hash), Some(room)) = (scrub, checks::room_of(actor)) {
                    placed.insert(hash, room);
                }
            }
        }
        assert!(!placed.is_empty());
        for c in all(&romfs)
            .unwrap()
            .iter()
            .filter(|c| scrubs::of(c).is_some())
        {
            assert_eq!(c.room, placed.get(&c.hash).copied(), "{}", c.hash);
        }
    }

    /// Arrows and seeds wait for their weapon whatever holds them: every
    /// ammo item a check holds in the game has its row.
    #[test]
    fn every_ammo_a_check_holds_has_a_row() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut held: Vec<_> = every(&romfs).unwrap().iter().map(|c| c.item).collect();
        held.sort();
        held.dedup();
        let ammo: Vec<_> = (held.into_iter())
            .filter(|i| {
                let item = crate::items::get(&romfs, i).unwrap();
                item.is_some_and(|it| it.category() == Category::Ammo)
            })
            .collect();
        assert!(ammo.contains(item::OBJ_ARROW_BUNDLE_SMALL));
        for i in ammo {
            assert!(
                crate::ammo::need(&i, Lines::widest(false)).is_some(),
                "{i} has no row"
            );
        }
    }

    #[test]
    fn every_pool_item_can_stand_in() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let tables = Tables::load(&romfs).unwrap();
        let mut items: Vec<ItemName> = every(&romfs).unwrap().into_iter().map(|c| c.item).collect();
        items.extend([*item::T_BOX_RUPEE_BLUE, *item::T_BOX_RUPEE_RED]);
        // A silver rupee's pack is the seed's to make.
        items.retain(|i| !crate::holders::silver::is_copy(i));
        items.sort();
        items.dedup();
        let mut unable = Vec::new();
        for item in &items {
            let ok = (|| -> Result<()> {
                let pack = ActorPack::load(&romfs, item)?;
                component(&pack.param()?, MODEL).context("no model")?;
                resolved(&pack, &path_of(&pack, POUCH)?)?;
                row(&tables.actor, item)?;
                row(&tables.pouch, item)?;
                Ok(())
            })();
            if let Err(e) = ok {
                unable.push(format!("{item}: {e:#}"));
            }
        }
        assert!(unable.is_empty(), "{unable:#?}");
    }
}
