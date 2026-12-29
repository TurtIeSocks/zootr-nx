//! The bean seller has a word about a bean planted by him. Without his soul
//! that part is skipped.

use anyhow::{Context, Result, ensure};
use ounce_formats::Flowchart;

use super::scenes::ask_by;
use super::waits;
use crate::flows::{self, IS_BOOL, Model, Rewrites, SET_BOOL};
use crate::known::ours::name;
use crate::known::{actor, entry, flow};
use crate::settings::NewGame;

pub(super) fn flows(rewrites: &mut Rewrites, new_game: &NewGame) -> Result<()> {
    if waits(new_game, name::SOUL_BEAN_SELLER) {
        // The soil's own flow asks nothing of the save.
        let asking = flows::timeline(rewrites.romfs(), flow::ENEMY_SCRUB_BUSINESS_COMMON)?;
        let asks = Model::first(&asking, IS_BOOL)?;
        rewrites.edit(flow::FIELD_PLANT_MAGIC_BEAN, |f| plant_alone(f, &asks))?;
    }
    Ok(())
}

/// Have a bean go into the soil by the seller with no word from him.
fn plant_alone(f: &mut Flowchart, asks: &Model) -> Result<()> {
    let grown = flows::running(f, SET_BOOL);
    ensure!(grown.len() == 1, "{} soils marked", grown.len());
    let (plants, watched) = (
        f.start(entry::PLANT_MAGIC_BEAN_ZORA_RIVER_CHANGED)?,
        f.start(entry::PLANT_MAGIC_BEAN_ZORA_RIVER_01_CHANGED)?,
    );
    let planted = f.next(plants).context("nothing is planted")?;
    for (his, past) in [(plants, planted), (watched, grown[0])] {
        ensure!(
            super::scenes::does(f, his, actor::NPC_HYLIA_047_CHILD),
            "the seller has no part in planting"
        );
        ask_by(f, asks, name::SOUL_BEAN_SELLER, f.links_to(his), his, past)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use ounce_formats::EventKind;

    use super::*;
    use crate::flows::GAME_DATA;
    use crate::game::dev_dump;
    use crate::gamedata::got_flag;
    use crate::known::EntryName;
    use crate::settings::Words;
    use zootr_ids::npcs;

    fn edited() -> Option<Flowchart> {
        let romfs = dev_dump()?;
        let new_game = NewGame {
            on: Words::of(npcs::SETTINGS),
            ..Default::default()
        };
        let mut rewrites = Rewrites::new(&romfs);
        flows(&mut rewrites, &new_game).unwrap();
        Some(rewrites.flow(flow::FIELD_PLANT_MAGIC_BEAN.get()).unwrap())
    }

    /// Where `flow`'s `entry` goes with no soul, which it asks first.
    fn missing(flow: &Flowchart, entry: &EntryName) -> u16 {
        let ask = flow.start(entry).unwrap();
        let soul = got_flag(name::SOUL_BEAN_SELLER);
        let owned = flows::running_on(flow, IS_BOOL, GAME_DATA, &soul);
        assert!(owned.contains(&ask), "{entry} doesn't ask");
        flow.case(ask, EventKind::NO).unwrap()
    }

    /// The seller says nothing, and the soil is still marked.
    #[test]
    fn a_bean_grows_beside_a_missing_seller() {
        let Some(flow) = edited() else {
            return;
        };
        let theirs = |from| {
            let all = flows::reachable_from(&flow, Some(from));
            let mut all = all.into_iter();
            all.any(|at| super::super::scenes::does(&flow, at, actor::NPC_HYLIA_047_CHILD))
        };
        let plants = missing(&flow, entry::PLANT_MAGIC_BEAN_ZORA_RIVER_CHANGED);
        assert!(!theirs(plants));
        let watched = missing(&flow, entry::PLANT_MAGIC_BEAN_ZORA_RIVER_01_CHANGED);
        assert!(!theirs(watched));
        assert_eq!(flows::running(&flow, SET_BOOL), [watched]);
    }
}
