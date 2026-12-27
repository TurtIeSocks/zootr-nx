//! What `zootr probe`'s arguments read into: the settings a probe deals
//! with, and the words for a dungeon, a map and a point.

use std::convert::Infallible;

use anyhow::{Context, Result};
use zootr_game::known::MapName;
use zootr_ids::dungeon::Dungeon;
use zootr_ids::settings::Settings;

/// The settings a probe deals its seeds with.
#[derive(clap::Args)]
pub struct Dealt {
    /// Start from a favorite's settings, as `shuffle` does, then lay each
    /// `--setting` over it.
    #[arg(long, value_name = "NAME", value_parser = zootr_services::asked::favorite)]
    favorite: Option<Settings>,
    /// A setting by id, as `shuffle` takes it. Repeatable.
    #[arg(long = "setting", value_name = "ID=VALUE", value_parser = zootr_services::asked::setting)]
    settings: Vec<(String, serde_json::Value)>,
}

impl Dealt {
    /// The favorite's settings, or none, with each `--setting` over them.
    pub(super) fn settings(self) -> Settings {
        let mut out = self.favorite.unwrap_or_default();
        out.lay(Settings::spelled(self.settings));
        out
    }
}

/// A dungeon by its id, like `fire-temple`.
pub fn dungeon(arg: &str) -> Result<Dungeon> {
    Dungeon::from_word(arg).with_context(|| format!("no dungeon {arg}"))
}

/// A map by its Banc param name.
pub(super) fn map_name(arg: &str) -> Result<MapName, Infallible> {
    Ok(MapName::of(arg))
}

pub(super) fn point(arg: &str) -> Result<[f32; 3]> {
    numbers(arg)
}

/// `N` numbers with commas between: a point X,Y,Z or a spot X,Z.
pub(super) fn numbers<const N: usize>(arg: &str) -> Result<[f32; N]> {
    let v: Vec<f32> = arg
        .split(',')
        .map(|n| n.trim().parse())
        .collect::<Result<_, _>>()?;
    v.try_into()
        .map_err(|_| anyhow::anyhow!("want {N} numbers with commas between"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_parse_with_negatives() {
        assert_eq!(point("1,-2.5, 3").unwrap(), [1.0, -2.5, 3.0]);
        assert!(point("1,2").is_err());
        assert_eq!(numbers("-1,2.5").unwrap(), [-1.0, 2.5]);
    }
}
