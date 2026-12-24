//! The made-up items and small worlds the engine's tests are built on.

use super::*;
use zootr_game::world::Era;

pub(super) const A: &str = "Item_FakeA";
pub(super) const B: &str = "Item_FakeB";
pub(super) const C: &str = "Item_FakeC";
pub(super) const E: &str = "Item_FakeEvent";
pub(super) const K: &str = "Item_FakeKey";
pub(super) const FLAG: &str = "#0f0f0f0f";

/// One `a`.
pub(super) fn item(a: &str) -> Need {
    items(a, 1)
}

/// `count` of `a`.
pub(super) fn items(a: &str, count: u32) -> Need {
    Need::Items {
        actors: vec![a.into()],
        count,
    }
}

/// The check `hash` at `place`.
pub(super) fn at(hash: u64, place: usize, need: Need) -> Location {
    Location {
        hash,
        place,
        need,
        words: None,
    }
}

/// The way from `from` to `to`.
pub(super) fn edge(from: usize, to: usize, need: Need) -> Edge {
    Edge {
        from: Some(from),
        to,
        need,
        words: None,
    }
}

/// A child hill, and a cave off it past `cave`, with `locations` and
/// `sources`.
pub(super) fn hill(cave: Need, locations: Vec<Location>, sources: Vec<Source>) -> Graph {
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
pub(super) fn source(place: usize, item: &str, gives: Gives, need: Need) -> Source {
    Source {
        name: "Fake Source".into(),
        places: vec![place],
        item: item.into(),
        gives,
        need,
        words: None,
    }
}
