//! The folder a generated mod lives in: marked as ours, cleared only when
//! it is, and swapped in whole.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};

/// Marks a mod folder as generated, so regenerating may clear it.
const MARKER: &str = ".ounce-mod";

/// Whether [`ModBuilder`](crate::ModBuilder) made the folder `dir`, finished
/// or not.
pub fn is_generated(dir: &Path) -> bool {
    dir.join(MARKER).exists()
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
            mark(dir)?;
        }
        tries -= 1;
        if tries == 0 {
            return Err(e).with_context(|| format!("clearing {}", dir.display()));
        }
    }
}

/// An empty folder of ours beside `dir`, to build what replaces it in.
pub fn stage(dir: &Path) -> Result<PathBuf> {
    ensure_ours(dir, "replace")?;
    let staging = sibling(dir, "part")?;
    clear(&staging)?;
    std::fs::create_dir_all(&staging)?;
    mark(&staging)?;
    Ok(staging)
}

/// Mark `dir` as ours.
fn mark(dir: &Path) -> std::io::Result<()> {
    std::fs::write(dir.join(MARKER), b"")
}

/// Replace `mod_dir` whole with `staging`, keeping it until the move lands.
/// What it replaced may stay behind, hidden: the next swap clears it first.
pub fn swap_in(staging: &Path, mod_dir: &Path) -> Result<()> {
    let rename = |from: &Path, to: &Path| std::fs::rename(from, to);
    swap_with(staging, mod_dir, rename, |d| std::fs::remove_dir_all(d))
}

/// [`swap_in`], moving folders with `rename` and deleting what it replaced
/// with `remove`.
fn swap_with(
    staging: &Path,
    mod_dir: &Path,
    rename: impl Fn(&Path, &Path) -> std::io::Result<()>,
    remove: impl Fn(&Path) -> std::io::Result<()>,
) -> Result<()> {
    let old = sibling(mod_dir, "old")?;
    clear(&old)?;
    let moved = mod_dir.exists();
    if moved {
        rename(mod_dir, &old)?;
    }
    if let Err(e) = rename(staging, mod_dir) {
        let mut failed = format!("moving the mod into {}", mod_dir.display());
        if moved && rename(&old, mod_dir).is_err() {
            failed += &format!(
                "; the old one is left in {}, which the next install deletes",
                old.display()
            );
        }
        return Err(e).context(failed);
    }
    // The new mod is in: failing now would say it isn't.
    _ = clear_with(&old, remove);
    Ok(())
}

/// Copy a written mod folder over `to`, staged and swapped in as
/// [`ModBuilder::finish`](crate::ModBuilder::finish) does, so a failed copy
/// leaves `to` as it was.
pub fn copy_mod(from: &Path, to: &Path) -> Result<()> {
    let staging = stage(to)?;
    copy_dir(from, &staging)
        .with_context(|| format!("copying {} to {}", from.display(), to.display()))?;
    swap_in(&staging, to)
}

/// Copy what's in `from` into `to`, folders and all.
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

    /// A folder at `dir` holding `file`, marked as ours or not.
    fn folder(dir: &Path, file: &str, contents: &[u8], ours: bool) {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join(file), contents).unwrap();
        if ours {
            mark(dir).unwrap();
        }
    }

    #[test]
    fn clear_only_deletes_our_folders() {
        let base = scratch::dir("ounce-clear");
        let (theirs, ours) = (base.join("theirs"), base.join("ours"));
        folder(&theirs, "save.dat", b"x", false);
        folder(&ours, "save.dat", b"x", true);
        assert!(clear(&theirs).is_err());
        clear(&ours).unwrap();
        assert!(theirs.exists() && !ours.exists());
        assert_eq!(sibling(&ours, "part").unwrap(), base.join(".ours.part"));
    }

    #[test]
    fn a_delete_cut_short_leaves_the_folder_ours() {
        let base = scratch::dir("ounce-cut");
        let ours = base.join("ours");
        folder(&ours, "a.bin", b"x", true);
        // Takes the marker, then fails, as a delete raced by a writer does.
        let cut_short = |d: &Path| {
            std::fs::remove_file(d.join(MARKER))?;
            Err(std::io::Error::other("Directory not empty"))
        };
        assert!(clear_with(&ours, cut_short).is_err());
        assert!(is_generated(&ours));
        clear(&ours).unwrap();
        assert!(!ours.exists());
        // Cut short once, the second try clears it.
        folder(&ours, "a.bin", b"x", true);
        let tried = std::cell::Cell::new(false);
        let once = |d: &Path| match tried.replace(true) {
            false => cut_short(d),
            true => std::fs::remove_dir_all(d),
        };
        clear_with(&ours, once).unwrap();
        assert!(!ours.exists());
    }

    #[test]
    fn copy_mod_replaces_ours_and_leaves_a_foreign_folder() {
        let base = scratch::dir("ounce-copy");
        let (from, ours) = (base.join("from"), base.join("ours"));
        let theirs = base.join("theirs");
        folder(&from.join("romfs"), "a.bin", b"new", false);
        folder(&ours, "old.bin", b"old", true);
        folder(&theirs, "save.dat", b"x", false);
        copy_mod(&from, &ours).unwrap();
        assert_eq!(std::fs::read(ours.join("romfs/a.bin")).unwrap(), b"new");
        assert!(is_generated(&ours) && !ours.join("old.bin").exists());
        assert!(copy_mod(&from, &theirs).is_err());
        assert_eq!(std::fs::read(theirs.join("save.dat")).unwrap(), b"x");
        for dir in [&ours, &theirs] {
            assert!(!sibling(dir, "old").unwrap().exists());
            assert!(!sibling(dir, "part").unwrap().exists());
        }
    }

    /// The new mod is in, so the install goes on: the next one clears what
    /// is left of the old.
    #[test]
    fn an_old_mod_that_stays_doesnt_fail_the_swap() {
        let base = scratch::dir("ounce-stays");
        let (new, mod_dir) = (base.join("new"), base.join("mod"));
        folder(&new, "a.bin", b"new", true);
        folder(&mod_dir, "a.bin", b"old", true);
        let stuck = |_: &Path| Err(std::io::Error::other("Directory not empty"));
        let rename = |from: &Path, to: &Path| std::fs::rename(from, to);
        swap_with(&new, &mod_dir, rename, stuck).unwrap();
        assert_eq!(std::fs::read(mod_dir.join("a.bin")).unwrap(), b"new");
        let old = sibling(&mod_dir, "old").unwrap();
        assert!(old.exists());
        folder(&new, "a.bin", b"newer", true);
        swap_in(&new, &mod_dir).unwrap();
        assert!(!old.exists());
    }

    /// The error says where the old mod is, before the next install
    /// clears it.
    #[test]
    fn a_failed_move_back_names_the_old_mod() {
        let base = scratch::dir("ounce-back");
        let (new, mod_dir) = (base.join("new"), base.join("mod"));
        folder(&mod_dir, "a.bin", b"old", true);
        // Only the old mod's own move aside works.
        let only_aside = |from: &Path, to: &Path| match from == mod_dir {
            true => std::fs::rename(from, to),
            false => Err(std::io::Error::other("busy")),
        };
        let remove = |d: &Path| std::fs::remove_dir_all(d);
        let e = swap_with(&new, &mod_dir, only_aside, remove).unwrap_err();
        let old = sibling(&mod_dir, "old").unwrap();
        assert!(old.join("a.bin").exists());
        let said = format!("{e:#}");
        assert!(said.contains(&old.display().to_string()), "{said}");
    }

    #[test]
    fn a_failed_swap_puts_the_old_mod_back() {
        let base = scratch::dir("ounce-swap");
        let mod_dir = base.join("mod");
        folder(&mod_dir, "a.bin", b"old", true);
        assert!(swap_in(&base.join("missing"), &mod_dir).is_err());
        assert_eq!(std::fs::read(mod_dir.join("a.bin")).unwrap(), b"old");
    }
}
