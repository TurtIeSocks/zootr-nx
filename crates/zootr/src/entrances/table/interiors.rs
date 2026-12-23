//! The interiors' exits (total entrance spec, stage 5). A room has no
//! loading zone at its door, so no banc holds them:
//! [`crate::entrances::interiors`] makes one each way once they shuffle.

use anyhow::Result;

use super::{Exit, Kind, Table, made_id};
use crate::entrances::{Role, interiors};
use crate::world::Era;

impl Table {
    /// The table with each room's two exits, each the other's way back:
    /// `kokiri-forest>links-house` and `links-house>kokiri-forest`. Each
    /// leads like another door into its maps, at its own arrival. A room one
    /// age's map lacks lends that age a landing.
    pub(super) fn with_interiors(self) -> Result<Self> {
        let lands_in = |way: Role<usize>| {
            self.aimed_into(interiors::folder_of(way), interiors::name(way.back()))
        };
        let made = interiors::ways().map(|way| {
            let block = lands_in(way)?;
            let mut exit = Exit {
                from: interiors::folder_of(way).to_owned(),
                name: interiors::name(way).to_owned(),
                kind: Kind::Interior(way),
                ..Exit::with(id(way), [block.clone(), block])
            };
            for era in Era::BOTH {
                if let Some(by) = interiors::lent_by(way, era) {
                    exit.lands[era as usize] = lands_in(by)?;
                    exit.lent[era as usize] = Some(id(by));
                }
            }
            Ok((exit, id(way.back())))
        });
        let made = made.collect::<Result<_>>()?;
        Ok(self.with_made(made))
    }

    /// The room exit that is `way`.
    pub fn interior(&self, way: Role<usize>) -> Option<usize> {
        self.one(Kind::Interior(way))
    }
}

fn id(way: Role<usize>) -> String {
    made_id(
        way,
        interiors::folder_of(way),
        interiors::INTERIORS[way.room()].id,
    )
}
