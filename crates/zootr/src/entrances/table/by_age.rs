//! Landing by age (total entrance shuffle spec): every target lands both
//! ages somewhere real. The castle's single-era doors merge into one exit
//! each way, and a target one age's maps lack lends that age a
//! counterpart's landing.

use std::collections::BTreeMap;

use anyhow::{Result, bail};

use super::{Exit, Table};
use crate::known::{Name, field};
use crate::world::Era;

/// The Market's castle door, one per era file (child to Hyrule Castle,
/// adult to Ganon's Castle grounds), and its ways back: each pair of
/// single-era exits, by their arrivals (the child's, then the adult's),
/// becomes one exit with an id of its own, landing by age.
pub(in crate::entrances) const MERGED: [(&Name, &Name, &str); 2] = [
    (
        field::HYRULE_CASTLE_ENTRANCE,
        field::GANON_CASTLE_ENTRANCE,
        "market>castle-grounds",
    ),
    (
        field::MARKET_FRONT_OF_HYRULE_CASTLE,
        field::MARKET_ENTRANCE_FROM_CASTLE,
        "castle-grounds>market",
    ),
];

/// Targets only one era's maps can arrive at, by their arrival: the other
/// era lands at a counterpart's in the same area. Gerudo Fortress has no
/// child map, and child Link in the adult one reads adult to every door
/// after it, so child lands in the valley. The child's Zora's Fountain has
/// no arrival from the Ice Cavern, so child lands at the one from Zora's
/// Domain, where the fountain's own way in puts him.
pub(in crate::entrances) const BORROWED: [(&Name, Era, &Name); 8] = [
    (
        field::GRAVE_YARD_KAKARIKO_WINDMILL_SIDE,
        Era::Child,
        field::GRAVE_YARD_KAKARIKO_SIDE,
    ),
    (
        field::KAKARIKO_WINDMILL_GRAVE_YARD_SIDE,
        Era::Child,
        field::KAKARIKO_GRAVE_YARD_SIDE,
    ),
    (
        field::GERUDO_VALLEY_FROM_GERUDO_FORTRESS,
        Era::Child,
        field::GERUDO_VALLEY_ENTRANCE,
    ),
    (
        field::HOUNTED_WASTELAND_FROM_GERUDO_FORTRESS,
        Era::Child,
        field::HOUNTED_WASTELAND_FROM_DESERT_COLOSSUS,
    ),
    (
        field::GERUDO_FORTRESS_FROM_GERUDO_VALLEY,
        Era::Child,
        field::GERUDO_VALLEY_ENTRANCE,
    ),
    (
        field::GERUDO_FORTRESS_FROM_HOUNTED_WASTELAND,
        Era::Child,
        field::GERUDO_VALLEY_ENTRANCE,
    ),
    // The Gerudo Training Ground's way out, once child can come in.
    (
        field::GERUDO_FORTRESS_FROM_GERUDO_TRAINING_GROUND,
        Era::Child,
        field::GERUDO_VALLEY_ENTRANCE,
    ),
    // The Ice Cavern's way out, once child can come in.
    (
        field::ZORA_FOUNTAIN_FROM_ICE_CAVERN,
        Era::Child,
        field::ZORA_FOUNTAIN_FROM_ZORA_DOMAIN,
    ),
];

impl Table {
    /// Lands every target both ages somewhere real: each of [`MERGED`]'s
    /// pairs of single-era exits becomes one exit with the id given, and
    /// each of [`BORROWED`]'s targets lands an era at its counterpart's
    /// arrival.
    pub(super) fn by_age(self) -> Result<Self> {
        let merged = MERGED.map(|(c, a, id)| (c.get(), a.get(), id));
        let borrowed = BORROWED.map(|(t, era, by)| (t.get(), era, by.get()));
        self.by_age_with(&merged, &borrowed)
    }

    /// [`Table::by_age`] with `merged` and `borrowed` given.
    fn by_age_with(
        mut self,
        merged: &[(&str, &str, &str)],
        borrowed: &[(&str, Era, &str)],
    ) -> Result<Self> {
        let one = |exits: &[Exit], start: &str| -> Result<usize> {
            let mut found = (exits.iter().enumerate()).filter(|(_, e)| e.start() == start);
            match (found.next(), found.next()) {
                (Some((i, _)), None) => Ok(i),
                (Some(_), Some(_)) => bail!("several exits land at {start}"),
                (None, _) => bail!("no exit lands at {start}"),
            }
        };
        // Pairs by id, so they survive the merge.
        let mut pairs: BTreeMap<String, String> = (self.exits.iter())
            .filter_map(|e| Some((e.id.clone(), self.exits[e.pair?].id.clone())))
            .collect();
        for &(child, adult, id) in merged {
            let (c, a) = (one(&self.exits, child)?, one(&self.exits, adult)?);
            let adult = self.exits[a].clone();
            let renamed = [self.exits[c].id.clone(), adult.id.clone()];
            let e = &mut self.exits[c];
            e.id = id.to_owned();
            e.blocks[Era::Adult as usize] = adult.blocks[Era::Adult as usize].clone();
            e.lands = e.blocks.clone();
            e.adult_door = Some((adult.from, adult.name));
            self.exits.remove(a);
            for old in renamed {
                if let Some(pair) = pairs.remove(&old) {
                    pairs.insert(id.to_owned(), pair);
                }
                for pair in pairs.values_mut().filter(|p| **p == old) {
                    *pair = id.to_owned();
                }
            }
        }
        self.exits.sort_by(|a, b| a.id.cmp(&b.id));
        for i in 0..self.exits.len() {
            let pair = pairs.get(&self.exits[i].id);
            self.exits[i].pair = pair.and_then(|p| self.index(p));
        }
        for &(target, era, by) in borrowed {
            let (t, by) = (one(&self.exits, target)?, one(&self.exits, by)?);
            let (lands, lent) = (self.exits[by].block(era).clone(), self.exits[by].id.clone());
            self.exits[t].lands[era as usize] = lands;
            self.exits[t].lent[era as usize] = Some(lent);
        }
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::super::Kind;
    use super::super::tests::{fake_blocks, fake_table};
    use super::*;
    use crate::entrances::table::Block;

    /// A one-era exit from `from` to `to` at `start`, standing in `from`'s
    /// `era` map, named after where it lands back.
    fn one_era(
        from: &str,
        era: &str,
        to: &str,
        start: &str,
        name: &str,
    ) -> (String, String, String, [Block; 2]) {
        (
            from.into(),
            format!("{from}_{era}"),
            name.into(),
            fake_blocks(&format!("{to}_Child"), &format!("{to}_Adult"), start),
        )
    }

    #[test]
    fn merged_exits_are_one_each_way_and_borrowed_landings_lend() {
        let mut exits = vec![
            one_era(
                "FakeTown",
                "Child",
                "FakeKeep",
                "FakeKeep_Gate",
                "FakeTown_Keep",
            ),
            one_era(
                "FakeKeep",
                "Child",
                "FakeTown",
                "FakeTown_Keep",
                "FakeKeep_Gate",
            ),
            one_era(
                "FakeTown",
                "Adult",
                "FakeKeep",
                "FakeRuin_Gate",
                "FakeTown_Ruin",
            ),
            one_era(
                "FakeRuin",
                "Adult",
                "FakeTown",
                "FakeTown_Ruin",
                "FakeRuin_Gate",
            ),
        ];
        let table = fake_table(&[("FakeHill", "FakeVale")]);
        for e in table.exits() {
            exits.push((
                e.from.clone(),
                format!("{}_Child", e.from),
                e.name.clone(),
                e.blocks.clone(),
            ));
        }
        let table = Table::new(exits).unwrap();
        let merged = [
            ("FakeKeep_Gate", "FakeRuin_Gate", "fake-town>fake-grounds"),
            ("FakeTown_Keep", "FakeTown_Ruin", "fake-grounds>fake-town"),
        ];
        let borrowed = [("FakeHill_ToFakeVale", Era::Child, "FakeKeep_Gate")];
        let table = table.by_age_with(&merged, &borrowed).unwrap();
        assert_eq!(table.exits().len(), 4);
        let (into, back) = (
            table.index("fake-town>fake-grounds").unwrap(),
            table.index("fake-grounds>fake-town").unwrap(),
        );
        assert_eq!(table.exit(into).pair, Some(back));
        assert_eq!(table.exit(back).pair, Some(into));
        let back = table.exit(back);
        assert_eq!(back.door(Era::Child), ("FakeKeep", "FakeKeep_Gate"));
        assert_eq!(back.door(Era::Adult), ("FakeRuin", "FakeRuin_Gate"));
        assert_eq!(back.copy_in("FakeRuin"), Era::Adult);
        assert_eq!(back.copy_in("FakeKeep"), Era::Child);
        let into = table.exit(into);
        assert_eq!(
            into.lands_at(Era::Child, Era::Child),
            Some(("FakeKeep_Child", "FakeKeep_Gate"))
        );
        assert_eq!(
            into.lands_at(Era::Adult, Era::Adult),
            Some(("FakeKeep_Adult", "FakeRuin_Gate"))
        );
        assert_eq!(
            table.find(
                "FakeTown_Adult",
                Era::Adult,
                "FakeKeep_Adult",
                "FakeRuin_Gate",
                Some("FakeTown_Ruin")
            ),
            table.index("fake-town>fake-grounds")
        );
        // The hill's way back lands child at the keep, adult at home.
        let hill = table.exit(table.index("fake-vale>fake-hill").unwrap());
        assert_eq!(hill.lent(Era::Child), Some("fake-town>fake-grounds"));
        assert_eq!(
            hill.lands_at(Era::Child, Era::Child),
            Some(("FakeKeep_Child", "FakeKeep_Gate"))
        );
        assert_eq!(
            hill.lands_at(Era::Adult, Era::Adult),
            Some(("FakeHill_Adult", "FakeHill_ToFakeVale"))
        );
        assert_eq!(
            hill.start(),
            "FakeHill_ToFakeVale",
            "its own door is unchanged"
        );
        assert!(
            fake_table(&[])
                .by_age_with(&[], &[("FakeNowhere", Era::Child, "FakeKeep_Gate")])
                .is_err()
        );
    }

    #[test]
    fn the_castle_is_one_exit_each_way_and_every_borrowed_landing_is_its_counterparts() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        for (child, adult, id) in MERGED {
            let e = table.exit(table.index(id).unwrap());
            assert_eq!(e.start_of(Era::Child), child.get(), "{id}");
            assert_eq!(e.start_of(Era::Adult), adult.get(), "{id}");
            assert_eq!(e.kind, Kind::Overworld, "{id}");
            assert!(
                table
                    .exits()
                    .iter()
                    .all(|o| o.id == id || ![child.get(), adult.get()].contains(&o.start()))
            );
        }
        let into = table.index(MERGED[0].2).unwrap();
        assert_eq!(table.exit(into).pair, table.index(MERGED[1].2));
        for (target, era, by) in BORROWED {
            let t = table
                .exits()
                .iter()
                .find(|e| e.start() == target.get())
                .unwrap();
            let by = table
                .exits()
                .iter()
                .find(|e| e.start() == by.get())
                .unwrap();
            assert_eq!(t.lent(era), Some(by.id.as_str()));
            assert_eq!(t.landing(era), by.block(era));
            assert_eq!(t.lands_at(era, era).unwrap().1, by.start());
        }
    }
}
