//! The grottos' exits (total entrance spec, stage 5). A grotto's hole and
//! bean leaf are no loading zones, so no banc holds them:
//! [`crate::entrances::grottos`] moves them once they shuffle.

use anyhow::Result;

use super::{Exit, Kind, Table, made_id};
use crate::entrances::{Role, grottos};

impl Table {
    /// The table with each grotto's two exits, each the other's way back:
    /// `kakariko-village>open-grotto` (its hole) and
    /// `open-grotto>kakariko-village` (its leaf). Each leads like another
    /// door into its maps, at its own arrival.
    pub(super) fn with_grottos(self) -> Result<Self> {
        let made = grottos::ways().map(|way| {
            let folder = grottos::folder_of(way);
            let block = self.aimed_into(folder, &grottos::name(way.back()))?;
            let exit = Exit {
                from: folder.to_owned(),
                name: grottos::door_name(way),
                kind: Kind::Grotto(way),
                ..Exit::with(id(way), [block.clone(), block])
            };
            Ok((exit, id(way.back())))
        });
        let made = made.collect::<Result<_>>()?;
        Ok(self.with_made(made))
    }

    /// The grotto exit that is `way`.
    pub fn grotto(&self, way: Role<usize>) -> Option<usize> {
        self.one(Kind::Grotto(way))
    }
}

fn id(way: Role<usize>) -> String {
    made_id(
        way,
        grottos::folder_of(way),
        grottos::GROTTOS[way.room()].id,
    )
}

#[cfg(test)]
mod tests {
    use super::super::{folder, map_of};
    use super::*;
    use crate::world::Era;

    /// Zora's River's storms grotto took a field door into Hyrule Field
    /// that sends an adult to Gerudo's Fortress.
    #[test]
    fn each_grotto_leads_both_ages_into_its_own_maps() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        for way in grottos::ways() {
            let exit = table.exit(table.grotto(way).unwrap());
            for era in Era::BOTH {
                let to = map_of(exit.block(Era::Child), era).map(folder);
                assert_eq!(to, Some(grottos::folder_of(way)), "{} {era:?}", exit.id);
            }
        }
    }
}
