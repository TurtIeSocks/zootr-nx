//! The logic data tree: every `*.toml` under [`LOGIC_DIR`], by its path
//! there, `/` between folders. It's built into the binary, or read from a
//! folder on disk (a worktree's edits) the same way. Every loader takes
//! its files from this one list, by path, and every entry it loads keeps
//! its [`Origin`].

use std::fmt;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

/// The data tree's folder in this checkout.
pub const LOGIC_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../zootr-logic/data");

/// Every data file, built in, by its path under [`LOGIC_DIR`]. `build.rs`
/// walks the folder, so no hand-kept list.
pub const BUILT_IN: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/logic_files.rs"));

/// A built-in file's text, by its path.
pub fn built_in(path: &str) -> &'static str {
    (BUILT_IN.iter())
        .find(|(p, _)| *p == path)
        .map(|(_, text)| *text)
        .unwrap_or_else(|| panic!("{path} isn't built in under the data root"))
}

/// Every data file under `dir` as it is on disk now, by its path there,
/// in the order the build lists them.
pub fn read(dir: &Path) -> Result<Vec<(String, String)>> {
    let mut paths = Vec::new();
    collect(dir, &mut paths)?;
    paths.sort();
    (paths.into_iter())
        .map(|p| {
            let rel = p.strip_prefix(dir)?.to_string_lossy().replace('\\', "/");
            let text = std::fs::read_to_string(&p).with_context(|| p.display().to_string())?;
            Ok((rel, text))
        })
        .collect()
}

/// The walk `build.rs` makes: every `*.toml`, in every folder.
fn collect(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    for entry in std::fs::read_dir(dir).with_context(|| dir.display().to_string())? {
        let path = entry.with_context(|| dir.display().to_string())?.path();
        if path.is_dir() {
            collect(&path, out)?;
        } else if path.extension().is_some_and(|e| e == "toml") {
            out.push(path);
        }
    }
    Ok(())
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
pub(crate) struct Lines {
    path: String,
    starts: Vec<usize>,
}

impl Lines {
    pub(crate) fn new(path: &str, text: &str) -> Self {
        let starts = std::iter::once(0)
            .chain(text.match_indices('\n').map(|(i, _)| i + 1))
            .collect();
        Lines {
            path: path.to_owned(),
            starts,
        }
    }

    /// The origin of what starts at byte `at`. With no text, line 0.
    pub(crate) fn at(&self, at: usize) -> Origin {
        let line = self.starts.partition_point(|&s| s <= at);
        Origin {
            path: self.path.clone(),
            line: u32::try_from(line).unwrap_or(u32::MAX),
        }
    }

    /// A spanned entry and its origin.
    pub(crate) fn take<T>(&self, spanned: toml::Spanned<T>) -> (T, Origin) {
        let origin = self.at(spanned.span().start);
        (spanned.into_inner(), origin)
    }

    /// Each spanned entry, its origin set.
    pub(crate) fn place<T: Placed>(&self, list: Vec<toml::Spanned<T>>) -> Vec<T> {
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
pub(crate) trait Placed {
    fn place(&mut self, origin: Origin);
}

/// [`Placed`] for each type, by its `origin` field.
macro_rules! placed {
    ($($ty:ty),* $(,)?) => {
        $(impl $crate::rules::data::Placed for $ty {
            fn place(&mut self, origin: $crate::rules::data::Origin) {
                self.origin = origin;
            }
        })*
    };
}
pub(crate) use placed;

/// `Debug` as `derive` writes it, less the `origin` field: where an
/// entry is kept isn't what it says. Every other field is named, in
/// order, so a new one can't be left out. Fields after `but` are left out
/// too.
macro_rules! debug_but_origin {
    ($ty:ident { $($field:ident),* $(,)? }) => {
        $crate::rules::data::debug_but_origin!($ty { $($field),* } but {});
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
pub(crate) use debug_but_origin;

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn the_walk_on_disk_finds_what_is_built_in() {
        let disk: Vec<String> = (read(Path::new(LOGIC_DIR)).unwrap().into_iter())
            .map(|(p, _)| p)
            .collect();
        let built: Vec<&str> = BUILT_IN.iter().map(|(p, _)| *p).collect();
        assert_eq!(disk, built);
        assert!(
            built.contains(&"actors/enemies.derived.toml")
                && built.contains(&"player/abilities.toml")
        );
    }

    /// The walk can't miss a file, so the one thing left to keep in step
    /// is that some loader reads each.
    #[test]
    fn every_file_is_read_by_a_loader() {
        let claimed = |p: &str| {
            super::super::files::HAND.contains(&p)
                || super::super::rooms::claims(p)
                // The crate above reads `nav`'s limits and ranges.
                || p == "player/limits.toml"
                || p == "player/arsenal.toml"
                // The damage model reads Link's attacks.
                || p == crate::damage::attacks::FILE
                || p == crate::damage::breaks::FILE
        };
        let stray: BTreeSet<&str> = (BUILT_IN.iter())
            .map(|(p, _)| *p)
            .filter(|p| !claimed(p))
            .collect();
        assert!(stray.is_empty(), "no loader reads {stray:?}");
    }

    #[test]
    fn a_walk_from_no_folder_fails_and_an_empty_one_finds_nothing() {
        let dir = scratch::dir("zootr-data-walk");
        let _ = std::fs::remove_dir_all(&dir);
        assert!(read(&dir).is_err());
        std::fs::create_dir_all(dir.join("actors")).unwrap();
        std::fs::write(dir.join("notes.txt"), "not data").unwrap();
        assert!(read(&dir).unwrap().is_empty());
        std::fs::write(dir.join("actors/a.toml"), "x = 1").unwrap();
        let got = read(&dir).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(got, [("actors/a.toml".to_owned(), "x = 1".to_owned())]);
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
