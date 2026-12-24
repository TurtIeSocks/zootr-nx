//! Logic read again from a data folder as its files change (logic layout
//! spec, phase 2). A file that doesn't load keeps the last good logic and
//! says where it broke.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use anyhow::{Context, Error, Result, anyhow};
use serde::Serialize;

use super::waterfall::{self, Rule};
use super::{Book, data};
use crate::impossible::{self, Mark};

/// Why the logic on disk doesn't load, and where.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct LogicError {
    /// The file, under the data folder, when the error names one.
    pub path: Option<String>,
    pub line: Option<u32>,
    pub message: String,
}

impl fmt::Display for LogicError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (&self.path, self.line) {
            (Some(path), Some(line)) => write!(f, "{path}:{line}: ")?,
            (Some(path), None) => write!(f, "{path}: ")?,
            _ => {}
        }
        f.write_str(&self.message)
    }
}

/// Logic that loaded.
pub struct Loaded {
    /// Shared, so what words its rules holds it too.
    pub book: Arc<Book>,
    pub marks: BTreeMap<u64, Mark>,
    /// Each check's rule's source, by hash. One left out has none.
    pub rules: BTreeMap<String, Rule>,
}

#[derive(Default)]
struct Held {
    /// The files last read, to read the logic again only when they change.
    files: Option<Vec<(String, String)>>,
    good: Option<Arc<Loaded>>,
    error: Option<LogicError>,
    version: u32,
}

/// The logic last read from a folder, or [`data::tree`]'s.
#[derive(Default)]
pub struct Kept(Mutex<Held>);

/// The logic as it is now.
pub struct Now {
    /// The last that loaded.
    pub good: Arc<Loaded>,
    /// Why the files don't load now.
    pub error: Option<LogicError>,
    /// Up by one each time new logic loads.
    pub version: u32,
}

impl Kept {
    /// The logic of the data folder `dir`, or [`data::tree`]'s with none, read
    /// again if its files changed, the last good kept when they don't load.
    pub fn read(&self, dir: Option<&Path>) -> Result<Now> {
        self.take(match dir {
            Some(dir) => data::read(dir),
            None => Ok(built_in()),
        })
    }

    /// The last logic that loaded and its version, `None` before the first
    /// read.
    pub fn last(&self) -> Option<(Arc<Loaded>, u32)> {
        let held = self.held();
        Some((held.good.clone()?, held.version))
    }

    /// Held after a panic too: what's kept changes only once new logic has
    /// loaded, so a load that panicked left it whole.
    fn held(&self) -> MutexGuard<'_, Held> {
        zootr_game::lock(&self.0)
    }

    /// The logic from the files just `read`, else the copy built in.
    fn take(&self, read: Result<Vec<(String, String)>>) -> Result<Now> {
        self.take_or(read, built_in)
    }

    /// The logic from the files just `read`. Broken from the first read: from
    /// `spare`'s, until those load.
    fn take_or(
        &self,
        read: Result<Vec<(String, String)>>,
        spare: impl FnOnce() -> Vec<(String, String)>,
    ) -> Result<Now> {
        let mut held = self.held();
        match read {
            Ok(files) if held.files.as_ref() != Some(&files) => {
                match load(&files) {
                    Ok(loaded) => {
                        held.good = Some(Arc::new(loaded));
                        held.error = None;
                        held.version += 1;
                    }
                    Err(e) => held.error = Some(located(&e, &files)),
                }
                held.files = Some(files);
            }
            Ok(_) => {}
            Err(e) => {
                held.error = Some(LogicError {
                    path: None,
                    line: None,
                    message: format!("{e:#}"),
                });
                // The next read loads again, even the same files.
                held.files = None;
            }
        }
        if held.good.is_none() {
            // A dev build's spare is the same broken files: say where.
            let spare = load(&spare()).map_err(|e| match &held.error {
                Some(broken) => anyhow!("{broken}"),
                None => e,
            })?;
            held.good = Some(Arc::new(spare));
            held.version += 1;
        }
        let good = held.good.clone().context("no logic")?;
        Ok(Now {
            good,
            error: held.error.clone(),
            version: held.version,
        })
    }
}

/// [`data::tree`], as [`data::read`] gives a folder's.
fn built_in() -> Vec<(String, String)> {
    (data::tree().iter())
        .map(|(p, t)| ((*p).to_owned(), (*t).to_owned()))
        .collect()
}

fn load(files: &[(String, String)]) -> Result<Loaded> {
    let pairs = data::pairs(files);
    let book = Arc::new(Book::from_tree(&pairs)?);
    let marks = impossible::marks(&pairs)?;
    let rules = (waterfall::rules(&book, &marks).into_iter())
        .map(|(h, r)| (h.to_string(), r))
        .collect();
    Ok(Loaded { book, marks, rules })
}

/// Why `files` don't load, at the file and line the error names: a file
/// that isn't TOML, else the first `path:line` of theirs the error says.
fn located(e: &Error, files: &[(String, String)]) -> LogicError {
    if let Some((at, why)) = data::unparsed(&data::pairs(files)) {
        return LogicError {
            path: Some(at.path),
            line: Some(at.line),
            message: why,
        };
    }
    let message = format!("{e:#}");
    let (path, line) = named(&message, |p| files.iter().any(|(f, _)| f == p));
    LogicError {
        path,
        line,
        message,
    }
}

/// The first data file `message` names that `known` knows, and the line
/// after it (`path:line`) if it gives one.
fn named(message: &str, known: impl Fn(&str) -> bool) -> (Option<String>, Option<u32>) {
    let pathy = |c: char| c.is_ascii_alphanumeric() || "-_./".contains(c);
    for (end, _) in message.match_indices(".toml") {
        let end = end + ".toml".len();
        let start = message[..end]
            .rfind(|c: char| !pathy(c))
            .map_or(0, |i| i + 1);
        let mut path = &message[start..end];
        // The book's own context says `logic/<path>`.
        if !known(path) {
            path = path.strip_prefix("logic/").unwrap_or(path);
        }
        if !known(path) {
            continue;
        }
        let digits: String = (message[end..].strip_prefix(':').unwrap_or_default().chars())
            .take_while(char::is_ascii_digit)
            .collect();
        return (Some(path.to_owned()), digits.parse().ok());
    }
    (None, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::anyhow;

    fn files() -> Vec<(String, String)> {
        vec![
            ("areas/fake-hill/checks.toml".into(), "x = 1\n".into()),
            ("areas/fake-hill/links.toml".into(), "y = 2\n".into()),
        ]
    }

    #[test]
    fn an_error_names_its_file_and_line() {
        let known = |p: &str| files().iter().any(|(f, _)| f == p);
        let got = named(
            "logic/areas/fake-hill/links.toml: areas/fake-hill/checks.toml:12: check 1 of yours matches nothing",
            known,
        );
        assert_eq!(got, (Some("areas/fake-hill/links.toml".into()), None));
        let got = named("areas/fake-hill/checks.toml:12: check 1", known);
        assert_eq!(got, (Some("areas/fake-hill/checks.toml".into()), Some(12)));
        assert_eq!(named("areas/other.toml:3: x", known), (None, None));
    }

    #[test]
    fn a_file_that_isnt_toml_is_where_it_breaks() {
        let mut files = files();
        files[1].1 = "y = 2\n[[link\n".into();
        let got = located(&anyhow!("whatever the book said"), &files);
        assert_eq!(got.path.as_deref(), Some("areas/fake-hill/links.toml"));
        assert_eq!(got.line, Some(2));
    }

    #[test]
    fn a_hash_past_i64_doesnt_take_the_blame() {
        let mut files = files();
        files[0].1 = "[[check]]\nhash = 13514633590582184597\n".into();
        let e = anyhow!("areas/fake-hill/links.toml:7: unknown word `fake`");
        let got = located(&e, &files);
        assert_eq!(got.path.as_deref(), Some("areas/fake-hill/links.toml"));
        assert_eq!(got.line, Some(7));
    }

    #[test]
    fn logic_that_stops_loading_keeps_the_last_good() {
        needs_names!();
        let logics = Kept::default();
        let first = logics.take(Ok(built_in())).unwrap();
        assert!(first.version >= 1 && first.error.is_none());
        assert!(first.good.rules.values().any(|r| *r == Rule::Yours));
        let again = logics.take(Ok(built_in())).unwrap();
        assert_eq!(
            again.version, first.version,
            "unchanged files read nothing new"
        );
        let mut broken = built_in();
        let at = (broken.iter().position(|(p, _)| p.ends_with("/checks.toml"))).unwrap();
        let path = broken[at].0.clone();
        broken[at]
            .1
            .push_str("\n[[check]]\nhash = 1\nneeds = \"no-such-word\"\nwhy = \"x\"\n");
        let kept = logics.take(Ok(broken)).unwrap();
        let error = kept.error.unwrap();
        assert_eq!(error.path.as_deref(), Some(path.as_str()), "{error:?}");
        assert_eq!(kept.version, first.version);
        assert_eq!(kept.good.rules, first.good.rules);
        let fixed = logics.take(Ok(built_in())).unwrap();
        assert!(fixed.error.is_none());
        assert_eq!(fixed.version, first.version + 1);
    }

    /// The built-in files, `edit` done to the one at `path`.
    fn edited(path: &str, edit: impl FnOnce(&mut String)) -> Vec<(String, String)> {
        let mut files = built_in();
        let file = files.iter_mut().find(|(p, _)| p == path);
        edit(&mut file.unwrap().1);
        files
    }

    const CHECKS: &str = "areas/kokiri-forest/checks.toml";

    /// The names once came from the files as the app started.
    #[test]
    fn a_check_renamed_on_disk_goes_by_its_new_name() {
        needs_names!();
        let hash = crate::check_names::named("KF Bean Sprout Child Fairy").unwrap();
        let logics = Kept::default();
        let files = edited(CHECKS, |text| {
            *text = text.replace("KF Bean Sprout Child Fairy", "KF Fake Fairy");
        });
        let now = logics.take(Ok(files)).unwrap();
        assert_eq!(now.error, None);
        let name = |book: &Book| book.check(hash).unwrap().name.clone();
        assert_eq!(name(&now.good.book), "KF Fake Fairy");
        let back = logics.take(Ok(built_in())).unwrap();
        assert_eq!(name(&back.good.book), "KF Bean Sprout Child Fairy");
    }

    #[test]
    fn a_labeled_holder_given_a_name_on_disk_is_a_check() {
        needs_names!();
        let labels = data::built_in("non-checks.toml");
        let holder = labels
            .split_inclusive("\n\n")
            .find(|b| b.contains("[[holder]]"));
        let holder = holder.unwrap();
        let start = holder.find("[[holder]]").unwrap();
        let hash = (holder.lines().find_map(|l| l.strip_prefix("hash = "))).unwrap();
        let mut files = edited(CHECKS, |text| {
            text.push_str(&format!(
                "\n[[check]]\nhash = {hash}\nname = \"KF Fake Rupee\"\nplace = \"kokiri-forest-child\"\n\
                 era = \"child\"\nneeds = \"always\"\n"
            ));
        });
        let file = files.iter_mut().find(|(p, _)| p == "non-checks.toml");
        let text = &mut file.unwrap().1;
        *text = text.replacen(&holder[start..], "", 1);
        let now = Kept::default().take(Ok(files)).unwrap();
        assert_eq!(now.error, None);
        let check = now.good.book.check(hash.parse().unwrap()).unwrap();
        assert_eq!(check.name, "KF Fake Rupee");
    }

    /// A dev build has no other copy to fall back on.
    #[test]
    fn files_broken_from_the_first_read_say_where_and_load_once_fixed() {
        needs_names!();
        let broken = edited(CHECKS, |text| text.push_str("\n[[check"));
        let logics = Kept::default();
        let spare = || broken.clone();
        let err = (logics.take_or(Ok(broken.clone()), spare)).err().unwrap();
        let line = broken
            .iter()
            .find(|(p, _)| p == CHECKS)
            .unwrap()
            .1
            .lines()
            .count();
        let at = format!("{CHECKS}:{line}: ");
        assert!(err.to_string().starts_with(&at), "{err}");
        let fixed = logics.take(Ok(built_in())).unwrap();
        assert_eq!((fixed.error, fixed.version), (None, 1));
    }

    #[test]
    fn a_folder_that_reads_again_drops_its_error() {
        needs_names!();
        let logics = Kept::default();
        logics.take(Ok(built_in())).unwrap();
        let gone = logics.take(Err(anyhow!("a FakeFolder gone"))).unwrap();
        assert!(gone.error.unwrap().message.contains("FakeFolder"));
        let back = logics.take(Ok(built_in())).unwrap();
        assert_eq!(back.error, None, "the same files as before the error");
    }

    #[test]
    fn a_read_that_panicked_leaves_the_last_logic_to_read() {
        needs_names!();
        let logics = Kept::default();
        let first = logics.take(Ok(built_in())).unwrap();
        let panicked = std::thread::scope(|s| {
            s.spawn(|| {
                let _held = logics.0.lock().unwrap();
                panic!("a FakeRule half read");
            })
            .join()
            .is_err()
        });
        assert!(panicked);
        assert_eq!(logics.last().unwrap().1, first.version);
        assert_eq!(logics.take(Ok(built_in())).unwrap().version, first.version);
    }
}
