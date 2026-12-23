//! What a click on the grid owes past its own counts. Owning or losing a
//! pouch tier goes through the game's give or take ([`Move`]), so what
//! follows from owning it follows: worn boots come off, a worn gauntlet's
//! name goes (live, 2026-12-14). What neither writes, the grid does: the
//! lift grade and dive depth a get only raises, the ocarina d-pad Left
//! draws, and the marks a key's get sets.

use ounce_formats::murmur3;

use super::{GRID, Inventory};
use crate::grid::{OCARINAS, SCALES, STRENGTH};
use crate::known::Name;
use crate::savefile::Edit;

/// A change of what Link owns, made by the game's own give or take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Give(&'static Name),
    Take(&'static Name),
}

const LIFT_GRADE: &str = "PlayerStatus.LiftGrade";
const DIVE_DEPTH: &str = "PlayerStatus.DiveDepth";
/// The ocarina d-pad Left draws, by its actor name.
const EQUIP_OCARINA: &str = "PlayerStatus.EquipOcarina";

/// The lift grade by how many strength tiers are held, from none: the
/// Power Bracelet's is none too.
const GRADES: [&str; 5] = ["None", "None", "Low", "Middle", "High"];
/// How deep Link dives by how many scales are held, in m: the Bronze
/// Scale's is the depth with no scale.
const DEPTHS: [&str; 4] = ["3", "3", "6", "9"];
/// With no ocarina held, d-pad Left draws none. A get sets it otherwise.
const NO_OCARINA: [&str; 1] = [""];

/// The entry a line's top tier held writes past its counts, if any, and
/// its value by how many tiers are held. A number past the values writes
/// nothing.
fn follower(tiers: &[&Name]) -> Option<(u32, &'static [&'static str])> {
    let (name, values): (&str, &[&str]) = match tiers {
        STRENGTH => (LIFT_GRADE, &GRADES),
        SCALES => (DIVE_DEPTH, &DEPTHS),
        OCARINAS => (EQUIP_OCARINA, &NO_OCARINA),
        _ => return None,
    };
    Some((murmur3(name.as_bytes()), values))
}

impl Inventory {
    /// Every entry a click on cell `at` may write past its counts.
    pub(super) fn follow_hashes(&self, at: usize) -> Vec<u32> {
        match GRID.get(at) {
            Some(slot) => (follower(slot.tiers).into_iter())
                .map(|(hash, _)| hash)
                .collect(),
            None => (self.dungeons.get(at - GRID.len())).map_or_else(Vec::new, |k| k.marks.clone()),
        }
    }

    /// The gives and takes `edits`, a click on cell `at`, make: each pouch
    /// tier Link comes to own or stops owning. Takes come first, highest
    /// first, then gives, lowest first, so an egg's cell ends on its new
    /// tier.
    pub fn moves(&self, at: usize, edits: &[Edit]) -> Vec<Move> {
        let Some(slot) = GRID.get(at) else {
            return Vec::new();
        };
        let (mut takes, mut gives) = (Vec::new(), Vec::new());
        for &a in slot.tiers.iter().filter(|&&a| slot.count != Some(a)) {
            let seat = self.seat(a);
            let key = self.keys[seat];
            let edit = edits.iter().find(|e| e.hash == key);
            let Some(edit) = edit.filter(|_| self.owned.contains_key(&key)) else {
                continue;
            };
            match (self.value(a) > 0, edit.value != "0") {
                (false, true) => gives.push(Move::Give(seat)),
                (true, false) => takes.push(Move::Take(seat)),
                _ => {}
            }
        }
        takes.reverse();
        takes.extend(gives);
        takes
    }

    /// What `edits`, a click on cell `at`, owe that no give or take writes.
    pub(super) fn follows(&self, at: usize, edits: &[Edit]) -> Vec<Edit> {
        let Some(slot) = GRID.get(at) else {
            return self.marks(at - GRID.len(), edits);
        };
        let Some((entry, values)) = follower(slot.tiers) else {
            return Vec::new();
        };
        let held =
            |a: &&'static Name| match edits.iter().find(|e| e.hash == self.keys[self.seat(a)]) {
                Some(e) => e.value != "0",
                None => self.value(a) > 0,
            };
        let top = (slot.tiers.iter()).rposition(held).map_or(0, |i| i + 1);
        (values.get(top).into_iter())
            .map(|value| Edit::new(entry, *value))
            .collect()
    }

    /// The marks a key count above none turns on, on dungeon cell `at`.
    fn marks(&self, at: usize, edits: &[Edit]) -> Vec<Edit> {
        let Some(kept) = self.dungeons.get(at) else {
            return Vec::new();
        };
        let counted = (edits.iter()).any(|e| Some(e.hash) == kept.key && e.value != "0");
        (kept.marks.iter())
            .filter(|_| counted)
            .map(|&m| Edit::new(m, "true"))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::super::tests::{cell_at, inventory, inventory_of};
    use super::*;
    use crate::known::{actor, item};

    fn h(a: &Name) -> u32 {
        murmur3(a.as_bytes())
    }

    /// The grid holding `held`, each a pouch count with an `IsGet`.
    fn holding(held: &[&'static Name]) -> Inventory {
        let mut inv = inventory();
        let actors = GRID.iter().flat_map(|s| s.tiers.iter());
        inv.owned = actors.map(|&a| (h(a), h(a) ^ 1)).collect();
        inv.values = held.iter().map(|&a| (h(a), 1)).collect();
        inv
    }

    fn edit(a: &Name, value: &str) -> Edit {
        Edit::new(h(a), value)
    }

    #[test]
    fn owning_changes_take_from_the_top_then_give_from_the_bottom() {
        needs_names!();
        let inv = holding(&[item::POCKET_EGG]);
        let egg = cell_at(&inv.cells(), "Pocket Egg");
        let swap = [edit(item::POCKET_EGG, "0"), edit(item::POCKET_CUCCO, "1")];
        let moves = inv.moves(egg, &swap);
        assert_eq!(
            moves,
            [Move::Take(item::POCKET_EGG), Move::Give(item::POCKET_CUCCO)]
        );

        let inv = holding(&[item::HOOKSHOT, item::LONGSHOT]);
        let hook = cell_at(&inv.cells(), "Hookshot");
        let none = [edit(item::HOOKSHOT, "0"), edit(item::LONGSHOT, "0")];
        let moves = inv.moves(hook, &none);
        assert_eq!(
            moves,
            [Move::Take(item::LONGSHOT), Move::Take(item::HOOKSHOT)]
        );
    }

    #[test]
    fn counts_and_flag_only_items_stay_written() {
        needs_names!();
        let inv = holding(&[item::BOMB_BAG_SMALL]);
        let bombs = cell_at(&inv.cells(), "Bombs");
        assert_eq!(inv.moves(bombs, &[edit(item::BOMB, "5")]), []);
        let mut inv = holding(&[]);
        inv.owned = HashMap::new();
        let hook = cell_at(&inv.cells(), "Hookshot");
        assert_eq!(inv.moves(hook, &[edit(item::HOOKSHOT, "1")]), []);
    }

    #[test]
    fn a_save_with_our_kokiri_wallet_gives_and_reads_it_for_the_first_wallet() {
        needs_names!();
        let ours = crate::starter_bags::WALLET;
        let mut inv = holding(&[]);
        inv.owned.insert(h(ours), h(ours) ^ 1);
        let wallet = cell_at(&inv.cells(), "Wallet");
        let first = |inv: &Inventory, a| inv.moves(wallet, &[edit(a, "1")]);
        assert_eq!(
            first(&inv, item::WALLET_SMALL),
            [Move::Give(item::WALLET_SMALL)]
        );

        inv.values.insert(h(ours), 0);
        assert_eq!(first(&inv, ours), [Move::Give(ours)]);
        inv.values.insert(h(ours), 1);
        assert_eq!(inv.cells()[wallet].tier, 1);
    }

    #[test]
    fn strength_writes_the_grade_its_top_tier_lifts_at() {
        needs_names!();
        let grade = |held: &[&'static Name], edits: &[Edit]| {
            let inv = holding(held);
            let at = cell_at(&inv.cells(), "Strength");
            inv.follows(at, edits)
        };
        let lift = |v: &str| vec![Edit::new(murmur3(LIFT_GRADE.as_bytes()), v)];
        let silver = actor::ARMOR_ADULT_GAUNTLET_SILVER;
        let goron = actor::ARMOR_CHILD_GAUNTLET_GORON;
        assert_eq!(grade(&[goron, silver], &[edit(silver, "0")]), lift("Low"));
        assert_eq!(grade(&[goron], &[edit(goron, "0")]), lift("None"));
        let gold = actor::ARMOR_ADULT_GAUNTLET_GOLD;
        assert_eq!(grade(&[goron, silver], &[edit(gold, "1")]), lift("High"));
    }

    #[test]
    fn a_scale_writes_its_depth() {
        needs_names!();
        let inv = holding(&[item::SCALE_SILVER]);
        let at = cell_at(&inv.cells(), "Scale");
        let depth = |v: &str| vec![Edit::new(murmur3(DIVE_DEPTH.as_bytes()), v)];
        assert_eq!(
            inv.follows(at, &[edit(item::SCALE_SILVER, "0")]),
            depth("3")
        );
        assert_eq!(inv.follows(at, &[edit(item::SCALE_GOLD, "1")]), depth("9"));
    }

    #[test]
    fn the_last_ocarina_taken_leaves_d_pad_left_empty() {
        needs_names!();
        let inv = holding(&[item::OCARINA_FAIRY, item::OCARINA_TIME]);
        let at = cell_at(&inv.cells(), "Ocarina");
        let empty = vec![Edit::new(murmur3(EQUIP_OCARINA.as_bytes()), "")];
        let both = [
            edit(item::OCARINA_FAIRY, "0"),
            edit(item::OCARINA_TIME, "0"),
        ];
        assert_eq!(inv.follows(at, &both), empty);
        assert_eq!(inv.follows(at, &[edit(item::OCARINA_TIME, "0")]), []);
    }

    #[test]
    fn a_key_count_above_none_sets_its_marks() {
        needs_names!();
        let mut inv = inventory_of(&[]);
        let at = (inv.dungeons.iter())
            .position(|k| k.small && k.key.is_some())
            .unwrap();
        inv.dungeons[at].marks = vec![7, 8];
        let key = inv.dungeons[at].key.unwrap();
        let cell = GRID.len() + at;
        let marks = inv.follows(cell, &[Edit::new(key, "2")]);
        assert_eq!(marks, [Edit::new(7, "true"), Edit::new(8, "true")]);
        assert_eq!(inv.follows(cell, &[Edit::new(key, "0")]), []);
    }
}
