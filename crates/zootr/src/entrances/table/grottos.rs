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
                name: grottos::name(way),
                kind: Kind::Grotto(way),
                ..Exit::with(id(way), [block.clone(), block])
            };
            Ok((exit, id(way.back())))
        });
        let made = made.collect::<Result<_>>()?;
        Ok(self.with_made(made))
    }

    /// The grotto exit that is `way`.
    pub fn grotto(&self, way: Role) -> Option<usize> {
        self.one(Kind::Grotto(way))
    }
}

fn id(way: Role) -> String {
    made_id(
        way,
        grottos::folder_of(way),
        grottos::GROTTOS[way.dungeon()].id,
    )
}
