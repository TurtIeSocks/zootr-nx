//! The logic data tree: every `*.toml` under [`LOGIC_DIR`], by its path
//! there, `/` between folders. A release build holds it, any other reads it
//! from the checkout, and a folder on disk (a worktree's edits) is read the
//! same way. Every loader takes its files from this one list, by path, and
//! every entry it loads keeps its [`Origin`].

use std::fmt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use anyhow::{Context, Result};

use crate::walk;

/// The data tree's folder in this checkout.
pub const LOGIC_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/data");

/// Every data file, by its path under [`LOGIC_DIR`], in order. A release build
/// holds them (`build.rs` lists the folder).
#[cfg(logic_built_in)]
pub fn tree() -> &'static [(&'static str, &'static str)] {
    include!(concat!(env!("OUT_DIR"), "/logic_files.rs"))
}

/// Every data file, by its path under [`LOGIC_DIR`], in order. A dev build
/// reads them there, once, so an edited file is no change to this crate.
#[cfg(not(logic_built_in))]
pub fn tree() -> &'static [(&'static str, &'static str)] {
    static TREE: std::sync::LazyLock<Vec<(&str, &str)>> = std::sync::LazyLock::new(|| {
        let files = read(Path::new(LOGIC_DIR))
            .unwrap_or_else(|e| panic!("no logic in the checkout this was built in: {e:#}"));
        (files.into_iter())
            .map(|(path, text)| (&*path.leak(), &*text.leak()))
            .collect()
    });
    &TREE
}

/// A data file's text in [`tree`], by its path.
pub fn built_in(path: &str) -> &'static str {
    (tree().iter())
        .find(|(p, _)| *p == path)
        .map(|(_, text)| *text)
        .unwrap_or_else(|| panic!("{path} isn't under the data root"))
}

/// Every data file's path under `dir`, in the order the build lists them.
fn paths(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    walk::tomls(dir, &mut paths).with_context(|| dir.display().to_string())?;
    paths.sort();
    Ok(paths)
}

/// Every data file under `dir` as it is on disk now, by its path there,
/// in the order the build lists them.
pub fn read(dir: &Path) -> Result<Vec<(String, String)>> {
    (paths(dir)?.into_iter())
        .map(|p| {
            let rel = walk::rel(dir, &p)?;
            let text = std::fs::read_to_string(&p).with_context(|| p.display().to_string())?;
            Ok((rel, text))
        })
        .collect()
}

/// A data file as [`look`] sees it: its path, its size, and when it was
/// last written.
pub type Seen = (PathBuf, u64, SystemTime);

/// Every data file under `dir` without its text. Two looks differ once a
/// file changed, came or went.
pub fn look(dir: &Path) -> Result<Vec<Seen>> {
    (paths(dir)?.into_iter())
        .map(|p| {
            let file = std::fs::metadata(&p).with_context(|| p.display().to_string())?;
            Ok((p, file.len(), file.modified()?))
        })
        .collect()
}

/// Borrowed `(path, text)` pairs, as the loaders take them.
pub fn pairs<N: AsRef<str>>(files: &[(N, String)]) -> Vec<(&str, &str)> {
    (files.iter())
        .map(|(n, t)| (n.as_ref(), t.as_str()))
        .collect()
}

/// The first of `files` that isn't TOML at all: where it breaks, and why.
/// Syntax only: a `toml::Table` holds integers as i64 and would refuse
/// every u64 hash past i64's max, which the loaders read fine.
pub fn unparsed(files: &[(&str, &str)]) -> Option<(Origin, String)> {
    files.iter().find_map(|&(path, text)| {
        let err = toml::de::DeTable::parse(text).err()?;
        let at = err.span().map_or(0, |s| s.start);
        Some((Lines::new(path, text).at(at), err.message().to_owned()))
    })
}

/// Where an entry came from: its file's path under the data root and the
/// 1-based line its table starts on. Its `Debug` says nothing of either,
/// so what logic loads reads the same wherever a file is kept.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Origin {
    pub path: String,
    pub line: u32,
}

impl fmt::Debug for Origin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Origin")
    }
}

impl fmt::Display for Origin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.path, self.line)
    }
}

/// A file's lines, to turn a byte offset `toml` spans give into an
/// [`Origin`].
#[derive(Default)]
pub struct Lines {
    path: String,
    starts: Vec<usize>,
}

impl Lines {
    pub fn new(path: &str, text: &str) -> Self {
        let starts = std::iter::once(0)
            .chain(text.match_indices('\n').map(|(i, _)| i + 1))
            .collect();
        Lines {
            path: path.to_owned(),
            starts,
        }
    }

    /// The origin of what starts at byte `at`. With no text, line 0.
    pub fn at(&self, at: usize) -> Origin {
        let line = self.starts.partition_point(|&s| s <= at);
        Origin {
            path: self.path.clone(),
            line: u32::try_from(line).unwrap_or(u32::MAX),
        }
    }

    /// A spanned entry and its origin.
    pub fn take<T>(&self, spanned: toml::Spanned<T>) -> (T, Origin) {
        let origin = self.at(spanned.span().start);
        (spanned.into_inner(), origin)
    }

    /// Each spanned entry, its origin set.
    pub fn place<T: Placed>(&self, list: Vec<toml::Spanned<T>>) -> Vec<T> {
        (list.into_iter())
            .map(|s| {
                let (mut entry, origin) = self.take(s);
                entry.place(origin);
                entry
            })
            .collect()
    }
}

/// An entry that keeps where it's written, in its `origin` field.
pub trait Placed {
    fn place(&mut self, origin: Origin);
}

/// [`Placed`] for each type, by its `origin` field.
#[macro_export]
macro_rules! placed {
    ($($ty:ty),* $(,)?) => {
        $(impl $crate::data::Placed for $ty {
            fn place(&mut self, origin: $crate::data::Origin) {
                self.origin = origin;
            }
        })*
    };
}

/// `Debug` as `derive` writes it, less the `origin` field: where an
/// entry is kept isn't what it says. Every other field is named, in
/// order, so a new one can't be left out. Fields after `but` are left out
/// too.
#[macro_export]
macro_rules! debug_but_origin {
    ($ty:ident { $($field:ident),* $(,)? }) => {
        $crate::debug_but_origin!($ty { $($field),* } but {});
    };
    ($ty:ident { $($field:ident),* $(,)? } but { $($skip:ident),* }) => {
        impl std::fmt::Debug for $ty {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                let $ty { origin: _, $($skip: _,)* $($field),* } = self;
                f.debug_struct(stringify!($ty))
                    $(.field(stringify!($field), $field))*
                    .finish()
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_walk_on_disk_finds_what_is_built_in() {
        let disk = read(Path::new(LOGIC_DIR)).unwrap();
        let built: Vec<&str> = tree().iter().map(|(p, _)| *p).collect();
        assert_eq!(disk.iter().map(|(p, _)| p).collect::<Vec<_>>(), built);
        assert!(pairs(&disk) == tree(), "the same text in every file");
        assert!(
            built.contains(&"actors/enemies.derived.toml")
                && built.contains(&"player/abilities.toml")
        );
    }

    #[test]
    fn a_walk_from_no_folder_fails_and_an_empty_one_finds_nothing() {
        let dir = scratch::dir("zootr-data-walk");
        let missing = format!("{:#}", read(&dir).unwrap_err());
        assert!(missing.contains(&dir.display().to_string()), "{missing}");
        std::fs::create_dir_all(dir.join("actors")).unwrap();
        std::fs::write(dir.join("notes.txt"), "not data").unwrap();
        assert!(read(&dir).unwrap().is_empty());
        std::fs::write(dir.join("actors/a.toml"), "x = 1").unwrap();
        let got = read(&dir).unwrap();
        assert_eq!(got, [("actors/a.toml".to_owned(), "x = 1".to_owned())]);
    }

    #[test]
    fn a_look_tells_a_file_changed_added_or_removed() {
        let dir = scratch::dir("zootr-data-look");
        std::fs::create_dir_all(dir.join("actors")).unwrap();
        let (a, b) = (dir.join("a.toml"), dir.join("actors/b.toml"));
        std::fs::write(&a, "x = 1").unwrap();
        let first = look(&dir).unwrap();
        assert_eq!(look(&dir).unwrap(), first, "nothing changed");
        std::fs::write(dir.join("notes.txt"), "not data").unwrap();
        assert_eq!(look(&dir).unwrap(), first, "no data file changed");
        // As long as it was, so only its time tells.
        std::fs::write(&a, "x = 2").unwrap();
        let later = first[0].2 + std::time::Duration::from_secs(1);
        let file = std::fs::File::options().write(true).open(&a).unwrap();
        file.set_modified(later).unwrap();
        let changed = look(&dir).unwrap();
        assert_ne!(changed, first);
        std::fs::write(&b, "y = 1").unwrap();
        let added = look(&dir).unwrap();
        assert_ne!(added, changed);
        std::fs::remove_file(&b).unwrap();
        assert_eq!(look(&dir).unwrap(), changed);
    }

    #[test]
    fn a_file_that_isnt_toml_says_where_it_breaks() {
        let good = ("a.toml", "x = 1\n");
        let bad = ("b/c.toml", "x = 1\n\ny = = 2\n");
        assert!(unparsed(&[good]).is_none());
        let (at, why) = unparsed(&[good, bad]).unwrap();
        assert_eq!(at.to_string(), "b/c.toml:3");
        assert!(!why.is_empty());
    }

    #[test]
    fn a_hash_past_i64_is_still_toml() {
        let big = ("a.toml", "[[check]]\nhash = 13514633590582184597\n");
        assert!(unparsed(&[big]).is_none());
    }

    #[test]
    fn an_origin_is_its_tables_line() {
        #[derive(serde::Deserialize)]
        struct File {
            check: Vec<toml::Spanned<toml::Table>>,
        }
        let text = "# note\n[[check]]\nhash = 1\n\n[[check]]\nhash = 2\n";
        let file: File = toml::from_str(text).unwrap();
        let lines = Lines::new("a/b.toml", text);
        let origins: Vec<String> = (file.check.into_iter())
            .map(|c| lines.take(c).1.to_string())
            .collect();
        assert_eq!(origins, ["a/b.toml:2", "a/b.toml:5"]);
        assert_eq!(format!("{:?}", lines.at(0)), "Origin");
    }
}
