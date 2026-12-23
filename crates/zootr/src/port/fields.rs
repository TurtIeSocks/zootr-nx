//! The struct field offsets the hook and the live tools read, from their
//! layout and their source, and which of them a matched window confirms: a window that
//! matched exactly holds the same unmasked immediates in both builds, so the
//! fields it reads are where they were.

use std::collections::HashSet;

use zootr_hook::layout;

use super::arm;
use super::image::{Image, Window};

/// The hook's files that name field offsets, by their path under its
/// `src`.
const SOURCES: &[(&str, &str)] = &[
    (
        "game/mod.rs",
        include_str!("../../../zootr-hook/src/game/mod.rs"),
    ),
    (
        "game/arrows.rs",
        include_str!("../../../zootr-hook/src/game/arrows.rs"),
    ),
    (
        "game/ask.rs",
        include_str!("../../../zootr-hook/src/game/ask.rs"),
    ),
    (
        "game/baba_drops.rs",
        include_str!("../../../zootr-hook/src/game/baba_drops.rs"),
    ),
    (
        "game/bracelet.rs",
        include_str!("../../../zootr-hook/src/game/bracelet.rs"),
    ),
    (
        "game/bunny.rs",
        include_str!("../../../zootr-hook/src/game/bunny.rs"),
    ),
    (
        "game/chests.rs",
        include_str!("../../../zootr-hook/src/game/chests.rs"),
    ),
    (
        "game/cursor.rs",
        include_str!("../../../zootr-hook/src/game/cursor.rs"),
    ),
    (
        "game/dev.rs",
        include_str!("../../../zootr-hook/src/game/dev.rs"),
    ),
    (
        "game/dream.rs",
        include_str!("../../../zootr-hook/src/game/dream.rs"),
    ),
    (
        "game/feather.rs",
        include_str!("../../../zootr-hook/src/game/feather.rs"),
    ),
    (
        "game/fish.rs",
        include_str!("../../../zootr-hook/src/game/fish.rs"),
    ),
    (
        "game/gear.rs",
        include_str!("../../../zootr-hook/src/game/gear.rs"),
    ),
    (
        "game/freeze.rs",
        include_str!("../../../zootr-hook/src/game/freeze.rs"),
    ),
    (
        "game/full_wallets.rs",
        include_str!("../../../zootr-hook/src/game/full_wallets.rs"),
    ),
    (
        "game/hunt.rs",
        include_str!("../../../zootr-hook/src/game/hunt.rs"),
    ),
    (
        "game/landing.rs",
        include_str!("../../../zootr-hook/src/game/landing.rs"),
    ),
    (
        "game/known.rs",
        include_str!("../../../zootr-hook/src/game/known.rs"),
    ),
    (
        "game/look.rs",
        include_str!("../../../zootr-hook/src/game/look.rs"),
    ),
    (
        "game/low.rs",
        include_str!("../../../zootr-hook/src/game/low.rs"),
    ),
    (
        "game/menu.rs",
        include_str!("../../../zootr-hook/src/game/menu.rs"),
    ),
    (
        "game/one_hit.rs",
        include_str!("../../../zootr-hook/src/game/one_hit.rs"),
    ),
    (
        "game/pot.rs",
        include_str!("../../../zootr-hook/src/game/pot.rs"),
    ),
    (
        "game/refill.rs",
        include_str!("../../../zootr-hook/src/game/refill.rs"),
    ),
    (
        "game/rescue.rs",
        include_str!("../../../zootr-hook/src/game/rescue.rs"),
    ),
    (
        "game/rt.rs",
        include_str!("../../../zootr-hook/src/game/rt.rs"),
    ),
    (
        "game/songbook.rs",
        include_str!("../../../zootr-hook/src/game/songbook.rs"),
    ),
    (
        "game/start.rs",
        include_str!("../../../zootr-hook/src/game/start.rs"),
    ),
    (
        "game/swap.rs",
        include_str!("../../../zootr-hook/src/game/swap.rs"),
    ),
    (
        "game/swim.rs",
        include_str!("../../../zootr-hook/src/game/swim.rs"),
    ),
    (
        "game/taken.rs",
        include_str!("../../../zootr-hook/src/game/taken.rs"),
    ),
    (
        "game/weapon_bags.rs",
        include_str!("../../../zootr-hook/src/game/weapon_bags.rs"),
    ),
    (
        "game/zr.rs",
        include_str!("../../../zootr-hook/src/game/zr.rs"),
    ),
    (
        "game/znx.rs",
        include_str!("../../../zootr-hook/src/game/znx.rs"),
    ),
    ("keys.rs", include_str!("../../../zootr-hook/src/keys.rs")),
    (
        "switches.rs",
        include_str!("../../../zootr-hook/src/switches.rs"),
    ),
    ("traps.rs", include_str!("../../../zootr-hook/src/traps.rs")),
    (
        "live/actors.rs",
        include_str!("../../../zootr-live/src/live/actors.rs"),
    ),
    (
        "live/mod.rs",
        include_str!("../../../zootr-live/src/live/mod.rs"),
    ),
    (
        "live/swim.rs",
        include_str!("../../../zootr-live/src/live/swim.rs"),
    ),
];
/// Consts there that count, size or time things rather than place a
/// field.
const NOT_FIELDS: &[&str] = &["MAX", "STRING64_SIZE", "THAW", "RATE", "BLOCK_LEN"];

/// A field offset the hook or the live tools read.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    /// Its const, `NAME.i` for the `i`th of a tuple or of the layout's
    /// steps.
    pub name: String,
    pub file: &'static str,
    pub value: u32,
    /// Whether a matched window reads at it.
    pub confirmed: bool,
}

impl Field {
    fn new(name: String, file: &'static str, value: u32) -> Self {
        Self {
            name,
            file,
            value,
            confirmed: false,
        }
    }
}

/// A literal, or a sum of them.
fn number(expr: &str) -> Option<u32> {
    (expr.split('+').map(str::trim))
        .map(|t| {
            let t = t.replace('_', "");
            match t.strip_prefix("0x") {
                Some(hex) => u32::from_str_radix(hex, 16).ok(),
                None => t.parse().ok(),
            }
        })
        .sum()
}

/// Every `usize` or `u64` const in `src`: each a field, or for a type slot's
/// `(slot, stride, offset)` tuple, its stride and offset.
fn consts(file: &'static str, src: &str) -> Vec<Field> {
    let mut out = Vec::new();
    for line in src.lines() {
        let line = line.trim_start();
        let line = line
            .strip_prefix("pub(super) ")
            .or(line.strip_prefix("pub "))
            .unwrap_or(line);
        let Some(rest) = line.strip_prefix("const ") else {
            continue;
        };
        let Some((name, rest)) = rest.split_once(':') else {
            continue;
        };
        let Some((ty, expr)) = rest.split_once('=') else {
            continue;
        };
        let (ty, expr) = (ty.trim(), expr.trim().trim_end_matches(';'));
        let field = |name, value| Field::new(name, file, value);
        if matches!(ty, "usize" | "u64") && !NOT_FIELDS.contains(&name) {
            out.extend(number(expr).map(|v| field(name.to_string(), v)));
        } else if ty.starts_with("(usize") {
            let parts = expr.trim_matches(|c| c == '(' || c == ')').split(',');
            for (i, part) in parts.enumerate().skip(1) {
                out.extend(number(part).map(|v| field(format!("{name}.{i}"), v)));
            }
        }
    }
    out
}

/// The layout's fields: `Struct::NAME`, a value for each step.
fn laid_out() -> impl Iterator<Item = Field> {
    layout::fields().flat_map(|f| {
        f.steps.iter().enumerate().map(move |(i, &at)| {
            let mut name = format!("{}::{}", f.of, f.name);
            if f.steps.len() > 1 {
                name += &format!(".{i}");
            }
            Field::new(name, "layout", at as u32)
        })
    })
}

/// Every field offset the hook and the live tools name.
fn all() -> Vec<Field> {
    let sources = SOURCES.iter().flat_map(|&(f, src)| consts(f, src));
    laid_out().chain(sources).collect()
}

/// Every field offset the hook names, each marked confirmed if a window in
/// `matched` (where each starts in `from`) reads at it.
pub fn confirm(from: &Image, matched: &[(Window, u32)]) -> Vec<Field> {
    let read: HashSet<u32> = (matched.iter())
        .flat_map(|(w, _)| w.each())
        .filter(|&at| from.unmasked(at))
        .filter_map(|at| arm::field(from.word(at)))
        .collect();
    let mut fields = all();
    for f in &mut fields {
        f.confirmed = read.contains(&f.value);
    }
    fields
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hooks_fields_read_from_its_layout_and_source() {
        let all = all();
        let value = |name: &str| all.iter().find(|f| f.name == name).map(|f| f.value);
        assert_eq!(value("EquipmentUser::PROJECTILE"), Some(0x12b4));
        assert_eq!(value("BLOCK"), Some(0x1b20 + 0x100));
        assert_eq!(value("KEYS"), Some(0xc58));
        assert_eq!(value("STRING64.1"), Some(0x108));
        assert_eq!(value("STRING64.2"), Some(0x74));
        assert_eq!(value("STRING64.0"), None);
        assert_eq!(value("MAX"), None);
        assert_eq!(value("THAW"), None);
        assert_eq!(value("Actor::PLACEMENT"), Some(0x3d8));
        assert_eq!(value("BODY"), None, "a name, not a number");
        assert_eq!(value("Components::CONTROLLER"), None);
        assert_eq!(value("Components::CONTROLLER.0"), Some(0x50));
        assert_eq!(value("Components::CONTROLLER.3"), Some(0x8));
        assert_eq!(value("Resident::SIZE"), Some(0x70));
        assert_eq!(value("BLOCK_LEN"), None);
        assert_eq!(value("Controller::FALLING"), Some(0x1dc));
        assert_eq!(value("MAP_CAP"), Some(0x24));
    }

    #[test]
    fn every_file_of_the_hooks_game_is_read() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../zootr-hook/src/game");
        for entry in std::fs::read_dir(dir).unwrap() {
            let name = format!("game/{}", entry.unwrap().file_name().to_str().unwrap());
            assert!(SOURCES.iter().any(|(f, _)| *f == name), "{name}");
        }
    }
}
