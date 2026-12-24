//! Reads the game's files, from its folder or the package behind it.

use std::borrow::Cow;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result, bail};

use nup_format::{Dir, File, Node, Nup};
use ounce_formats::{DICT_PACK, Dicts, FRAME_START, stamp, stamped_among};

use crate::files_with_suffix;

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

/// Where a file is kept.
enum Stored<'a> {
    /// In the game's folder, or a layer's.
    Folder(PathBuf),
    /// In the package alone.
    Package(&'a Nup, File),
}

impl Romfs {
    /// The romfs extracted to the folder `root`.
    pub fn open(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        let path = root.join(DICT_PACK);
        let raw = std::fs::read(&path).with_context(|| reading(path.display()))?;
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

    /// Its folder.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The dictionaries its files are compressed with.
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
        let here = found != rel
            || stamp(rel).is_none()
            || self.root.join(rel).exists()
            || self.packaged(rel).is_some();
        let Some((nup, _)) = self.package.as_ref().filter(|_| !here) else {
            return found;
        };
        let (dir, file) = split(rel);
        match stamped_among(self.names(nup, dir), file) {
            Some(name) => Cow::Owned(joined(dir, name)),
            None => found,
        }
    }

    /// A file's contents, decompressed when it is zstd. A stamped name
    /// reads this romfs's file under its own stamp ([`stamped`]).
    pub fn read(&self, rel: &str) -> Result<Vec<u8>> {
        let rel = self.resolve(rel);
        match self.stored(&rel) {
            Stored::Folder(path) => self.read_at(&path, &rel),
            Stored::Package(nup, file) => {
                let raw = nup.read(file).with_context(|| reading(&rel))?;
                self.dicts.decompress(&rel, &raw)
            }
        }
    }

    /// The contents of `rel` as the file `path` stores them.
    pub(crate) fn read_at(&self, path: &Path, rel: &str) -> Result<Vec<u8>> {
        let raw = std::fs::read(path).with_context(|| reading(path.display()))?;
        self.dicts.decompress(rel, &raw)
    }

    /// How many bytes [`Self::read`] gives for `rel`, already resolved.
    pub(crate) fn size(&self, rel: &str) -> Result<usize> {
        match self.stored(rel) {
            Stored::Folder(path) => self.size_at(&path, rel),
            Stored::Package(nup, file) => {
                let start = nup.head(file, FRAME_START);
                let start = start.with_context(|| reading(rel))?;
                self.dicts.size(rel, nup.size(file) as usize, &start)
            }
        }
    }

    /// How many bytes [`Self::read_at`] gives, learnt from the start of the
    /// file: a write asks every file's old size, and reading each one whole
    /// for it was a tenth of the writes.
    pub(crate) fn size_at(&self, path: &Path, rel: &str) -> Result<usize> {
        let reading = || reading(path.display());
        let file = std::fs::File::open(path).with_context(reading)?;
        let len = file.metadata().with_context(reading)?.len() as usize;
        let mut start = Vec::new();
        (file.take(FRAME_START).read_to_end(&mut start)).with_context(reading)?;
        self.dicts.size(rel, len, &start)
    }

    /// Where `rel`, already resolved, is read from. A file nothing has is
    /// looked for in the folder, which then says it's missing.
    fn stored(&self, rel: &str) -> Stored<'_> {
        let path = self.path(rel);
        match self.packaged(rel).filter(|_| !path.is_file()) {
            Some((nup, file)) => Stored::Package(nup, file),
            None => Stored::Folder(path),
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

    /// The package's folder `dir`.
    fn folder(&self, dir: &str) -> Option<Dir> {
        let (nup, top) = self.package.as_ref()?;
        match nup.find(*top, dir)? {
            Node::Dir(dir) => Some(dir),
            Node::File(_) => None,
        }
    }

    /// The names of the package's files in `dir`, none below it.
    fn names<'a>(&self, nup: &'a Nup, dir: &str) -> impl Iterator<Item = &'a str> {
        let nodes = self.folder(dir).map(|dir| nup.children(dir));
        let files = nodes.into_iter().flatten();
        let files = files.filter(|n| matches!(n, Node::File(_)));
        files.map(|n| nup.name(n))
    }

    /// The paths of the game's files at `at`, sorted: a folder's, in it and
    /// below, else every file whose path starts with `at`. That finds a
    /// file named for its platform by the stem before it (`Pack/Bootup.`).
    /// Empty when the game has none.
    pub fn files(&self, at: &str) -> Result<Vec<String>> {
        let (dir, name) = split(at);
        let mut found = Vec::new();
        if let Some((nup, _)) = &self.package {
            if let Some(folder) = self.folder(at) {
                let files = nup.files(folder)?;
                found.extend(files.into_iter().map(|(rel, _)| joined(at, &rel)));
            } else {
                let named = self.names(nup, dir).filter(|n| n.starts_with(name));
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
        const DIR: &str = "System/Resource";
        let mut found = self.files(DIR)?;
        found.retain(|f| f.ends_with(".rsizetable.zs"));
        match found.len() {
            1 => Ok(found.remove(0)),
            n => bail!("expected one RESTBL in {DIR}, found {n}"),
        }
    }
}

/// What was being done when a read of `what` failed.
fn reading(what: impl std::fmt::Display) -> String {
    format!("reading {what}")
}

/// `rel`'s folder and its own name.
fn split(rel: &str) -> (&str, &str) {
    rel.rsplit_once('/').unwrap_or(("", rel))
}

/// The path of `name` in the folder `dir`: [`split`], undone.
fn joined(dir: &str, name: &str) -> String {
    match dir {
        "" => name.to_owned(),
        dir => format!("{dir}/{name}"),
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

#[cfg(test)]
mod tests {
    use roead::sarc::SarcWriter;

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
    }

    /// A folder holding some of a package's files, over the package.
    fn partial(name: &str) -> (scratch::Scratch, Romfs) {
        use nup_format::fixture::{Package, build};
        let base = scratch::dir(name);
        let root = base.join("romfs");
        let framed = zstd::bulk::compress(&[7; 300], 3).unwrap();
        let files: &[(&str, &[u8])] = &[
            ("romfs/Fake/framed.rsizetable.zs", &framed),
            ("romfs/Fake/here.bin", b"packaged"),
            ("romfs/Fake/left.bin", b"left out"),
            ("romfs/Fake/Deep/one.Product.100.bin", b"stamped"),
            ("romfs/Fake/Deep/one.Product.90.bin", b"older"),
            ("romfs/Fake.Mac.bin", b"by platform"),
            ("romfs/System/Resource/Fake.rsizetable.zs", b"sizes"),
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
        std::fs::write(root.join(DICT_PACK), packed).unwrap();
        (base, Romfs::open(root).unwrap().over(nup, dir))
    }

    #[test]
    fn what_the_folder_lacks_is_read_from_the_package() {
        let (_base, romfs) = partial("ounce-package");
        assert_eq!(romfs.read("Fake/here.bin").unwrap(), b"extracted");
        assert_eq!(romfs.read("Fake/left.bin").unwrap(), b"left out");
        let other = "Fake/Deep/one.Product.111.bin";
        assert_eq!(romfs.resolve(other), "Fake/Deep/one.Product.100.bin");
        assert_eq!(romfs.read(other).unwrap(), b"stamped");
        // A stamp the package has is read as it is, newer ones aside.
        assert_eq!(
            romfs.read("Fake/Deep/one.Product.90.bin").unwrap(),
            b"older"
        );
        assert!(romfs.has("Fake/left.bin") && romfs.has(other));
        assert!(!romfs.has("Fake/gone.bin") && !romfs.has("Fake/Deep"));
        assert!(romfs.read("Fake/gone.bin").is_err());
    }

    #[test]
    fn the_size_table_is_found_in_the_package() {
        let (_base, romfs) = partial("ounce-restbl");
        let rel = "System/Resource/Fake.rsizetable.zs";
        assert_eq!(romfs.restbl_rel().unwrap(), rel);
    }

    #[test]
    fn a_file_s_size_is_what_reading_it_gives() {
        let (_base, romfs) = partial("ounce-size");
        let framed = "Fake/framed.rsizetable.zs";
        for rel in ["Fake/here.bin", "Fake/left.bin", framed] {
            assert_eq!(romfs.size(rel).unwrap(), romfs.read(rel).unwrap().len());
        }
        assert!(romfs.size("Fake/gone.bin").is_err());
    }

    #[test]
    fn the_files_of_a_folder_are_the_package_s() {
        let (_base, romfs) = partial("ounce-listing");
        let all = [
            "Fake/Deep/one.Product.100.bin",
            "Fake/Deep/one.Product.90.bin",
            "Fake/framed.rsizetable.zs",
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
    }
}
