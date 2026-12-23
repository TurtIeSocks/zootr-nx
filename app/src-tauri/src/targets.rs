//! The Targets page's commands: sharing a target as a preset, by text or
//! by file, and reading one back in.

use std::path::Path;

use zootr_game::durable;
use zootr_services::config::{Config, Detected, Finding, Target};

use crate::{Res, text};

/// A shared preset as a new target, named so no saved target has its name,
/// another game's included: saving drops another game's target that
/// shares a name with one of this shell's.
#[tauri::command]
#[specta::specta]
pub(crate) fn import_target(preset: String) -> Res<Target> {
    let mut target = Target::import(&preset).map_err(text)?;
    target.name = target.unique_name(&Config::load_all().map_err(text)?.targets);
    Ok(target)
}

/// A saved target's preset JSON, to share.
#[tauri::command]
#[specta::specta]
pub(crate) fn export_target(name: String) -> Res<String> {
    let config = Config::load().map_err(text)?;
    config.named(&name).map(Target::export).map_err(text)
}

/// A saved target's preset JSON, written to `file` to share.
#[tauri::command]
#[specta::specta]
pub(crate) fn save_target(name: String, file: String) -> Res<()> {
    write_preset(&file, &export_target(name)?)
}

/// Puts `preset` at `file`, whole or not at all.
fn write_preset(file: &str, preset: &str) -> Res<()> {
    durable::replace(file.as_ref(), preset).map_err(|e| format!("Writing {file}: {e}"))
}

/// What Check finds on `target`, saved or not.
#[tauri::command]
#[specta::specta]
pub(crate) async fn check_target(target: Target) -> Res<Vec<Finding>> {
    crate::blocking(move || Ok(target.check())).await
}

/// A target filled in from the shape of `folder`, for the player to check
/// and save.
#[tauri::command]
#[specta::specta]
pub(crate) async fn detect_target(folder: String) -> Res<Detected> {
    crate::blocking(move || Ok(Target::from_folder(Path::new(&folder)))).await
}

/// The largest file Import reads: a preset is a few hundred bytes, so a
/// bigger one was picked by mistake (a game dump).
const PRESET_MAX: u64 = 64 * 1024;

/// A shared target's file, read for Import to show before it adds it.
#[tauri::command]
#[specta::specta]
pub(crate) fn read_target_file(file: String) -> Res<String> {
    read_preset(Path::new(&file)).map_err(text)
}

fn read_preset(file: &Path) -> anyhow::Result<String> {
    let size = std::fs::metadata(file)?.len();
    anyhow::ensure!(
        size <= PRESET_MAX,
        "{} is too big for a target",
        file.display()
    );
    Ok(std::fs::read_to_string(file)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_preset_file_reads_and_a_huge_one_is_refused() {
        let dir = scratch::dir("zootr-targets");
        std::fs::create_dir_all(&*dir).unwrap();
        let small = dir.join("target.json");
        std::fs::write(&small, "{}").unwrap();
        assert_eq!(read_preset(&small).unwrap(), "{}");
        let huge = dir.join("game.nup");
        std::fs::File::create(&huge)
            .unwrap()
            .set_len(PRESET_MAX + 1)
            .unwrap();
        let err = read_preset(&huge).unwrap_err().to_string();
        assert!(err.contains("too big"), "{err}");
    }

    #[test]
    fn a_preset_replaces_the_old_file_instead_of_writing_over_it() {
        let dir = scratch::dir("zootr-targets-write");
        std::fs::create_dir_all(&*dir).unwrap();
        let (file, kept) = (dir.join("target.json"), dir.join("kept.json"));
        std::fs::write(&file, "old").unwrap();
        // A second name for the old file's bytes, which a write in place changes.
        std::fs::hard_link(&file, &kept).unwrap();
        write_preset(file.to_str().unwrap(), "new").unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "new");
        assert_eq!(std::fs::read_to_string(&kept).unwrap(), "old");
    }
}

/// Lets a target's next start run the hook after a crash held it off.
#[tauri::command]
#[specta::specta]
pub(crate) fn turn_hook_on(name: String) -> Res<()> {
    let config = Config::load().map_err(text)?;
    let target = config.named(&name).map_err(text)?;
    target.clear_crash_marks().map_err(text)
}
