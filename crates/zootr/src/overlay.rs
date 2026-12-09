//! Mods: local folders of files in romfs layout, laid over every seed in
//! the player's order, before Audio and Colors, which apply on top.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{ModBuilder, Msbt, Restbl, Romfs};
use roead::sarc::{Sarc, SarcWriter};
use serde::{Deserialize, Deserializer, Serialize};

/// A mod folder as zootr reads it: its `romfs/` when it holds one (how
/// mods ship), else the folder itself.
pub fn root(dir: &Path) -> PathBuf {
    let romfs = dir.join("romfs");
    match romfs.is_dir() {
        true => romfs,
        false => dir.to_path_buf(),
    }
}

/// The folder a mod was picked at, above its `romfs/` when picked there.
fn base(dir: &Path) -> &Path {
    match dir.file_name() == Some("romfs".as_ref()) {
        true => dir.parent().unwrap_or(dir),
        false => dir,
    }
}

/// A mod's name, as warnings and the app say it: its folder's.
pub fn name(dir: &Path) -> String {
    let dir = base(dir);
    dir.file_name().map_or_else(
        || dir.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// A mod's files, as the app lists them.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Listing {
    /// Each file's path in the game, sorted.
    pub files: Vec<String>,
    /// Whether it ships code patches too (`exefs/`), which zootr doesn't
    /// apply.
    pub code: bool,
}

/// What the mod at `dir` holds, or `None` if the folder is gone.
pub fn list(dir: &Path) -> Result<Option<Listing>> {
    if !dir.is_dir() {
        return Ok(None);
    }
    let root = root(dir);
    let mut files = Vec::new();
    walk(&root, &root, &mut files)?;
    files.sort();
    let code = base(dir).join("exefs").is_dir();
    Ok(Some(Listing { files, code }))
}

/// The mods in `dirs` (top first) laid over the seed in turn ([`lay`]):
/// what the seed or a higher mod changed stays, a lower mod fills in only
/// what's still the game's. A folder that's gone is skipped. Comes back
/// with a line for each mod that lost something, saying to whom, and the
/// files the mods wrote whole.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder, dirs: &[PathBuf]) -> Result<Laid> {
    let mut stack = Stack::default();
    let mut notes = Vec::new();
    for dir in dirs {
        let name = name(dir);
        if !dir.is_dir() {
            log::warn!("the mod {name} is skipped: {} is gone", dir.display());
            notes.push(ModNote {
                line: format!("{name}: folder not found, skipped"),
                pieces: vec![],
                name: Some(name),
                kind: NoteKind::Missing,
            });
            continue;
        }
        stack.lay(romfs, builder, &root(dir), &name)?;
    }
    notes.extend(stack.notes());
    let files = stack.files.into_iter().collect();
    Ok(Laid { notes, files })
}

/// What [`write`] did.
#[derive(Debug, Default)]
pub struct Laid {
    /// One per mod and who kept what it lost.
    pub notes: Vec<ModNote>,
    /// Each file a mod put in (a whole file, or an archive it merged
    /// into), which Colors paints without its check against the game.
    pub files: Vec<String>,
}

/// A note for the player on what a mod lost: one line, and the pieces it
/// counts, each a file (`rel`), a file in an archive (`rel/inner`) or a
/// text line (`rel/inner:label`). Colors' notes name no pieces.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ModNote {
    pub line: String,
    pub pieces: Vec<String>,
    /// The mod it's about, named as the app names it, so the app can put
    /// it under that mod. Left out for Colors' notes and seeds from before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What it counts. Left out for `Other`.
    #[serde(default, skip_serializing_if = "NoteKind::is_other")]
    pub kind: NoteKind,
}

/// What a [`ModNote`] counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum NoteKind {
    /// Files a mod above won.
    File,
    /// Text lines a mod above or the seed wrote.
    Line,
    /// New text lines the file couldn't take.
    Refused,
    /// A folder that's gone.
    Missing,
    /// Anything else: Colors' notes, and notes from before kinds.
    #[default]
    Other,
}

impl NoteKind {
    fn is_other(&self) -> bool {
        *self == Self::Other
    }
}

impl From<String> for ModNote {
    fn from(line: String) -> Self {
        Self {
            line,
            pieces: vec![],
            name: None,
            kind: NoteKind::Other,
        }
    }
}

/// Reads a note, or the bare line a seed from before the pieces kept.
impl<'de> Deserialize<'de> for ModNote {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Read {
            Line(String),
            Note {
                line: String,
                #[serde(default)]
                pieces: Vec<String>,
                #[serde(default)]
                name: Option<String>,
                #[serde(default)]
                kind: NoteKind,
            },
        }
        Ok(match Read::deserialize(d)? {
            Read::Line(line) => line.into(),
            Read::Note {
                line,
                pieces,
                name,
                kind,
            } => Self {
                line,
                pieces,
                name,
                kind,
            },
        })
    }
}

/// A piece of a mod that something above it already changed.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Clash {
    /// A whole file, or one in an archive (`rel/inner`).
    File,
    /// A text line.
    Line,
    /// A new text line its file can't take.
    Refused,
}

/// The mods laid so far: who put each piece and what each lost.
#[derive(Default)]
struct Stack {
    seen: Seen,
    /// The mod that put each file (`rel`), file in an archive
    /// (`rel/inner`) and text line (`rel/inner:label`).
    owners: HashMap<String, String>,
    /// The pieces each mod lost, by kind and who kept them (`None` for
    /// the seed).
    lost: BTreeMap<(String, Clash, Option<String>), Vec<String>>,
    /// Each file a mod put in, whole or merged into.
    files: BTreeSet<String>,
}

impl Stack {
    /// Each file under `dir` (stored as the game stores it) written into
    /// the seed at its path there, as the mod `name`: over the game's
    /// file, or added as a new one. Refuses a link and any file outside
    /// the game's romfs folders. A file the build already changed stays,
    /// but an archive merges file by file ([`merged`]). The seed writes
    /// its own size table, but no entry falls below the mod's own ([`floor`]).
    fn lay(
        &mut self,
        romfs: &Romfs,
        builder: &mut ModBuilder,
        dir: &Path,
        name: &str,
    ) -> Result<()> {
        let mut files = Vec::new();
        walk(dir, dir, &mut files)?;
        files.sort();
        let restbl = romfs.restbl_rel()?;
        let (tables, files): (Vec<_>, Vec<_>) =
            (files.into_iter()).partition(|rel| romfs.resolve(rel) == restbl);
        let read = |rel: &str| {
            romfs
                .dicts()
                .decompress(rel, &std::fs::read(dir.join(rel))?)
        };
        let table = match tables.first() {
            Some(rel) => Some(Restbl::parse(&read(rel)?)?),
            None => None,
        };
        for rel in files {
            let contents = read(&rel)?;
            self.lay_file(romfs, builder, &rel, name, &contents)?;
            if let Some(table) = &table {
                floor(builder, table, &rel, &contents)?;
            }
        }
        Ok(())
    }

    /// One file of the mod `name`, `contents` for `rel`: see [`Self::lay`].
    fn lay_file(
        &mut self,
        romfs: &Romfs,
        builder: &mut ModBuilder,
        rel: &str,
        name: &str,
        contents: &[u8],
    ) -> Result<()> {
        let resolved = romfs.resolve(rel).into_owned();
        if builder.written().contains(&resolved) {
            let game = romfs.read(rel).ok();
            let current = builder.read(rel)?;
            if game.as_ref() != Some(&current) {
                return self.over(builder, rel, name, game, &current, contents);
            }
        }
        // The dump's cache holds only some of the game's files: the
        // RESTBL knows the rest.
        if let Ok(current) = builder.read(rel) {
            // An archive laid whole sizes each file it changes or adds as a
            // merge does: a lend into a file only the mod has resizes its entry.
            if contents.starts_with(b"SARC") && current.starts_with(b"SARC") {
                sized(builder, &merged(Some(&current), &current, contents)?)?;
            }
            builder.write(rel, contents)?;
        } else if builder.has_entry(&resolved) {
            let (like, size) = like(romfs, rel, &mut self.seen)?;
            builder.write_unread_sized(rel, contents, &like, size)?;
        } else {
            let (like, size) = like(romfs, rel, &mut self.seen)?;
            // A type the RESTBL leaves out (streamed audio) needs no entry.
            match builder.has_entry(&like) {
                true => builder.add_sized(rel, contents, &like, size)?,
                false => builder.add_unlisted(rel, contents)?,
            }
        }
        self.files.insert(rel.to_owned());
        self.owners.insert(rel.to_owned(), name.to_owned());
        Ok(())
    }

    /// The mod `name`'s `contents` for `rel`, which the build already
    /// changed to `current`: an archive merges, anything else stays.
    fn over(
        &mut self,
        builder: &mut ModBuilder,
        rel: &str,
        name: &str,
        game: Option<Vec<u8>>,
        current: &[u8],
        contents: &[u8],
    ) -> Result<()> {
        if !(contents.starts_with(b"SARC") && current.starts_with(b"SARC")) {
            if current != contents {
                self.lose(name, Clash::File, &[rel.to_owned()]);
            }
            return Ok(());
        }
        let m = merged(game.as_deref(), current, contents)?;
        for (inner, label, clash) in &m.left {
            let mut keys = vec![format!("{rel}/{inner}"), rel.to_owned()];
            if let Some(label) = label {
                keys.insert(0, format!("{rel}/{inner}:{label}"));
            }
            self.lose(name, clash.clone(), &keys);
        }
        for key in &m.owned {
            self.owners.insert(format!("{rel}/{key}"), name.to_owned());
        }
        if !m.put.is_empty() {
            sized(builder, &m)?;
            builder.write(rel, &m.data)?;
            self.files.insert(rel.to_owned());
        }
        Ok(())
    }

    /// The mod `name` lost the piece `keys[0]` to whoever holds the first
    /// of `keys` (the seed if none).
    fn lose(&mut self, name: &str, clash: Clash, keys: &[String]) {
        let at = &keys[0];
        let owner = keys.iter().find_map(|k| self.owners.get(k)).cloned();
        let by = owner.as_deref().unwrap_or("the seed");
        match clash {
            Clash::Refused => log::warn!("{name}'s {at} is a new line its file can't take"),
            _ => log::warn!("{name}'s {at} is left as {by} wrote it"),
        }
        (self
            .lost
            .entry((name.to_owned(), clash, owner))
            .or_default())
        .push(at.clone());
    }

    /// A note for each mod and kind of piece it lost, and to whom.
    fn notes(&self) -> Vec<ModNote> {
        let count = |n: usize, one: &str| match n {
            1 => format!("1 {one}"),
            _ => format!("{n} {one}s"),
        };
        (self.lost.iter())
            .map(|((name, clash, owner), pieces)| {
                let n = pieces.len();
                let to = match owner {
                    Some(o) => format!("left to {o}"),
                    None => "left as the seed wrote them".to_owned(),
                };
                let kind = match clash {
                    Clash::File => NoteKind::File,
                    Clash::Line => NoteKind::Line,
                    Clash::Refused => NoteKind::Refused,
                };
                let line = match clash {
                    Clash::File => format!("{name}: {} {to}", count(n, "file")),
                    Clash::Line => format!("{name}: {} {to}", count(n, "text line")),
                    Clash::Refused => {
                        format!(
                            "{name}: {} their files can't take",
                            count(n, "new text line")
                        )
                    }
                };
                let mut pieces = pieces.clone();
                pieces.sort();
                ModNote {
                    line,
                    pieces,
                    name: Some(name.clone()),
                    kind,
                }
            })
            .collect()
    }
}

/// An archive [`merged`]: its bytes, the pieces left as the build had
/// them (file, line label, kind), the pieces put in (`inner` whole, or
/// `inner:label`), and each file put in, with its size before (`None` if
/// new) and after, which its own RESTBL entry follows.
struct Merged {
    data: Vec<u8>,
    left: Vec<(String, Option<String>, Clash)>,
    owned: Vec<String>,
    put: Vec<(String, Option<usize>, usize)>,
}

/// The mod's archive `ours` (a pack, a language's text) laid over the
/// build's `current` file by file, against the `game`'s (`None` for an
/// archive the game lacks): each file the mod changed or added goes in,
/// but where the build changed it too the build's stays and comes back.
/// A message file both changed merges line by line instead
/// ([`merged_lines`]).
fn merged(game: Option<&[u8]>, current: &[u8], ours: &[u8]) -> Result<Merged> {
    let game = game.map(Sarc::new).transpose()?;
    let (theirs, mine) = (Sarc::new(ours)?, Sarc::new(current)?);
    let mut writer = SarcWriter::from_sarc(&mine);
    let (mut left, mut owned, mut put) = (Vec::new(), Vec::new(), Vec::new());
    for file in theirs.files() {
        let Some(name) = file.name else {
            continue;
        };
        let old = game.as_ref().and_then(|g| g.get_data(name));
        let (new, current) = (file.data, mine.get_data(name));
        if old == Some(new) || current == Some(new) {
            continue;
        }
        let data = match current {
            Some(_) if current != old && !name.ends_with(".msbt") => {
                left.push((name.to_owned(), None, Clash::File));
                continue;
            }
            Some(cur) if current != old => {
                let lines = merged_lines(old, cur, new)?;
                for (label, clash) in lines.left {
                    left.push((name.to_owned(), Some(label), clash));
                }
                owned.extend(lines.set.iter().map(|l| format!("{name}:{l}")));
                if lines.set.is_empty() {
                    continue;
                }
                lines.data
            }
            _ => {
                owned.push(name.to_owned());
                new.to_vec()
            }
        };
        put.push((name.to_owned(), current.map(<[u8]>::len), data.len()));
        writer.add_file(name, data);
    }
    let data = writer.to_binary();
    Ok(Merged {
        data,
        left,
        owned,
        put,
    })
}

/// Size the RESTBL entry of each file `m` put in: one the table lists
/// follows its growth, a new one is sized from a file like it in the same
/// archive ([`pick`]). A file the table leaves out needs none.
fn sized(builder: &mut ModBuilder, m: &Merged) -> Result<()> {
    let archive = Sarc::new(&m.data[..])?;
    let names: Vec<String> = (archive.files())
        .filter_map(|f| Some(f.name?.to_owned()))
        .filter(|n| builder.has_entry(n))
        .collect();
    for (name, was, now) in &m.put {
        match was {
            Some(was) if builder.has_entry(name) => builder.resize(name, *was, *now)?,
            Some(_) => {}
            None if builder.has_entry(name) => builder.resize(name, 0, *now)?,
            None => {
                let (folder, file) = name.rsplit_once('/').unwrap_or(("", name));
                let siblings: Vec<String> = (names.iter())
                    .filter_map(|n| Some(n.strip_prefix(folder)?.strip_prefix('/')?.to_owned()))
                    .collect();
                let Some(like) = pick(&siblings, file) else {
                    continue;
                };
                let like = format!("{folder}/{like}");
                let size = archive.get_data(&like).map_or(0, <[u8]>::len);
                builder.add_entry(name, &like, size, *now)?;
            }
        }
    }
    Ok(())
}

/// A message file [`merged_lines`]: its bytes, the lines left as the
/// build had them (or refused), and the lines set.
struct Lines {
    data: Vec<u8>,
    left: Vec<(String, Clash)>,
    set: Vec<String>,
}

/// The mod's message file `ours` laid over the build's `current` line by
/// line, against the game's `old`: each line the mod changed goes in, but
/// where the build changed it too the build's stays and its label comes
/// back. So does a new line the file can't take.
fn merged_lines(old: Option<&[u8]>, current: &[u8], ours: &[u8]) -> Result<Lines> {
    let old = old.map(Msbt::parse).transpose()?;
    let (mut mine, theirs) = (Msbt::parse(current)?, Msbt::parse(ours)?);
    let (mut left, mut set) = (Vec::new(), Vec::new());
    for label in theirs.labels()? {
        let new = theirs.get(label)?;
        let was = match &old {
            Some(o) => o.get(label)?,
            None => None,
        };
        let current = mine.get(label)?;
        if new == was || new == current {
            continue;
        }
        if current != was {
            left.push((label.to_owned(), Clash::Line));
        } else if mine.set(label, &new.unwrap_or_default()).is_err() {
            left.push((label.to_owned(), Clash::Refused));
        } else {
            set.push(label.to_owned());
        }
    }
    let data = mine.to_binary();
    Ok(Lines { data, left, set })
}

/// Every file under `at`, as paths from `root` with `/` between parts.
fn walk(root: &Path, at: &Path, out: &mut Vec<String>) -> Result<()> {
    for entry in std::fs::read_dir(at).with_context(|| format!("reading {}", at.display()))? {
        let path = entry?.path();
        let kind = std::fs::symlink_metadata(&path)?.file_type();
        ensure!(
            !kind.is_symlink(),
            "the overlay holds a link: {}",
            path.display()
        );
        if kind.is_dir() {
            walk(root, &path, out)?;
            continue;
        }
        let rel = path.strip_prefix(root)?;
        out.push(rel_text(rel)?);
    }
    Ok(())
}

/// `rel` as a romfs path, refused unless every part is a plain name.
fn rel_text(rel: &Path) -> Result<String> {
    let mut parts = Vec::new();
    for c in rel.components() {
        match c {
            Component::Normal(p) => parts.push(p.to_str().context("a name that isn't text")?),
            _ => bail!("{}: not a path inside the overlay", rel.display()),
        }
    }
    ensure!(
        parts.len() >= 2,
        "{}: a file outside any romfs folder",
        rel.display()
    );
    Ok(parts.join("/"))
}

/// The first of `names` (sorted) like `name`, first rule that matches:
/// 1. the same type: the name after its first dot (`.Skeleton.bfres.zs`);
/// 2. the same stem and extension: `A.B.bfres.zs` like `A.A.bfres.zs`;
/// 3. the same extension, its last two parts (`.bfres.zs`).
fn pick<'a>(names: &'a [String], name: &str) -> Option<&'a String> {
    let (stem, kind) = name.split_once('.').unwrap_or((name, ""));
    let ext = (name.match_indices('.').map(|(i, _)| &name[i..]))
        .nth_back(1)
        .unwrap_or(kind);
    let rules: [&dyn Fn(&str) -> bool; 3] = [
        &|n| n.split_once('.').is_some_and(|(_, k)| k == kind),
        &|n| n.split_once('.').is_some_and(|(s, _)| s == stem) && n.ends_with(ext),
        &|n| n.ends_with(ext),
    ];
    let mut sorted: Vec<&String> = names.iter().collect();
    sorted.sort();
    rules
        .iter()
        .find_map(|r| sorted.iter().find(|n| r(n)).copied())
}

/// What [`like`] read from the dump: each folder's names, each file's size.
#[derive(Default)]
struct Seen {
    listings: HashMap<String, Vec<String>>,
    sizes: HashMap<String, usize>,
}

/// Raise the entry of `rel`, and of each file in it when it's an archive,
/// to at least the mod's own `table` gives it. A new file is sized from
/// one like it, which falls short when the game's cost grows faster than
/// its bytes: a new animation came up hundreds of KB short and crashed
/// the game loading it.
fn floor(builder: &mut ModBuilder, table: &Restbl, rel: &str, contents: &[u8]) -> Result<()> {
    let inner: Vec<String> = match contents.starts_with(b"SARC") {
        true => (Sarc::new(contents)?.files())
            .filter_map(|f| Some(f.name?.to_owned()))
            .collect(),
        false => vec![],
    };
    for path in std::iter::once(rel.to_owned()).chain(inner) {
        if let Some(size) = table.get(&path).filter(|_| builder.has_entry(&path)) {
            builder.raise(&path, size)?;
        }
    }
    Ok(())
}

/// A file the game ships beside `rel`, like it ([`pick`]), and its size,
/// which a new file's entry is sized from (its size table entry's overhead
/// carries over). Looked up in the whole game.
fn like(romfs: &Romfs, rel: &str, seen: &mut Seen) -> Result<(String, usize)> {
    let (folder, name) = rel.rsplit_once('/').context("no folder")?;
    if !seen.listings.contains_key(folder) {
        let mut names = crate::game::listing(romfs, folder)?;
        names.sort();
        seen.listings.insert(folder.to_owned(), names);
    }
    let Some(first) = pick(&seen.listings[folder], name) else {
        bail!("no file like {name} in {folder} to size it from");
    };
    let like = format!("{folder}/{first}");
    let size = match seen.sizes.get(&like) {
        Some(&size) => size,
        None => crate::game::read_any(romfs, &like)?.len(),
    };
    seen.sizes.insert(like.clone(), size);
    Ok((like, size))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ounce_formats::replace_file;

    #[test]
    fn an_overlay_path_stays_inside_a_romfs_folder() {
        assert_eq!(
            rel_text(Path::new("Tex/Fake_Alb.bntx.zs")).unwrap(),
            "Tex/Fake_Alb.bntx.zs"
        );
        for bad in ["Fake.bntx.zs", "../Tex/Fake.bntx.zs", "/Tex/Fake.bntx.zs"] {
            assert!(rel_text(Path::new(bad)).is_err(), "{bad}");
        }
    }

    /// A file the game has and a file it doesn't, both laid over a seed
    /// that already changed the first: each lands, and the new one gets a
    /// RESTBL entry.
    #[test]
    fn an_overlay_writes_over_a_file_and_adds_a_new_one() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let root = scratch::dir("zootr-overlay");
        _ = std::fs::remove_dir_all(&root);
        let (dir, mod_dir) = (root.join("overlay"), root.join("mod"));
        let put = |rel: &str, contents: &[u8]| {
            let at = dir.join(rel);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(at, romfs.dicts().compress(rel, contents).unwrap()).unwrap();
        };
        let model = crate::colors::files::ADULT;
        let link = romfs.read(model).unwrap();
        put(model, &link);
        let mut textures: Vec<_> = std::fs::read_dir(romfs.root().join("Tex"))
            .unwrap()
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|n| n.ends_with(".bntx.zs"))
            .collect();
        textures.sort();
        let texture = romfs.read(&format!("Tex/{}", textures[0])).unwrap();
        let name = ounce_formats::top_level(&texture).unwrap().name;
        let to = format!("Q{}", &name[1..]);
        let new = format!("Tex/{to}.bntx.zs");
        put(&new, &ounce_formats::rename(&texture, &name, &to).unwrap());

        let mut builder = ModBuilder::new(&romfs, &mod_dir).unwrap();
        builder.write(model, &link).unwrap();
        write(&romfs, &mut builder, std::slice::from_ref(&dir)).unwrap();
        assert!(builder.has_entry(&new));
        builder.finish().unwrap();
        for rel in [model, new.as_str()] {
            assert!(mod_dir.join("romfs").join(rel).exists(), "{rel}");
        }
    }

    /// A file of a type the cache holds none of is sized from one in the
    /// dump.
    #[test]
    fn a_new_type_is_sized_from_the_whole_game() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let rel = "Model/Fake_Animation.Skeleton.bfres.zs";
        let seen = &mut Seen::default();
        let (skeleton, size) = like(&romfs, rel, seen).unwrap();
        assert!(skeleton.starts_with("Model/") && skeleton.ends_with(".Skeleton.bfres.zs"));
        assert!(size > 0);
        let rel = "Model/Fake_Actor.Fake_Model.bfres.zs";
        let (model, _) = like(&romfs, rel, seen).unwrap();
        assert!(
            model.ends_with(".bfres.zs") && !model.contains("Fake"),
            "{model}"
        );
    }

    /// A mod that ships its own size table keeps at least its entries,
    /// and one smaller than ours never shrinks it.
    #[test]
    fn a_mods_own_size_table_floors_its_files() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let root = scratch::dir("zootr-overlay-floor");
        _ = std::fs::remove_dir_all(&root);
        let big = "Model/Fake_Big.Skeleton.bfres.zs";
        let small = "Model/Fake_Small.Skeleton.bfres.zs";
        let (like_rel, _) = like(&romfs, big, &mut Seen::default()).unwrap();
        let skeleton = crate::game::read_any(&romfs, &like_rel).unwrap();
        let table_rel = romfs.restbl_rel().unwrap();
        let mut table = Restbl::parse(&romfs.read(&table_rel).unwrap()).unwrap();
        table.add(big, 50_000_000).unwrap();
        table.add(small, 1).unwrap();
        let dir = root.join("fake-mod");
        let put = |rel: &str, contents: &[u8]| {
            let at = dir.join(rel);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(at, romfs.dicts().compress(rel, contents).unwrap()).unwrap();
        };
        put(big, &skeleton);
        put(small, &skeleton);
        put(&table_rel, &table.to_binary());
        let out = root.join("mod");
        let mut builder = ModBuilder::new(&romfs, &out).unwrap();
        write(&romfs, &mut builder, &[dir]).unwrap();
        builder.finish().unwrap();
        let written = crate::game::read_built(&romfs, &out, &table_rel);
        let written = Restbl::parse(&written).unwrap();
        assert_eq!(written.get(big), Some(50_000_000));
        assert!(written.get(small).unwrap() > 1);
    }

    /// The seed changed one line, the overlay that one and another: the
    /// other takes the overlay's, the first keeps the seed's and is named.
    #[test]
    fn text_merges_line_by_line_and_the_seed_keeps_its_own() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let rel = crate::text::archives(&romfs).unwrap().remove(0);
        let game = romfs.read(&rel).unwrap();
        let sarc = Sarc::new(&game[..]).unwrap();
        let (name, msbt) = (sarc.files())
            .filter_map(|f| Some((f.name?.to_owned(), Msbt::parse(f.data).ok()?)))
            .find(|(n, m)| n.ends_with(".msbt") && m.labels().is_ok_and(|l| l.len() >= 2))
            .unwrap();
        let labels: Vec<String> = msbt
            .labels()
            .unwrap()
            .iter()
            .map(|l| l.to_string())
            .collect();
        let said = |text: &str| vec![ounce_formats::Part::Text(text.into())];
        let edit = |lines: &[(&str, &str)]| {
            let mut m = Msbt::parse(sarc.get_data(&name).unwrap()).unwrap();
            for (label, text) in lines {
                m.set(label, &said(text)).unwrap();
            }
            replace_file(&game, &name, &m.to_binary()).unwrap()
        };
        let (a, b) = (labels[0].as_str(), labels[1].as_str());
        let seed = edit(&[(a, "Fake seed")]);
        let ours = edit(&[(a, "Fake overlay"), (b, "Fake overlay too")]);
        let m = merged(Some(&game), &seed, &ours).unwrap();
        let (merged, left, owned) = (Sarc::new(&m.data[..]).unwrap(), m.left, m.owned);
        let m = Msbt::parse(merged.get_data(&name).unwrap()).unwrap();
        assert_eq!(m.get(a).unwrap(), Some(said("Fake seed")));
        assert_eq!(m.get(b).unwrap(), Some(said("Fake overlay too")));
        assert_eq!(owned, [format!("{name}:{b}")]);
        assert_eq!(left, [(name, Some(a.to_owned()), Clash::Line)]);
    }

    /// A pack the seed and the overlay both changed: the overlay's other
    /// file goes in, the one the seed changed stays the seed's and is named.
    #[test]
    fn a_pack_merges_file_by_file() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut packs = crate::game::listing(&romfs, "Pack/Actor").unwrap();
        packs.sort();
        let game = (packs.iter())
            .filter(|p| p.ends_with(".pack.zs"))
            .filter_map(|p| romfs.read(&format!("Pack/Actor/{p}")).ok())
            .find(|g| Sarc::new(&g[..]).is_ok_and(|s| s.files().count() >= 2))
            .unwrap();
        let sarc = Sarc::new(&game[..]).unwrap();
        let names: Vec<String> = (sarc.files())
            .filter_map(|f| Some(f.name?.to_owned()))
            .take(2)
            .collect();
        let (a, b) = (names[0].as_str(), names[1].as_str());
        let changed = |name: &str, tag: u8| {
            let mut data = sarc.get_data(name).unwrap().to_vec();
            *data.last_mut().unwrap() ^= tag;
            data
        };
        let seed = replace_file(&game, a, &changed(a, 1)).unwrap();
        let ours = replace_file(&game, a, &changed(a, 2)).unwrap();
        let ours = replace_file(&ours, b, &changed(b, 2)).unwrap();
        let new = "Component/Fake.bgyml";
        let ours = {
            let mut w = SarcWriter::from_sarc(&Sarc::new(&ours[..]).unwrap());
            w.add_file(new, changed(b, 3));
            w.to_binary()
        };
        let m = merged(Some(&game), &seed, &ours).unwrap();
        let out = Sarc::new(&m.data[..]).unwrap();
        assert_eq!(out.get_data(a).unwrap(), changed(a, 1));
        assert_eq!(out.get_data(b).unwrap(), changed(b, 2));
        assert_eq!(out.get_data(new).unwrap(), changed(b, 3));
        assert_eq!(m.left, [(a.to_owned(), None, Clash::File)]);
        assert_eq!(m.owned, [b, new]);
        let put: Vec<_> = m
            .put
            .iter()
            .map(|(n, was, _)| (n.as_str(), was.is_some()))
            .collect();
        assert_eq!(put, [(b, true), (new, false)]);
    }

    /// A pack the seed left alone, laid whole: the file the overlay adds to
    /// it gets a RESTBL entry, as it would in a merge.
    #[test]
    fn a_pack_laid_whole_sizes_the_file_it_adds() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let root = scratch::dir("zootr-overlay-whole");
        _ = std::fs::remove_dir_all(&root);
        let mut builder = ModBuilder::new(&romfs, &root.join("mod")).unwrap();
        let rel = ounce_formats::pack_file(crate::known::actor::PLAYER_CHILD);
        let game = romfs.read(&rel).unwrap();
        let sarc = Sarc::new(&game[..]).unwrap();
        let like = (sarc.files())
            .filter_map(|f| f.name)
            .find(|n| n.contains('/') && builder.has_entry(n))
            .unwrap();
        let (folder, _) = like.rsplit_once('/').unwrap();
        let new = format!("{folder}/Fake.bgyml");
        assert!(!builder.has_entry(&new));
        let mut w = SarcWriter::from_sarc(&sarc);
        w.add_file(&new, sarc.get_data(like).unwrap().to_vec());
        let dir = root.join("fake-mod");
        let at = dir.join(&rel);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        let ours = romfs.dicts().compress(&rel, &w.to_binary()).unwrap();
        std::fs::write(at, ours).unwrap();
        write(&romfs, &mut builder, &[dir]).unwrap();
        assert!(builder.has_entry(&new));
    }

    /// Two mods over a seed that changed one text line: the top mod wins
    /// what both changed, the seed keeps its own line, what only one mod
    /// changed goes in, and each mod's losses are named with who kept them.
    #[test]
    fn mods_stack_top_first_under_the_seed() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let root = scratch::dir("zootr-overlay-stack");
        _ = std::fs::remove_dir_all(&root);
        let put = |m: &str, rel: &str, contents: &[u8]| {
            let at = root.join(m).join("romfs").join(rel);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(at, romfs.dicts().compress(rel, contents).unwrap()).unwrap();
        };
        let rel = crate::text::archives(&romfs).unwrap().remove(0);
        let game = romfs.read(&rel).unwrap();
        let sarc = Sarc::new(&game[..]).unwrap();
        let (inner, msbt) = (sarc.files())
            .filter_map(|f| Some((f.name?.to_owned(), Msbt::parse(f.data).ok()?)))
            .find(|(n, m)| n.ends_with(".msbt") && m.labels().is_ok_and(|l| l.len() >= 3))
            .unwrap();
        let labels: Vec<String> = (msbt.labels().unwrap().iter())
            .map(|l| l.to_string())
            .collect();
        let said = |text: &str| vec![ounce_formats::Part::Text(text.into())];
        let edit = |lines: &[(&str, &str)]| {
            let mut m = Msbt::parse(sarc.get_data(&inner).unwrap()).unwrap();
            for (label, text) in lines {
                m.set(label, &said(text)).unwrap();
            }
            replace_file(&game, &inner, &m.to_binary()).unwrap()
        };
        let (l0, l1, l2) = (labels[0].as_str(), labels[1].as_str(), labels[2].as_str());
        put("top", &rel, &edit(&[(l0, "Fake top"), (l1, "Fake top")]));
        put("low", &rel, &edit(&[(l1, "Fake low"), (l2, "Fake low")]));
        let mut textures: Vec<_> = std::fs::read_dir(romfs.root().join("Tex"))
            .unwrap()
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|n| n.ends_with(".bntx.zs"))
            .collect();
        textures.sort();
        let tex = format!("Tex/{}", textures[0]);
        let changed = |tag: u8| {
            let mut data = romfs.read(&tex).unwrap();
            *data.last_mut().unwrap() ^= tag;
            data
        };
        put("top", &tex, &changed(1));
        put("low", &tex, &changed(2));

        let mut builder = ModBuilder::new(&romfs, &root.join("mod")).unwrap();
        builder.write(&rel, &edit(&[(l0, "Fake seed")])).unwrap();
        let dirs = ["top", "low", "gone"].map(|m| root.join(m));
        let laid = write(&romfs, &mut builder, &dirs).unwrap();
        let out = builder.read(&rel).unwrap();
        let out = Sarc::new(&out[..]).unwrap();
        let out = Msbt::parse(out.get_data(&inner).unwrap()).unwrap();
        assert_eq!(out.get(l0).unwrap(), Some(said("Fake seed")));
        assert_eq!(out.get(l1).unwrap(), Some(said("Fake top")));
        assert_eq!(out.get(l2).unwrap(), Some(said("Fake low")));
        assert_eq!(builder.read(&tex).unwrap(), changed(1));
        let notes: Vec<_> = (laid.notes.iter())
            .map(|n| (n.line.as_str(), n.pieces.clone()))
            .collect();
        let line = |label: &str| vec![format!("{rel}/{inner}:{label}")];
        assert_eq!(
            notes,
            [
                ("gone: folder not found, skipped", vec![]),
                ("low: 1 file left to top", vec![tex.clone()]),
                ("low: 1 text line left to top", line(l1)),
                ("top: 1 text line left as the seed wrote them", line(l0)),
            ]
        );
        let mut files = vec![rel, tex];
        files.sort();
        assert_eq!(laid.files, files);
    }

    #[test]
    fn a_note_reads_the_bare_line_an_older_seed_kept() {
        let old: ModNote = serde_json::from_str(r#""Fake: 1 file left to top""#).unwrap();
        assert_eq!(old, ModNote::from("Fake: 1 file left to top".to_owned()));
        let note = ModNote {
            line: "Fake: 1 file left to top".into(),
            pieces: vec!["Fake/File.bin".into()],
            name: Some("Fake".into()),
            kind: NoteKind::File,
        };
        let json = serde_json::to_string(&note).unwrap();
        assert_eq!(serde_json::from_str::<ModNote>(&json).unwrap(), note);
    }

    #[test]
    fn a_note_names_its_mod_and_what_it_counts() {
        let mut stack = Stack::default();
        stack.owners.insert("Fake/A.bin".into(), "top".into());
        stack.lose("low", Clash::File, &["Fake/A.bin".into()]);
        stack.lose("low", Clash::Line, &["Fake/B.sarc/C.msbt:L1".into()]);
        stack.lose("low", Clash::Refused, &["Fake/B.sarc/C.msbt:L2".into()]);
        let notes = stack.notes();
        let kinds: Vec<_> = notes.iter().map(|n| (n.kind, n.name.as_deref())).collect();
        assert_eq!(
            kinds,
            [
                (NoteKind::File, Some("low")),
                (NoteKind::Line, Some("low")),
                (NoteKind::Refused, Some("low")),
            ]
        );
        assert_eq!(notes[0].line, "low: 1 file left to top");
        assert_eq!(
            notes[1].line,
            "low: 1 text line left as the seed wrote them"
        );
    }

    #[test]
    fn a_note_from_before_kinds_reads_as_other() {
        let old: ModNote =
            serde_json::from_str(r#"{"line":"Fake: 1 file left to top","pieces":["a"]}"#).unwrap();
        assert_eq!((old.name, old.kind), (None, NoteKind::Other));
    }

    /// A mod picked at its own folder or at its `romfs/` reads the same,
    /// named for the folder above, and says it ships code patches.
    #[test]
    fn a_mod_is_read_from_its_romfs_folder() {
        let dir = scratch::dir("zootr-overlay-list");
        _ = std::fs::remove_dir_all(&dir);
        let at = dir.join("FakeMod");
        std::fs::create_dir_all(at.join("romfs/Tex")).unwrap();
        std::fs::create_dir_all(at.join("exefs")).unwrap();
        std::fs::write(at.join("romfs/Tex/Fake.bntx.zs"), b"").unwrap();
        let want = Listing {
            files: vec!["Tex/Fake.bntx.zs".into()],
            code: true,
        };
        for picked in [at.clone(), at.join("romfs")] {
            assert_eq!(name(&picked), "FakeMod");
            assert_eq!(list(&picked).unwrap(), Some(want.clone()));
        }
        assert_eq!(list(&dir.join("Gone")).unwrap(), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_in_the_overlay_is_refused() {
        let dir = scratch::dir("zootr-overlay-link");
        _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Tex")).unwrap();
        std::os::unix::fs::symlink("/etc/hosts", dir.join("Tex/Fake.bntx.zs")).unwrap();
        let mut files = Vec::new();
        let error = walk(&dir, &dir, &mut files).unwrap_err();
        assert!(error.to_string().contains("a link"), "{error}");
    }
}
