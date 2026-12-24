//! A build of the game, and its `main` as the dump holds it.

use std::path::Path;

use anyhow::{Context, Result, bail};
use nup_format::Node;
use nup_format::nso::Nso;
use serde::{Deserialize, Serialize};

#[cfg(any(test, feature = "fixture"))]
use super::DEV_DUMP;
use super::{BASE, TITLE, UPDATE, open};

crate::worded! {
    /// A build of the game: the base package (1.0.0) or the update (1.1.1),
    /// each with its own `main` and romfs. Seeds from before a seed kept its
    /// build were all made for 1.1.1.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
    #[cfg_attr(feature = "specta", derive(specta::Type))]
    pub enum Release {
        #[serde(rename = "1.0.0")]
        V100 = "1.0.0";
        #[default]
        #[serde(rename = "1.1.1")]
        V111 = "1.1.1";
    }
}

impl Release {
    /// The build of the romfs at `root`: 1.0.0's stamps its GameData list
    /// `Product.100`, where 1.1.1's has its own.
    pub fn of(root: &Path) -> Self {
        let list = ounce_romfs::stamped(root, crate::gamedata::PATH);
        match list.contains(".Product.100.") {
            true => Self::V100,
            false => Self::V111,
        }
    }

    pub const fn name(self) -> &'static str {
        self.word()
    }

    /// What a seed made for it should say about it, if anything.
    pub const fn notice(self) -> Option<&'static str> {
        match self {
            Self::V100 => {
                Some("Base game (1.0.0) support is experimental and not verified in game")
            }
            Self::V111 => None,
        }
    }

    /// The package that holds it: title and version.
    pub const fn package(self) -> (u64, u32) {
        match self {
            Self::V100 => (TITLE, BASE),
            Self::V111 => (TITLE | 0x800, UPDATE),
        }
    }
}

/// `release`'s `exefs/main` as the `.nup` at `path` holds it: an NSO file.
pub fn main_nso(path: &Path, release: Release) -> Result<Vec<u8>> {
    let nup = open(path)?;
    let (title, version) = release.package();
    let name = release.name();
    let exefs = (nup.find_package(title, version))
        .and_then(|p| p.exefs)
        .with_context(|| {
            format!("this dump has no {name} exefs (title {title:016X}, version {version})")
        })?;
    match nup.find(exefs, "main") {
        Some(Node::File(main)) => Ok(nup.read(main)?),
        _ => bail!("{name}'s exefs has no main"),
    }
}

/// `release`'s `main` as it lies in memory, and its NSO header.
pub fn main_image(path: &Path, release: Release) -> Result<(Nso, Vec<u8>)> {
    let file = main_nso(path, release)?;
    let nso = Nso::parse(&file)?;
    let image =
        (nso.image(&file)).with_context(|| format!("decoding {}'s main", release.name()))?;
    Ok((nso, image))
}

/// `release`'s `main` from the dev dump as it lies in memory, decoded
/// once a test run, or `None` without the dump.
#[cfg(any(test, feature = "fixture"))]
pub fn dumped_main(release: Release) -> Option<&'static (Nso, Vec<u8>)> {
    use std::sync::OnceLock;
    static MAINS: [OnceLock<(Nso, Vec<u8>)>; 2] = [OnceLock::new(), OnceLock::new()];
    let path = Path::new(DEV_DUMP);
    let read = || main_image(path, release).unwrap();
    match path.exists() {
        true => Some(MAINS[release as usize].get_or_init(read)),
        false => super::skipped("dev dump"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_item_add_starts_with_a_pacibsp_in_each_release() {
        // 1.0.0's is sloperinaGZ's, from its per-build table.
        let adds = [
            (Release::V111, zootr_hook::OFFSETS.entries.granted),
            (Release::V100, 0x113_78f0),
        ];
        for (release, at) in adds {
            let Some((_, image)) = dumped_main(release) else {
                return;
            };
            let word = u32::from_le_bytes(image[at as usize..][..4].try_into().unwrap());
            assert_eq!(word, 0xd503_237f, "{}", release.name());
        }
    }

    #[test]
    fn mod0_and_bss_lie_where_each_release_puts_them() {
        // 1.1.1's from our notes on `main`, 1.0.0's MOD0 from sloperinaGZ.
        for (release, at) in [(Release::V111, 0x3c4_705c), (Release::V100, 0x3be_705c)] {
            let Some((nso, image)) = dumped_main(release) else {
                return;
            };
            assert_eq!(nso.mod0(image).unwrap(), at, "{}", release.name());
        }
        let Some((nso, image)) = dumped_main(Release::V111) else {
            return;
        };
        // MOD0's fourth word: how far past it bss ends.
        let mod0 = nso.mod0(image).unwrap() as usize;
        let to_end = i32::from_le_bytes(image[mod0 + 12..][..4].try_into().unwrap());
        assert_eq!(mod0 as i64 + i64::from(to_end), 0x4e9_a4c8);
    }

    #[test]
    fn each_release_is_saved_as_its_word() {
        crate::world::same_words::<Release>();
    }
}
