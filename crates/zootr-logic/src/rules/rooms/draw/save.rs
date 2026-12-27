//! Writing an edit's files, putting them back, and making it again (draw
//! the logic spec, part 5).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Result, ensure};

use super::Files;
use crate::rules::data;
use crate::rules::set::write_checked;

/// Writes each file of `after` that isn't as `before` has it under
/// `dir`, only if the whole tree still loads. Returns their paths.
pub fn save(dir: &Path, before: &Files, after: &Files) -> Result<Vec<PathBuf>> {
    let had: BTreeSet<_> = before.iter().collect();
    let changed: Vec<usize> = (0..after.len())
        .filter(|&i| !had.contains(&after[i]))
        .collect();
    write_checked(dir, after, &changed)
}

/// A file an edit changed: its text before and after, none where there was
/// no file.
#[derive(Clone)]
struct Change {
    path: String,
    before: Option<String>,
    after: Option<String>,
}

/// What puts an edit's files back.
#[derive(Clone)]
pub struct Undo(Vec<Change>);

impl Undo {
    /// What takes the tree `after` back to `before`.
    fn between(before: &Files, after: &Files) -> Self {
        let before: BTreeMap<_, _> = before.iter().map(|(p, t)| (p, t)).collect();
        let after: BTreeMap<_, _> = after.iter().map(|(p, t)| (p, t)).collect();
        let paths: BTreeSet<_> = before.keys().chain(after.keys()).collect();
        let changes = paths.into_iter().map(|p| Change {
            path: (*p).clone(),
            before: before.get(p).map(|t| (*t).clone()),
            after: after.get(p).map(|t| (*t).clone()),
        });
        Self(changes.filter(|c| c.before != c.after).collect())
    }

    /// Whether the edit changed nothing.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Puts the files back under `dir`, all or none: refused once one of
    /// them changed again. Returns what redoes the edit.
    pub fn put_back(&self, dir: &Path) -> Result<Undo> {
        let now = data::read(dir)?;
        let mut tree: BTreeMap<String, String> = now.iter().cloned().collect();
        ensure!(
            self.0.iter().all(|c| tree.get(&c.path) == c.after.as_ref()),
            "The logic files changed since, and this would lose that"
        );
        for c in &self.0 {
            match &c.before {
                Some(text) => tree.insert(c.path.clone(), text.clone()),
                None => tree.remove(&c.path),
            };
        }
        save(dir, &now, &tree.into_iter().collect())?;
        for c in self.0.iter().filter(|c| c.before.is_none()) {
            fs::remove_file(dir.join(&c.path))?;
        }
        Ok(Self(
            (self.0.iter().cloned())
                .map(|c| Change {
                    before: c.after,
                    after: c.before,
                    ..c
                })
                .collect(),
        ))
    }
}

/// Runs `edit` on the logic folder `dir`, all of it or none: what it wrote
/// before it failed is put back. Returns what it gives, with its undo.
pub fn recorded<T>(dir: &Path, edit: impl FnOnce(&Path) -> Result<T>) -> Result<(T, Undo)> {
    let before = data::read(dir)?;
    let done = edit(dir);
    let undo = Undo::between(&before, &data::read(dir)?);
    match done {
        Ok(done) => Ok((done, undo)),
        Err(e) => {
            undo.put_back(dir)?;
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use anyhow::bail;

    use super::*;
    use crate::rules::rooms::write::deku_scratch;

    /// Writes `text` over `path`, or a new file.
    fn write(dir: &Path, path: &str, text: &str) -> Result<()> {
        Ok(fs::write(dir.join(path), text)?)
    }

    /// An edit's undo and redo turn it back and forth, files it made
    /// included, and leave another file's later change alone. Each is
    /// refused once a file of the edit's own changed again.
    #[test]
    fn an_edit_is_undone_and_redone() {
        needs_names!();
        let dir = deku_scratch("undo-redo", &[]);
        let before = data::read(&dir).unwrap();
        let [(a, was), (b, _)] = &before[..2] else {
            panic!("two files");
        };
        let in_rooms = || {
            (before.iter())
                .filter(|(p, _)| p.contains("/room-"))
                .filter_map(|(p, _)| p.rsplit_once('/'))
        };
        let made = in_rooms()
            .flat_map(|(room, _)| in_rooms().map(move |(_, name)| format!("{room}/{name}")))
            .find(|p| before.iter().all(|(had, _)| had != p))
            .expect("a room without one of the files");
        let (_, undo) = recorded(&dir, |dir| {
            write(dir, a, &format!("{was}# Fake edit.\n"))?;
            write(dir, &made, "# Fake file.\n")
        })
        .unwrap();
        let after = data::read(&dir).unwrap();
        assert!(after != before && !undo.is_empty());
        let redo = undo.put_back(&dir).unwrap();
        assert!(data::read(&dir).unwrap() == before && !dir.join(&made).exists());
        let undo = redo.put_back(&dir).unwrap();
        assert!(data::read(&dir).unwrap() == after);

        let other = std::fs::read_to_string(dir.join(b)).unwrap();
        write(&dir, b, &format!("{other}# Fake other.\n")).unwrap();
        let redo = undo.put_back(&dir).unwrap();
        assert!(std::fs::read_to_string(dir.join(b)).unwrap() != other);
        write(&dir, a, &format!("{was}# Fake later.\n")).unwrap();
        let Err(e) = redo.put_back(&dir) else {
            panic!("it would lose the later change");
        };
        assert!(e.to_string().contains("changed since"), "{e}");
    }

    #[test]
    fn an_edit_that_fails_halfway_writes_nothing() {
        needs_names!();
        let dir = deku_scratch("undo-failed", &[]);
        let before = data::read(&dir).unwrap();
        let failed = recorded(&dir, |dir| {
            write(dir, &before[0].0, "# Fake half.\n")?;
            bail!("fake failure") as Result<()>
        });
        assert_eq!(failed.err().unwrap().to_string(), "fake failure");
        assert!(data::read(&dir).unwrap() == before);
    }
}
