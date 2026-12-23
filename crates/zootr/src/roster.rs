//! Every check there is, and the ones a seed's settings deal. A kind of
//! check is a line here: its own module lists its holders.

use anyhow::Result;
use ounce_romfs::Romfs;

use crate::checks::{self, ItemCheck};
use crate::settings::{NewGame, Setting};
use crate::{carpenters, cows, fairies, fish, gifts, goron_pot, pickups, scrubs, shops, signs};

/// Every check: placed actors, then gifts, then scrubs.
pub fn all(romfs: &Romfs) -> Result<Vec<ItemCheck>> {
    // Pickups deals the placed holders it knows, like pots, by setting.
    let (mut out, rooms) = checks::scan_rooms(romfs)?;
    out.retain(|c| !pickups::is_pickup(c));
    out.extend(gifts::checks());
    out.extend(scrubs::checks().into_iter().map(|c| ItemCheck {
        room: rooms.get(&c.hash).copied(),
        ..c
    }));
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
    // The Boss Rush's rest room chests, the remix's only checks, wait on
    // their setting.
    let boss_rush = new_game.on.has(Setting::BossRushChests);
    out.retain(|c| {
        (boss_rush || !c.file.starts_with(pickups::REMIX))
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
    out.retain(|c| !(new_game.fortress_keys.moved() && carpenters::keys::is_carried(c)));
    let pickups = pickups::dealt(romfs, new_game)?;
    out.extend(pickups::variants::checks(pickups)?);
    out.retain(|c| !carpenters::keys::freed_thief(c, new_game.gerudo_fortress));
    if new_game.on.has(Setting::Freestanding) {
        out.push(goron_pot::check());
    }
    out.extend(cows::dealt(romfs, new_game.on.has(Setting::Cows))?);
    out.extend(fish::dealt(romfs, new_game.on.has(Setting::Fishsanity))?);
    out.extend(signs::dealt(romfs, new_game.on.has(Setting::Signs))?);
    out.extend(fairies::dealt(romfs, new_game.on.has(Setting::Fairies))?);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use anyhow::Context;
    use ounce_romfs::ActorPack;

    use super::*;
    use crate::actors::{MODEL, POUCH, Tables, component, path_of, resolved, row};
    use crate::known::{Name, actor, field, item};
    use crate::progressive::Lines;

    #[test]
    fn the_boss_rush_chests_are_dealt_only_with_their_setting() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = all(&romfs).unwrap();
        // Each remix check dealt, and how many are the rest room's chests.
        let remix = |game: &NewGame| {
            let dealt = dealt_of(&romfs, all.clone(), game).unwrap();
            let remix: Vec<_> = (dealt.into_iter())
                .filter(|c| c.file.starts_with(crate::pickups::REMIX))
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
        assert_eq!(remix(&game).1, 10);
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
        let mut checks = all(&romfs).unwrap();
        checks.extend(crate::pickups::every(&romfs).unwrap());
        let mut held: Vec<_> = checks.iter().map(|c| c.item.as_str()).collect();
        held.sort();
        held.dedup();
        let ammo: Vec<_> = (held.into_iter())
            .filter(|i| {
                let item = crate::items::get(&romfs, i).unwrap();
                item.is_some_and(|it| it.category() == "ammo")
            })
            .collect();
        assert!(ammo.contains(&actor::OBJ_ARROW_BUNDLE_SMALL.get()));
        for i in ammo {
            assert!(
                crate::ammo::need(i, Lines::widest(false)).is_some(),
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
        let mut items: Vec<String> = all(&romfs).unwrap().into_iter().map(|c| c.item).collect();
        items.extend([
            actor::T_BOX_RUPEE_BLUE.to_string(),
            actor::T_BOX_RUPEE_RED.to_string(),
        ]);
        items.sort();
        items.dedup();
        let mut unable = Vec::new();
        for item in &items {
            let ok = (|| -> Result<()> {
                let pack = ActorPack::load(&romfs, item)?;
                let param = pack
                    .actor_param()?
                    .with_context(|| format!("no {}", field::ACTOR_PARAM))?;
                component(&param, MODEL).context("no model")?;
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

    /// The items every kind of check holds: placed holders (pots and the
    /// rest), gifts, scrubs, every shop slot, cows and signs.
    fn check_items(romfs: &Romfs) -> Vec<String> {
        let slots = crate::shops::slots(romfs).unwrap();
        let checks = (crate::checks::scan(romfs).unwrap().into_iter())
            .chain(crate::gifts::checks())
            .chain(crate::scrubs::checks())
            .chain(crate::shops::checks(&slots, crate::shops::Counts::EVERY))
            .chain(crate::cows::dealt(romfs, true).unwrap())
            .chain(crate::signs::dealt(romfs, true).unwrap());
        let mut items: Vec<String> = checks.map(|c| c.item).collect();
        items.sort();
        items.dedup();
        items
    }

    #[test]
    fn every_item_a_check_holds_is_held_up_in_its_get() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let items = check_items(&romfs);
        for u in crate::held::UNBOUND {
            assert!(items.iter().any(|i| *i == **u), "{u} is in no check");
        }
        let unbound = crate::held::fixture::empty_handed(&romfs, &items);
        assert!(unbound.is_empty(), "held up empty-handed: {unbound:?}");
    }

    /// What a chest may be dealt that isn't held up to turn: the
    /// Scarecrow's Song never reaches the pool (#1402), and bugs (a bush's
    /// drop) are a critter that flies off, not an item held up.
    const NOT_HELD: [&Name; 2] = [item::MELODY_SCARECROW_SONG, actor::ANIMAL_INSECT];

    /// Whatever a chest is dealt, what it drops turns in the get: the
    /// item's own actor, or its get copy (#912, #1692).
    #[test]
    fn every_item_a_check_holds_turns_in_a_chest_s_get() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut items = check_items(&romfs);
        items.retain(|i| !NOT_HELD.iter().any(|n| **n == **i));
        let still = crate::held::fixture::still(&romfs, &items);
        assert!(still.is_empty(), "held up still: {still:?}");
    }
}
