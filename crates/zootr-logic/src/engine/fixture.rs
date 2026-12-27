//! The made-up items and small worlds the tests of what plays a world are
//! built on.

use super::*;
use zootr_game::world::Era;

pub const A: &str = "Item_FakeA";
pub const B: &str = "Item_FakeB";
pub const C: &str = "Item_FakeC";
pub const E: &str = "Item_FakeEvent";
pub const K: &str = "Item_FakeKey";
pub const FLAG: &str = "#0f0f0f0f";

/// One `a`.
pub fn item(a: &str) -> Need {
    items(a, 1)
}

/// `count` of `a`.
pub fn items(a: &str, count: u32) -> Need {
    Need::Items {
        actors: vec![a.into()],
        count,
    }
}

/// The check `hash` at `place`.
pub fn at(hash: u64, place: usize, need: Need) -> Location {
    Location {
        hash,
        place,
        need,
        words: None,
        more: None,
        also: vec![],
    }
}

/// The way from `from` to `to`.
pub fn edge(from: usize, to: usize, need: Need) -> Edge {
    Edge {
        from: Some(from),
        to,
        need,
        words: None,
    }
}

/// A child hill, and a cave off it past `cave`, with `locations` and
/// `sources`.
pub fn hill(cave: Need, locations: Vec<Location>, sources: Vec<Source>) -> Graph {
    Graph {
        places: vec![
            ("FakeHill_Child".into(), Era::Child),
            ("FakeCave_Child".into(), Era::Child),
        ],
        edges: vec![edge(0, 1, cave)],
        locations,
        sources,
        ..Default::default()
    }
}

/// A source of `item` at `place`.
pub fn source(place: usize, item: &str, gives: Gives, need: Need) -> Source {
    Source {
        name: "Fake Source".into(),
        places: vec![place],
        item: item.into(),
        gives,
        need,
        words: None,
    }
}
