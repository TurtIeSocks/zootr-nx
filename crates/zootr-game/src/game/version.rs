//! Which version of the game a dump holds, as its romfs's size table
//! names it: every build renames that one file (`Product.111` is 1.1.1).

use std::path::Path;

use anyhow::{Context, Result};
use nup_format::{Dir, Kind, Node, Nup};
use ounce_formats::stamp;
use ounce_romfs::Romfs;

use super::{TITLE, open};

/// Where every build keeps its size table.
const TABLES: &str = "System/Resource";

/// One package of the game in a `.nup`.
pub struct Package {
    pub kind: Kind,
    pub title: u64,
    /// The NCM content version, opaque: 131072 is not 2.0.0.
    pub ncm: u32,
    /// The version its romfs names, none for a package without one.
    pub version: Option<String>,
}

/// The version of the game in `romfs`, the one zootr reads.
pub fn of(romfs: &Romfs) -> Result<String> {
    dotted(&romfs.restbl_rel()?)
}

/// The game's packages in the `.nup` at `path`, as it lists them.
pub fn packages(path: &Path) -> Result<Vec<Package>> {
    let nup = open(path)?;
    (nup.packages().iter())
        .filter(|p| p.title_id & !0x800 == TITLE)
        .map(|p| {
            Ok(Package {
                kind: p.kind,
                title: p.title_id,
                ncm: p.version,
                version: p.romfs.map(|romfs| named(&nup, romfs)).transpose()?,
            })
        })
        .collect()
}

/// The version the size table in `nup`'s `romfs` names.
fn named(nup: &Nup, romfs: Dir) -> Result<String> {
    let Some(Node::Dir(tables)) = nup.find(romfs, TABLES) else {
        anyhow::bail!("a romfs with no {TABLES}");
    };
    let table = (nup.children(tables))
        .map(|n| nup.name(n))
        .find(|n| n.ends_with(".rsizetable.zs"))
        .with_context(|| format!("no size table in {TABLES}"))?;
    dotted(table)
}

/// The version a stamped file name names, a digit a part: `Product.111`
/// is 1.1.1.
fn dotted(name: &str) -> Result<String> {
    let digits = stamp(name).with_context(|| format!("{name} has no version stamp"))?;
    Ok((digits.chars().map(String::from))
        .collect::<Vec<_>>()
        .join("."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{DEV_DUMP, dev_dump};

    #[test]
    fn a_size_tables_stamp_is_its_version_a_digit_a_part() {
        let table = "System/Resource/ResourceSizeTable.Product.111.rsizetable.zs";
        assert_eq!(dotted(table).unwrap(), "1.1.1");
        assert!(dotted("System/Resource/FakeTable.rsizetable.zs").is_err());
    }

    #[test]
    fn the_dev_dump_is_1_1_1_over_a_1_0_0_base() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        assert_eq!(of(&romfs).unwrap(), "1.1.1");
        let packages = packages(Path::new(DEV_DUMP)).unwrap();
        let said: Vec<_> = (packages.iter())
            .map(|p| (p.kind, p.version.as_deref()))
            .collect();
        assert_eq!(
            said,
            [(Kind::Base, Some("1.0.0")), (Kind::Update, Some("1.1.1"))]
        );
    }
}
