//! The playthrough page's Share menu: the files it saves besides a report
//! (the installed mod, the save, the spoiler), and a share string with no
//! seed.

use std::path::PathBuf;

use anyhow::Context;
use serde::Deserialize;
use specta::Type;
use zootr_game::platform;
use zootr_seed::share;
use zootr_services::config::Config;
use zootr_services::history::History;
use zootr_services::playthroughs::Runs;
use zootr_services::report_bundle;

use crate::{Res, blocking};

/// What a run's Share menu saves to a file.
#[derive(Clone, Copy, Deserialize, Type)]
pub(crate) enum Export {
    /// The installed mod folder, as a zip.
    Mod,
    /// The run's save folder, as a zip.
    Save,
    /// The spoiler log.
    Spoiler,
}

impl Export {
    /// What it's called in a file name, and the file's extension.
    fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::Mod => ("mod", "zip"),
            Self::Save => ("save", "zip"),
            Self::Spoiler => ("spoiler", "txt"),
        }
    }
}

/// The file name `what` of run `run` is saved under to begin with.
#[tauri::command]
#[specta::specta]
pub(crate) fn export_name(run: String, what: Export) -> Res<String> {
    let name = Runs::load()
        .and_then(|runs| Ok(runs.get(&run)?.name.clone()))
        .map_err(crate::text)?;
    let (word, ext) = what.words();
    Ok(report_bundle::export_file_name(&name, word, ext))
}

/// Saves `what` of run `run` at `path`, then shows it in the file browser.
/// The mod and the spoiler are the run's only while its seed is the one
/// installed.
#[tauri::command]
#[specta::specta]
pub(crate) async fn export_save(run: String, what: Export, path: PathBuf) -> Res<()> {
    blocking(move || {
        let config = Config::load()?;
        let runs = Runs::load()?;
        match what {
            Export::Mod => {
                let dir = runs.installed_mod(&config, &History::load()?, &run)?;
                // The install stamp names this machine's game folder.
                let skip = [zootr_seed::generate::STAMP];
                report_bundle::write_folder(&dir, "mod", &skip, &path)?;
            }
            Export::Save => {
                let dir = runs.save_now(&config, &run)?;
                report_bundle::write_save(&dir, &path)?;
            }
            Export::Spoiler => {
                let spoiler = runs.spoiler(&config, &History::load()?, &run)?;
                std::fs::write(&path, spoiler)
                    .with_context(|| format!("writing {}", path.display()))?;
            }
        }
        // Saved: failing to show it isn't a failure to save.
        if platform::reveal(&path).is_err() {
            log::warn!("couldn't show {}", path.display());
        }
        Ok(())
    })
    .await
}

/// `code` as a share string with no seed: pasting it draws a new one.
#[tauri::command]
#[specta::specta]
pub(crate) fn share_without_seed(code: String) -> Res<String> {
    let shared = share::decode(&code).map_err(crate::text)?;
    Ok(share::encode_settings(&shared.settings, &shared.extras))
}

#[cfg(test)]
mod tests {
    use zootr_ids::settings::{Setting, Settings};
    use zootr_seed::generate::Extras;

    use super::*;

    #[test]
    fn a_share_string_loses_only_its_seed() {
        let settings = Settings::from([(Setting::Chests, true.into())]);
        let code = share::encode(77, &settings, &Extras::default());
        let bare = share_without_seed(code).unwrap();
        let shared = share::decode(&bare).unwrap();
        assert_eq!((shared.seed, shared.settings), (None, settings));
        assert!(share_without_seed("ZR2-!!".into()).is_err());
    }
}
