//! Pictures decoded from the dump into its cache folder, served to the UI
//! by name: the item icons and the pause map's pictures. Data read from
//! the dump is kept there too, until the dump or the app changes.

use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::bail;
use ounce_formats::Romfs;
use serde::Serialize;
use serde::de::DeserializeOwned;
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

/// What `build` reads from the dump at `game`, kept in its cache folder as
/// `<name>.json`. The copy holds until the dump or this app's binary
/// changes, since a new build may read the dump differently.
pub(crate) fn kept<T: Serialize + DeserializeOwned>(
    game: &Path,
    name: &str,
    build: impl FnOnce() -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    let file = zootr::game::cached(game, "data")?.join(format!("{name}.json"));
    kept_at(&file, &app_stamp()?, build)
}

/// This app's binary: its size and when it was written.
fn app_stamp() -> anyhow::Result<String> {
    let meta = std::fs::metadata(std::env::current_exe()?)?;
    let written = meta.modified()?.duration_since(std::time::UNIX_EPOCH)?;
    Ok(format!("{}-{}", meta.len(), written.as_nanos()))
}

/// [`kept`] at `file`, good while it carries `stamp`.
fn kept_at<T: Serialize + DeserializeOwned>(
    file: &Path,
    stamp: &str,
    build: impl FnOnce() -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    let had = std::fs::read(file).ok();
    if let Some((had, data)) = had.and_then(|b| serde_json::from_slice::<(String, T)>(&b).ok())
        && had == stamp
    {
        return Ok(data);
    }
    let data = build()?;
    // A copy that can't be written costs the next start a rebuild, nothing more.
    if let Err(e) = write(file, &(stamp, &data)) {
        log::warn!("Couldn't keep {}: {e:#}", file.display());
    }
    Ok(data)
}

/// Writes `data` beside `file`, then moves it over, so a reader never
/// finds half a copy.
fn write(file: &Path, data: &impl Serialize) -> anyhow::Result<()> {
    std::fs::create_dir_all(file.parent().expect("a cache file has a folder"))?;
    let part = file.with_extension("part");
    std::fs::write(&part, serde_json::to_vec(data)?)?;
    std::fs::rename(&part, file)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    #[test]
    fn a_kept_copy_lasts_until_the_stamp_changes() {
        let dir = std::env::temp_dir().join(format!("zootr-kept-{}", std::process::id()));
        let file = dir.join("FakeData.json");
        let builds = Cell::new(0);
        let build = |v: u8| {
            builds.set(builds.get() + 1);
            Ok(v)
        };
        assert_eq!(kept_at(&file, "a", || build(1)).unwrap(), 1);
        assert_eq!(kept_at(&file, "a", || build(2)).unwrap(), 1);
        assert_eq!(builds.get(), 1, "the second read is the copy");
        assert_eq!(kept_at(&file, "b", || build(3)).unwrap(), 3);
        std::fs::write(&file, "not json").unwrap();
        assert_eq!(kept_at(&file, "b", || build(4)).unwrap(), 4);
        assert_eq!(builds.get(), 3, "a new stamp or a broken copy builds again");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
