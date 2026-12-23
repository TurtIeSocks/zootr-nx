//! `zootr save`: reading, comparing, watching and editing a save slot by
//! flag name.

use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use ounce_romfs::Romfs;

use super::args::SaveCommand;
use super::running::{named, stamp};
use crate::config::Config;
use crate::inventory::Inventory;
use crate::playthroughs::{self, Runs};
use crate::pouch::Pouch;
use crate::{kept, presets, recorder, save_editor, savefile, starting};

/// `zootr save`: a save slot read, compared, watched or edited.
pub(super) fn save_command(romfs: &Romfs, cmd: SaveCommand) -> Result<()> {
    let gd = recorder::gamedata(romfs)?;
    let wanted = |grep: Option<&str>, e: ounce_formats::SaveEntry| named(&gd, grep, e.hash);
    match cmd {
        SaveCommand::Show { slot, grep, all } => {
            let save = savefile::load(&zootr::config::Config::save_file(&slot)?)?;
            for &e in save.entries() {
                if wanted(grep.as_deref(), e) && (all || savefile::changed(&gd, &save, e)) {
                    println!(
                        "{}",
                        savefile::line(&gd, e.hash, e.kind, &savefile::shown(&gd, &save, e))
                    );
                }
            }
        }
        SaveCommand::Diff { a, b, grep } => {
            let a = savefile::load(&zootr::config::Config::save_file(&a)?)?;
            let b = savefile::load(&zootr::config::Config::save_file(&b)?)?;
            for c in savefile::diff(&gd, &a, &b, |e| wanted(grep.as_deref(), e)) {
                println!("{c}");
            }
        }
        SaveCommand::Watch { slot, grep } => {
            let mut watcher = savefile::Watcher::default();
            let start = std::time::Instant::now();
            println!("watching, Ctrl-C stops");
            loop {
                let paths = zootr::config::Config::save_files(slot.as_deref())?;
                for (path, lines) in watcher.look(&gd, &paths, |e| wanted(grep.as_deref(), e)) {
                    let name = path.parent().and_then(Path::file_name).unwrap_or_default();
                    println!("{} {} changed", stamp(start), name.display());
                    lines.iter().for_each(|c| println!("  {c}"));
                }
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
        }
        SaveCommand::Keep {
            name,
            slot,
            from,
            note,
        } => {
            let from = match from {
                Some(from) => from,
                None => Config::load()?.save_dir()?,
            };
            let kept = kept::keep(&gd, &name, &from, slot, note)?;
            println!("kept {name}: {}", shown(&kept));
        }
        SaveCommand::Kept => {
            for (name, kept) in kept::list()? {
                println!("{name}: {}", shown(&kept));
            }
        }
        SaveCommand::Set {
            slot,
            edits,
            presets,
        } => {
            let edits = presets::for_save(&presets, &edits)?;
            let (log, backup) = savefile::edit(&gd, &to_write(&slot)?, &edits)?;
            log.iter().for_each(|l| println!("{l}"));
            println!("backup at {}", backup.display());
        }
        SaveCommand::Give { slot, words } => {
            let mut start = starting::Start::default();
            for (word, n) in words.iter().filter(|(w, _)| w != starting::NONE) {
                start.add_word(word, *n)?;
            }
            let (inv, pouch) = (Inventory::new(romfs)?, Pouch::load(romfs)?);
            let path = to_write(&slot)?;
            let mut save = savefile::load(&path)?;
            let log = save_editor::new_game::onto(&gd, &inv, &pouch, &mut save, &start)?;
            log.iter().for_each(|l| println!("{l}"));
            println!("backup at {}", savefile::write(&path, &save)?.display());
        }
    }
    Ok(())
}

/// Slot `slot`'s save, to write: refused while a game playing from its
/// folder runs. A swap folder lent to a run holds that run's save
/// ([`Runs::lent_at`]), so the edit is that run's and goes back to it with
/// the folder, as the output says.
fn to_write(slot: &str) -> Result<PathBuf> {
    let path = zootr::config::Config::save_file(slot)?;
    let config = Config::load()?;
    let dirs: Vec<_> = (config.targets.iter())
        .filter(|t| t.save_dir.as_deref().is_some_and(|d| path.starts_with(d)))
        .collect();
    if let Some(t) = dirs.iter().find(|t| t.running()) {
        bail!("Close the game first: {} is running", t.name);
    }
    let runs = Runs::load_from(&playthroughs::dir()?)?;
    for dir in dirs.iter().filter_map(|t| t.save_dir.as_deref()) {
        if let Some(run) = runs.lent_at(&config, dir)? {
            println!(
                "{} holds run {}'s save: editing it there, so it goes back to the run",
                dir.display(),
                run.name
            );
            break;
        }
    }
    Ok(path)
}

/// A kept save's map, age, time and note on one line.
fn shown(kept: &kept::Kept) -> String {
    let age = match kept.child {
        Some(true) => " (child)",
        Some(false) => " (adult)",
        None => "",
    };
    let map = if kept.map.is_empty() { "?" } else { &kept.map };
    let note = match kept.note.is_empty() {
        true => String::new(),
        false => format!(", {}", kept.note),
    };
    format!("{map}{age}, kept {}{note}", kept.kept)
}
