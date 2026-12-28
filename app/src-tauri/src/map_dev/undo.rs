//! Undoing and redoing the map editor's saves of the logic, in turn.

use std::path::Path;
use std::sync::{Mutex, TryLockError};

use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager};
use zootr_game::lock;
use zootr_logic::rules::rooms::draw::{Undo, recorded};

use super::{DevLogics, checkout};
use crate::{Res, blocking};

/// How many saves can be undone.
const KEPT: usize = 100;

/// A save, and what turns it back, or makes it again once undone.
struct Edit {
    id: u32,
    /// What it changed, in words.
    what: &'static str,
    files: Undo,
}

/// The saves made since the app started, the last one last.
#[derive(Default)]
struct Turns {
    undo: Vec<Edit>,
    redo: Vec<Edit>,
    /// The last save's id.
    last: u32,
}

impl Turns {
    /// Makes `edit` in `dir` and keeps it to undo, all of it or none. What
    /// was undone before it can't be redone. Returns its id.
    fn save<T>(
        &mut self,
        dir: &Path,
        what: &'static str,
        edit: impl FnOnce(&Path) -> anyhow::Result<T>,
    ) -> anyhow::Result<(T, u32)> {
        let (done, files) = recorded(dir, edit)?;
        self.last += 1;
        let id = self.last;
        if !files.is_empty() {
            self.redo.clear();
            self.undo.push(Edit { id, what, files });
            if self.undo.len() > KEPT {
                self.undo.remove(0);
            }
        }
        Ok((done, id))
    }

    /// Undoes the last save in `dir`, or with `redo` makes the last one
    /// undone again. One that's refused can be tried again. Returns its id
    /// and what it changed, or none where there's no save to turn.
    fn turn(&mut self, dir: &Path, redo: bool) -> anyhow::Result<Option<(u32, &'static str)>> {
        let (from, to) = match redo {
            true => (&mut self.redo, &mut self.undo),
            false => (&mut self.undo, &mut self.redo),
        };
        let Some(edit) = from.pop() else {
            return Ok(None);
        };
        match edit.files.put_back(dir) {
            Ok(files) => {
                let Edit { id, what, .. } = edit;
                to.push(Edit { id, what, files });
                Ok(Some((id, what)))
            }
            Err(e) => {
                from.push(edit);
                Err(e)
            }
        }
    }
}

/// The saves to undo and redo. Held through each, so two never mix.
#[derive(Default)]
pub(crate) struct Edits(Mutex<Turns>);

impl Edits {
    /// A save, an undo or a redo is writing files now.
    pub(super) fn busy(&self) -> bool {
        matches!(self.0.try_lock(), Err(TryLockError::WouldBlock))
    }
}

/// Makes `edit` in the checkout's logic, kept to undo as `what`. Returns
/// its id with what it gives.
pub(super) fn saved<T>(
    app: &AppHandle,
    what: &'static str,
    edit: impl FnOnce(&Path) -> anyhow::Result<T>,
) -> anyhow::Result<(T, u32)> {
    lock(&app.state::<Edits>().0).save(&checkout()?, what, edit)
}

/// A save made, undone or redone.
#[derive(Serialize, Type)]
pub(crate) struct DevTurn {
    /// The save's id.
    edit: u32,
    /// What it changed, in words.
    what: String,
    /// The version of the logic it makes.
    version: u32,
}

impl DevTurn {
    /// Edit `edit` of `what`, the logic read again after it.
    pub(super) fn of(app: &AppHandle, edit: u32, what: &str) -> anyhow::Result<Self> {
        Ok(Self {
            edit,
            what: what.into(),
            version: app.state::<DevLogics>().refresh()?.version,
        })
    }
}

/// Undoes the editor's last save, or with `redo` makes the last one undone
/// again. None where there's none. Refused once a file of it changed since.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_undo(app: AppHandle, redo: bool) -> Res<Option<DevTurn>> {
    blocking(move || {
        let turned = lock(&app.state::<Edits>().0).turn(&checkout()?, redo)?;
        turned
            .map(|(edit, what)| DevTurn::of(&app, edit, what))
            .transpose()
    })
    .await
}

#[cfg(test)]
mod tests {
    use zootr_logic::rules::data;
    use zootr_logic::rules::rooms::write::deku_scratch;

    use super::*;

    /// It's busy while a save writes its files, and not once it's done.
    #[test]
    fn a_save_is_busy_until_its_done() {
        let edits = Edits::default();
        let turns = lock(&edits.0);
        assert!(edits.busy());
        drop(turns);
        assert!(!edits.busy());
    }

    /// Saves undo from the last back and redo from the first on, and a new
    /// save ends the redo.
    #[test]
    fn saves_undo_and_redo_in_turn() {
        zootr_game::needs_names!();
        let dir = deku_scratch("editor-turns", &[]);
        let path = data::read(&dir).unwrap()[0].0.clone();
        let text = || std::fs::read_to_string(dir.join(&path)).unwrap();
        let add = |line: &'static str| {
            let path = path.clone();
            move |dir: &Path| {
                let had = std::fs::read_to_string(dir.join(&path))?;
                Ok(std::fs::write(dir.join(&path), format!("{had}# {line}\n"))?)
            }
        };
        let was = text();
        let mut turns = Turns::default();
        let (_, a) = turns.save(&dir, "a", add("Fake a")).unwrap();
        let one = text();
        let (_, b) = turns.save(&dir, "b", add("Fake b")).unwrap();
        turns.save(&dir, "nothing", |_| Ok(())).unwrap();
        let two = text();
        assert_eq!(turns.turn(&dir, false).unwrap(), Some((b, "b")));
        assert_eq!(text(), one);
        assert_eq!(turns.turn(&dir, false).unwrap(), Some((a, "a")));
        assert_eq!(text(), was);
        assert_eq!(turns.turn(&dir, false).unwrap(), None);
        assert_eq!(turns.turn(&dir, true).unwrap(), Some((a, "a")));
        assert_eq!(turns.turn(&dir, true).unwrap(), Some((b, "b")));
        assert_eq!(text(), two);
        turns.turn(&dir, false).unwrap();
        turns.save(&dir, "c", add("Fake c")).unwrap();
        assert_eq!(turns.turn(&dir, true).unwrap(), None);
    }
}
