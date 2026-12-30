//! A check slot sets a seed Bool when it sells, which the tracker ticks by.
//! So each sale first asks which slot sold ([`Picks`]), and sets that
//! slot's Bool. A slot showing a line's level or ammo then asks which step
//! it shows, and sets that step's Bool, so the sold slot keeps naming what
//! it sold.

use std::collections::HashMap;

use anyhow::{Result, ensure};

use super::picks::Picks;
use super::steps::{Step, stepped};
use super::{Counts, Slot, dealt};
use crate::checks::Dropped;
use crate::flows::{self, GAME_DATA, IS_BOOL, IS_EXP, Model, Rewrites, SET_BOOL, string};
use crate::known::{ActorName, EntryName, actor, entry, flow};
use crate::picked;
use crate::settings::NewGame;

/// The shop flow's event counting a sale.
const SALE: (&ActorName, &EntryName) = (
    actor::NPC_EVENT_STARTER,
    entry::EVENT_TRIGGER_ADD_SHOP_ITEM_SOLD_NUM,
);

/// The Bool a check slot sets when it sells.
pub fn flag(slot: &Slot) -> String {
    picked::flag(slot.hash())
}

pub fn flags(slots: &[Slot], counts: Counts) -> Vec<String> {
    dealt(slots, counts).map(flag).collect()
}

/// Make every sale in the shop flow set its check slot's Bool first, and
/// the step it showed if `drops` deals it a line's level or ammo.
pub fn write(
    rewrites: &mut Rewrites,
    slots: &[Slot],
    new_game: &NewGame,
    drops: &HashMap<u64, Dropped>,
) -> Result<()> {
    let steps: HashMap<u64, Vec<Step>> = (stepped(slots, drops, new_game).into_iter())
        .map(|(slot, steps)| (slot.hash(), steps))
        .collect();
    let picks = Picks::of(rewrites.romfs(), slots, Counts::of(new_game))?;
    rewrites.edit(flow::DISPLAY_SHOP, |flow| {
        let sales = flows::running(flow, SALE);
        ensure!(!sales.is_empty(), "the shop flow counts no sale");
        let is_exp = Model::first(flow, IS_BOOL)?.asking(IS_EXP);
        let set = Model::first(flow, SET_BOOL)?;
        for sale in sales {
            let links = flow.links_to(sale);
            let head = picks.ask(flow, sale, |flow, slot| {
                // Which step shows, if the slot has steps. One always does.
                let mut shown = sale;
                for step in steps.get(&slot.hash()).into_iter().flatten().rev() {
                    let set_step = set.mark(flow, string(&step.sold), Some(sale))?;
                    let shows = [(GAME_DATA, string(&step.shows))];
                    shown = is_exp.ask(flow, shows, set_step, shown)?;
                }
                set.mark(flow, string(&flag(slot)), Some(shown))
            })?;
            flow.link_all(links, Some(head))?;
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flows::param;
    use crate::game::dev_dump;
    use crate::settings::{Setting, Words};
    use crate::shops::slots;
    use ounce_formats::{EventKind, Link};

    #[test]
    fn a_sale_sets_its_slot_bool_first() {
        let Some(romfs) = dev_dump() else { return };
        let slots = slots(&romfs).unwrap();
        let mut rewrites = Rewrites::new(&romfs);
        let new_game = NewGame {
            shop_slots: Some(crate::settings::ShopSlots::Four),
            ..NewGame::default()
        };
        write(&mut rewrites, &slots, &new_game, &HashMap::new()).unwrap();
        let flow = rewrites.flow(flow::DISPLAY_SHOP).unwrap();
        let text = flows::render(&flow);
        assert_eq!(
            flags(&slots, Counts::each(crate::settings::ShopSlots::Four)).len(),
            32
        );
        for slot in slots.iter().filter(|s| s.number <= 4) {
            assert!(text.contains(&flag(slot)), "{} {}", slot.shop, slot.number);
        }
        assert!(
            !slots
                .iter()
                .filter(|s| s.number > 4)
                .any(|s| text.contains(&flag(s)))
        );
        // Every sale is reached only through the questions now.
        let vanilla = flows::load(&romfs, flow::DISPLAY_SHOP).unwrap().unwrap();
        for sale in flows::running(&flow, SALE) {
            for link in flow.links_to(sale) {
                let (Link::Next(e) | Link::Branch(e, _)) = link else {
                    panic!("{link:?}");
                };
                assert!(e as usize >= vanilla.events.len(), "{link:?}");
            }
        }
    }

    #[test]
    fn a_stepped_slots_sale_sets_the_step_it_showed() {
        let Some(romfs) = dev_dump() else { return };
        let slots = slots(&romfs).unwrap();
        let slot = slots.iter().find(|s| s.number == 1).unwrap();
        let drops = HashMap::from([(slot.hash(), Dropped::from(crate::known::item::HOOKSHOT))]);
        let new_game = NewGame {
            shop_slots: Some(crate::settings::ShopSlots::One),
            on: Words::of([Setting::ProgressiveItems]),
            ..NewGame::default()
        };
        let mut rewrites = Rewrites::new(&romfs);
        write(&mut rewrites, &slots, &new_game, &drops).unwrap();
        let flow = rewrites.flow(flow::DISPLAY_SHOP).unwrap();
        let text = flows::render(&flow);
        let (_, steps) = (stepped(&slots, &drops, &new_game).into_iter())
            .find(|(s, _)| std::ptr::eq(*s, slot))
            .unwrap();
        assert_eq!(steps.len(), 2, "the Hookshot, then the Longshot");
        for step in &steps {
            assert!(text.contains(&step.shows), "{}", step.shows);
            assert!(text.contains(&step.sold), "{}", step.sold);
        }
        // The slot's own Bool is set first, then its lowest step is asked.
        let names = |e: &EventKind| match e {
            EventKind::Action { params, .. } | EventKind::Switch { params, .. } => {
                param(params, GAME_DATA).map(str::to_owned)
            }
            _ => None,
        };
        let sets = (flow.events.iter())
            .find(|e| names(&e.kind).as_deref() == Some(&flag(slot)))
            .unwrap();
        let EventKind::Action {
            next: Some(next), ..
        } = sets.kind
        else {
            panic!("{:?}", sets.kind);
        };
        let asks = &flow.events[next as usize].kind;
        assert!(matches!(asks, EventKind::Switch { .. }));
        assert_eq!(names(asks).as_deref(), Some(steps[0].shows.as_str()));
    }
}
