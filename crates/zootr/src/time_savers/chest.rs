//! The Treasure Chest Game's every pick wins. Each of its 5 rooms holds a
//! pair of chests, linked to each other: the hit, which runs the hit event
//! (the key, and one more hit) and shows the game's key, and the miss, which
//! runs the miss event (the run ends) and shows a rupee. The room's logic
//! graph only swaps the pair's sides. Each miss chest takes its partner's
//! get event and both its drop fields, so both chests of a room are the
//! hit. The prize chest, the check, is left alone.

use anyhow::{Context, Result, bail, ensure};
use oot_api::Placement;
use ounce_formats::Byml;
use ounce_romfs::Romfs;

use crate::checks::{self, DROP_ACTOR, DYNAMIC, GYAML, hash_of, load_banc, str_field};
use crate::known::{Name, actor, field, flag, flow, map};

/// The miss chest of each room, first to last.
pub(super) const MISSES: [Placement; 5] = [
    Placement::MarketTreasureChestGameMissChest1,
    Placement::MarketTreasureChestGameMissChest2,
    Placement::MarketTreasureChestGameMissChest3,
    Placement::MarketTreasureChestGameMissChest4,
    Placement::MarketTreasureChestGameMissChest5,
];

/// A hit chest's fields a miss takes: the event it runs, what it gives,
/// and what it shows.
const TAKEN: [&Name; 3] = [field::GET_EVENT_NAME, DROP_ACTOR, field::DROP_VIEW_ACTOR];

/// The Banc file the game's chests are placed in.
fn file() -> String {
    format!(
        "Banc/{}/{}_Static.bcett.byml.zs",
        flag::MARKET,
        map::MARKET_CHILD
    )
}

/// The placement fields making each room's miss chest its hit.
pub(super) fn fields(romfs: &Romfs) -> Result<Vec<String>> {
    let doc = load_banc(romfs, &file())?;
    hits(checks::actors(&doc.root)?)
}

/// `key` of `chest`'s dynamic fields.
fn dynamic<'a>(chest: &'a Byml, key: &str) -> Option<&'a str> {
    str_field(chest.as_map().ok()?.get(DYNAMIC)?, key)
}

/// The placements `chest` links to.
fn linked(chest: &Byml) -> Vec<u64> {
    let links = chest.as_map().ok().and_then(|m| m.get("Links"));
    let links = links.and_then(|l| l.as_array().ok()).map_or(&[][..], |l| l);
    (links.iter())
        .filter_map(|l| l.as_map().ok()?.get("Dst")?.as_int::<u64>().ok())
        .collect()
}

/// The fields giving each miss chest in `actors` its partner's: the
/// chest of its own kind it links to, which holds the key.
fn hits(actors: &[Byml]) -> Result<Vec<String>> {
    let placed = |h: u64| actors.iter().find(|a| hash_of(a) == Some(h));
    let miss = flow::MINIGAME_CHOICE_TREASURE_OPEN_MISS_TREASURE_BOX.get();
    let key = actor::OBJ_MINI_GAME_SMALL_KEY.get();
    let mut out = Vec::new();
    for hash in MISSES.map(|p| p.hash()) {
        let chest = placed(hash).with_context(|| format!("no chest game chest {hash}"))?;
        let runs = dynamic(chest, field::GET_EVENT_NAME.get());
        ensure!(
            runs == Some(miss),
            "chest {hash} runs {runs:?}, not the miss"
        );
        let kind = str_field(chest, GYAML);
        let partners: Vec<&Byml> = (linked(chest).into_iter())
            .filter_map(placed)
            .filter(|a| str_field(a, GYAML) == kind)
            .collect();
        let [hit] = partners[..] else {
            bail!("chest {hash} links {} chests, not one", partners.len());
        };
        let holds = dynamic(hit, DROP_ACTOR.get());
        ensure!(holds == Some(key), "chest {hash}'s partner holds {holds:?}");
        for name in TAKEN {
            let value = dynamic(hit, name.get());
            let value = value.with_context(|| format!("chest {hash}'s partner has no {name}"))?;
            out.push(format!("{hash}.{DYNAMIC}.{name}={value}"));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use oot_api::Check;

    use super::super::tests::on;
    use super::*;
    use crate::settings::Setting;

    /// The prize chest, the game's check.
    const PRIZE: u64 = Check::MarketTreasureChestGameReward.hash();

    #[test]
    fn every_room_chest_runs_a_hit_and_holds_the_key() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let fields = super::super::fields(&romfs, &on(&[Setting::ChestGameSureWin])).unwrap();
        let mut doc = load_banc(&romfs, &file()).unwrap();
        let mut changed = checks::set_fields(&mut doc.root, &fields).unwrap();
        changed.sort_unstable();
        changed.dedup();
        let mut misses = MISSES.map(|p| p.hash());
        misses.sort_unstable();
        assert_eq!(changed, misses);
        let actors = checks::actors(&doc.root).unwrap();
        let room = actor::OBJ_HRL_CITY_SHOP_T_BOX_A_01.get();
        let chests: Vec<&Byml> = (actors.iter())
            .filter(|a| str_field(a, GYAML) == Some(room))
            .collect();
        assert_eq!(chests.len(), 2 * MISSES.len());
        let (hit, last) = (
            flow::MINIGAME_CHOICE_TREASURE_OPEN_HIT_TREASURE_BOX.get(),
            flow::MINIGAME_CHOICE_TREASURE_OPEN_LAST_HIT_TREASURE_BOX.get(),
        );
        let key = actor::OBJ_MINI_GAME_SMALL_KEY.get();
        for chest in &chests {
            let event = dynamic(chest, field::GET_EVENT_NAME.get());
            assert!(event == Some(hit) || event == Some(last), "{event:?}");
            assert_eq!(dynamic(chest, DROP_ACTOR.get()), Some(key));
            assert_eq!(dynamic(chest, field::DROP_VIEW_ACTOR.get()), Some(key));
        }
        // The last room's pair both run the last hit.
        let lasts = chests
            .iter()
            .filter(|c| dynamic(c, field::GET_EVENT_NAME.get()) == Some(last));
        assert_eq!(lasts.count(), 2);
        // The prize chest is the game's.
        let vanilla = load_banc(&romfs, &file()).unwrap();
        let prize = |root: &Byml| {
            let all = checks::actors(root).unwrap();
            all.iter().find(|a| hash_of(a) == Some(PRIZE)).cloned()
        };
        assert!(prize(&vanilla.root).is_some());
        assert_eq!(prize(&vanilla.root), prize(&doc.root));
    }

    #[test]
    fn off_no_chest_changes() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        assert!(super::super::fields(&romfs, &on(&[])).unwrap().is_empty());
    }
}
