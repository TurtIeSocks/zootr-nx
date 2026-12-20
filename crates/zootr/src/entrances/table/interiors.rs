//! The interiors' exits (total entrance spec, stage 5). A room has no
//! loading zone at its door, so no banc holds them:
//! [`crate::entrances::interiors`] makes one each way once they shuffle.

use anyhow::Result;

use super::{Exit, Kind, Table, made_id};
use crate::entrances::{Role, interiors};

impl Table {
    /// The table with each room's two exits, each the other's way back:
    /// `kokiri-forest>links-house` and `links-house>kokiri-forest`. Each
    /// leads like another door into its maps, at its own arrival.
    pub(super) fn with_interiors(self) -> Result<Self> {
        let made = interiors::ways().map(|way| {
            let folder = interiors::folder_of(way);
            let block = self.aimed_into(folder, interiors::name(way.back()))?;
            let exit = Exit {
                from: folder.to_owned(),
                name: interiors::name(way).to_owned(),
                kind: Kind::Interior(way),
                ..Exit::with(id(way), [block.clone(), block])
            };
            Ok((exit, id(way.back())))
        });
        let made = made.collect::<Result<_>>()?;
        Ok(self.with_made(made))
    }

    /// The room exit that is `way`.
    pub fn interior(&self, way: Role) -> Option<usize> {
        self.one(Kind::Interior(way))
    }
}

fn id(way: Role) -> String {
    made_id(
        way,
        interiors::folder_of(way),
        interiors::INTERIORS[way.dungeon()].id,
    )
}
