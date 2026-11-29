//! Pictures decoded from the dump into its cache folder, served to the UI
//! by name: the item icons and the pause map's pictures.

use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::bail;
use ounce_formats::Romfs;
use zootr::config::Config;

use crate::{icon_dump, romfs};

/// How one kind of picture is baked from a dump into a folder.
pub(crate) trait Bake {
    fn bake(romfs: &Romfs, game: &Path) -> anyhow::Result<PathBuf>;
}

/// A baked folder, kept with the dump it was built from.
pub(crate) struct Baked<B>(Mutex<Option<(PathBuf, PathBuf)>>, PhantomData<B>);

impl<B> Default for Baked<B> {
    fn default() -> Self {
        Self(Mutex::default(), PhantomData)
    }
}

impl<B: Bake> Baked<B> {
    /// The dump's folder, built on first use. Callers wait while another
    /// builds it. Refused while game assets are off.
    pub(crate) fn folder(&self) -> anyhow::Result<PathBuf> {
        let config = Config::load()?;
        let game = icon_dump(&config)?;
        let mut cached = self.0.lock().unwrap();
        if cached.as_ref().is_none_or(|(had, _)| *had != game) {
            let dir = B::bake(&romfs(&config)?, &game)?;
            *cached = Some((game, dir));
        }
        Ok(cached.as_ref().expect("just built").1.clone())
    }

    /// `<name>.png`, refusing a name that isn't a plain picture name.
    pub(crate) fn read(&self, name: &str) -> anyhow::Result<Vec<u8>> {
        let stem = name.strip_suffix(".png").unwrap_or_default();
        if stem.is_empty() || !stem.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            bail!("{name} isn't a picture");
        }
        Ok(std::fs::read(self.folder()?.join(name))?)
    }
}

pub(crate) struct Sprites;

impl Bake for Sprites {
    fn bake(romfs: &Romfs, game: &Path) -> anyhow::Result<PathBuf> {
        zootr::sprites::folder(romfs, game)
    }
}

/// The item icons.
pub(crate) type Icons = Baked<Sprites>;
