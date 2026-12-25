//! Builds a mod over the game's files.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use ounce_formats::{Restbl, par_map};
use roead::sarc::{Sarc, SarcWriter};

use crate::mod_dir::{stage, swap_in};
use crate::{ActorPack, Romfs, pack_file};

/// How much a mod holds uncompressed before compressing it: enough files
/// to keep every core busy, few enough to keep memory down.
const BATCH_BYTES: usize = 16 << 20;

/// Writes changed files into a LayeredFS mod folder (`<mod>/romfs/...`) and
/// keeps the mod's RESTBL in step with them.
///
/// Files go to a hidden sibling first and replace the mod only in `finish`,
/// so a failed build leaves the previous mod playable.
pub struct ModBuilder<'a> {
    romfs: &'a Romfs,
    mod_dir: PathBuf,
    staging: PathBuf,
    restbl_rel: String,
    restbl: Restbl,
    written: Vec<String>,
    /// Files to compress and write, a batch at a time, in order.
    pending: Vec<(String, Vec<u8>)>,
    pending_bytes: usize,
}

/// Where a mod has a file's contents so far.
enum Held<'a> {
    /// Waiting to be written.
    Pending(&'a [u8]),
    /// In this file of the mod's.
    Written(PathBuf),
    /// Nowhere: the game's are still the ones.
    Game,
}

impl<'a> ModBuilder<'a> {
    /// `mod_dir` is the folder the game loads as a mod, holding `romfs/`.
    /// `finish` replaces it whole, so stale files from an earlier seed can't
    /// leak in.
    pub fn new(romfs: &'a Romfs, mod_dir: &Path) -> Result<Self> {
        let staging = stage(mod_dir)?;
        let restbl_rel = romfs.restbl_rel()?;
        let restbl = Restbl::parse(&romfs.read(&restbl_rel)?)?;
        Ok(Self {
            romfs,
            mod_dir: mod_dir.to_owned(),
            staging,
            restbl_rel,
            restbl,
            written: Vec::new(),
            pending: Vec::new(),
            pending_bytes: 0,
        })
    }

    /// A file's decompressed contents as this mod has them so far: the
    /// last written, else the game's. Two edits of one file (both Links'
    /// packs, the pause menu's table) build on each other this way, in
    /// whichever order they run.
    pub fn read(&self, rel: &str) -> Result<Vec<u8>> {
        let rel = self.romfs.resolve(rel);
        match self.held(&rel) {
            Held::Pending(contents) => Ok(contents.to_vec()),
            Held::Written(path) => self.romfs.read_at(&path, &rel),
            Held::Game => self.romfs.read(&rel),
        }
    }

    /// Whether [`Self::read`] finds a file at `rel`, this mod's or the game's.
    pub fn has(&self, rel: &str) -> bool {
        let rel = self.romfs.resolve(rel);
        !matches!(self.held(&rel), Held::Game) || self.romfs.has(&rel)
    }

    /// How many bytes [`Self::read`] gives for `rel`, already resolved.
    fn size(&self, rel: &str) -> Result<usize> {
        match self.held(rel) {
            Held::Pending(contents) => Ok(contents.len()),
            Held::Written(path) => self.romfs.size_at(&path, rel),
            Held::Game => self.romfs.size(rel),
        }
    }

    /// `rel`'s contents, already resolved, as this mod has them so far.
    fn held(&self, rel: &str) -> Held<'_> {
        if let Some((_, contents)) = self.pending.iter().rev().find(|(r, _)| r == rel) {
            return Held::Pending(contents);
        }
        match self.written.iter().any(|w| w == rel) {
            true => Held::Written(self.staging.join("romfs").join(rel)),
            false => Held::Game,
        }
    }

    /// Actor `name`'s pack as this mod has it so far, [`ActorPack::load`]
    /// being the game's. A pack built from another starts from this one, or
    /// it carries files the mod changed as they were, and the game keeps
    /// whichever copy of a file loads first.
    pub fn pack(&self, name: &str) -> Result<ActorPack> {
        ActorPack::from_bytes(name, self.read(&pack_file(name))?)
    }

    /// The romfs this builds over.
    pub fn romfs(&self) -> &'a Romfs {
        self.romfs
    }

    /// Every file written so far, by its romfs path, in order.
    pub fn written(&self) -> &[String] {
        &self.written
    }

    /// Write a changed file, given its decompressed contents. Its RESTBL
    /// entry grows from what [`Self::read`] had. A stamped name is written
    /// under the game's own stamp ([`stamped`](crate::stamped)).
    pub fn write(&mut self, rel: &str, contents: &[u8]) -> Result<()> {
        let rel = self.romfs.resolve(rel);
        let rel = rel.as_ref();
        let old_size = self.size(rel)?;
        self.restbl.resize(rel, old_size, contents.len())?;
        self.put(rel, contents)
    }

    /// Write a changed file that took on parts of `like`, a shipped file of
    /// its type `like_size` bytes: its entry grows by its bytes, and to at
    /// least `like`'s at its new size, since each part costs the game more
    /// than its bytes.
    pub fn write_like(
        &mut self,
        rel: &str,
        contents: &[u8],
        like: &str,
        like_size: usize,
    ) -> Result<()> {
        self.write(rel, contents)?;
        self.floor(rel, like, like_size, contents.len())
    }

    /// Write a file whose own size isn't to go by: its RESTBL entry is
    /// raised to what a new file of its size needs, sized from `like`,
    /// which is `like_size` bytes (see [`Self::add`]), never lowered.
    pub fn write_unread_sized(
        &mut self,
        rel: &str,
        contents: &[u8],
        like: &str,
        like_size: usize,
    ) -> Result<()> {
        self.floor(rel, like, like_size, contents.len())?;
        self.put(&self.romfs.resolve(rel), contents)
    }

    /// Write a file the game doesn't ship, its RESTBL entry sized from
    /// `like`, a file of the same type the game ships or this mod adds.
    pub fn add(&mut self, rel: &str, contents: &[u8], like: &str) -> Result<()> {
        let like_size = self.size(&self.romfs.resolve(like))?;
        self.add_sized(rel, contents, like, like_size)
    }

    /// [`Self::add`] for a `like` known to be `like_size` bytes.
    pub fn add_sized(
        &mut self,
        rel: &str,
        contents: &[u8],
        like: &str,
        like_size: usize,
    ) -> Result<()> {
        self.add_entry(rel, like, like_size, contents.len())?;
        self.put(rel, contents)
    }

    /// Write a file of a type the RESTBL doesn't list (streamed audio), so
    /// with no entry.
    pub fn add_unlisted(&mut self, rel: &str, contents: &[u8]) -> Result<()> {
        self.put(rel, contents)
    }

    /// Account for a file inside a changed pack, which has its own RESTBL
    /// entry. Like every call on an existing entry, a stamped name sizes the
    /// game's own stamp ([`stamped`](crate::stamped)), as [`Self::write`] does.
    pub fn resize(&mut self, path: &str, old_size: usize, new_size: usize) -> Result<()> {
        let path = self.romfs.resolve(path);
        self.restbl.resize(&path, old_size, new_size)
    }

    /// Account for a byml inside a changed pack that gained nodes: see
    /// [`Restbl::scale`].
    pub fn scale(&mut self, path: &str, old_size: usize, new_size: usize) -> Result<()> {
        let path = self.romfs.resolve(path);
        self.restbl.scale(&path, old_size, new_size)
    }

    /// Account for a file inside a changed pack that took on parts of
    /// `like`, a shipped file of its type `like_size` bytes: its entry
    /// grows by its bytes, and to at least `like`'s at its new size, since
    /// each part costs the game more than its bytes.
    pub fn resize_like(
        &mut self,
        path: &str,
        old_size: usize,
        new_size: usize,
        like: &str,
        like_size: usize,
    ) -> Result<()> {
        self.resize(path, old_size, new_size)?;
        self.floor(path, like, like_size, new_size)
    }

    /// Raise `path`'s entry to at least what `like`, `like_size` bytes,
    /// would need at `new_size`.
    fn floor(&mut self, path: &str, like: &str, like_size: usize, new_size: usize) -> Result<()> {
        self.raise(path, self.like(like, like_size, new_size)?)
    }

    /// The RESTBL size a file of `new_size` bytes needs, going by `like`,
    /// a file of its type that is `like_size` bytes.
    fn like(&self, like: &str, like_size: usize, new_size: usize) -> Result<u32> {
        let like = self.romfs.resolve(like);
        self.restbl.like(&like, like_size, new_size)
    }

    /// Rewrite `param`, a path inside the pack, with `edit` in the pack of each
    /// actor `packs` names, and size its RESTBL entry. `edit` gets the file's
    /// bytes and gives the new ones. Every copy is edited alike, since whichever
    /// pack loads first serves it to all.
    pub fn edit_param(
        &mut self,
        packs: &[&str],
        param: &str,
        edit: impl Fn(&[u8]) -> Result<Vec<u8>>,
    ) -> Result<()> {
        let mut sizes = None;
        for pack in packs {
            let rel = pack_file(pack);
            let sarc = Sarc::new(self.read(&rel)?).with_context(|| format!("reading {rel}"))?;
            let old = (sarc.get_data(param)).with_context(|| format!("{rel} has no {param}"))?;
            let new = edit(old)?;
            sizes = Some((old.len(), new.len()));
            let packed = SarcWriter::from_sarc(&sarc)
                .with_file(param, new)
                .to_binary();
            self.write(&rel, &packed)?;
        }
        let (old, new) = sizes.context("no pack to edit")?;
        self.resize(param, old, new)
    }

    /// Raise `path`'s RESTBL entry to at least `size`.
    pub fn raise(&mut self, path: &str, size: u32) -> Result<()> {
        let path = self.romfs.resolve(path);
        self.restbl.raise(&path, size)
    }

    /// Whether `path` has a RESTBL entry: a shipped file the game sizes.
    pub fn has_entry(&self, path: &str) -> bool {
        self.entry(path).is_some()
    }

    /// `path`'s RESTBL entry.
    pub fn entry(&self, path: &str) -> Option<u32> {
        self.restbl.get(&self.romfs.resolve(path))
    }

    /// Give a new file inside a pack its RESTBL entry, sized from `like`, a
    /// shipped file of the same type that is `like_size` bytes.
    pub fn add_entry(
        &mut self,
        path: &str,
        like: &str,
        like_size: usize,
        new_size: usize,
    ) -> Result<()> {
        let size = self.like(like, like_size, new_size)?;
        self.restbl.add(path, size)
    }

    /// [`Self::add_entry`] for a byml that may hold more nodes than `like`:
    /// see [`Restbl::scaled_like`].
    pub fn add_scaled_entry(
        &mut self,
        path: &str,
        like: &str,
        like_size: usize,
        new_size: usize,
    ) -> Result<()> {
        let size = (self.restbl).scaled_like(&self.romfs.resolve(like), like_size, new_size)?;
        self.restbl.add(path, size)
    }

    /// Have `rel`, already resolved, written with the next batch.
    fn put(&mut self, rel: &str, contents: &[u8]) -> Result<()> {
        note(&mut self.written, rel);
        self.pending.push((rel.to_owned(), contents.to_vec()));
        self.pending_bytes += contents.len();
        match self.pending_bytes >= BATCH_BYTES {
            true => self.flush(),
            false => Ok(()),
        }
    }

    /// Compress and write every pending file at once, each on the core
    /// that compressed it.
    fn flush(&mut self) -> Result<()> {
        let dicts = self.romfs.dicts();
        let pending = std::mem::take(&mut self.pending);
        self.pending_bytes = 0;
        let root = self.staging.join("romfs");
        let write = |(rel, contents): &&(String, Vec<u8>)| -> Result<()> {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().expect("romfs paths have a parent"))?;
            std::fs::write(&path, dicts.compress(rel, contents)?)
                .with_context(|| format!("writing {}", path.display()))
        };
        par_map(&latest(&pending), write).into_iter().collect()
    }

    /// Write the RESTBL, swap the new mod in and return the romfs paths
    /// written, RESTBL included.
    pub fn finish(mut self) -> Result<Vec<String>> {
        let restbl_rel = std::mem::take(&mut self.restbl_rel);
        self.put(&restbl_rel, &self.restbl.to_binary())?;
        self.flush()?;
        swap_in(&self.staging, &self.mod_dir)?;
        Ok(self.written)
    }
}

/// List `rel` among the files `written`, once however often it's written.
fn note(written: &mut Vec<String>, rel: &str) {
    if !written.iter().any(|w| w == rel) {
        written.push(rel.to_owned());
    }
}

/// Each file's last contents among `pending`, in the order they came: a
/// file written twice keeps its last, so only that is written.
fn latest(pending: &[(String, Vec<u8>)]) -> Vec<&(String, Vec<u8>)> {
    let last: HashMap<&str, usize> = (pending.iter().enumerate())
        .map(|(i, (rel, _))| (rel.as_str(), i))
        .collect();
    let latest = pending
        .iter()
        .enumerate()
        .filter(|(i, (rel, _))| last[rel.as_str()] == *i);
    latest.map(|(_, file)| file).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_written_twice_keeps_its_last_contents() {
        let file = |rel: &str, byte| (rel.to_owned(), vec![byte]);
        let pending = [file("a", 1), file("b", 2), file("a", 3)];
        assert_eq!(latest(&pending), [&pending[1], &pending[2]]);
    }

    #[test]
    fn a_file_written_twice_is_listed_once() {
        let mut written = Vec::new();
        for rel in ["a", "b", "a"] {
            note(&mut written, rel);
        }
        assert_eq!(written, ["a", "b"]);
    }
}
