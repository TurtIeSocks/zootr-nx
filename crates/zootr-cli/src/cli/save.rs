//! `zootr save`: reading, comparing, watching and editing a save slot by
//! flag name.

use std::path::Path;

use anyhow::Result;
use ounce_romfs::Romfs;

use super::args::SaveCommand;
use super::running::{named, stamp};
use zootr_edits::inventory::Inventory;
use zootr_edits::presets;
use zootr_game::savefile;
use zootr_ids::pouch::Pouch;
use zootr_ids::starting;
use zootr_live::recorder;
use zootr_services::config::Config;
use zootr_services::playthroughs::{self, Lent, ToWrite};
use zootr_services::{kept, save_editor};

/// `zootr save`: a save slot read, compared, watched or edited.
pub(super) fn save_command(romfs: &Romfs, cmd: SaveCommand) -> Result<()> {
    let gd = recorder::gamedata(romfs)?;
    let wanted = |grep: Option<&str>, e: ounce_formats::SaveEntry| named(&gd, grep, e.hash);
    match cmd {
        SaveCommand::Show { slot, grep, all } => {
            let save = savefile::load(&zootr_services::config::Config::save_file(&slot)?)?;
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
            let a = savefile::load(&zootr_services::config::Config::save_file(&a)?)?;
            let b = savefile::load(&zootr_services::config::Config::save_file(&b)?)?;
            for c in savefile::diff(&gd, &a, &b, |e| wanted(grep.as_deref(), e)) {
                println!("{c}");
            }
        }
        SaveCommand::Watch { slot, grep } => {
            let mut watcher = savefile::Watcher::default();
            let start = std::time::Instant::now();
            println!("watching, Ctrl-C stops");
            loop {
                let paths = zootr_services::config::Config::save_files(slot.as_deref())?;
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
            let (log, backup) = savefile::edit(&gd, &to_write(&slot)?.path, &edits)?;
            log.iter().for_each(|l| println!("{l}"));
            println!("backup at {}", backup.display());
        }
        SaveCommand::Give { slot, words } => {
            let mut start = starting::Start::default();
            for (word, n) in words.iter().filter(|(w, _)| w != starting::NONE) {
                start.add_word(word, *n)?;
            }
            let ToWrite { path, lent } = to_write(&slot)?;
            let run = lent.as_ref().map(|l| l.run.as_str());
            let pouch = save_editor::dealt(&Pouch::load(romfs)?, run)?;
            let inv = Inventory::new(romfs)?;
            let mut save = savefile::load(&path)?;
            let log = save_editor::new_game::onto(&gd, &inv, &pouch, &mut save, &start)?;
            log.iter().for_each(|l| println!("{l}"));
            println!("backup at {}", savefile::write(&path, &save)?.display());
        }
    }
    Ok(())
}

/// Slot `slot`'s save, to write ([`playthroughs::to_write`]), saying whose
/// it is when a run's is lent there.
fn to_write(slot: &str) -> Result<ToWrite> {
    let save = playthroughs::to_write(slot)?;
    if let Some(Lent { folder, name, .. }) = &save.lent {
        println!(
            "{} holds run {name}'s save: editing it there, so it goes back to the run",
            folder.display()
        );
    }
    Ok(save)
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

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::super::args::{Cli, Command};

    /// The preset became a setting, which a save doesn't take: `presets`
    /// says so, not the command line.
    #[test]
    fn a_save_reads_an_old_presets_name() {
        let line = ["zootr", "save", "set", "1", "--preset", "trials-done"];
        let read = Cli::try_parse_from(line).unwrap().command;
        assert!(matches!(read, Command::Save(_)));
    }
}
