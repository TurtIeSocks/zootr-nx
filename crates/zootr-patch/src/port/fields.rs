//! The struct field offsets the hook and the live tools read, from their
//! layout, and which of them a matched window confirms: a
//! window that matched exactly holds the same unmasked immediates in both
//! builds, so the fields it reads are where they were. A window reading the
//! number from another struct confirms it too.

use std::collections::HashSet;

use zootr_hook::layout;

use super::arm;
use super::image::{Image, Window};

/// A field offset the hook or the live tools read.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    /// `Struct::NAME`, or `Struct::NAME.i` for a path's step `i`.
    pub name: String,
    pub value: u32,
    /// Whether a matched window reads at it.
    pub confirmed: bool,
}

/// The layout's fields, one for each step of a path.
fn laid_out() -> impl Iterator<Item = Field> {
    layout::fields().flat_map(|f| {
        f.steps.iter().enumerate().map(move |(i, &at)| {
            let mut name = format!("{}::{}", f.of, f.name);
            if f.steps.len() > 1 {
                name += &format!(".{i}");
            }
            Field {
                name,
                value: at as u32,
                confirmed: false,
            }
        })
    })
}

/// Every field offset the hook names, each marked confirmed if a window in
/// `matched` (where each starts in `from`) reads at it.
pub fn confirm(from: &Image, matched: &[(Window, u32)]) -> Vec<Field> {
    let read: HashSet<u32> = (matched.iter())
        .flat_map(|(w, _)| w.each())
        .filter(|&at| from.unmasked(at))
        .filter_map(|at| arm::field(from.word(at)))
        .collect();
    let mut fields: Vec<_> = laid_out().collect();
    for f in &mut fields {
        f.confirmed = read.contains(&f.value);
    }
    fields
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hooks_fields_read_from_its_layout() {
        let all: Vec<_> = laid_out().collect();
        let value = |name: &str| all.iter().find(|f| f.name == name).map(|f| f.value);
        assert_eq!(value("EquipmentUser::PROJECTILE"), Some(0x12b4));
        assert_eq!(value("EventRequest::SIZE"), Some(0x1b20));
        assert_eq!(value("GameData::KEY_COUNT"), Some(0xc58));
        assert_eq!(value("String64Row::SIZE"), Some(0x108));
        assert_eq!(value("String64Row::VALUE"), Some(0x74));
        assert_eq!(value("Actor::PLACEMENT"), Some(0x3d8));
        assert_eq!(value("Components::CONTROLLER"), None);
        assert_eq!(value("Components::CONTROLLER.0"), Some(0x50));
        assert_eq!(value("Components::CONTROLLER.3"), Some(0x8));
        assert_eq!(value("Resident::SIZE"), Some(0x70));
        assert_eq!(value("Controller::FALLING"), Some(0x1dc));
        assert_eq!(value("Table::MAP_SIZE"), Some(0x24));
        let far: Vec<_> = all.iter().filter(|f| f.value > 0xffff).collect();
        assert!(far.is_empty(), "addresses, not fields: {far:?}");
    }
}
