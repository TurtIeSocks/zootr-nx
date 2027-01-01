//! A check slot sets a seed Bool when it sells, which the tracker ticks by.
//! So each sale first asks which slot sold ([`Picks`]), and sets that
//! slot's Bool. A slot showing a line's level or ammo then asks which step
//! it shows, and sets that step's Bool, so the sold slot keeps naming what
//! it sold. The game's own count of the sale is kept with it.
//!
//! Opening a shop sets a Bool of its own for each of its dealt slots, which
//! marks the check known: the shelf stands in front of Link the moment he
//! talks to the keeper, so he knows what it sells before he buys it.

use std::collections::HashMap;

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, Link};

use super::picks::Picks;
use super::steps::{Step, stepped};
use super::{Counts, Slot, dealt};
use crate::checks::Dropped;
use crate::flows::{self, GAME_DATA, IS_BOOL, IS_EXP, Model, Rewrites, SET_BOOL, string};
use crate::gamedata;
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

/// The Bool a check slot sets when Link opens its shop, which marks the
/// check known (`picked::known_flag`).
pub fn known(slot: &Slot) -> String {
    picked::known_flag(slot.hash())
}

pub fn known_flags(slots: &[Slot], counts: Counts) -> Vec<String> {
    dealt(slots, counts).map(known).collect()
}

/// Make every sale in the shop flow set its check slot's Bool first, and
/// the step it showed if `drops` deals it a line's level or ammo. Opening
/// the shop sets each dealt slot of the keeper's own known Bool.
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
        // The opening's first event sets the keeper's Bool, so the questions
        // after it name the shop whose shelf Link is looking at.
        let open = flow.start(entry::ROOT_BUY.get())?;
        let rest = flow.next(open).with_context(|| {
            format!(
                "{}'s {} entry runs nothing after opening",
                flow.name,
                entry::ROOT_BUY.get()
            )
        })?;
        let marks = picks.open(flow, rest, |flow, slot, next| {
            set.mark(flow, string(&known(slot)), Some(next))
        })?;
        flow.link(Link::Next(open), Some(marks))?;
        Ok(())
    })
}

/// The Struct of how many of each slot's goods Link has bought, by its
/// keeper, then its entry in his goods list.
const SOLD_COUNTS: u32 = 0xaa3c_beef;

/// Keep the sold count of each of `slots`, the check slots, for good. The
/// game clears every shop's with a new day, which put a sold check back on
/// the shelf.
pub fn game_data(root: &mut Byml, slots: &[&Slot]) -> Result<()> {
    for slot in slots {
        let index = slot.goods_index.to_string();
        let mut counted = false;
        for keeper in &slot.keepers {
            counted |= gamedata::keep_int(root, SOLD_COUNTS, &[keeper, &index])?;
        }
        ensure!(counted, "nothing counts what {} sold", slot.holder());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flows::param;
    use crate::game::dev_dump;
    use crate::gamedata::GameData;
    use crate::settings::{Setting, Words};
    use crate::shops::slots;
    use ounce_formats::{EventKind, Link, murmur3};
    use std::collections::HashSet;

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
    fn opening_a_shop_marks_every_dealt_slot_of_it_known() {
        let Some(romfs) = dev_dump() else { return };
        let slots = slots(&romfs).unwrap();
        let new_game = NewGame {
            shop_slots: Some(crate::settings::ShopSlots::Four),
            ..NewGame::default()
        };
        let mut rewrites = Rewrites::new(&romfs);
        write(&mut rewrites, &slots, &new_game, &HashMap::new()).unwrap();
        let flow = rewrites.flow(flow::DISPLAY_SHOP).unwrap();
        let vanilla = flows::load(&romfs, flow::DISPLAY_SHOP).unwrap().unwrap();
        let ours = |e: u16| e as usize >= vanilla.events.len();
        // The opening still sets the keeper's Bool first, and then asks
        // which shop's keeper it was.
        let open = flow.start(entry::ROOT_BUY.get()).unwrap();
        let head = flow.next(open).unwrap();
        assert!(ours(head), "the opening runs our questions first");
        assert!(matches!(
            flow.events[head as usize].kind,
            EventKind::Switch { .. }
        ));
        // Each answer marks that shop's dealt slots known and goes on to
        // what the opening ran before.
        let mut seen = HashSet::new();
        let mut todo = vec![head];
        let mut marks: Vec<String> = Vec::new();
        while let Some(e) = todo.pop() {
            if !ours(e) || !seen.insert(e) {
                continue;
            }
            let kind = &flow.events[e as usize].kind;
            if let EventKind::Action { params, .. } = kind {
                marks.extend(param(params, GAME_DATA).map(str::to_owned));
            }
            todo.extend(kind.after());
        }
        marks.sort();
        let mut want = known_flags(&slots, Counts::each(crate::settings::ShopSlots::Four));
        want.sort();
        assert_eq!(marks, want);
    }

    #[test]
    fn shopsanity_off_leaves_the_opening_as_the_game_has_it() {
        let Some(romfs) = dev_dump() else { return };
        let slots = slots(&romfs).unwrap();
        let new_game = NewGame {
            shop_slots: None,
            ..NewGame::default()
        };
        let mut rewrites = Rewrites::new(&romfs);
        write(&mut rewrites, &slots, &new_game, &HashMap::new()).unwrap();
        let flow = rewrites.flow(flow::DISPLAY_SHOP).unwrap();
        let vanilla = flows::load(&romfs, flow::DISPLAY_SHOP).unwrap().unwrap();
        // Nothing is dealt, so the opening goes straight on to what it did.
        let open = flow.start(entry::ROOT_BUY.get()).unwrap();
        assert_eq!(flow.next(open), vanilla.next(open));
        let text = flows::render(&flow);
        for slot in &slots {
            assert!(
                !text.contains(&known(slot)),
                "{} {}",
                slot.shop,
                slot.number
            );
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

    #[test]
    fn a_check_slot_stays_sold_after_a_new_day_and_the_rest_restock() {
        let Some(romfs) = dev_dump() else { return };
        let slots = slots(&romfs).unwrap();
        let (check, rest) = slots.split_at(slots.len() / 2);
        // The Ints a new day clears.
        let daily = |checks: &[Slot]| -> HashSet<u32> {
            let checks: Vec<&Slot> = checks.iter().collect();
            let gd = GameData::edited(&romfs, |root| game_data(root, &checks)).unwrap();
            let daily = gd.resets().filter(|(_, kind, r)| (*kind, *r) == ("Int", 2));
            daily.map(|(hash, ..)| hash).collect()
        };
        let gd = GameData::load(&romfs).unwrap();
        let keepers = gd.members(SOLD_COUNTS).unwrap();
        let count = |slot: &Slot| -> Vec<u32> {
            let of = |hash: u32, name: &str| {
                let members = gd.members(hash).unwrap();
                members.iter().find(|m| m.0 == murmur3(name)).map(|m| m.1)
            };
            let kept = (slot.keepers.iter()).filter_map(|k| of(SOLD_COUNTS, k));
            kept.filter_map(|k| of(k, &slot.goods_index.to_string()))
                .collect()
        };
        assert_eq!(keepers.len(), 13);
        let (none, half) = (daily(&[]), daily(check));
        for slot in check {
            assert!(!count(slot).is_empty(), "{}", slot.holder());
            assert!(count(slot).iter().all(|c| none.contains(c)));
            assert!(count(slot).iter().all(|c| !half.contains(c)));
        }
        let checks: HashSet<u32> = check.iter().flat_map(count).collect();
        for slot in rest {
            let own = count(slot).into_iter().filter(|c| !checks.contains(c));
            assert!(own.into_iter().all(|c| half.contains(&c)));
        }
    }
}
