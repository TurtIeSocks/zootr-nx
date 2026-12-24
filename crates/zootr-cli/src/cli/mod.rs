//! The command line: parses arguments and prints what the
//! crates below return.
//!
//! `args` holds the command tree and the handlers sit beside it, one module
//! per family of commands. What only a developer runs is in `developer`,
//! which a release leaves out.

use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use clap::Parser;
use ounce_romfs::Romfs;

use args::{ApCommand, AudioCommand, Cli, ColorsCommand, Command};
use connect::ap_connect;
use model::{ModelCommand, model_command};
use save::save_command;
use seed::shuffle;
use target::target_command;
use zootr_game::game;
use zootr_game::progress::Run;
use zootr_services::config::Config;

pub(crate) mod args;
mod connect;
#[cfg(feature = "developer")]
mod developer;
mod lists;
mod model;
mod save;
mod seed;
mod target;

/// The game dump the command line names, or the app's.
struct Dump(Option<PathBuf>);

impl Dump {
    /// Where it is.
    fn path(&self) -> Result<PathBuf> {
        Ok(match &self.0 {
            Some(path) => path.clone(),
            None => Config::load()?.dump(),
        })
    }

    /// Its files, and where it is.
    fn open(&self) -> Result<(Romfs, PathBuf)> {
        let path = self.path()?;
        Ok((game::prepare(&path, None, &Run::silent())?, path))
    }

    /// Its files.
    fn romfs(&self) -> Result<Romfs> {
        Ok(self.open()?.0)
    }
}

pub fn run() -> Result<()> {
    zootr_game::logging::to_stderr();
    // Agents run a developer's build: it plays and installs on the
    // harness's games, never the maintainer's (`shuffle --hand` alone takes
    // hers). A released one has the player's, as the app does.
    #[cfg(feature = "developer")]
    zootr_services::config::Side::Harness.take();
    let cli = Cli::parse();
    let dump = Dump(cli.game);
    match cli.command {
        Command::Target(cmd) => target_command(cmd),
        Command::Extract => {
            println!(
                "{}",
                game::folder(&dump.path()?, None, &Run::silent())?.display()
            );
            Ok(())
        }
        // Its run reads the dump as its first step.
        Command::Shuffle(args) => shuffle(&dump.path()?, *args),
        Command::Audio(AudioCommand::List { pool }) => {
            audio_list(pool);
            Ok(())
        }
        Command::Audio(AudioCommand::Songs {
            dirs,
            n64_rom,
            n64_music,
        }) => audio_songs(dirs, n64_rom, n64_music),
        Command::Audio(AudioCommand::Play { song, out }) => {
            std::fs::write(&out, zootr_cosmetics::audio::wav(&dump.path()?, &song)?)?;
            println!("wrote {}", out.display());
            Ok(())
        }
        Command::Colors(ColorsCommand::List) => {
            colors_list();
            Ok(())
        }
        Command::Colors(ColorsCommand::Preview {
            id,
            color,
            out,
            texture,
            changes,
            view,
            overlay,
        }) => {
            let (romfs, game) = dump.open()?;
            let mods = overlay
                .iter()
                .map(|d| zootr_content::overlay::root(d))
                .collect();
            let romfs = romfs.layered(mods);
            let sheet = match view {
                Some(view) => Sheet::View(view, &game),
                None => Sheet::Texture(texture, changes),
            };
            colors_preview(&romfs, &id, &color, &out, sheet)
        }
        Command::Ap(ApCommand::Open { file, install }) => {
            seed::ap_open(&dump.path()?, &file, install)
        }
        Command::Census => lists::census(&dump.romfs()?),
        Command::Model(cmd) => {
            let (romfs, path) = dump.open()?;
            model_command(&romfs, &path, cmd)
        }
        Command::Ap(ApCommand::Connect {
            server,
            slot,
            password,
            timings,
        }) => ap_connect(&dump.romfs()?, server, slot, password, timings),
        #[cfg(feature = "developer")]
        Command::Ap(ApCommand::Developer(command)) => developer::ap(command, &dump),
        Command::Exits => lists::exits(&dump.romfs()?),
        Command::Spawns => lists::spawns(&dump.romfs()?),
        Command::Items => lists::items(&dump.romfs()?),
        Command::Save(cmd) => save_command(&dump.romfs()?, cmd),
        #[cfg(feature = "developer")]
        Command::Developer(command) => developer::run(*command, &dump),
    }
}

/// What `colors preview` writes: a texture or material's sheet (greying
/// what the palette leaves alone), or a model view, read with the dump at
/// the path for the albedos it names.
enum Sheet<'a> {
    Texture(usize, bool),
    View(usize, &'a Path),
}

/// `colors preview`: one sheet or model view of a palette's.
fn colors_preview(romfs: &Romfs, id: &str, color: &str, out: &Path, sheet: Sheet) -> Result<()> {
    use zootr_cosmetics::colors::{Mode, Pick, parse_arg, preview};
    let picked = match parse_arg(&format!("{id}={color}"))?.1 {
        Pick::Color(picked) => Some(picked),
        Pick::Mode(Mode::Vanilla) => None,
        Pick::Mode(Mode::Random) => bail!("a preview takes a color, not random"),
    };
    let previews = preview::Previews::default();
    let (texture, changes) = match sheet {
        Sheet::Texture(texture, changes) => (texture, changes),
        Sheet::View(view, game) => {
            let (mesh, albedos) = previews.model(romfs, game, id, view)?;
            for albedo in &albedos {
                previews.albedo(romfs, id, albedo, picked.as_ref())?;
            }
            std::fs::write(out, mesh)?;
            println!("{}: {} albedos drawn", out.display(), albedos.len());
            return Ok(());
        }
    };
    let view = match changes {
        true => preview::View::Changes,
        false => preview::View::Paint,
    };
    let png = previews.png(romfs, id, texture, picked.as_ref(), view)?;
    std::fs::write(out, png)?;
    let sheets = preview::sheets(zootr_cosmetics::colors::palette(id)?);
    println!("{} ({} of {})", out.display(), texture + 1, sheets.len());
    Ok(())
}

fn colors_list() {
    use zootr_cosmetics::colors::{PALETTES, hex};
    let width = PALETTES.iter().map(|p| p.id.len()).max().unwrap_or(0);
    for p in PALETTES {
        let vanilla: Vec<_> = p.vanilla.iter().map(|&c| hex(c)).collect();
        let group = format!("{:?}", p.group).to_lowercase();
        println!(
            "{:<width$}  {group:<5}  {}  {}",
            p.id,
            vanilla.join(" "),
            p.label
        );
    }
}

/// `audio songs`: one song a line, then each file left out.
fn audio_songs(folders: Vec<PathBuf>, rom: Option<PathBuf>, n64_music: bool) -> Result<()> {
    let sources = zootr_cosmetics::audio::custom::Sources {
        folders,
        rom,
        ..Default::default()
    };
    let found = zootr_cosmetics::audio::custom::found(&sources, n64_music);
    for song in &found.songs {
        let pools: Vec<_> = song.pools.iter().map(|p| p.word()).collect();
        let plays = match (song.looping(), song.loop_start) {
            (false, _) => "once".to_owned(),
            (true, None) => "loops whole".to_owned(),
            (true, Some(at)) => format!("loops from {at:.1}s"),
        };
        println!(
            "{}  {:<14}  {:>6.1}s  {plays:<16}  {}",
            song.donor(),
            pools.join(","),
            song.secs,
            song.path
        );
    }
    for left in &found.left_out {
        let at = match &left.folder {
            Some(folder) => folder.join(&left.path),
            None => PathBuf::from(&left.path),
        };
        println!("left out  {}: {}", at.display(), left.why);
    }
    if found.songs.is_empty() && found.left_out.is_empty() {
        println!("no songs found");
    }
    Ok(())
}

/// `audio list`: one track a line.
fn audio_list(pool: Option<zootr_cosmetics::audio::Pool>) {
    use zootr_cosmetics::audio::TRACKS;
    let shown = TRACKS.iter().filter(|t| pool.is_none_or(|p| t.pool == p));
    let width = TRACKS.iter().map(|t| t.id.len()).max().unwrap_or(0);
    for t in shown {
        let song = match t.song {
            Some(_) => "",
            None => "  (sections: receives only)",
        };
        let lasts = if t.looping {
            "loop".to_owned()
        } else {
            format!("{:.1}s", t.secs)
        };
        println!(
            "{:<width$}  {:<7}  {:<6}  {lasts:>6}  {}{song}",
            t.id,
            t.pool.word(),
            t.band_label(),
            t.label
        );
    }
}
