//! Talon's cucco game. Its check is the first win's plain hand-over, a new
//! bottle of milk, which asks for no bottle. Every empty-bottle ask and
//! bottle fill in the flow belongs to the replays after a clear (milk into
//! an empty bottle) or the 30-rupee milk sale. Those stay the game's milk
//! whatever the check holds, so a dealt check renames the hand-over and
//! nothing else. Rewriting the sale's fill into a hand-over (#454) left
//! every talk with Talon dead.
//!
//! The prize stands on show too: a bottle of milk on the crate by Talon,
//! which his camera turns to as he tells Link of it. A dealt check shows its
//! own item there instead, until the first win: the replays give milk, and
//! the prize won has nothing left to show (maintainer, 2026-12-19). The
//! camera turns to it only before that win.

use std::collections::HashMap;

use anyhow::Result;
use oot_api::placement;
use ounce_formats::{ModBuilder, Romfs};

use super::display::Prop;
use super::{Call, GIFTS, HAND_OVER, item_at};
use crate::checks::Drop;
use crate::flows;
use crate::known::{Name, actor, flag, flow, item};
use crate::settings::NewGame;
use crate::standins::Tables;

pub(super) const FLOW: &Name = flow::MINIGAME_FIND_OUT_CUCCO;
/// The plain hand-over, and the first win's one call to it.
pub(super) const CALL: &[Call] = &[HAND_OVER];
/// What the first win gives, the gift's vanilla item.
pub(super) const MILK: &Name = item::BOTTLE_MILK;
/// Set by the first win.
pub(super) const CLEARED: &Name = flag::IS_CLEAR_MINIGAME_FIND_OUT_CUCCO;

/// The milk on the crate, in the field's child static file.
pub(super) const PROP: Prop = Prop {
    actor: actor::ITEM_ORNAMENTAL_BOTTLE_MILK,
    hash: placement!(11457557478267217151).hash,
    stand_in: "Obj_Rando_CuccoGift",
};

/// What the check holds, if the seed deals it something other than its milk.
fn dealt(drops: &HashMap<u64, Drop>) -> Option<&str> {
    let gift = GIFTS.iter().find(|g| g.flow == FLOW).unwrap();
    Some(item_at(drops, gift.hash(), gift.item)).filter(|&i| i != MILK.get())
}

/// Have the crate show what the seed deals the check. Returns the fields
/// the prop's placement takes.
pub(crate) fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    drops: &HashMap<u64, Drop>,
    new_game: &NewGame,
) -> Result<Vec<String>> {
    match dealt(drops) {
        Some(item) => PROP.write(romfs, builder, tables, item, new_game),
        None => Ok(Vec::new()),
    }
}

/// The dealt prize's stand-in, gone once the first win sets its flag.
pub(crate) fn gone(drops: &HashMap<u64, Drop>) -> Option<(u64, String)> {
    dealt(drops).map(|_| (PROP.hash, CLEARED.get().to_owned()))
}

/// Turn Talon's camera to the stand-in, where it turned to the milk.
pub(crate) fn rename(
    romfs: &Romfs,
    rewrites: &mut flows::Rewrites,
    drops: &HashMap<u64, Drop>,
) -> Result<()> {
    match dealt(drops) {
        Some(_) => flows::edit(romfs, rewrites, FLOW, |f| PROP.bind(f)),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use ounce_formats::{EventKind, Flowchart};

    use super::super::{GIFTS, ITEM_PARAMS, calls_to, get, give_all};
    use super::*;
    use crate::flows::{self, param};
    use crate::known::{actor, field};

    const HEART: &Name = actor::OBJ_HEART_PIECE;

    /// The item each call to `call` names, in event order.
    fn named(flow: &Flowchart, call: &[Call]) -> Vec<String> {
        let names = |i: u16| match &flow.events[i as usize].kind {
            EventKind::SubFlow { params, .. } => ITEM_PARAMS
                .iter()
                .filter_map(|k| param(params, k))
                .map(str::to_owned)
                .collect(),
            _ => vec![],
        };
        calls_to(flow, call).into_iter().flat_map(names).collect()
    }

    /// The flow as a seed writes it with the check holding `item`, if it
    /// writes it at all.
    fn dealt(romfs: &ounce_formats::Romfs, item: &str) -> Option<Flowchart> {
        let gift = GIFTS.iter().find(|g| g.flow == FLOW).unwrap();
        let flows = crate::events::Flows::shared(romfs).unwrap();
        let drops = HashMap::from([(gift.hash(), crate::checks::Drop::from(item.to_owned()))]);
        let mut rewrites = flows::Rewrites::default();
        give_all(
            romfs,
            &flows,
            &mut rewrites,
            &drops,
            crate::progressive::Lines::default(),
            crate::gifts::Rules::usual(&Default::default()),
            crate::prices::Asking::vanilla(),
        )
        .unwrap();
        let bytes = rewrites.get(&flows::rel(FLOW))?;
        Some(Flowchart::parse(bytes).unwrap().unwrap())
    }

    #[test]
    fn a_dealt_check_renames_the_first_win_and_leaves_the_milk_sale_and_replays_alone() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let vanilla = flows::load(&romfs, FLOW).unwrap().unwrap();
        assert!(
            dealt(&romfs, MILK).is_none(),
            "a vanilla check writes nothing"
        );
        let flow = dealt(&romfs, HEART).unwrap();
        assert_eq!(flow.events.len(), vanilla.events.len());
        assert_eq!(named(&flow, CALL), [HEART.get()], "the first win");
        // The sale's fill and the replays' hand-over into a bottle.
        let fills = [
            get(flow::GET_IN_EVENT_IN_BOTTLE),
            super::super::call(
                flow::NPC_COMMON,
                flow::NPC_COMMON_HAND_OVER_NPC_TO_PLAYER_EMPTY_BOTTLE,
            ),
        ];
        assert_eq!(calls_to(&flow, &fills).len(), 2);
        // Every event but the first win's hand-over and the talks naming
        // its prize is the game's own.
        let talks = super::super::lines::talks(&flow, HEART);
        assert_eq!(talks.len(), 2, "the prize is named twice");
        let changed: Vec<u16> = (0..flow.events.len() as u16)
            .filter(|&i| flow.events[i as usize] != vanilla.events[i as usize])
            .filter(|i| !talks.contains(i))
            .collect();
        assert_eq!(changed, calls_to(&flow, CALL));
    }

    /// The map the milk stands in.
    fn the_field(romfs: &ounce_formats::Romfs) -> ounce_formats::Byml {
        let file = format!(
            "Banc/{}/{}_Static.bcett.byml.zs",
            crate::known::flag::HYRULE_FIELD,
            crate::known::map::HYRULE_FIELD_CHILD
        );
        let doc = ounce_formats::BymlDoc::parse(&romfs.read(&file).unwrap()).unwrap();
        doc.root
    }

    #[test]
    fn the_milk_stands_on_the_crate_for_good_and_no_logic_group_names_it() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let root = the_field(&romfs);
        let milk = (crate::checks::actors(&root).unwrap())
            .iter()
            .find(|a| crate::checks::hash_of(a) == Some(PROP.hash))
            .unwrap();
        assert_eq!(
            crate::checks::str_field(milk, crate::checks::GYAML),
            Some(PROP.actor.get())
        );
        // Ungated, so the lazy gate `gone_once` gives it is its only one.
        assert!(milk.as_map().unwrap().get("Presence").is_none());
        // A logic module's group naming it would need an eager gate.
        let groups = root
            .as_map()
            .unwrap()
            .get(crate::known::field::AI_GROUPS.get());
        let groups = groups.map_or(&[][..], |g| g.as_array().unwrap());
        assert!(
            !groups
                .iter()
                .any(|g| crate::pickups::groups::names(g, PROP.hash))
        );
    }

    #[test]
    fn a_vanilla_check_leaves_the_milk_standing() {
        let gift = GIFTS.iter().find(|g| g.flow == FLOW).unwrap();
        let milk = HashMap::from([(
            gift.hash(),
            crate::checks::Drop::from(MILK.get().to_owned()),
        )]);
        for drops in [HashMap::new(), milk] {
            assert_eq!(super::dealt(&drops), None);
            assert_eq!(gone(&drops), None);
        }
        let heart = HashMap::from([(
            gift.hash(),
            crate::checks::Drop::from(HEART.get().to_owned()),
        )]);
        assert_eq!(gone(&heart), Some((PROP.hash, CLEARED.get().to_owned())));
    }

    #[test]
    fn talons_camera_turns_to_the_stand_in_before_the_first_win_and_nothing_else_changes() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let vanilla = flows::load(&romfs, FLOW).unwrap().unwrap();
        let mut flow = flows::load(&romfs, FLOW).unwrap().unwrap();
        PROP.bind(&mut flow).unwrap();
        let flow = Flowchart::parse(&flow.to_bytes()).unwrap().unwrap();
        let changed: Vec<usize> = (0..flow.events.len())
            .filter(|&i| flow.events[i] != vanilla.events[i])
            .collect();
        let [camera] = changed[..] else {
            panic!("{changed:?}");
        };
        // Its one param naming the milk, its instance name kept.
        let params = |f: &Flowchart| flows::params_of(&f.events[camera].kind).unwrap().clone();
        let (now, was) = (params(&flow), params(&vanilla));
        let moved: Vec<&str> = (now.iter().zip(&was))
            .filter(|(n, w)| n != w)
            .map(|((k, _), _)| k.as_str())
            .collect();
        assert_eq!(moved, [field::TURN_TARGET_ACTOR_NAME.get()]);
        assert_eq!(
            param(&now, field::TURN_TARGET_ACTOR_NAME),
            Some(PROP.stand_in)
        );
        assert_eq!(flow.actors, vanilla.actors);
    }
}
