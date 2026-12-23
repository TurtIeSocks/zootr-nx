use std::borrow::Cow;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result, anyhow, ensure};

use roead::sarc::{Sarc, SarcWriter};

use nup_format::{Dir, File, Node, Nup};
use ounce_formats::{DICTS, Dicts, FRAME_START, Restbl, par_map, stamp, stamped_among};

use crate::{files_with_suffix, pack_file};

/// The game's files, read-only: an extracted romfs folder, over the package
/// it came from when it holds only some of them. A clone shares its
/// dictionaries.
#[derive(Clone)]
pub struct Romfs {
    root: PathBuf,
    dicts: Arc<Dicts>,
    /// The package the folder came from and its romfs, which has every
    /// file. `None` for a folder that's whole.
    package: Option<(Arc<Nup>, Dir)>,
    /// Folders laid out like it that [`Romfs::read`] tries first, top
    /// first: mods, for a preview. Empty for the game itself.
    layers: Arc<[PathBuf]>,
}

impl Romfs {
    pub fn open(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        let path = root.join(DICTS);
        let raw = std::fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
        let dicts = Arc::new(Dicts::parse(&raw)?);
        let layers = Arc::new([]);
        Ok(Self {
            root,
            dicts,
            package: None,
            layers,
        })
    }

    /// This romfs over `dir` of `nup`, the package its folder came from: a
    /// file the folder lacks is read from there.
    pub fn over(self, nup: Arc<Nup>, dir: Dir) -> Self {
        Self {
            package: Some((nup, dir)),
            ..self
        }
    }

    /// This romfs read through `layers` first, top first. Only a preview
    /// wants one: a seed's build compares against the game itself.
    pub fn layered(&self, layers: Vec<PathBuf>) -> Self {
        let layers = layers.into();
        Self {
            layers,
            ..self.clone()
        }
    }

    /// The layer `rel` reads from, if one has it.
    pub fn layer_of(&self, rel: &str) -> Option<&Path> {
        let rel = self.resolve(rel);
        let has = |dir: &&PathBuf| dir.join(rel.as_ref()).is_file();
        self.layers.iter().find(has).map(PathBuf::as_path)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn dicts(&self) -> &Dicts {
        &self.dicts
    }

    /// The romfs-relative path of a file under this root, with `/` separators.
    pub fn rel(&self, path: &Path) -> Result<String> {
        let rel = path.strip_prefix(&self.root)?;
        Ok(rel.to_string_lossy().replace('\\', "/"))
    }

    /// `rel` as this romfs names it: see [`stamped`].
    pub fn resolve<'a>(&self, rel: &'a str) -> Cow<'a, str> {
        let found = stamped(&self.root, rel);
        let here = found != rel || stamp(rel).is_none() || self.root.join(rel).exists();
        let Some((nup, _)) = self.package.as_ref().filter(|_| !here) else {
            return found;
        };
        let (dir, file) = split(rel);
        let names = (self.nodes(dir)).filter(|n| matches!(n, Node::File(_)));
        match stamped_among(names.map(|n| nup.name(n)), file) {
            Some(name) => Cow::Owned(joined(dir, name)),
            None => found,
        }
    }

    /// A file's contents, decompressed when it is zstd. A stamped name
    /// reads this romfs's file under its own stamp ([`stamped`]).
    pub fn read(&self, rel: &str) -> Result<Vec<u8>> {
        let rel = self.resolve(rel);
        self.dicts.decompress(&rel, &self.raw(&rel)?)
    }

    /// `rel`'s bytes, already resolved, as the game stores them.
    fn raw(&self, rel: &str) -> Result<Vec<u8>> {
        let path = self.path(rel);
        let reading = || format!("reading {}", path.display());
        match self.packaged(rel).filter(|_| !path.is_file()) {
            Some((nup, file)) => nup.read(file).with_context(reading),
            None => std::fs::read(&path).with_context(reading),
        }
    }

    /// `rel`, already resolved, in the package.
    fn packaged(&self, rel: &str) -> Option<(&Nup, File)> {
        let (nup, dir) = self.package.as_ref()?;
        match nup.find(*dir, rel)? {
            Node::File(file) => Some((nup, file)),
            Node::Dir(_) => None,
        }
    }

    /// Whether the game, or a layer over it, has the file `rel`.
    pub fn has(&self, rel: &str) -> bool {
        let rel = self.resolve(rel);
        self.path(&rel).is_file() || self.packaged(&rel).is_some()
    }

    /// What the package's folder `dir` holds.
    fn nodes(&self, dir: &str) -> impl Iterator<Item = Node> {
        let found = self.package.as_ref().and_then(|(nup, top)| {
            let Node::Dir(dir) = nup.find(*top, dir)? else {
                return None;
            };
            Some(nup.children(dir))
        });
        found.into_iter().flatten()
    }

    /// The paths of the game's files at `at`, sorted: a folder's, in it and
    /// below, else every file whose path starts with `at`. That finds a
    /// file named for its platform by the stem before it (`Pack/Bootup.`).
    /// Empty when the game has none.
    pub fn files(&self, at: &str) -> Result<Vec<String>> {
        let (dir, name) = split(at);
        let mut found = Vec::new();
        if let Some((nup, _)) = &self.package {
            for node in self.nodes(at) {
                list(nup, node, at, &mut found);
            }
            if found.is_empty() {
                let files = self.nodes(dir).filter(|n| matches!(n, Node::File(_)));
                let named = files.map(|n| nup.name(n)).filter(|n| n.starts_with(name));
                found.extend(named.map(|n| joined(dir, n)));
            }
        } else if self.root.join(at).is_dir() {
            for path in files_with_suffix(&self.root.join(at), "")? {
                found.push(self.rel(&path)?);
            }
        } else if self.root.join(dir).is_dir() {
            for entry in std::fs::read_dir(self.root.join(dir))? {
                let entry = entry?;
                let file = entry.file_name().to_string_lossy().into_owned();
                if file.starts_with(name) && entry.path().is_file() {
                    found.push(joined(dir, &file));
                }
            }
        }
        found.sort();
        Ok(found)
    }

    /// Where `rel`, already resolved, is read from: the first layer that
    /// has it, else the game's folder.
    fn path(&self, rel: &str) -> PathBuf {
        self.layer_of(rel).unwrap_or(&self.root).join(rel)
    }

    /// The RESTBL file's romfs-relative path. The game ships exactly one.
    pub fn restbl_rel(&self) -> Result<String> {
        let dir = self.root.join("System/Resource");
        let found = files_with_suffix(&dir, ".rsizetable.zs")?;
        let [only] = found.as_slice() else {
            return Err(anyhow!(
                "expected one RESTBL in {}, found {}",
                dir.display(),
                found.len()
            ));
        };
        self.rel(only)
    }
}

/// `rel`'s folder and its own name.
fn split(rel: &str) -> (&str, &str) {
    rel.rsplit_once('/').unwrap_or(("", rel))
}

fn joined(dir: &str, name: &str) -> String {
    match dir {
        "" => name.to_owned(),
        dir => format!("{dir}/{name}"),
    }
}

/// `node`'s files, in `dir`, onto `found` by their paths.
fn list(nup: &Nup, node: Node, dir: &str, found: &mut Vec<String>) {
    let path = joined(dir, nup.name(node));
    match node {
        Node::File(_) => found.push(path),
        Node::Dir(d) => nup.children(d).for_each(|n| list(nup, n, &path, found)),
    }
}

/// `rel` as the romfs at `root` names it. Each build stamps some files
/// with its version, and not all alike: 1.0.0's `Product.100` is
/// `Product.110` or `Product.111` in 1.1.1. A stamped name `root` lacks is
/// looked up in its folder under any stamp ([`stamped_among`]). Anything
/// else, or a name no stamp finds, is `rel` as it is.
pub fn stamped<'a>(root: &Path, rel: &'a str) -> Cow<'a, str> {
    if stamp(rel).is_none() || root.join(rel).exists() {
        return Cow::Borrowed(rel);
    }
    let (dir, file) = split(rel);
    let entries = std::fs::read_dir(root.join(dir)).into_iter().flatten();
    let names: Vec<String> = entries
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .collect();
    match stamped_among(names.iter().map(String::as_str), file) {
        Some(found) => Cow::Owned(joined(dir, found)),
        None => Cow::Borrowed(rel),
    }
}

/// How much a mod holds uncompressed before compressing it: enough files
/// to keep every core busy, few enough to keep memory down.
const BATCH_BYTES: usize = 16 << 20;

/// Marks a mod folder as generated, so regenerating may clear it.
const MARKER: &str = ".ounce-mod";

/// Whether [`ModBuilder`] made the folder `dir`, finished or not.
pub fn is_generated(dir: &Path) -> bool {
    dir.join(MARKER).exists()
}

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

/// `dir` with `suffix`, hidden next to it.
fn sibling(dir: &Path, suffix: &str) -> Result<PathBuf> {
    let name = dir.file_name().context("mod folder has no name")?;
    Ok(dir.with_file_name(format!(".{}.{suffix}", name.to_string_lossy())))
}

/// Refuse to `verb` `dir` unless it is missing, empty or carries our
/// marker: a mistyped path must never touch someone's files.
fn ensure_ours(dir: &Path, verb: &str) -> Result<()> {
    if dir.exists() && !is_generated(dir) {
        ensure!(
            std::fs::read_dir(dir)?.next().is_none(),
            "{} exists and wasn't made by this tool (no {MARKER}); refusing to {verb} it",
            dir.display()
        );
    }
    Ok(())
}

/// Delete `dir` if it exists, but only when [`ensure_ours`] allows it.
fn clear(dir: &Path) -> Result<()> {
    clear_with(dir, |d| std::fs::remove_dir_all(d))
}

/// [`clear`], deleting with `remove`. A delete cut short (seen on the Mac:
/// "Directory not empty", something writing into it meanwhile) may have
/// taken the marker already, which left the folder blocking every install
/// after. So the marker goes back on each failure, and it tries once more.
fn clear_with(dir: &Path, remove: impl Fn(&Path) -> std::io::Result<()>) -> Result<()> {
    ensure_ours(dir, "clear")?;
    if !dir.exists() {
        return Ok(());
    }
    let mut tries = 2;
    loop {
        let Err(e) = remove(dir) else { return Ok(()) };
        if dir.exists() {
            std::fs::write(dir.join(MARKER), b"")?;
        }
        tries -= 1;
        if tries == 0 {
            return Err(e).with_context(|| format!("clearing {}", dir.display()));
        }
    }
}

impl<'a> ModBuilder<'a> {
    /// `mod_dir` is the folder the game loads as a mod, holding `romfs/`.
    /// `finish` replaces it whole, so stale files from an earlier seed can't
    /// leak in.
    pub fn new(romfs: &'a Romfs, mod_dir: &Path) -> Result<Self> {
        ensure_ours(mod_dir, "replace")?;
        let staging = sibling(mod_dir, "part")?;
        clear(&staging)?;
        std::fs::create_dir_all(&staging)?;
        std::fs::write(staging.join(MARKER), b"")?;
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
            Ok(contents) => Ok(contents.to_vec()),
            Err(Some(path)) => {
                let reading = || format!("reading {}", path.display());
                let raw = std::fs::read(&path).with_context(reading)?;
                self.romfs.dicts().decompress(&rel, &raw)
            }
            Err(None) => self.romfs.read(&rel),
        }
    }

    /// How many bytes [`Self::read`] gives for `rel`, already resolved,
    /// learnt from the start of its file: a write asks every file's old
    /// size, and reading each one whole for it was a tenth of the writes.
    fn size(&self, rel: &str) -> Result<usize> {
        match self.held(rel) {
            Ok(contents) => Ok(contents.len()),
            Err(path) => {
                let path = path.unwrap_or_else(|| self.romfs.path(rel));
                if let Some((nup, file)) = self.romfs.packaged(rel).filter(|_| !path.is_file()) {
                    let raw = nup.read(file)?;
                    return self.romfs.dicts().size(rel, raw.len(), &raw);
                }
                let reading = || format!("reading {}", path.display());
                let file = std::fs::File::open(&path).with_context(reading)?;
                let len = file.metadata().with_context(reading)?.len() as usize;
                let mut start = Vec::new();
                (file.take(FRAME_START).read_to_end(&mut start)).with_context(reading)?;
                self.romfs.dicts().size(rel, len, &start)
            }
        }
    }

    /// `rel`'s contents, already resolved, as this mod has them so far:
    /// the bytes waiting to be written, else the file it wrote them to,
    /// else `None` for the game's.
    fn held(&self, rel: &str) -> Result<&[u8], Option<PathBuf>> {
        if let Some((_, contents)) = self.pending.iter().rev().find(|(r, _)| r == rel) {
            return Ok(contents);
        }
        let written = self.written.iter().any(|w| w == rel);
        Err(written.then(|| self.staging.join("romfs").join(rel)))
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
    /// under the game's own stamp ([`stamped`]).
    pub fn write(&mut self, rel: &str, contents: &[u8]) -> Result<()> {
        let rel = self.romfs.resolve(rel);
        let rel = rel.as_ref();
        let old_size = self.size(rel)?;
        self.restbl.resize(rel, old_size, contents.len())?;
        self.put(rel, contents)?;
        self.written.push(rel.to_owned());
        Ok(())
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
        let rel = self.romfs.resolve(rel).into_owned();
        let size = self.restbl.like(like, like_size, contents.len())?;
        self.restbl.raise(&rel, size)?;
        self.put(&rel, contents)?;
        self.written.push(rel);
        Ok(())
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
        self.put(rel, contents)?;
        self.written.push(rel.to_owned());
        Ok(())
    }

    /// Write a file of a type the RESTBL doesn't list (streamed audio), so
    /// with no entry.
    pub fn add_unlisted(&mut self, rel: &str, contents: &[u8]) -> Result<()> {
        self.put(rel, contents)?;
        self.written.push(rel.to_owned());
        Ok(())
    }

    /// Account for a file inside a changed pack, which has its own RESTBL
    /// entry. Like every RESTBL call here, a stamped name sizes the game's
    /// own stamp ([`stamped`]), as [`Self::write`] does.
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
        let floor = self
            .restbl
            .like(&self.romfs.resolve(like), like_size, new_size)?;
        self.raise(path, floor)
    }

    /// Rewrite `param` with `edit` in each actor pack of `packs`, and size
    /// its RESTBL entry. Every copy is edited alike, since whichever pack
    /// loads first serves it to all.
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
        let size = self
            .restbl
            .like(&self.romfs.resolve(like), like_size, new_size)?;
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

    fn put(&mut self, rel: &str, contents: &[u8]) -> Result<()> {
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
        let (restbl_rel, restbl) = (self.restbl_rel.clone(), self.restbl.to_binary());
        self.put(&restbl_rel, &restbl)?;
        self.flush()?;
        self.written.push(self.restbl_rel);
        swap_in(&self.staging, &self.mod_dir)?;
        Ok(self.written)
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

/// Replace `mod_dir` whole with `staging`, keeping it until the move lands.
fn swap_in(staging: &Path, mod_dir: &Path) -> Result<()> {
    let old = sibling(mod_dir, "old")?;
    clear(&old)?;
    let moved = mod_dir.exists();
    if moved {
        std::fs::rename(mod_dir, &old)?;
    }
    if let Err(e) = std::fs::rename(staging, mod_dir) {
        if moved {
            _ = std::fs::rename(&old, mod_dir);
        }
        return Err(e).with_context(|| format!("moving the mod into {}", mod_dir.display()));
    }
    clear(&old)
}

/// Copy a written mod folder over `to`, staged and swapped in as
/// [`ModBuilder::finish`] does, so a failed copy leaves `to` as it was.
pub fn copy_mod(from: &Path, to: &Path) -> Result<()> {
    ensure_ours(to, "replace")?;
    let staging = sibling(to, "part")?;
    clear(&staging)?;
    copy_dir(from, &staging)
        .with_context(|| format!("copying {} to {}", from.display(), to.display()))?;
    std::fs::write(staging.join(MARKER), b"")?;
    swap_in(&staging, to)
}

fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let dest = to.join(entry.file_name());
        match entry.file_type()?.is_dir() {
            true => copy_dir(&entry.path(), &dest)?,
            false => _ = std::fs::copy(entry.path(), &dest)?,
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stamped_name_finds_the_file_under_its_own_stamp() {
        let root = scratch::dir("ounce-stamp");
        std::fs::create_dir_all(root.join("Mals")).unwrap();
        for f in [
            "USen.Product.100.sarc.zs",
            "USen.Product.90.sarc.zs",
            "USes.Product.100.sarc.zs",
        ] {
            std::fs::write(root.join("Mals").join(f), b"").unwrap();
        }
        std::fs::write(root.join("Top.Product.111.byml"), b"").unwrap();
        let s = |rel| stamped(&root, rel).into_owned();
        assert_eq!(
            s("Mals/USen.Product.110.sarc.zs"),
            "Mals/USen.Product.100.sarc.zs"
        );
        assert_eq!(
            s("Mals/USen.Product.100.sarc.zs"),
            "Mals/USen.Product.100.sarc.zs"
        );
        assert_eq!(s("Top.Product.100.byml"), "Top.Product.111.byml");
        // Nothing to find, or no stamp to look by: as it is.
        assert_eq!(
            s("Mals/JPja.Product.110.sarc.zs"),
            "Mals/JPja.Product.110.sarc.zs"
        );
        assert_eq!(
            s("Gone/USen.Product.110.sarc.zs"),
            "Gone/USen.Product.110.sarc.zs"
        );
        assert_eq!(s("Mals/USen.sarc.zs"), "Mals/USen.sarc.zs");
        std::fs::remove_dir_all(root).unwrap();
    }

    /// A folder holding some of a package's files, over the package.
    fn partial(name: &str) -> (scratch::Scratch, Romfs) {
        use nup_format::fixture::{Package, build};
        let base = scratch::dir(name);
        let root = base.join("romfs");
        let files: &[(&str, &[u8])] = &[
            ("romfs/Fake/here.bin", b"packaged"),
            ("romfs/Fake/left.bin", b"left out"),
            ("romfs/Fake/Deep/one.Product.100.bin", b"stamped"),
            ("romfs/Fake.Mac.bin", b"by platform"),
        ];
        let packages = [Package {
            kind: 1,
            version: 1,
            title_id: 2,
            files,
        }];
        std::fs::create_dir_all(root.join("Fake")).unwrap();
        std::fs::write(root.join("Fake/here.bin"), b"extracted").unwrap();
        std::fs::write(base.join("fake.nup"), build(&packages)).unwrap();
        let nup = Arc::new(Nup::open(base.join("fake.nup")).unwrap());
        let dir = nup.packages()[0].romfs.unwrap();
        let names = ["zs", "bcett.byml", "pack", "bkprb"].map(|n| format!("{n}.zsdic"));
        let dicts = names.map(|n| (n, b"fake".to_vec()));
        let mut packed = SarcWriter::new(roead::Endian::Little).with_files(dicts);
        let packed = zstd::encode_all(&*packed.to_binary(), 0).unwrap();
        std::fs::create_dir_all(root.join("Pack")).unwrap();
        std::fs::write(root.join(DICTS), packed).unwrap();
        (base, Romfs::open(root).unwrap().over(nup, dir))
    }

    #[test]
    fn what_the_folder_lacks_is_read_from_the_package() {
        let (base, romfs) = partial("ounce-package");
        assert_eq!(romfs.read("Fake/here.bin").unwrap(), b"extracted");
        assert_eq!(romfs.read("Fake/left.bin").unwrap(), b"left out");
        let other = "Fake/Deep/one.Product.111.bin";
        assert_eq!(romfs.resolve(other), "Fake/Deep/one.Product.100.bin");
        assert_eq!(romfs.read(other).unwrap(), b"stamped");
        assert!(romfs.has("Fake/left.bin") && romfs.has(other));
        assert!(!romfs.has("Fake/gone.bin") && !romfs.has("Fake/Deep"));
        assert!(romfs.read("Fake/gone.bin").is_err());
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn the_files_of_a_folder_are_the_package_s() {
        let (base, romfs) = partial("ounce-listing");
        let all = [
            "Fake/Deep/one.Product.100.bin",
            "Fake/here.bin",
            "Fake/left.bin",
        ];
        assert_eq!(romfs.files("Fake").unwrap(), all);
        assert_eq!(romfs.files("Fake.").unwrap(), ["Fake.Mac.bin"]);
        assert_eq!(romfs.files("Fake/left.bin").unwrap(), ["Fake/left.bin"]);
        assert!(romfs.files("Gone").unwrap().is_empty());
        let whole = Romfs {
            package: None,
            ..romfs
        };
        assert_eq!(whole.files("Fake").unwrap(), ["Fake/here.bin"]);
        assert_eq!(whole.files("Fake/he").unwrap(), ["Fake/here.bin"]);
        assert!(whole.files("Gone").unwrap().is_empty());
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn a_file_written_twice_keeps_its_last_contents() {
        let file = |rel: &str, byte| (rel.to_owned(), vec![byte]);
        let pending = [file("a", 1), file("b", 2), file("a", 3)];
        assert_eq!(latest(&pending), [&pending[1], &pending[2]]);
    }

    #[test]
    fn clear_only_deletes_our_folders() {
        let base = scratch::dir("ounce-clear");
        let (theirs, ours) = (base.join("theirs"), base.join("ours"));
        for dir in [&theirs, &ours] {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(dir.join("save.dat"), b"x").unwrap();
        }
        std::fs::write(ours.join(MARKER), b"").unwrap();
        assert!(clear(&theirs).is_err());
        clear(&ours).unwrap();
        assert!(theirs.exists() && !ours.exists());
        assert_eq!(sibling(&ours, "part").unwrap(), base.join(".ours.part"));
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn a_delete_cut_short_leaves_the_folder_ours() {
        let base = scratch::dir("ounce-cut");
        let ours = base.join("ours");
        std::fs::create_dir_all(&ours).unwrap();
        std::fs::write(ours.join(MARKER), b"").unwrap();
        std::fs::write(ours.join("a.bin"), b"x").unwrap();
        // Takes the marker, then fails, as a delete raced by a writer does.
        let cut_short = |d: &Path| {
            std::fs::remove_file(d.join(MARKER))?;
            Err(std::io::Error::other("Directory not empty"))
        };
        assert!(clear_with(&ours, cut_short).is_err());
        assert!(ours.join(MARKER).exists());
        clear(&ours).unwrap();
        assert!(!ours.exists());
        // Cut short once, the second try clears it.
        std::fs::create_dir_all(&ours).unwrap();
        std::fs::write(ours.join(MARKER), b"").unwrap();
        let tried = std::cell::Cell::new(false);
        let once = |d: &Path| match tried.replace(true) {
            false => cut_short(d),
            true => std::fs::remove_dir_all(d),
        };
        clear_with(&ours, once).unwrap();
        assert!(!ours.exists());
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn copy_mod_leaves_a_foreign_folder_where_it_is() {
        let base = scratch::dir("ounce-copy");
        let (from, to) = (base.join("from"), base.join("theirs"));
        for dir in [&from, &to] {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::write(from.join("a.bin"), b"new").unwrap();
        std::fs::write(to.join("save.dat"), b"x").unwrap();
        assert!(copy_mod(&from, &to).is_err());
        assert_eq!(std::fs::read(to.join("save.dat")).unwrap(), b"x");
        assert!(!sibling(&to, "old").unwrap().exists());
        assert!(!sibling(&to, "part").unwrap().exists());
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn a_failed_swap_puts_the_old_mod_back() {
        let base = scratch::dir("ounce-swap");
        let mod_dir = base.join("mod");
        std::fs::create_dir_all(&mod_dir).unwrap();
        std::fs::write(mod_dir.join(MARKER), b"").unwrap();
        std::fs::write(mod_dir.join("a.bin"), b"old").unwrap();
        assert!(swap_in(&base.join("missing"), &mod_dir).is_err());
        assert_eq!(std::fs::read(mod_dir.join("a.bin")).unwrap(), b"old");
        std::fs::remove_dir_all(base).unwrap();
    }
}
