//! Placements that count as another's check. [`variants::LINKED`] always
//! does. With [`Setting::MergeAges`] on, so does each adult's copy of a spot
//! the child has too ([`table`]). Each copy keeps its own placement, room
//! and rule, and gives the main check's item and sets its flag.

use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;

use anyhow::{Context, Result};

use super::pickups::variants;
use crate::checks::{Dropped, ItemCheck};
use crate::settings::{NewGame, Setting};

pub mod table;

/// Which placements count as which check, in one seed.
#[derive(Debug, Default)]
pub struct Links {
    /// Each copy's main check.
    mains: HashMap<u64, u64>,
    /// Each main check's copies.
    copies: BTreeMap<u64, Vec<u64>>,
    /// The table's own pairs, empty while the setting is off.
    merged: HashMap<u64, u64>,
}

static APART: LazyLock<Links> = LazyLock::new(|| Links::with(HashMap::new()));
static MERGED: LazyLock<Links> = LazyLock::new(|| Links::with(table::pairs().collect()));

impl Links {
    /// The links `new_game`'s settings make.
    pub fn of(new_game: &NewGame) -> &'static Self {
        match new_game.on.has(Setting::MergeAges) {
            true => &MERGED,
            false => Self::apart(),
        }
    }

    /// The links every seed has.
    pub fn apart() -> &'static Self {
        &APART
    }

    fn with(merged: HashMap<u64, u64>) -> Self {
        // A linked rock's main can itself be a copy of another check.
        let main = |hash: u64| merged.get(&hash).copied().unwrap_or(hash);
        let linked = (variants::LINKED.iter()).map(|&(copy, of)| (copy.hash(), main(of.hash())));
        let mains: BTreeMap<u64, u64> =
            linked.chain(merged.iter().map(|(&c, &m)| (c, m))).collect();
        let mut copies: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
        for (&copy, &main) in &mains {
            copies.entry(main).or_default().push(copy);
        }
        Self {
            mains: mains.into_iter().collect(),
            copies,
            merged,
        }
    }

    /// The check the placement `hash` counts as: its main's for a copy, else
    /// its own.
    pub fn main(&self, hash: u64) -> u64 {
        self.mains.get(&hash).copied().unwrap_or(hash)
    }

    /// The check the setting folds the placement `hash` into, else its own.
    /// Unlike [`Self::main`], a linked rock's copy stays apart.
    pub fn folded(&self, hash: u64) -> u64 {
        self.merged.get(&hash).copied().unwrap_or(hash)
    }

    /// The copies that count as the check `hash`.
    pub fn copies(&self, hash: u64) -> &[u64] {
        self.copies.get(&hash).map_or(&[], Vec::as_slice)
    }

    /// Whether the setting made the placement `hash` a copy, or gave it one.
    pub fn merges(&self, hash: u64) -> bool {
        self.merged.contains_key(&hash)
            || (self.copies(hash).iter()).any(|c| self.merged.contains_key(c))
    }

    /// Point each check the setting makes a copy at its main check, whose
    /// item it holds, keeping its placement ([`ItemCheck::copy`]). The
    /// copies go last, so the main's name and file identify the check.
    pub fn fold(&self, checks: Vec<ItemCheck>) -> Result<Vec<ItemCheck>> {
        if self.merged.is_empty() {
            return Ok(checks);
        }
        let (mut folded, mut out): (Vec<_>, Vec<_>) =
            (checks.into_iter()).partition(|c| self.merged.contains_key(&c.hash));
        let mains: HashMap<u64, usize> = (out.iter().enumerate().rev())
            .map(|(i, c)| (c.hash, i))
            .collect();
        for copy in &mut folded {
            let main = self.main(copy.hash);
            let main = mains
                .get(&main)
                .with_context(|| format!("copy {} needs check {main}", copy.hash))?;
            let main = &out[*main];
            copy.copy = Some(copy.placement());
            copy.hash = main.hash;
            copy.item = main.item;
            copy.filler = main.filler;
        }
        out.extend(folded);
        Ok(out)
    }

    /// `drops`, with every copy given what its main check is dealt. An
    /// unchanged main may be missing from `drops`: its copy holds the main's
    /// own item, which `pieces` tells.
    pub fn drops(
        &self,
        pieces: &[ItemCheck],
        drops: &HashMap<u64, Dropped>,
    ) -> HashMap<u64, Dropped> {
        let own: HashMap<u64, &ItemCheck> = pieces.iter().map(|c| (c.hash, c)).collect();
        let mut out = drops.clone();
        for (copy, main) in &self.mains {
            let dealt =
                (drops.get(main).cloned()).or_else(|| own.get(main).map(|c| Dropped::from(c.item)));
            if let Some(dealt) = dealt {
                out.insert(*copy, dealt);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::game::dev_dump;
    use crate::holders::roster;
    use crate::settings::every_shuffle;

    fn game(merge: bool) -> NewGame {
        let mut settings = every_shuffle();
        settings.set(Setting::MergeAges, merge);
        NewGame::from_settings(&settings).unwrap()
    }

    #[test]
    fn off_only_the_linked_rocks_count_as_another() {
        let links = Links::of(&game(false));
        for (copy, main) in variants::LINKED {
            assert_eq!(links.main(copy.hash()), main.hash());
            assert!(links.copies(main.hash()).contains(&copy.hash()));
            assert!(!links.merges(main.hash()) && !links.merges(copy.hash()));
        }
        assert_eq!(links.mains.len(), variants::LINKED.len());
    }

    #[test]
    fn no_main_is_a_copy() {
        let links = Links::of(&game(true));
        assert!(links.mains.values().all(|m| !links.mains.contains_key(m)));
        assert_eq!(
            links.mains.len(),
            table::pairs().count() + variants::LINKED.len()
        );
    }

    /// One check per spot, and one item fewer for each check folded.
    #[test]
    fn on_each_table_copy_leaves_the_checks_and_its_placement_stays() {
        let Some(romfs) = dev_dump() else { return };
        let (off, on) = (game(false), game(true));
        let (off, on) = (
            roster::dealt(&romfs, &off).unwrap(),
            roster::dealt(&romfs, &on).unwrap(),
        );
        let checks = |c: &[ItemCheck]| c.iter().map(|c| c.hash).collect::<BTreeSet<_>>();
        let stands = |c: &[ItemCheck]| c.iter().map(ItemCheck::placement).collect::<BTreeSet<_>>();
        let folded: BTreeSet<u64> = table::pairs().map(|(copy, _)| copy).collect();
        assert_eq!(
            checks(&off)
                .difference(&checks(&on))
                .copied()
                .collect::<BTreeSet<_>>(),
            folded
        );
        assert!(checks(&on).is_subset(&checks(&off)));
        assert_eq!(stands(&off), stands(&on));
        for c in &on {
            let main = on.iter().find(|m| m.hash == c.hash).unwrap();
            assert_eq!(c.item, main.item, "{}", c.placement());
        }
    }
}
