//! Sales with no one in a statue's place to refuse them. A Business Scrub
//! fights as he always did, then says his soul is missing and sells nothing.
//! The bean seller has a word about a bean planted by him, and that part is
//! skipped.

use anyhow::{Context, Result, ensure};
use ounce_formats::{EventKind, Flowchart, Value};

use super::scenes::ask_soul;
use super::waits;
use crate::flows::{self, GAME_DATA, IS_BOOL, Model, Rewrites, SET_BOOL, string};
use crate::gamedata::got_flag;
use crate::known::ours::name;
use crate::known::{EntryName, actor, entry, field, flag, flow};
use crate::scrubs;
use crate::settings::NewGame;
use crate::text::{Copies, CopyLine, Says};

/// What a scrub says without his soul.
const LINE: &str = "Rando_ScrubSoulMissing";

/// Where each kind of a scrub's sale starts.
const SALES: [&EntryName; 4] = [
    scrubs::ROOT,
    actor::ENEMY_SCRUB_BUSINESS_SEED.flow().entry(),
    entry::SECRET,
    entry::ENEMY_SCRUB_BUSINESS_DLYING_UP,
];

pub(super) fn flows(rewrites: &mut Rewrites, new_game: &NewGame) -> Result<()> {
    if waits(new_game, name::SOUL_BUSINESS_SCRUBS) {
        rewrites.edit(flow::ENEMY_SCRUB_BUSINESS_COMMON, refuse)?;
    }
    if waits(new_game, name::SOUL_BEAN_SELLER) {
        // The soil's own flow asks nothing of the save.
        let asking = flows::timeline(rewrites.romfs(), flow::ENEMY_SCRUB_BUSINESS_COMMON)?;
        let asks = Model::first(&asking, IS_BOOL)?;
        rewrites.edit(flow::FIELD_PLANT_MAGIC_BEAN, |f| plant_alone(f, &asks))?;
    }
    Ok(())
}

/// Have each sale turn Link away until the scrubs' soul is found.
fn refuse(f: &mut Flowchart) -> Result<()> {
    let faces = f.matching(|e| {
        matches!(e, EventKind::SubFlow { entry_point, .. }
            if entry_point == entry::INIT_TALK_ENEMY_SCRUB_BUSINESS.get())
    });
    let faces = *faces.first().context("no scrub turns to Link")?;
    let talk = (actor::ENEMY_SCRUB_BUSINESS, entry::EVENT_TALK);
    let plain = |id: &str| {
        id == format!(
            "{}:{}",
            *scrubs::TEXT,
            field::ENEMY_SCRUB_BUSINESS_SECRET_07
        )
    };
    let says = flows::running(f, talk).into_iter().find(|&at| {
        let params = flows::params_of(&f.events[at as usize].kind);
        params.is_some_and(|p| flows::param(p, field::MESSAGE_ID).is_some_and(plain))
    });
    let says = flows::model(f, talk, says.context("no line to copy")?)?;
    // A caller asks this next, and takes a stale yes for a sale.
    let unsold = Model::first(f, SET_BOOL)?.push(
        f,
        [
            (GAME_DATA, string(flag::SCRUB_BUSINESS_BUY_SUCCESS)),
            (field::VALUE, Value::Bool(vec![false])),
        ],
        None,
    )?;
    let id = format!("{}:{LINE}", *scrubs::TEXT);
    let says = says.push(f, [(field::MESSAGE_ID, string(&id))], Some(unsold))?;
    let turned = f.copy(faces, Some(says));
    for sale in SALES {
        let start = f.start(sale)?;
        ask_soul(
            f,
            name::SOUL_BUSINESS_SCRUBS,
            f.links_to(start),
            start,
            turned,
        )?;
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
        let owned = string(&got_flag(name::SOUL_BEAN_SELLER));
        let ask = asks.ask(f, [(GAME_DATA, owned)], his, past)?;
        let into = f.links_to(his);
        let into = into
            .into_iter()
            .filter(|l| *l != ounce_formats::Link::Branch(ask, 0));
        f.link_all(into.collect::<Vec<_>>(), Some(ask))?;
    }
    Ok(())
}

pub fn captions(new_game: &NewGame) -> Option<Copies<'static>> {
    waits(new_game, name::SOUL_BUSINESS_SCRUBS).then(|| Copies {
        file: &scrubs::TEXT,
        new: vec![CopyLine {
            label: LINE.into(),
            sources: vec![field::ENEMY_SCRUB_BUSINESS_GREETING_06.get().into()],
            says: Says::Text("...\nTheir soul is missing.".into()),
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::settings::NpcSouls;

    fn edited(flow: &'static crate::known::FlowName) -> Option<Flowchart> {
        let romfs = dev_dump()?;
        let new_game = NewGame {
            npc_souls: NpcSouls::Merchants,
            ..Default::default()
        };
        let mut rewrites = Rewrites::new(&romfs);
        flows(&mut rewrites, &new_game).unwrap();
        Some(rewrites.flow(flow.get()).unwrap())
    }

    /// Where `flow`'s `entry` goes with no soul, which it asks first.
    fn missing(flow: &Flowchart, entry: &EntryName) -> u16 {
        let ask = flow.start(entry).unwrap();
        let owned = flows::running_on(
            flow,
            IS_BOOL,
            GAME_DATA,
            &got_flag(match flow.name.as_str() {
                n if n == flow::FIELD_PLANT_MAGIC_BEAN.get() => name::SOUL_BEAN_SELLER,
                _ => name::SOUL_BUSINESS_SCRUBS,
            }),
        );
        assert!(owned.contains(&ask), "{entry} doesn't ask");
        flow.case(ask, EventKind::NO).unwrap()
    }

    /// A caller marks the scrub sold out if the last sale's yes still stands.
    #[test]
    fn a_scrub_with_no_soul_ends_unsold() {
        let Some(flow) = edited(flow::ENEMY_SCRUB_BUSINESS_COMMON) else {
            return;
        };
        for sale in SALES {
            let mut at = missing(&flow, sale);
            while let Some(next) = flow.next(at) {
                at = next;
            }
            let bought = flag::SCRUB_BUSINESS_BUY_SUCCESS.get();
            assert!(flows::running_on(&flow, SET_BOOL, GAME_DATA, bought).contains(&at));
            let params = flows::params_of(&flow.events[at as usize].kind).unwrap();
            let value = params.iter().find(|(k, _)| k == field::VALUE.get());
            assert_eq!(value.unwrap().1, Value::Bool(vec![false]));
        }
    }

    /// The seller says nothing, and the soil is still marked.
    #[test]
    fn a_bean_grows_beside_a_missing_seller() {
        let Some(flow) = edited(flow::FIELD_PLANT_MAGIC_BEAN) else {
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
