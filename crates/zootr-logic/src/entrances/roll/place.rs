//! Placing exits one at a time, OoTR's way: each exit takes a target only
//! while logic can still beat the seed, every exit not yet placed leading
//! to any target left. The fallback for a mix that blind rolls rarely beat.

use anyhow::Result;

use super::{Entrances, Lane, Shuffle, take};
use crate::entrances::Table;
use crate::rng::Rng;

impl Entrances {
    /// `shuffle`'s exits placed one at a time, with `pins` holding. Each
    /// placement is kept only while `beatable` holds for the layout so far.
    /// None once an exit has no target left that keeps it.
    pub fn place(
        table: &Table,
        shuffle: Shuffle,
        pins: &[String],
        rng: &mut Rng,
        mut beatable: impl FnMut(&Self) -> Result<bool>,
    ) -> Result<Option<Self>> {
        let (mut out, mut lanes) = Self::pinned(table, shuffle, pins)?;
        out.open_up(table, &lanes);
        if !beatable(&out)? {
            return Ok(None);
        }
        let mut order: Vec<(usize, usize)> = (lanes.iter().enumerate())
            .flat_map(|(l, lane)| lane.sources().iter().map(move |&e| (l, e)))
            .collect();
        rng.shuffle(&mut order);
        for (l, exit) in order {
            // A pair's partner was placed with it.
            if !lanes[l].sources().contains(&exit) {
                continue;
            }
            let mut besides = lanes[l].besides(exit);
            rng.shuffle(&mut besides);
            let mut kept = false;
            for beside in besides {
                let (was, lane) = (out.clone(), lanes[l].clone());
                lanes[l].land(table, &mut out, exit, beside);
                out.open_up(table, &lanes);
                if beatable(&out)? {
                    kept = true;
                    break;
                }
                (out, lanes[l]) = (was, lane);
            }
            if !kept {
                return Ok(None);
            }
        }
        out.open.clear();
        Ok(Some(out))
    }

    /// Every exit `shuffle` shuffles leading to every target it might
    /// take: a world that rolls the doors itself reads each one's edges.
    pub fn opened(table: &Table, shuffle: Shuffle) -> Result<Self> {
        let (mut out, lanes) = Self::pinned(table, shuffle, &[])?;
        out.open_up(table, &lanes);
        Ok(out)
    }

    /// Each exit `lanes` hasn't landed yet leads to every target it still
    /// might take.
    fn open_up(&mut self, table: &Table, lanes: &[Lane]) {
        self.open.clear();
        let id = |i: usize| table.exit(i).id.clone();
        for lane in lanes {
            let mut open = |exits: &[usize], besides: &dyn Fn(usize) -> Vec<usize>| {
                for &exit in exits {
                    let targets =
                        (besides(exit).into_iter()).map(|b| id(table.exit(b).pair.unwrap_or(b)));
                    let targets: Vec<String> = targets.collect();
                    for exit in self.along(table, exit) {
                        let open = self.open.entry(id(exit)).or_default();
                        open.extend(targets.iter().cloned());
                    }
                }
            };
            open(lane.sources(), &|exit| lane.besides(exit));
            if let Lane::TwoWay { from, to } = lane {
                open(to, &|_| from.clone());
            }
        }
    }
}

impl Lane {
    /// The exits that pick where they land.
    pub(super) fn sources(&self) -> &[usize] {
        match self {
            Lane::OneWay { from, .. } | Lane::TwoWay { from, .. } => from,
            Lane::Pairs(exits) => exits,
        }
    }

    /// The exits `exit` might land beside.
    fn besides(&self, exit: usize) -> Vec<usize> {
        match self {
            Lane::OneWay { to, .. } | Lane::TwoWay { to, .. } => to.clone(),
            Lane::Pairs(exits) => exits.iter().copied().filter(|&e| e != exit).collect(),
        }
    }

    /// Whether an exit landed here takes its way back with it.
    pub(super) fn couples(&self) -> bool {
        !matches!(self, Lane::OneWay { .. })
    }

    /// Lands `exit` beside `beside`, with the way back when it couples.
    fn land(&mut self, table: &Table, out: &mut Entrances, exit: usize, beside: usize) {
        match self {
            Lane::OneWay { from, to } | Lane::TwoWay { from, to } => {
                take(from, exit);
                take(to, beside);
            }
            Lane::Pairs(exits) => {
                take(exits, exit);
                take(exits, beside);
            }
        }
        out.join(table, exit, beside, self.couples());
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{behind, dungeon_table, dungeons};
    use super::*;
    use crate::dungeon::Dungeon;
    use crate::settings::DungeonEntrances;

    #[test]
    fn placing_keeps_only_what_beatable_allows_and_repeats_per_seed() {
        let table = dungeon_table();
        let (deku, ground) = (Dungeon::DekuTree, Dungeon::TrainingGround);
        let front = table.exit(table.front_of(deku).unwrap()).id.clone();
        let ground_target = table.exit(table.front_of(ground).unwrap()).id.clone();
        // Deku's door may only ever lead into the Training Ground.
        let only_ground = |e: &Entrances| Ok(e.targets(&front).contains(&ground_target.as_str()));
        let place = |seed| {
            Entrances::place(
                &table,
                dungeons(DungeonEntrances::On),
                &[],
                &mut Rng::new(seed),
                only_ground,
            )
            .unwrap()
            .unwrap()
        };
        for seed in 0..10 {
            let e = place(seed);
            assert_eq!(e.behind(&table, deku).unwrap(), Some(ground));
            assert!(e.open.is_empty(), "nothing left open");
            let mut dealt = behind(&table, &e);
            dealt.sort();
            assert_eq!(dealt, Dungeon::ALL);
            super::super::tests::assert_coupled(&table, &e);
        }
        assert_eq!(place(3), place(3));
    }

    #[test]
    fn a_layout_nothing_keeps_places_nothing() {
        let table = dungeon_table();
        let placed = Entrances::place(
            &table,
            dungeons(DungeonEntrances::On),
            &[],
            &mut Rng::new(1),
            |e: &Entrances| Ok(!e.open.is_empty()),
        )
        .unwrap();
        assert_eq!(placed, None, "the last placement closes everything");
    }

    #[test]
    fn an_open_exit_might_take_any_target_left() {
        let table = dungeon_table();
        let mut first = None;
        Entrances::place(
            &table,
            dungeons(DungeonEntrances::On),
            &[],
            &mut Rng::new(1),
            |e: &Entrances| {
                first.get_or_insert_with(|| e.clone());
                Ok(true)
            },
        )
        .unwrap();
        let first = first.unwrap();
        let front = table
            .exit(table.front_of(Dungeon::DekuTree).unwrap())
            .id
            .clone();
        // Ganon's Castle stays put under `on`: eleven doors trade.
        assert_eq!(first.targets(&front).len(), Dungeon::ALL.len() - 1);
    }
}
