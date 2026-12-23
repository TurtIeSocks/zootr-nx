//! A copy of what the app keeps, for one an agent uses out of sight
//! (`zootr app`): nothing it does reaches what was copied, or any game.

use std::path::Path;

use anyhow::{Context, Result};
use zootr_game::platform::config_file;

use crate::config::Config;
use crate::history::History;
use crate::playthroughs;

/// Copies the config, the history and the runs into `folder`, its targets
/// pointed there too.
pub fn copy_into(folder: &Path) -> Result<()> {
    let mut config = Config::load_all()?;
    config.move_inside(folder)?;
    let kept = config_file()?;
    let name = kept.file_name().context("the config has no name")?;
    std::fs::write(folder.join(name), serde_json::to_vec_pretty(&config)?)?;
    for (from, skip) in [
        (History::folder()?, &[][..]),
        // Which game's own folder holds a run's save. The app puts such a
        // save back as it starts, from wherever this says.
        (playthroughs::dir()?, &playthroughs::HELD_ELSEWHERE[..]),
    ] {
        let to = folder.join(from.file_name().context("a folder with no name")?);
        copy_tree(&from, &to, skip)?;
    }
    Ok(())
}

/// Copies `from`, but for the names in `skip` at its top and any link.
/// On the Mac each file is a clone, which takes no room until it changes.
fn copy_tree(from: &Path, to: &Path, skip: &[&str]) -> Result<()> {
    if !from.is_dir() {
        return Ok(());
    }
    std::fs::create_dir_all(to).with_context(|| to.display().to_string())?;
    for entry in std::fs::read_dir(from).with_context(|| from.display().to_string())? {
        let entry = entry?;
        let (name, kind) = (entry.file_name(), entry.file_type()?);
        if skip.iter().any(|s| name == *s) {
            continue;
        }
        let (from, to) = (entry.path(), to.join(&name));
        if kind.is_dir() {
            copy_tree(&from, &to, &[])?;
        } else if kind.is_file() {
            std::fs::copy(&from, &to).with_context(|| from.display().to_string())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_leaves_out_what_points_at_a_game() {
        let dir = scratch::dir("zootr-copied");
        let (from, to) = (dir.join("from"), dir.join("to"));
        std::fs::create_dir_all(from.join("fake-run/save")).unwrap();
        std::fs::create_dir_all(from.join(".unowned/fake")).unwrap();
        for file in [
            "index.json",
            "loans.json",
            "fake-run/save/a",
            "fake-run/loans.json",
        ] {
            std::fs::write(from.join(file), file).unwrap();
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(&from, from.join("fake-run/cache")).unwrap();
        copy_tree(&from, &to, &playthroughs::HELD_ELSEWHERE).unwrap();
        assert_eq!(
            std::fs::read(to.join("fake-run/save/a")).unwrap(),
            b"fake-run/save/a"
        );
        assert!(to.join("index.json").exists() && to.join("fake-run/loans.json").exists());
        for gone in ["loans.json", ".unowned", "fake-run/cache"] {
            assert!(!to.join(gone).exists(), "{gone}");
        }
    }
}
