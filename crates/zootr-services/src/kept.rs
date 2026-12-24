//! Kept saves: named save folders under `saves/NAME/` beside the config,
//! never in the repo. A boot plays a copy of one, so a kept save never
//! changes. Also the copies a save folder is moved around with.

use std::collections::HashSet;
use std::fs::DirEntry;
use std::io;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};

use crate::config::Target;
use zootr_game::saved;
use zootr_game::savefile;

/// What `kept.json` says about a kept save.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// The folder it was kept from.
    pub from: PathBuf,
    /// The slot kept, when only one was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<u8>,
    /// When it was kept.
    pub kept: String,
    /// Where Continue loads: the newest slot's map and age.
    #[serde(default)]
    pub map: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub child: Option<bool>,
}

const META: &str = "kept.json";

/// The lock file in the library, held while a save is kept.
const LOCK: &str = ".lock";

/// The library's folder.
pub fn library() -> Result<PathBuf> {
    Ok(zootr_game::platform::config_file()?.with_file_name("saves"))
}

/// The kept save `name`, which must exist.
pub fn path(name: &str) -> Result<PathBuf> {
    let path = folder(name)?;
    if !path.is_dir() {
        let kept = list()?;
        let near = zootr_game::nearest::offer(name, kept.iter().map(|(k, _)| k.as_str()));
        bail!("no kept save {name}: `zootr save kept` lists them{near}");
    }
    Ok(path)
}

fn folder(name: &str) -> Result<PathBuf> {
    ensure!(
        plain(name),
        "a kept save's name is one plain word, not {name:?}"
    );
    Ok(library()?.join(name))
}

/// Whether `name` can name a file in a folder of its own: one word, not
/// hidden, and no path that reaches out of the folder.
pub fn plain(name: &str) -> bool {
    !name.is_empty() && !name.contains(['/', '\\', ':']) && !name.starts_with('.')
}

/// Keep the save folder `from` as `name`: every slot, or only `slot`
/// (as `slot_00`, so Continue loads it), with the `.sav` files beside
/// them. Replaces a kept save of the same name.
pub fn keep(name: &str, from: &Path, slot: Option<u8>, note: String) -> Result<Kept> {
    keep_in(&folder(name)?, from, slot, note)
}

/// [`keep`], as the folder `to`, one at a time: two would each remove the
/// copy the other is making.
fn keep_in(to: &Path, from: &Path, slot: Option<u8>, note: String) -> Result<Kept> {
    let lock = to.with_file_name(LOCK);
    let _one =
        zootr_game::durable::hold(&lock).with_context(|| format!("locking {}", lock.display()))?;
    holds_a_save(from, slot)?;
    staged(from, to, slot, |part| described(part, from, slot, note))
}

/// Writes what the kept save `part`, copied from `from`, is beside it.
fn described(part: &Path, from: &Path, slot: Option<u8>, note: String) -> Result<Kept> {
    let newest = savefile::newest(part)?;
    let save = newest.as_deref().map(savefile::load).transpose()?;
    let kept = Kept {
        note,
        from: from.to_path_buf(),
        slot,
        kept: jiff::ZonedDateTime::now()
            .strftime("%Y-%m-%d %H:%M")
            .to_string(),
        map: save
            .as_ref()
            .and_then(|s| savefile::read(s, saved::MAP))
            .unwrap_or_default(),
        child: save
            .as_ref()
            .and_then(|s| savefile::read(s, saved::CHILDHOOD)),
    };
    let mut json = serde_json::to_vec_pretty(&kept)?;
    json.push(b'\n');
    let meta = part.join(META);
    zootr_game::durable::replace(&meta, json)
        .with_context(|| format!("writing {}", meta.display()))?;
    Ok(kept)
}

/// Every kept save by name, sorted.
pub fn list() -> Result<Vec<(String, Kept)>> {
    Ok(list_in(&library()?))
}

/// Every kept save in the library `dir`: its folders a kept save's name
/// can name, so not a stray file or a half-made copy.
fn list_in(dir: &Path) -> Vec<(String, Kept)> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return vec![];
    };
    let mut kept: Vec<(String, Kept)> = entries
        .filter_map(|e| {
            let e = e.ok()?;
            let name = e.file_name().to_str()?.to_owned();
            if !e.file_type().ok()?.is_dir() || !plain(&name) {
                return None;
            }
            let meta = std::fs::read(e.path().join(META)).unwrap_or_default();
            Some((name, serde_json::from_slice(&meta).unwrap_or_default()))
        })
        .collect();
    kept.sort_by(|a, b| a.0.cmp(&b.0));
    kept
}

/// Fails unless `from` holds a slot's folder, `slot`'s when it's given.
fn holds_a_save(from: &Path, slot: Option<u8>) -> Result<()> {
    if let Some(n) = slot {
        let slot = from.join(format!("slot_{n:02}"));
        ensure!(slot.is_dir(), "{} has no slot {n}", from.display());
    }
    let reading = || format!("reading {}", from.display());
    let mut slots = 0;
    for entry in save_entries(from).with_context(reading)? {
        slots += usize::from(entry.with_context(reading)?.1);
    }
    ensure!(
        slots > 0,
        "{} holds no slot_NN folder: --from takes the folder the slots are in",
        from.display()
    );
    Ok(())
}

/// `from`'s save files into a fresh `to`: the top-level `.sav` files, and
/// every `slot_NN` folder or only `slot`'s, renamed `slot_00`. The copy is
/// made beside `to`, given to `finish`, and replaces `to` only once whole,
/// so a failed one leaves the old `to` as it was. Gives what `finish` gave.
fn staged<T>(
    from: &Path,
    to: &Path,
    slot: Option<u8>,
    finish: impl FnOnce(&Path) -> Result<T>,
) -> Result<T> {
    let part = beside(to, "part")?;
    let _ = std::fs::remove_dir_all(&part);
    let made = (|| {
        copy_into(from, &part, slot)?;
        let done = finish(&part)?;
        swap(&part, to)?;
        Ok(done)
    })();
    if made.is_err() {
        let _ = std::fs::remove_dir_all(&part);
    }
    made
}

/// Makes `to` a copy of `from`'s save files, every slot, though `from` may
/// hold none yet. The copy it replaces goes once the new one is in (a run's
/// snapshots keep the old ones), and a swap cut off part-way is healed first
/// ([`heal`]).
pub fn replace(from: &Path, to: &Path) -> Result<()> {
    heal(to)?;
    staged(from, to, None, |_| Ok(()))
}

/// Puts back the old copy of `to` a swap cut off part-way left aside, with
/// no `to` in its place.
pub fn heal(to: &Path) -> Result<()> {
    let old = beside(to, "old")?;
    if to.symlink_metadata().is_err() && old.is_dir() {
        zootr_game::durable::rename(&old, to)
            .with_context(|| format!("moving {} back to {}", old.display(), to.display()))?;
    }
    Ok(())
}

/// The hidden folder beside `to` a copy is made in (`part`) or the copy it
/// replaces is moved to (`old`).
fn beside(to: &Path, what: &str) -> Result<PathBuf> {
    let name = to.file_name().context("a save folder has no name")?;
    Ok(to.with_file_name(format!(".{}.{what}", name.to_string_lossy())))
}

/// Put the finished `part` in `to`'s place. The old `to` is moved aside
/// first and deleted once `part` is in, so a failed swap puts it back, or
/// names where it's left when that fails too. A leftover old copy with no
/// `to` is the only one, so it's refused, never deleted.
fn swap(part: &Path, to: &Path) -> Result<()> {
    let old = beside(to, "old")?;
    if old.exists() {
        ensure!(
            to.exists(),
            "{} holds the only copy of an earlier keep: move it back to {} or delete it",
            old.display(),
            to.display()
        );
        let _ = std::fs::remove_dir_all(&old);
    }
    let aside = match std::fs::rename(to, &old) {
        Ok(()) => true,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(e) => return Err(e).with_context(|| format!("moving {} aside", to.display())),
    };
    if let Err(e) = zootr_game::durable::rename(part, to) {
        let err = anyhow::Error::new(e).context(format!("moving the copy to {}", to.display()));
        return match aside.then(|| std::fs::rename(&old, to)) {
            Some(Err(back)) => Err(err.context(format!(
                "the earlier keep is left in {} ({back})",
                old.display()
            ))),
            _ => Err(err),
        };
    }
    if aside && let Err(e) = std::fs::remove_dir_all(&old) {
        log::warn!("removing the old copy {}: {e}", old.display());
    }
    Ok(())
}

/// `copy`'s files, into a `to` made for them.
fn copy_into(from: &Path, to: &Path, slot: Option<u8>) -> Result<()> {
    std::fs::create_dir_all(to).with_context(|| format!("making {}", to.display()))?;
    for entry in save_entries(from).with_context(|| format!("reading {}", from.display()))? {
        let (entry, dir) = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        match (dir, savefile::slot_of(&name)) {
            (true, Some(n)) => match slot {
                Some(want) if want != n => {}
                Some(_) => copy_dir(&entry.path(), &to.join("slot_00"))?,
                None => copy_dir(&entry.path(), &to.join(&name))?,
            },
            _ => copy_file(&entry.path(), &to.join(&name))?,
        }
    }
    flush(to)
}

/// What the save folder `dir` holds of its save ([`is_save`]), each with
/// whether it's a folder.
pub(crate) fn save_entries(
    dir: &Path,
) -> io::Result<impl Iterator<Item = io::Result<(DirEntry, bool)>>> {
    Ok(std::fs::read_dir(dir)?.filter_map(|entry| {
        entry
            .and_then(|entry| {
                let dir = entry.file_type()?.is_dir();
                let save = is_save(&entry.file_name().to_string_lossy(), dir);
                Ok(save.then_some((entry, dir)))
            })
            .transpose()
    }))
}

/// Whether `name`, a folder when `dir`, is part of a save folder's save:
/// a `slot_NN` folder or a `.sav` file.
pub fn is_save(name: &str, dir: bool) -> bool {
    match dir {
        true => savefile::slot_of(name).is_some(),
        false => name.ends_with(".sav"),
    }
}

fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to).with_context(|| format!("making {}", to.display()))?;
    for entry in entries(from)? {
        copy_file(&entry.path(), &to.join(entry.file_name()))?;
    }
    flush(to)
}

fn copy_file(from: &Path, to: &Path) -> Result<()> {
    zootr_game::durable::copy(from, to).with_context(|| format!("copying {}", from.display()))
}

/// The target's shader cache, which it keeps beside the save folder
/// it's given. A run folder links them to the shared ones, or every run
/// compiles every shader from nothing.
const SHADER_CACHE: [&str; 2] = ["pso_archive", "pso_user.tsv"];

/// Link the shader cache beside `target`'s own save folder into the run
/// folder holding `save`. Pruning a run removes the links, never what
/// they point to.
pub fn share_cache(target: &Target, save: &Path) -> Result<()> {
    let shared = target.save_dir.as_deref().and_then(Path::parent);
    let (Some(shared), Some(run)) = (shared, save.parent()) else {
        return Ok(());
    };
    link_cache(shared, run)
}

fn link_cache(shared: &Path, run: &Path) -> Result<()> {
    for name in SHADER_CACHE {
        let (from, to) = (shared.join(name), run.join(name));
        if from.exists() && to.symlink_metadata().is_err() {
            link(&from, &to).with_context(|| format!("linking {}", to.display()))?;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn link(from: &Path, to: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(from, to)
}

#[cfg(windows)]
fn link(from: &Path, to: &Path) -> std::io::Result<()> {
    match from.is_dir() {
        true => std::os::windows::fs::symlink_dir(from, to),
        false => std::os::windows::fs::symlink_file(from, to),
    }
}

/// Make the save folder `to` the one at `from`. Whatever save `from`
/// lacks goes: the game keeps writing autosaves into slots `from` never
/// had, and Continue loads the newest. At `to`'s top level that's its
/// `slot_NN` folders and `.sav` files, so its other neighbours of the
/// save stay; below it, everything.
pub fn restore(from: &Path, to: &Path) -> Result<()> {
    mirror(from, to, is_save)
}

/// Makes `to` hold what `from` does: every file copied, then whatever
/// `from` lacks that `prune` says goes.
fn mirror(from: &Path, to: &Path, prune: fn(&str, bool) -> bool) -> Result<()> {
    std::fs::create_dir_all(to).with_context(|| format!("making {}", to.display()))?;
    let mut kept = HashSet::new();
    for entry in entries(from)? {
        let dest = to.join(entry.file_name());
        if is_dir(&entry)? {
            mirror(&entry.path(), &dest, |_, _| true)?;
        } else {
            copy_file(&entry.path(), &dest)?;
        }
        kept.insert(entry.file_name());
    }
    for entry in entries(to)? {
        let (name, dir) = (entry.file_name(), is_dir(&entry)?);
        if kept.contains(&name) || !prune(&name.to_string_lossy(), dir) {
            continue;
        }
        let path = entry.path();
        match dir {
            true => std::fs::remove_dir_all(&path),
            false => std::fs::remove_file(&path),
        }
        .with_context(|| format!("removing {}", path.display()))?;
    }
    flush(to)
}

/// What the folder `dir` holds.
fn entries(dir: &Path) -> Result<Vec<DirEntry>> {
    std::fs::read_dir(dir)
        .and_then(Iterator::collect)
        .with_context(|| format!("reading {}", dir.display()))
}

/// Whether `entry` is a folder.
fn is_dir(entry: &DirEntry) -> Result<bool> {
    let kind = entry.file_type();
    Ok(kind
        .with_context(|| format!("reading {}", entry.path().display()))?
        .is_dir())
}

/// Flushes the folder `dir`.
fn flush(dir: &Path) -> Result<()> {
    zootr_game::durable::folder(dir).with_context(|| format!("flushing {}", dir.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [`keep_in`]'s copy, with nothing written beside it.
    fn copy(from: &Path, to: &Path, slot: Option<u8>) -> Result<()> {
        holds_a_save(from, slot)?;
        staged(from, to, slot, |_| Ok(()))
    }

    #[test]
    fn keeping_one_slot_renames_it_slot_00_beside_the_sav_files() {
        let root = scratch::dir("zootr-keep");
        let (from, to) = (root.join("save"), root.join("kept"));
        let write = |rel: &str, text: &str| {
            let path = from.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write("option.sav", "options");
        write("account.sav", "account");
        write("slot_00/progress.sav", "manual");
        write("slot_03/progress.sav", "autosave");
        write("slot_03/caption.sav", "caption");
        write("stray/notes.txt", "not a save");
        std::fs::create_dir_all(&to).unwrap();
        std::fs::write(to.join("old.sav"), "from an earlier keep").unwrap();
        copy(&from, &to, Some(3)).unwrap();
        let read = |rel: &str| std::fs::read_to_string(to.join(rel)).ok();
        assert_eq!(read("slot_00/progress.sav").as_deref(), Some("autosave"));
        assert_eq!(read("slot_00/caption.sav").as_deref(), Some("caption"));
        assert_eq!(read("option.sav").as_deref(), Some("options"));
        assert_eq!(read("account.sav").as_deref(), Some("account"));
        assert!(!to.join("slot_03").exists() && !to.join("stray").exists());
        assert_eq!(read("old.sav"), None);
        assert!(
            copy(&from, &to, Some(4))
                .unwrap_err()
                .to_string()
                .contains("no slot 4")
        );
        copy(&from, &to, None).unwrap();
        assert_eq!(read("slot_00/progress.sav").as_deref(), Some("manual"));
        assert!(to.join("slot_03/progress.sav").exists());
    }

    #[test]
    fn a_folder_with_no_slots_is_refused_and_the_old_keep_stays() {
        let root = scratch::dir("zootr-keep-none");
        let (from, to) = (root.join("data"), root.join("kept"));
        let nested = from.join("game/save/user/slot_00");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(nested.join("progress.sav"), "deeper down").unwrap();
        std::fs::create_dir_all(&to).unwrap();
        std::fs::write(to.join("option.sav"), "kept before").unwrap();
        let err = copy(&from, &to, None).unwrap_err().to_string();
        assert!(err.contains("no slot_NN folder"), "{err}");
        assert!(to.join("option.sav").exists());
    }

    /// A save that won't read is no reason to lose the one kept before it.
    #[test]
    fn keeping_a_damaged_save_leaves_the_old_keep() {
        let root = scratch::dir("zootr-keep-damaged");
        let (from, to) = (root.join("save"), root.join("kept"));
        for (dir, text) in [(&from, "damaged"), (&to, "kept before")] {
            std::fs::create_dir_all(dir.join("slot_00")).unwrap();
            std::fs::write(dir.join("slot_00/progress.sav"), text).unwrap();
        }
        keep_in(&to, &from, None, String::new()).unwrap_err();
        let read = std::fs::read_to_string(to.join("slot_00/progress.sav"));
        assert_eq!(read.unwrap(), "kept before");
    }

    #[test]
    #[cfg(unix)]
    fn a_failed_copy_keeps_the_old_keep_whole() {
        let root = scratch::dir("zootr-keep-fail");
        let (from, to) = (root.join("save"), root.join("kept"));
        std::fs::create_dir_all(from.join("slot_00")).unwrap();
        std::fs::write(from.join("slot_00/progress.sav"), "new").unwrap();
        std::os::unix::fs::symlink(root.join("gone"), from.join("broken.sav")).unwrap();
        std::fs::create_dir_all(&to).unwrap();
        std::fs::write(to.join("option.sav"), "kept before").unwrap();
        let err = format!("{:#}", copy(&from, &to, None).unwrap_err());
        assert!(err.contains("broken.sav"), "{err}");
        assert!(to.join("option.sav").exists());
        assert!(!to.join("slot_00").exists());
        assert!(!root.join(".kept.part").exists());
    }

    #[test]
    fn a_failed_swap_puts_the_old_keep_back() {
        let root = scratch::dir("zootr-keep-swap");
        let to = root.join("kept");
        std::fs::create_dir_all(&to).unwrap();
        std::fs::write(to.join("option.sav"), "kept before").unwrap();
        let err = format!("{:#}", swap(&root.join(".kept.part"), &to).unwrap_err());
        assert!(err.contains("moving the copy"), "{err}");
        assert!(to.join("option.sav").exists());
        assert!(!root.join(".kept.old").exists());
        // A whole part goes in, and the old copy goes.
        let part = root.join(".kept.part");
        std::fs::create_dir_all(&part).unwrap();
        std::fs::write(part.join("account.sav"), "new").unwrap();
        swap(&part, &to).unwrap();
        assert!(to.join("account.sav").exists() && !to.join("option.sav").exists());
        assert!(!part.exists() && !root.join(".kept.old").exists());
    }

    #[test]
    fn a_leftover_old_keep_is_never_deleted_when_it_is_the_only_copy() {
        let root = scratch::dir("zootr-keep-old");
        let (from, to, old) = (root.join("save"), root.join("kept"), root.join(".kept.old"));
        std::fs::create_dir_all(from.join("slot_00")).unwrap();
        std::fs::write(from.join("slot_00/progress.sav"), "new").unwrap();
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("option.sav"), "kept before").unwrap();
        let err = format!("{:#}", copy(&from, &to, None).unwrap_err());
        assert!(err.contains(".kept.old"), "{err}");
        assert!(old.join("option.sav").exists());
        assert!(!to.exists() && !root.join(".kept.part").exists());
        // Beside a whole keep, a leftover is stale and goes.
        std::fs::create_dir_all(&to).unwrap();
        copy(&from, &to, None).unwrap();
        assert!(to.join("slot_00/progress.sav").exists() && !old.exists());
    }

    #[test]
    fn a_replace_takes_a_save_with_no_slot_and_leaves_no_copy_aside() {
        let root = scratch::dir("zootr-replace");
        let (from, to, old) = (root.join("game"), root.join("save"), root.join(".save.old"));
        std::fs::create_dir_all(&from).unwrap();
        std::fs::write(from.join("option.sav"), "first").unwrap();
        std::fs::write(from.join("notes.txt"), "not a save").unwrap();
        replace(&from, &to).unwrap();
        let read = |at: &Path| std::fs::read_to_string(at.join("option.sav")).ok();
        assert_eq!(read(&to).as_deref(), Some("first"));
        assert!(!to.join("notes.txt").exists() && !old.exists());
        std::fs::write(from.join("option.sav"), "second").unwrap();
        replace(&from, &to).unwrap();
        assert_eq!(read(&to).as_deref(), Some("second"));
        assert!(!old.exists(), "snapshots keep the old ones");
        std::fs::write(from.join("option.sav"), "third").unwrap();
        replace(&from, &to).unwrap();
        assert!(replace(&root.join("gone"), &to).is_err());
        assert_eq!(read(&to).as_deref(), Some("third"));
    }

    #[test]
    #[cfg(unix)]
    fn a_failed_replace_leaves_the_copy_whole() {
        let root = scratch::dir("zootr-replace-fail");
        let (from, to, old) = (root.join("game"), root.join("save"), root.join(".save.old"));
        std::fs::create_dir_all(from.join("slot_00")).unwrap();
        std::fs::write(from.join("slot_00/progress.sav"), "before").unwrap();
        replace(&from, &to).unwrap();
        replace(&from, &to).unwrap();
        std::fs::write(from.join("slot_00/progress.sav"), "after").unwrap();
        std::os::unix::fs::symlink(root.join("gone"), from.join("broken.sav")).unwrap();
        let err = format!("{:#}", replace(&from, &to).unwrap_err());
        assert!(err.contains("broken.sav"), "{err}");
        let read = |at: &Path| std::fs::read_to_string(at.join("slot_00/progress.sav")).ok();
        assert_eq!(read(&to).as_deref(), Some("before"));
        assert!(!old.exists());
        assert!(!root.join(".save.part").exists());
    }

    #[test]
    fn a_replace_cut_off_mid_swap_is_healed_by_the_next() {
        // Killed between moving the old copy aside and moving the new one
        // in: only the copy aside is left.
        let root = scratch::dir("zootr-replace-heal");
        let (from, to, old) = (root.join("game"), root.join("save"), root.join(".save.old"));
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("option.sav"), "only copy").unwrap();
        std::fs::create_dir_all(root.join(".save.part")).unwrap();
        heal(&to).unwrap();
        let read = |at: &Path| std::fs::read_to_string(at.join("option.sav")).ok();
        assert_eq!(read(&to).as_deref(), Some("only copy"));
        assert!(!old.exists());
        std::fs::rename(&to, &old).unwrap();
        std::fs::create_dir_all(&from).unwrap();
        std::fs::write(from.join("option.sav"), "new").unwrap();
        replace(&from, &to).unwrap();
        assert_eq!(read(&to).as_deref(), Some("new"));
        assert!(!old.exists(), "healed, then replaced");
    }

    #[test]
    fn slots_are_folders_named_with_two_digits() {
        let root = scratch::dir("zootr-keep-slots");
        let (from, to) = (root.join("save"), root.join("kept"));
        std::fs::create_dir_all(from.join("slot_3")).unwrap();
        std::fs::write(from.join("slot_00"), "a file, not a slot").unwrap();
        let err = copy(&from, &to, None).unwrap_err().to_string();
        assert!(err.contains("no slot_NN folder"), "{err}");
    }

    #[test]
    fn the_list_holds_only_kept_save_folders() {
        let root = scratch::dir("zootr-keep-list");
        std::fs::create_dir_all(root.join("deku")).unwrap();
        std::fs::create_dir_all(root.join(".deku.part")).unwrap();
        std::fs::write(root.join(".DS_Store"), "").unwrap();
        std::fs::write(root.join("notes"), "").unwrap();
        let names: Vec<_> = list_in(&root).into_iter().map(|(n, _)| n).collect();
        assert_eq!(names, ["deku"]);
    }

    #[test]
    fn a_kept_saves_name_is_one_plain_word() {
        for bad in ["", "../x", "a/b", ".hidden"] {
            assert!(folder(bad).is_err(), "{bad:?}");
        }
        assert!(
            folder("kokiri-deck")
                .unwrap()
                .ends_with("saves/kokiri-deck")
        );
    }

    #[test]
    fn a_run_shares_the_shader_cache_and_pruning_it_keeps_the_cache() {
        let dir = scratch::dir("zootr-cache");
        let (shared, run) = (dir.join("shared"), dir.join("boot").join("run"));
        std::fs::create_dir_all(shared.join(SHADER_CACHE[0])).unwrap();
        std::fs::write(shared.join(SHADER_CACHE[0]).join("a.keys"), "k").unwrap();
        std::fs::write(shared.join(SHADER_CACHE[1]), "t").unwrap();
        std::fs::create_dir_all(&run).unwrap();

        link_cache(&shared, &run).unwrap();
        link_cache(&shared, &run).unwrap();
        assert!(run.join(SHADER_CACHE[0]).join("a.keys").exists());
        assert_eq!(
            std::fs::read_to_string(run.join(SHADER_CACHE[1])).unwrap(),
            "t"
        );

        zootr_game::logging::keep_newest([run.clone()].into_iter(), 0).unwrap();
        assert!(!run.exists());
        assert!(shared.join(SHADER_CACHE[0]).join("a.keys").exists());
        assert!(shared.join(SHADER_CACHE[1]).exists());
    }

    #[test]
    fn a_restore_into_a_profile_folder_drops_its_stale_slots() {
        // A kept save holds the slots at its top, and so does the profile
        // folder a target's save folder names: an autosave left beside
        // them was what Continue loaded (other machine, 2026-11-17).
        let root = scratch::dir("zootr-profile");
        let (kept, saves) = (root.join("kept"), root.join("profile"));
        let write = |path: PathBuf, text: &str| {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write(kept.join("slot_00/progress.sav"), "start");
        write(kept.join("account.sav"), "account");
        write(saves.join("slot_00/progress.sav"), "played");
        write(saves.join("slot_02/progress.sav"), "autosave");
        write(saves.join("option.sav"), "stray");
        write(saves.join("cache/keep"), "the target's own");
        restore(&kept, &saves).unwrap();
        let read = |rel: &str| std::fs::read_to_string(saves.join(rel)).ok();
        assert_eq!(read("slot_00/progress.sav").as_deref(), Some("start"));
        assert_eq!(read("account.sav").as_deref(), Some("account"));
        assert!(!saves.join("slot_02").exists());
        assert_eq!(read("option.sav"), None);
        assert_eq!(read("cache/keep").as_deref(), Some("the target's own"));
    }

    #[test]
    fn a_restore_drops_autosaves_the_kept_save_never_had() {
        let root = scratch::dir("zootr-restore");
        let (kept, saves) = (root.join("kept"), root.join("data"));
        let write = |path: PathBuf, text: &str| {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write(kept.join("target/save/p/slot_00/progress.sav"), "start");
        write(saves.join("target/save/p/slot_00/progress.sav"), "played");
        write(saves.join("target/save/p/slot_03/progress.sav"), "autosave");
        write(saves.join("target/save/p/stray.sav"), "stray");
        write(saves.join("containers/keep"), "the target's own");
        restore(&kept, &saves).unwrap();
        let read = |rel: &str| std::fs::read_to_string(saves.join(rel)).ok();
        assert_eq!(
            read("target/save/p/slot_00/progress.sav").as_deref(),
            Some("start")
        );
        assert!(!saves.join("target/save/p/slot_03").exists());
        assert_eq!(read("target/save/p/stray.sav"), None);
        assert_eq!(read("containers/keep").as_deref(), Some("the target's own"));
    }

    /// Two at once would each remove the copy the other is making.
    #[test]
    fn a_keep_waits_for_the_one_under_way() {
        let root = scratch::dir("zootr-keep-wait");
        let (from, to) = (root.join("save"), root.join("saves/kept"));
        std::fs::create_dir_all(from.join("slot_00")).unwrap();
        let other = zootr_game::durable::hold(&to.with_file_name(LOCK)).unwrap();
        std::thread::scope(|s| {
            let keeping = s.spawn(|| keep_in(&to, &from, None, String::new()).unwrap());
            std::thread::sleep(std::time::Duration::from_millis(200));
            assert!(!keeping.is_finished(), "kept beside another keep");
            drop(other);
            keeping.join().unwrap();
        });
        assert!(to.join("slot_00").is_dir());
    }

    #[test]
    fn a_failed_restore_names_the_file() {
        let root = scratch::dir("zootr-restore-names");
        let (kept, saves) = (root.join("kept"), root.join("game"));
        let err = format!("{:#}", restore(&kept, &saves).unwrap_err());
        assert!(err.contains(&kept.display().to_string()), "{err}");
        std::fs::create_dir_all(&kept).unwrap();
        std::fs::write(kept.join("option.sav"), "options").unwrap();
        std::fs::create_dir_all(saves.join("option.sav")).unwrap();
        let err = format!("{:#}", restore(&kept, &saves).unwrap_err());
        assert!(err.contains("option.sav"), "{err}");
    }
}
