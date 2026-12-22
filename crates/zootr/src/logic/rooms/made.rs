//! The doors the writer makes itself (total entrance spec, stage 5), a
//! grotto's hole and a house's door, as logic takes them: a way in from
//! the field's part, asking for its cover, that lands in the room's part,
//! and a way out that lands back beside it. Each is an exit of the table at
//! an arrival point the writer puts in the maps, so one a roll moves leads
//! like any other door. Until then the room file's own links stand for it.

use std::collections::HashMap;

use crate::entrances::{Kind, grottos, interiors};
use crate::rules::Expr;
use crate::rules::rooms::spot;

use super::Part;

/// A made door as one map's room file places it.
#[derive(Clone, Debug)]
pub(in crate::logic) struct Made {
    /// Its way in, as the table has it.
    pub into: Kind,
    /// The part it's entered from.
    pub field: Part,
    /// The part Link lands in past it.
    pub room: Part,
    /// The rule of its way in: a hole's cover, a house's lock and hours.
    pub cover: Expr,
    /// The links that go in by it, from parts outside its room.
    pub ins: Vec<(Part, Part)>,
    /// The links that leave its room.
    pub outs: Vec<(Part, Part)>,
}

/// Whether `kind` is a door the writer makes, which logic follows by its
/// room file's links until a roll moves it.
pub(in crate::logic) fn is_made(kind: Kind) -> bool {
    matches!(kind, Kind::Grotto(_) | Kind::Interior(_))
}

/// The way back of made door `kind`.
fn back(kind: Kind) -> Kind {
    match kind {
        Kind::Grotto(way) => Kind::Grotto(way.back()),
        Kind::Interior(way) => Kind::Interior(way.back()),
        kind => kind,
    }
}

/// The arrival point beside made door `kind`.
fn name(kind: Kind) -> String {
    match kind {
        Kind::Grotto(way) => grottos::name(way),
        Kind::Interior(way) => interiors::name(way).to_owned(),
        _ => String::new(),
    }
}

/// A spot's key and the part it stands in.
type Spot = (u32, Part);

impl Made {
    /// Adds the spots its two ways land at and leave from in map `node`, by
    /// key: the room's arrival (`_In`) stands in the room, and the door that
    /// leads there is left from the field; the field's (`_Out`) the other way
    /// round. A leaving spot is keyed by the map it leads to, an
    /// `_Alternative` map's plain one.
    pub(super) fn add_spots(
        &self,
        node: &str,
        arrivals: &mut HashMap<u32, Part>,
        exits: &mut HashMap<u32, Part>,
    ) {
        let (inside, beside) = (name(back(self.into)), name(self.into));
        let lands: [Spot; 2] = [
            (spot(node, &inside), self.room),
            (spot(node, &beside), self.field),
        ];
        let leaves: [Spot; 2] = [
            (spot(plain(node), &inside), self.field),
            (spot(plain(node), &beside), self.room),
        ];
        arrivals.extend(lands);
        exits.extend(leaves);
    }
}

/// `node`, or the plain map an `_Alternative` one stands in for.
fn plain(node: &str) -> &str {
    node.strip_suffix("_Alternative").unwrap_or(node)
}

impl super::RoomPlaces {
    /// The cover a door from `from` to `to`'s spot `start` asks for, when
    /// it is a made door's way in.
    pub fn cover(&self, from: &str, to: &str, start: &str) -> Option<&Expr> {
        let made = (self.made.get(from)?.iter())
            .find(|m| to == plain(from) && name(back(m.into)) == start)?;
        Some(&made.cover)
    }

    /// The made door a link of `node` from `from` to `to` goes through, by
    /// the way it goes.
    pub fn through(&self, node: &str, from: Part, to: Part) -> Option<Kind> {
        let link = (from, to);
        self.made.get(node)?.iter().find_map(|m| {
            let way = |links: &[(Part, Part)], kind| links.contains(&link).then_some(kind);
            way(&m.ins, m.into).or_else(|| way(&m.outs, back(m.into)))
        })
    }

    /// Whether `node`'s rooms place made door `kind` and its room.
    pub fn has_made(&self, node: &str, kind: Kind) -> bool {
        (self.made.get(node))
            .is_some_and(|m| m.iter().any(|m| m.into == kind || back(m.into) == kind))
    }
}
