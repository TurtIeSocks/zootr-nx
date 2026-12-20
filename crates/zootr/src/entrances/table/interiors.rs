//! The interiors' exits (total entrance spec, stage 5). A room has no
//! loading zone at its door, so no banc holds them:
//! [`crate::entrances::interiors`] makes one each way once they shuffle.

use anyhow::{Context, Result};

use super::{Exit, Kind, Table, kebab};
use crate::entrances::{Role, interiors};
use crate::world::Era;

impl Table {
    /// The table with each room's two exits, each the other's way back:
    /// `kokiri-forest>links-house` and `links-house>kokiri-forest`. Each
    /// leads like another door into its maps, at its own arrival.
    pub(super) fn with_interiors(mut self) -> Result<Self> {
        let mut pairs = self.pairs();
        for way in interiors::ways() {
            let folder = interiors::folder_of(way);
            let like = (self.exits.iter())
                .find(|e| e.kind == Kind::Overworld && e.leads_to() == Some(folder))
                .with_context(|| format!("no door into {folder}"))?;
            let block = interiors::block(way, like.block(Era::Child));
            pairs.insert(id(way), id(interiors::back(way)));
            self.exits.push(Exit {
                from: folder.to_owned(),
                name: interiors::name(way).to_owned(),
                kind: Kind::Interior(way),
                ..Exit::with(id(way), [block.clone(), block])
            });
        }
        self.resort(&pairs);
        Ok(self)
    }

    /// The room exit that is `way`.
    pub fn interior(&self, way: Role) -> Option<usize> {
        self.one(Kind::Interior(way))
    }
}

fn id(way: Role) -> String {
    let room = interiors::INTERIORS[way.dungeon()].id;
    let map = kebab(interiors::folder_of(way));
    match way {
        Role::Into(_) => format!("{map}>{room}"),
        Role::OutOf(_) => format!("{room}>{map}"),
    }
}
