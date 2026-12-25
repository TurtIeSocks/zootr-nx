//! What only a developer runs: the commands that read the game's data and
//! our logic, play and test the running game, and keep the Archipelago
//! world. A released CLI is built without them (the `developer` feature).

use std::collections::HashMap;

use anyhow::{Result, bail};

use super::Dump;
use args::DrillReport;
pub(super) use args::{ApCommand, Command, SaveCommand, TargetCommand};
use dev_args::Dev;
use logic_args::LogicCommand;
use play::{
    Shoot, boot_command, drill, drill_report, gauntlet_run, look, photo, play, quit_command, sweep,
    sweep_report,
};
use research::{chest_events, cutscenes, flags, flow, logic, logic_command, logic_sample};
use running::{click, dev, find, give, live, mem, set, take};
use sweep_args::{SweepArgs, SweepReport};
use turn::turn;
use zootr_devtools::selftest::selftest;
use zootr_game::known::ItemName;
use zootr_game::progress::Run;
use zootr_game::{events, flows};
use zootr_seed::generate;
use zootr_services::config::Config;
use zootr_services::kept;

mod ap;
mod api;
mod args;
mod dev_args;
mod flagmap;
mod logic_args;
mod logic_reviewed;
mod logic_sets;
mod logic_show;
mod logic_why;
mod play;
mod research;
mod running;
mod sweep_args;
mod turn;

/// Runs one of the commands of its own.
pub(super) fn run(command: Command, dump: &Dump) -> Result<()> {
    match command {
        Command::Turn(args) => turn(args),
        Command::Listen {
            dump: heard,
            songs,
            from,
            to,
            step,
            channels,
        } => listen(&dump.path()?, &heard, channels, (from, to, step), &songs),
        Command::ChestEvents => chest_events(&dump.romfs()?),
        Command::Effects { event } => {
            let flows = events::Flows::load(&dump.romfs()?)?;
            let Some(effects) = flows.effects(&event) else {
                bail!("no flow defines {event}")
            };
            effects.iter().for_each(|e| println!("{e}"));
            Ok(())
        }
        Command::Cutscenes => cutscenes(&dump.romfs()?),
        Command::Logic {
            edit:
                Some(LogicCommand::Sample {
                    id,
                    sets,
                    places,
                    new_game,
                }),
            ..
        } => logic_sample(&dump.romfs()?, &new_game, &id, &sets, places),
        Command::Logic {
            edit: Some(edit), ..
        } => {
            let (romfs, path) = dump.open()?;
            logic_command(&romfs, &path, edit)
        }
        Command::Logic { new_game, .. } => logic(&dump.romfs()?, &new_game),
        Command::Flags => {
            let survey = flags(&dump.romfs()?)?;
            for (flag, u) in &survey.presence {
                println!(
                    "{flag} +{} -{} in {}",
                    u.when_set,
                    u.when_unset,
                    u.areas
                        .iter()
                        .map(|a| a.get())
                        .collect::<Vec<_>>()
                        .join(",")
                );
                println!("    {}", survey.describe(flag)?);
            }
            Ok(())
        }
        Command::Flag { name } => {
            println!("{}", flags(&dump.romfs()?)?.describe(&name)?);
            Ok(())
        }
        Command::Api(cmd) => api::api(cmd),
        Command::Flagmap { json, query } => flagmap::flagmap(&dump.romfs()?, query, json),
        Command::Flow { name, mod_dir } => match flow(&dump.romfs()?, &name, mod_dir.as_deref())? {
            Some(flow) => {
                print!("{}", flows::render(&flow));
                Ok(())
            }
            None => bail!("{name} only holds a timeline"),
        },
        Command::Probe(probe) => {
            let (romfs, path) = dump.open()?;
            zootr_devtools::probe::run(&romfs, &path, probe)
        }
        #[cfg(unix)]
        Command::App(cmd) => zootr_devtools::app::run(cmd),
        Command::Selftest => selftest(&dump.romfs()?),
        Command::SetDrop {
            hash,
            item,
            new_game,
            out,
        } => {
            let drops = HashMap::from([(hash, ItemName::of(&item).into())]);
            let new_game = new_game.resolve()?.into();
            let (romfs, run) = (dump.romfs()?, Run::silent());
            let release = zootr_game::game::Release::of(romfs.root());
            let targets = Config::load()?.targets;
            let put = out.to(false).write(&targets, release, &run, None, |d| {
                generate::write_mod(&romfs, d, &drops, &new_game, &[], &[], &[], &run)
            })?;
            if let Some(dir) = &put.into {
                println!("wrote {}", dir.display());
            }
            println!("{}", put.made);
            Ok(())
        }
        // These read the game's names, which opening the dump registers.
        Command::Boot { start, limit } => {
            dump.open()?;
            boot_command(start, limit)
        }
        Command::Quit { session } => quit_command(&session),
        Command::Live { grep, all, named } => live(&dump.romfs()?, grep, all, named),
        Command::Give { actor, count } => give(&dump.romfs()?, &actor, count),
        Command::Take { actor } => take(&actor),
        Command::Click { cell, down } => click(&dump.romfs()?, &cell, down),
        Command::Set { name, value } => set(&dump.romfs()?, &name, &value),
        Command::Dev(Dev::Find { kind, text, json }) => find(&dump.romfs()?, kind, &text, json),
        Command::Dev(Dev::Running(cmd)) => {
            let (romfs, path) = dump.open()?;
            dev(&romfs, &path, cmd)
        }
        Command::Mem(cmd) => {
            dump.open()?;
            mem(cmd)
        }
        Command::Look {
            questions,
            vision,
            keep,
            frame,
        } => look(
            &vision.vision()?,
            &questions,
            keep.as_deref(),
            frame.as_deref(),
        ),
        Command::Photo {
            area,
            hash,
            out,
            list,
            go,
            side,
            step,
            here,
            orbit,
            raise,
            day_skulltulas,
            vision,
        } => {
            use zootr_live::sweep::photo::{Mode, Swing};
            let mode = match (go, here) {
                (true, _) => Mode::Go(side.map(|s| (s, step))),
                (_, true) => Mode::Here,
                _ => Mode::Pass,
            };
            let shoot = Shoot {
                area: area.as_deref(),
                hashes: &hash,
                out: out.as_deref().filter(|_| !list),
                mode,
                swing: Swing { orbit, raise },
                day_skulltulas,
            };
            let (romfs, path) = dump.open()?;
            photo(&romfs, &path, shoot, || vision.vision())
        }
        Command::Play {
            script,
            attach,
            stall,
            start,
        } => play(&dump.romfs()?, &script, attach, stall, start),
        Command::Sweep(SweepArgs {
            report:
                Some(SweepReport::Report {
                    out,
                    from,
                    to,
                    drills,
                }),
            ..
        }) => {
            dump.open()?;
            sweep_report(&out, from, to, &drills)
        }
        Command::Sweep(mut args) if args.out.is_some() => {
            let (romfs, path) = dump.open()?;
            let out = args.out.take().unwrap_or_default();
            sweep(&romfs, &path, out, args)
        }
        Command::Drill {
            report: Some(DrillReport::Report { out }),
            ..
        } => drill_report(&out),
        Command::Drill {
            out: Some(out),
            skill,
            name,
            repeat,
            judge,
            ..
        } => {
            let (romfs, path) = dump.open()?;
            drill(&romfs, &path, judge, out, skill, name.as_deref(), repeat)
        }
        Command::Gauntlet(args) => {
            let (romfs, path) = dump.open()?;
            let (g, out, saves) = args.gauntlet();
            gauntlet_run(&romfs, &path, g, out, saves)
        }
        Command::Sweep(_) | Command::Drill { .. } => bail!("--out is required"),
    }
}

/// `zootr ap`'s: the `znx` world's data, a local room and the timings.
pub(super) fn ap(command: ApCommand, dump: &Dump) -> Result<()> {
    match command {
        ApCommand::Room { cmd } => ap::room_command(&dump.path()?, cmd),
        ApCommand::Bench(args) => ap::bench_command(&dump.path()?, args),
        ApCommand::Compat { write } => {
            if write {
                let changed = zootr_ap::compat::write(&dump.romfs()?)?;
                let what = if changed { "saved" } else { "unchanged" };
                println!("AP contract {}: {what}", zootr_ap::AP_COMPAT);
            } else {
                println!("{}", zootr_ap::AP_COMPAT);
            }
            Ok(())
        }
        ApCommand::Export { out } => {
            let dir = out.unwrap_or_else(zootr_ap::data_dir);
            zootr_ap::write(&dump.romfs()?, &dir)?;
            println!("{}", dir.display());
            Ok(())
        }
    }
}

/// `zootr save`'s: the library of kept saves.
pub(super) fn save(command: SaveCommand) -> Result<()> {
    match command {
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
            let kept = kept::keep(&name, &from, slot, note)?;
            println!("kept {name}: {}", shown(&kept));
        }
        SaveCommand::Kept => {
            for (name, kept) in kept::list()? {
                println!("{name}: {}", shown(&kept));
            }
        }
    }
    Ok(())
}

/// `zootr target`'s: the harness's games.
pub(super) fn target(command: TargetCommand) -> Result<()> {
    match command {
        TargetCommand::Harness { mark: None } => println!("{}", Config::add_harness()?),
        TargetCommand::Harness { mark: Some(name) } => {
            Config::mark_harness(&name)?;
            println!("{name}");
        }
    }
    Ok(())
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

/// `listen`: each window of the dump and what plays in it.
fn listen(
    game: &std::path::Path,
    dump: &std::path::Path,
    channels: usize,
    (from, to, step): (f32, Option<f32>, f32),
    songs: &[String],
) -> Result<()> {
    let windows =
        zootr_cosmetics::audio::listen::listen(game, dump, channels, (from, to, step), songs)?;
    for w in windows {
        let heard = match w.best {
            Some((name, score, at)) => format!("{name:<40} {score:.2} @ {at:6.1}"),
            None => "-".into(),
        };
        println!("{:8.1}  rms {:6.0}  {heard}", w.at, w.rms);
    }
    Ok(())
}

/// The developer command a line reads as, for a test.
#[cfg(test)]
fn parsed<'a>(line: impl IntoIterator<Item = &'a str>) -> Command {
    use clap::Parser;

    let read = super::Cli::try_parse_from(line).unwrap_or_else(|e| panic!("{e}"));
    match read.command {
        super::Command::Developer(command) => *command,
        _ => panic!("not a developer command"),
    }
}
