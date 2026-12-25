//! Reads the game's files, from its folder or the package behind it.

use std::borrow::Cow;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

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
    /// The package the folder came from, which has every file. `None` for a
    /// folder that's whole.
    package: Option<Arc<Package>>,
    /// Folders laid out like it that [`Romfs::read`] tries first, top
    /// first: mods, for a preview. Empty for the game itself.
    layers: Arc<[PathBuf]>,
}

/// A package, and the romfs in it. Each [`Romfs`] over one shares the list of
/// its files, read once.
pub struct Package {
    nup: Arc<Nup>,
    romfs: Dir,
    files: OnceLock<Vec<(String, File)>>,
}

impl Package {
    /// The romfs `romfs` of `nup`.
    pub fn new(nup: Arc<Nup>, romfs: Dir) -> Self {
        Self {
            nup,
            romfs,
            files: OnceLock::new(),
        }
    }

    /// Every file by its path, in the order the package lists them. Kept: a
    /// level reads a dozen files or more by a piece of their path, and
    /// listing them all takes 20 ms.
    fn files(&self) -> Result<&[(String, File)]> {
        if self.files.get().is_none() {
            _ = self.files.set(self.nup.files(self.romfs)?);
        }
        Ok(self.files.get().map_or(&[], Vec::as_slice))
    }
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

    /// This romfs over `package`, which its folder came from: a file the
    /// folder lacks is read from there.
    pub fn over(self, package: Arc<Package>) -> Self {
        Self {
            package: Some(package),
            ..self
        }
    }

    /// The package its folder came from, if it came from one.
    pub fn nup(&self) -> Option<&Nup> {
        self.package.as_deref().map(|p| &*p.nup)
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
        let Some(nup) = self.nup().filter(|_| !here) else {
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
        let package = self.package.as_deref()?;
        match package.nup.find(package.romfs, rel)? {
            Node::File(file) => Some((&package.nup, file)),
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
        let package = self.package.as_deref()?;
        match package.nup.find(package.romfs, dir)? {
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
        if let Some(nup) = self.nup() {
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

    /// Hands `f` every file of the game whose path `keep` takes, as it's
    /// stored: the package's own, in the order it lists them, or with no
    /// package the folder's, by path. A layer's aren't read. One walk reads
    /// many named files.
    pub fn each_where(
        &self,
        keep: impl Fn(&str) -> bool,
        mut f: impl FnMut(String, Vec<u8>) -> Result<()>,
    ) -> Result<()> {
        let Some(package) = &self.package else {
            for path in files_with_suffix(&self.root, "")? {
                let rel = self.rel(&path)?;
                if keep(&rel) {
                    f(rel, std::fs::read(&path)?)?;
                }
            }
            return Ok(());
        };
        for (rel, file) in package.files()? {
            if keep(rel) {
                f(rel.clone(), package.nup.read(*file)?)?;
            }
        }
        Ok(())
    }

    /// [`Self::each_where`] for the files whose path contains `pattern`.
    pub fn each(&self, pattern: &str, f: impl FnMut(String, Vec<u8>) -> Result<()>) -> Result<()> {
        // The pattern is made ready once for every path it's looked for in.
        let pattern = memchr::memmem::Finder::new(pattern);
        self.each_where(|p| pattern.find(p.as_bytes()).is_some(), f)
    }

    /// [`Self::each_where`], decompressed, and opening archives: a SARC hands
    /// over each member as `ARCHIVE/MEMBER` with `true`, any other file
    /// itself with `false`.
    pub fn unpacked_where(
        &self,
        keep: impl Fn(&str) -> bool,
        mut f: impl FnMut(&str, &[u8], bool) -> Result<()>,
    ) -> Result<()> {
        self.each_where(keep, |rel, data| {
            let data = self.dicts.decompress(&rel, &data)?;
            match roead::sarc::Sarc::new(&data) {
                Ok(sarc) => {
                    for file in sarc.files() {
                        if let Some(name) = file.name() {
                            f(&format!("{rel}/{name}"), file.data(), true)?;
                        }
                    }
                    Ok(())
                }
                Err(_) => f(&rel, &data, false),
            }
        })
    }

    /// Every file of the game whose path contains `pattern`, as it's stored.
    pub fn search(&self, pattern: &str) -> Result<Vec<(String, Vec<u8>)>> {
        let mut found = Vec::new();
        self.each(pattern, |rel, data| {
            found.push((rel, data));
            Ok(())
        })?;
        Ok(found)
    }

    /// The one file of the game whose path contains `part`, decompressed, or
    /// `None` without one.
    pub fn find(&self, part: &str) -> Result<Option<Vec<u8>>> {
        match &self.search(part)?[..] {
            [] => Ok(None),
            [(rel, data)] => self.dicts.decompress(rel, data).map(Some),
            found => bail!("{} files match {part}", found.len()),
        }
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
        let packed = zstd::bulk::compress(&packed.to_binary(), 0).unwrap();
        std::fs::create_dir_all(root.join("Pack")).unwrap();
        std::fs::write(root.join(DICT_PACK), packed).unwrap();
        let package = super::Package::new(nup, dir);
        (base, Romfs::open(root).unwrap().over(Arc::new(package)))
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

    #[test]
    fn a_search_reads_the_game_s_own_files_and_no_layer_s() {
        let (base, romfs) = partial("ounce-search");
        let layer = base.join("layer");
        std::fs::create_dir_all(layer.join("Fake")).unwrap();
        std::fs::write(layer.join("Fake/left.bin"), b"a mod's").unwrap();
        let romfs = romfs.layered(vec![layer]);
        let paths = |pattern| {
            let found = romfs.search(pattern).unwrap();
            found.into_iter().map(|(rel, _)| rel).collect::<Vec<_>>()
        };
        // In the package's order, a file the folder has among them.
        let listed: Vec<String> = {
            let nup = romfs.nup().unwrap();
            let files = nup.files(nup.packages()[0].romfs.unwrap()).unwrap();
            files.into_iter().map(|(rel, _)| rel).collect()
        };
        assert_eq!(paths(""), listed);
        assert_eq!(listed.len(), 7);
        assert_eq!(paths("e.Product.9"), ["Fake/Deep/one.Product.90.bin"]);
        assert!(paths("Gone").is_empty());
        assert_eq!(romfs.find("left").unwrap().unwrap(), b"left out");
        assert_eq!(romfs.find("framed").unwrap().unwrap(), [7; 300]);
        assert!(romfs.find("Gone").unwrap().is_none());
        let many = romfs.find("one.Product").unwrap_err();
        assert_eq!(many.to_string(), "2 files match one.Product");
    }

    #[test]
    fn a_whole_folder_is_searched_in_order() {
        let (_base, romfs) = partial("ounce-search-folder");
        let whole = Romfs {
            package: None,
            ..romfs
        };
        let found = whole.search("").unwrap();
        let paths: Vec<&str> = found.iter().map(|(rel, _)| rel.as_str()).collect();
        assert_eq!(paths, ["Fake/here.bin", DICT_PACK]);
    }

    #[test]
    fn an_archive_is_walked_by_its_members() {
        let (_base, romfs) = partial("ounce-unpacked");
        let whole = Romfs {
            package: None,
            ..romfs
        };
        let mut seen = Vec::new();
        whole
            .unpacked_where(
                |_| true,
                |path, _, member| {
                    seen.push((path.to_owned(), member));
                    Ok(())
                },
            )
            .unwrap();
        assert_eq!(seen[0], ("Fake/here.bin".to_owned(), false));
        assert_eq!(seen.len(), 5);
        assert!(seen[1..].iter().all(|(path, member)| {
            *member && path.starts_with(DICT_PACK) && path.ends_with(".zsdic")
        }));
    }
}
