//! A slot dealt a line's level or ammo shows what Link would get
//! ([`crate::shows`]). Each step gets a placement of its own on the slot's
//! spot, with its own stand-in, standing while that step is the one the
//! slot gives. The gates are lazy, so a shelf swaps once a purchase's get
//! window closes.

use std::collections::{HashMap, HashSet};

use anyhow::Result;
use ounce_formats::Byml;

use super::boards::{self, Board};
use super::signs::{BLANK, Several, relink, settle, several};
use super::{Counts, Slot, sells, sold};
use crate::actors::Tables;
use crate::checks::{Dropped, actor_list, copy_hash, dst, hash_of, links};
use crate::foreign::Foreign;
use crate::gamedata::{GameData, Op};
use crate::holder_steps;
use crate::holders::shops::BOARD;
use crate::known::ItemName;
use crate::settings::NewGame;
use crate::shows::{and, by_name, not, or, steps, within};

/// One stand-in on a check slot's shelf.
pub struct Stand<'a> {
    pub slot: &'a Slot,
    pub actor: String,
    /// What it shows and sells.
    pub item: &'a ItemName,
    pub placements: Vec<u64>,
    /// The sign under each placement that has one: all of them, where a
    /// step of the slot gives several.
    pub signs: Vec<u64>,
    /// How many this sale gives, for its sign to say. One, and
    /// [`Stand::signs`] stands gated on [`BLANK`].
    pub several: Option<Several>,
}

/// One step of a slot: the BoolExp true while it's the one the slot gives,
/// and the Bool a sale sets while it is, so a sold slot keeps naming it.
pub struct Step {
    pub shows: String,
    pub sold: String,
}

impl Step {
    fn of(slot: &Slot, k: usize) -> Self {
        Self {
            shows: format!("ZootrStep.{}.{k}", slot.hash()),
            sold: format!("ZootrSold.{}.{k}", slot.hash()),
        }
    }
}

/// Each check slot dealt a line's level or ammo, with its steps lowest
/// first.
pub(super) fn stepped<'a>(
    slots: &'a [Slot],
    drops: &'a HashMap<u64, Dropped>,
    new_game: &NewGame,
) -> Vec<(&'a Slot, Vec<Step>)> {
    let dealt = sells(slots, Counts::of(new_game), drops);
    let counted = dealt.filter_map(|(slot, item)| {
        Some((
            slot,
            steps(item, crate::progressive::Lines::of(new_game))?.len(),
        ))
    });
    counted
        .map(|(slot, n)| (slot, (0..n).map(|k| Step::of(slot, k)).collect()))
        .collect()
}

/// Every check slot's shelf: a stand-in per step, and what placing and
/// gating the steps takes.
pub struct Shelves<'a> {
    pub sold: Vec<&'a Slot>,
    pub stands: Vec<Stand<'a>>,
    /// Each board's BoolExp, and each step's: its own, then one per
    /// placement.
    pub exps: Vec<(String, Vec<Op>)>,
    /// The Bools a sale sets, one per step, and the blank sign's.
    pub bools: Vec<String>,
    /// Each step's placement past a slot's own, by the placement it copies.
    copies: Vec<(u64, u64)>,
    /// Each board's BoolExp by its hash, each step's placement's, and its
    /// sign's.
    gates: HashMap<u64, String>,
    /// Each step's sign past a slot's own, by the sign it copies.
    sign_copies: Vec<(u64, u64)>,
    /// Each step's placement past a slot's own: the sign it copied, and
    /// its own copy of it.
    relinks: HashMap<u64, (u64, u64)>,
    /// The "Sold Out" board to stand behind each of a slot's own
    /// placements, shared by its steps.
    boards: HashMap<u64, Board>,
    /// The count sign to stand behind each placement that needs one and has
    /// no vanilla one.
    signs: HashMap<u64, Board>,
}

impl<'a> Shelves<'a> {
    pub fn new(
        slots: &'a [Slot],
        drops: &'a HashMap<u64, Dropped>,
        new_game: &NewGame,
        gd: &GameData,
        tables: &Tables,
        foreign: &[Foreign],
    ) -> Result<Self> {
        let mut shelves = Self {
            sold: Vec::new(),
            stands: Vec::new(),
            exps: Vec::new(),
            bools: Vec::new(),
            copies: Vec::new(),
            gates: HashMap::new(),
            sign_copies: Vec::new(),
            relinks: HashMap::new(),
            boards: HashMap::new(),
            signs: HashMap::new(),
        };
        let several = |item: &ItemName| several(tables, foreign, item);
        let mut blank = false;
        for (slot, item) in sells(slots, Counts::of(new_game), drops) {
            shelves.sold.push(slot);
            let slot_sold = by_name(&sold::flag(slot), Op::Bool);
            let behind = boards::behind(slot, slots);
            for &of in &slot.placements {
                let board = slot.boarded.get(&of).copied();
                let hash = board.unwrap_or_else(|| boards::hash(of));
                let name = shelf_exp(hash);
                // One board can stand behind two placements of its slot.
                if shelves.gates.insert(hash, name.clone()).is_none() {
                    let program = within(slot.presence.get(&of), slot_sold.clone(), gd)?;
                    shelves.exps.push((name, program));
                }
            }
            shelves.boards.extend(behind);
            let steps = steps(item, crate::progressive::Lines::of(new_game));
            let counted = match &steps {
                Some(steps) => steps.iter().any(|(shows, _)| several(shows).is_some()),
                None => several(item).is_some(),
            };
            let mut under = slot.signs.clone();
            if counted {
                let bare = slot
                    .placements
                    .iter()
                    .filter(|p| !slot.signs.contains_key(p));
                for &of in bare {
                    under.insert(of, boards::sign_hash(of));
                    shelves.signs.insert(of, boards::sign(slot, slots));
                }
            }
            let Some(steps) = steps else {
                let count = several(item);
                let signs: Vec<u64> = (slot.placements.iter())
                    .filter_map(|p| under.get(p).copied())
                    .collect();
                if count.is_none() {
                    blank |= !signs.is_empty();
                    for &named in &signs {
                        shelves.gates.insert(named, BLANK.to_string());
                    }
                }
                shelves.stands.push(Stand {
                    slot,
                    actor: slot.actor(),
                    item,
                    placements: slot.placements.clone(),
                    signs,
                    several: count,
                });
                continue;
            };
            for (k, (shows, program)) in steps.into_iter().enumerate() {
                let (step, count) = (Step::of(slot, k), several(shows));
                shelves.exps.push((step.shows.clone(), program));
                // Unsold, the step Link's pouch points at. Sold, the one
                // that sold.
                let program = or(
                    and(by_name(&step.shows, Op::Exp), not(slot_sold.clone())),
                    by_name(&step.sold, Op::Bool),
                );
                shelves.bools.push(step.sold);
                let (mut placements, mut signs) = (Vec::new(), Vec::new());
                for &of in &slot.placements {
                    let hash = copy_hash(of, k);
                    // The slot's own gate still holds: the Kokiri Shop's
                    // goods change once the Deku Tree is done.
                    let program = within(slot.presence.get(&of), program.clone(), gd)?;
                    let name = shelf_exp(hash);
                    shelves.exps.push((name.clone(), program));
                    if let Some(&named) = under.get(&of) {
                        let copy = copy_hash(named, k);
                        // A step with no count to show keeps its sign hidden.
                        blank |= count.is_none();
                        let gate = match count {
                            Some(_) => name.clone(),
                            None => BLANK.to_string(),
                        };
                        shelves.gates.insert(copy, gate);
                        if k > 0 {
                            shelves.sign_copies.push((named, copy));
                            shelves.relinks.insert(hash, (named, copy));
                        }
                        signs.push(copy);
                    }
                    shelves.gates.insert(hash, name);
                    if k > 0 {
                        shelves.copies.push((of, hash));
                    }
                    placements.push(hash);
                }
                shelves.stands.push(Stand {
                    slot,
                    actor: match k {
                        0 => slot.actor(),
                        k => format!("{}_{k}", slot.actor()),
                    },
                    item: shows,
                    placements,
                    signs,
                    several: count,
                });
            }
        }
        if blank {
            shelves.bools.push(BLANK.to_string());
        }
        Ok(shelves)
    }

    /// Stand a "Sold Out" board behind each slot, and a count sign where one
    /// is missing, and copy in each step's placement past a slot's own. Link
    /// each copy from whoever links the slot (its keeper sells it), and give
    /// it a copy of the slot's sign. Then gate each of them on its BoolExp.
    /// Whether `root`, a map's doc, changed.
    pub fn place(&self, root: &mut Byml) -> Result<bool> {
        let boarded = boards::place(root, &self.boards, boards::hash)?
            | boards::place(root, &self.signs, boards::sign_hash)?;
        let copied = holder_steps::copy_in(root, &self.copies)?;
        let signed = holder_steps::copy_in(root, &self.sign_copies)?;
        let Some(list) = actor_list(root)? else {
            return Ok(false);
        };
        let goods: HashSet<u64> = (self.stands.iter())
            .flat_map(|s| s.placements.iter().copied())
            .collect();
        let blank = |h: u64| self.gates.get(&h).is_some_and(|g| g == BLANK);
        let mut linked = false;
        for actor in list.iter_mut() {
            let mut more = Vec::new();
            if let Some(&(from, to)) = hash_of(actor).and_then(|h| self.relinks.get(&h)) {
                linked |= relink(actor, from, to)?;
            }
            if let Some(hash) = hash_of(actor).filter(|h| goods.contains(h)) {
                linked |= settle(actor, hash, blank)?;
            }
            for link in links(actor) {
                let dst = dst(link);
                for &(_, hash) in self.copies.iter().filter(|(of, _)| Some(*of) == dst) {
                    let mut copy = link.clone();
                    copy.as_mut_map()?.insert("Dst".into(), Byml::U64(hash));
                    more.push(copy);
                }
            }
            if !more.is_empty() {
                let links = actor.as_mut_map()?.get_mut("Links");
                links.expect("linked").as_mut_array()?.extend(more);
                linked = true;
            }
        }
        // Lazily: an eager gate keeps a step that's off loaded, asleep. The
        // shop screen keeps one actor a slot, the last its keeper links that
        // is loaded, and its cursor steps over a sleeping one, so the step
        // that stands couldn't be picked. No get plays on a shelf, so none
        // can freeze (#1769). A board nobody picks stays loaded, so it goes
        // up as the slot sells.
        let gated = holder_steps::gate(root, &self.gates, |actor| actor != BOARD.get())?;
        Ok(boarded || copied || signed || linked || gated)
    }
}

/// The BoolExp gating what stands at `hash` on a shelf.
fn shelf_exp(hash: u64) -> String {
    format!("ZootrShelf.{hash}")
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::super::signs::COUNTED;
    use super::*;
    use crate::checks::{self, hash_of};
    use crate::known::{field, item};
    use crate::settings::{Setting, Words};

    #[test]
    fn every_vanilla_board_on_a_check_slot_is_gated_once() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let tables = Tables::load(&romfs).unwrap();
        let slots = super::super::slots(&romfs).unwrap();
        let drops = (slots.iter())
            .map(|s| (s.hash(), Dropped::from(item::HOOKSHOT)))
            .collect();
        let new_game = NewGame {
            shop_slots: Some(crate::settings::ShopSlots::Eight),
            ..NewGame::default()
        };
        let shelves = Shelves::new(&slots, &drops, &new_game, &gd, &tables, &[]).unwrap();
        let boards: Vec<u64> = slots
            .iter()
            .flat_map(|s| s.boarded.values().copied())
            .collect();
        assert!(boards.iter().all(|b| shelves.gates.contains_key(b)));
        // One stands behind both of a Kakariko Potion Shop slot's goods.
        let once: HashSet<u64> = boards.iter().copied().collect();
        assert_eq!((boards.len(), once.len()), (11, 10));
        let named: HashSet<&String> = shelves.exps.iter().map(|(name, _)| name).collect();
        assert_eq!(named.len(), shelves.exps.len());
    }

    #[test]
    fn a_shelf_places_a_gated_copy_per_step_keeping_the_slots_own_gate() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let tables = Tables::load(&romfs).unwrap();
        let slots = super::super::slots(&romfs).unwrap();
        // A Kokiri Shop slot: its goods stand only before or after the
        // Deku Tree.
        let slot = (slots.iter())
            .find(|s| s.number == 1 && !s.presence.is_empty())
            .unwrap();
        let (of, own) = slot.presence.iter().next().unwrap();
        let drops = HashMap::from([(slot.hash(), Dropped::from(item::HOOKSHOT))]);
        let new_game = NewGame {
            shop_slots: Some(crate::settings::ShopSlots::One),
            on: Words::of([Setting::ProgressiveItems]),
            ..NewGame::default()
        };
        let shelves = Shelves::new(&slots, &drops, &new_game, &gd, &tables, &[]).unwrap();
        let mine: Vec<_> = (shelves.stands.iter())
            .filter(|s| std::ptr::eq(s.slot, slot))
            .map(|s| (s.actor.as_str(), s.item))
            .collect();
        let actor = slot.actor();
        assert_eq!(
            mine,
            [
                (actor.as_str(), item::HOOKSHOT),
                (format!("{actor}_1").as_str(), item::LONGSHOT)
            ]
        );
        let copy = copy_hash(*of, 1);

        // The slot's own gate, then the step's.
        let mut ours = GameData::edited(&romfs, |root| {
            crate::gamedata::add_exps(root, &shelves.exps)
        })
        .unwrap();
        ours.learn(&own.flag);
        let bang = if own.negated { "!" } else { "" };
        let exp = ours.expr(&shelf_exp(copy)).unwrap().unwrap();
        assert!(exp.starts_with(&format!("{bang}{} && ", own.flag)), "{exp}");

        let (_, banc) = (crate::checks::bancs(&romfs).unwrap())
            .map(|(f, d)| (f, d.unwrap()))
            .find(|(_, d)| {
                let actors = crate::checks::actors(&d.root).unwrap();
                actors.iter().any(|a| hash_of(a) == Some(*of))
            })
            .unwrap();
        let mut root = std::sync::Arc::unwrap_or_clone(banc).root;
        assert!(shelves.place(&mut root).unwrap());
        let actors = crate::checks::actors(&root).unwrap();
        let placed = |h: u64| {
            let mut at = actors.iter().filter(|a| hash_of(a) == Some(h));
            let a = at.next().unwrap_or_else(|| panic!("{h} not placed"));
            assert!(at.next().is_none(), "{h} placed twice");
            a
        };
        for (hash, k) in [(*of, 0), (copy, 1)] {
            let a = placed(hash);
            let gate = crate::world::presence_of(a).unwrap();
            assert_eq!(gate.flag, shelf_exp(hash), "step {k}");
            assert!(!gate.negated);
            // Asleep, it would hide the step that stands from the cursor.
            let presence = &a.as_map().unwrap()[crate::checks::PRESENCE];
            let lazy = &presence.as_map().unwrap()[field::IS_CHECK_LAZY.get()];
            assert!(lazy.as_bool().unwrap(), "step {k}");
            let id = &a.as_map().unwrap()["Phive"].as_map().unwrap()["Placement"]
                .as_map()
                .unwrap()["ID"];
            assert_eq!(id.as_int::<u64>().unwrap(), hash);
        }
        // The keeper sells and references the copy as it does the slot, or
        // its menu can't price, name or reach it.
        let to = |dst: u64| {
            let mut by: Vec<(u64, String)> = (actors.iter())
                .flat_map(|a| links(a).iter().map(move |l| (a, l)))
                .filter(|(_, l)| super::dst(l) == Some(dst))
                .map(|(a, l)| {
                    (
                        hash_of(a).unwrap(),
                        checks::str_field(l, "Name").unwrap().into(),
                    )
                })
                .collect();
            by.sort();
            by
        };
        assert!(to(*of).iter().any(|(_, name)| name == "ForSale"));
        assert_eq!(to(copy), to(*of));
    }

    #[test]
    fn a_sale_of_one_gates_every_step_s_sign_off() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let tables = Tables::load(&romfs).unwrap();
        let slots = super::super::slots(&romfs).unwrap();
        let slot = slots.iter().find(|s| !s.signs.is_empty()).unwrap();
        let (&of, &sign) = slot.signs.iter().next().unwrap();
        let drops = HashMap::from([(slot.hash(), Dropped::from(item::HOOKSHOT))]);
        let new_game = NewGame {
            shop_slots: Some(crate::settings::ShopSlots::Eight),
            on: Words::of([Setting::ProgressiveItems]),
            ..NewGame::default()
        };
        let shelves = Shelves::new(&slots, &drops, &new_game, &gd, &tables, &[]).unwrap();
        let (copy, sign_copy) = (copy_hash(of, 1), copy_hash(sign, 1));
        let mine = |s: &&Stand| std::ptr::eq(s.slot, slot);
        let signs: Vec<_> = shelves
            .stands
            .iter()
            .filter(mine)
            .map(|s| &s.signs)
            .collect();
        assert!(signs[0].contains(&sign) && signs[1].contains(&sign_copy));

        let (_, banc) = (crate::checks::bancs(&romfs).unwrap())
            .map(|(f, d)| (f, d.unwrap()))
            .find(|(_, d)| {
                let actors = crate::checks::actors(&d.root).unwrap();
                actors.iter().any(|a| hash_of(a) == Some(of))
            })
            .unwrap();
        let mut root = std::sync::Arc::unwrap_or_clone(banc).root;
        assert!(shelves.place(&mut root).unwrap());
        let actors = crate::checks::actors(&root).unwrap();
        let placed = |h: u64| actors.iter().find(|a| hash_of(a) == Some(h)).unwrap();
        for (goods, sign) in [(of, sign), (copy, sign_copy)] {
            // Goods name no sign that never stands.
            let mut named = super::super::signs_of(placed(goods));
            assert!(named.all(|s| s != sign), "{goods}");
            let gate = crate::world::presence_of(placed(sign)).unwrap();
            assert_eq!(gate.flag, BLANK, "{goods}");
            assert!(!gate.negated);
        }
        let blanked: Vec<_> = (shelves.stands.iter())
            .filter(mine)
            .map(|s| (s.item, s.several))
            .filter(|(_, sign)| sign.is_some())
            .collect();
        assert!(blanked.is_empty(), "{blanked:?}");
        assert!(shelves.bools.contains(&BLANK.to_string()));
    }

    #[test]
    fn a_counted_sale_gates_its_sign_like_its_goods() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let tables = Tables::load(&romfs).unwrap();
        let slots = super::super::slots(&romfs).unwrap();
        let slot = slots.iter().find(|s| !s.signs.is_empty()).unwrap();
        let &sign = slot.signs.values().next().unwrap();
        let drops = HashMap::from([(slot.hash(), Dropped::from(item::T_BOX_RUPEE_RED))]);
        let new_game = NewGame {
            shop_slots: Some(crate::settings::ShopSlots::Eight),
            ..NewGame::default()
        };
        let shelves = Shelves::new(&slots, &drops, &new_game, &gd, &tables, &[]).unwrap();
        let mine = (shelves.stands.iter())
            .find(|s| std::ptr::eq(s.slot, slot))
            .unwrap();
        assert_eq!(mine.several.unwrap().sign(), format!("{COUNTED}20"));
        assert!(!mine.signs.is_empty());

        let (_, banc) = (crate::checks::bancs(&romfs).unwrap())
            .map(|(f, d)| (f, d.unwrap()))
            .find(|(_, d)| {
                let actors = crate::checks::actors(&d.root).unwrap();
                actors.iter().any(|a| hash_of(a) == Some(sign))
            })
            .unwrap();
        let mut root = std::sync::Arc::unwrap_or_clone(banc).root;
        let gate = |root: &Byml| {
            let actors = crate::checks::actors(root).unwrap();
            let placed = actors.iter().find(|a| hash_of(a) == Some(sign)).unwrap();
            format!("{:?}", crate::world::presence_of(placed))
        };
        // Its goods keep their own gate, so their sign keeps its own.
        let vanilla = gate(&root);
        shelves.place(&mut root).unwrap();
        assert_eq!(gate(&root), vanilla);
    }

    /// Whatever its vanilla goods, each slot's sale of twenty has a sign,
    /// which its goods name, so it goes as they sell out.
    #[test]
    fn every_slot_that_sells_several_has_a_sign_its_goods_name() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let tables = Tables::load(&romfs).unwrap();
        let slots = super::super::slots(&romfs).unwrap();
        let drops = (slots.iter())
            .map(|s| (s.hash(), Dropped::from(item::T_BOX_RUPEE_RED)))
            .collect();
        let new_game = NewGame {
            shop_slots: Some(crate::settings::ShopSlots::Eight),
            ..NewGame::default()
        };
        let shelves = Shelves::new(&slots, &drops, &new_game, &gd, &tables, &[]).unwrap();
        let mut left: HashSet<u64> = (shelves.stands.iter())
            .flat_map(|s| s.slot.placements.iter().copied())
            .collect();
        let signs: HashSet<u64> = (shelves.stands.iter())
            .flat_map(|s| s.signs.iter().copied())
            .collect();
        assert_eq!(signs.len(), left.len());
        for (_, doc) in crate::checks::bancs(&romfs).unwrap() {
            let mut root = std::sync::Arc::unwrap_or_clone(doc.unwrap()).root;
            if !shelves.place(&mut root).unwrap() {
                continue;
            }
            let actors = crate::checks::actors(&root).unwrap();
            let placed: HashSet<u64> = actors.iter().filter_map(hash_of).collect();
            for goods in actors {
                let Some(of) = hash_of(goods).filter(|h| left.contains(h)) else {
                    continue;
                };
                let named = |s: &u64| signs.contains(s) && placed.contains(s);
                let named = super::super::signs_of(goods).filter(named).count();
                assert_eq!(named, 1, "{of}");
                left.remove(&of);
            }
        }
        assert!(left.is_empty(), "{left:?}");
    }

    #[test]
    fn a_copy_never_takes_a_placed_hash() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let slots = super::super::slots(&romfs).unwrap();
        let mut placed = std::collections::HashSet::new();
        for (_, doc) in crate::checks::bancs(&romfs).unwrap() {
            let doc = doc.unwrap();
            let actors = crate::checks::actors(&doc.root).unwrap();
            placed.extend(actors.iter().filter_map(hash_of));
        }
        for of in slots.iter().flat_map(|s| s.placements.iter()) {
            for k in 1..4 {
                assert!(!placed.contains(&copy_hash(*of, k)), "{of} step {k}");
            }
            assert!(!placed.contains(&boards::hash(*of)), "{of}'s board");
            assert!(!placed.contains(&boards::sign_hash(*of)), "{of}'s sign");
        }
    }
}
