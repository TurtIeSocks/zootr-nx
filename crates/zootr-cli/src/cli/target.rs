//! `zootr target`: adding a target from a shared preset, printing one,
//! filling one in from a folder, rebuilding one's game, and checking its
//! setup.

use std::io::Read;
use std::path::Path;

use anyhow::{Context, Result, bail};

use super::args::TargetCommand;
use crate::build;
use crate::config::{Config, FindingMark, Side, Target, harness_dir};
use crate::progress::{self, Run};

pub(super) fn target_command(cmd: TargetCommand) -> Result<()> {
    match cmd {
        TargetCommand::Import { file } => {
            let text = read(&file)?;
            let mut target = Target::import(&text).context("not a target preset")?;
            if let Some(note) = target.fix_mods_root() {
                eprintln!("{note}");
            }
            let mut config = Config::load()?;
            let name = config.add_imported(target, &Config::load_all()?);
            config.save()?;
            println!("{name}");
        }
        TargetCommand::Export { name } => {
            let config = Config::load()?;
            println!("{}", named(&config, &name)?.export());
        }
        TargetCommand::Detect { folder } => {
            let found = Target::from_folder(&std::path::absolute(&folder)?);
            match found.shape {
                Some(shape) => eprintln!("taken for {shape:?}"),
                None => eprintln!("nothing recognized in {}", folder.display()),
            }
            println!("{}", found.target.export());
        }
        TargetCommand::Rebuild { name } => {
            let config = Config::load()?;
            let target = named(&config, &name)?;
            let run = Run::silent().with(build::echo).with(progress::print);
            let done = build::rebuild(target, config.game.as_deref(), &run);
            run.end(&done);
            done?;
            println!("{name}'s build has the installed hook patch");
        }
        TargetCommand::Check { name } => {
            for line in check_lines(&Config::load()?.targets, name.as_deref())? {
                println!("{line}");
            }
        }
        TargetCommand::Harness { mark } => println!("{}", harness(mark)?),
    }
    Ok(())
}

/// `zootr target harness`: the harness target's name, added or marked.
fn harness(mark: Option<String>) -> Result<String> {
    let mut own = Config::load_on(Side::Player)?;
    if let Some(name) = mark {
        let target = (own.targets.iter_mut().find(|t| t.name == name))
            .with_context(|| format!("no target named {name} the app uses"))?;
        target.harness = true;
        own.save()?;
        return Ok(name);
    }
    let from = own.target()?;
    let target = from.harness_of(&harness_dir(&from.name)?)?;
    let mut config = Config::load()?;
    if config.targets.iter().any(|t| t.name == target.name) {
        bail!("{} is there already", target.name);
    }
    for dir in [&target.mod_dir].into_iter().chain(&target.save_dir) {
        std::fs::create_dir_all(dir).with_context(|| format!("making {}", dir.display()))?;
    }
    let name = target.name.clone();
    config.targets.push(target);
    config.save()?;
    Ok(name)
}

fn named<'a>(config: &'a Config, name: &str) -> Result<&'a Target> {
    match config.targets.iter().find(|t| t.name == name) {
        Some(target) => Ok(target),
        None => bail!("no target named {name}"),
    }
}

/// Each target's name, or only `name`'s, then its findings one a line.
fn check_lines(targets: &[Target], name: Option<&str>) -> Result<Vec<String>> {
    let picked: Vec<&Target> = match name {
        Some(name) => vec![
            (targets.iter().find(|t| t.name == name))
                .with_context(|| format!("no target named {name}"))?,
        ],
        None => targets.iter().collect(),
    };
    if picked.is_empty() {
        bail!("no targets to check; add one in the app or with `zootr target import`");
    }
    let mut lines = vec![];
    for target in picked {
        lines.push(target.name.clone());
        for found in target.check() {
            let mark = match found.mark {
                FindingMark::Pass => "✅",
                FindingMark::Warn => "⚠️",
                FindingMark::Info => "ℹ️",
            };
            lines.push(format!("  {mark} {}", found.text));
        }
    }
    Ok(lines)
}

/// The file's text, or stdin's for `-`.
fn read(file: &Path) -> Result<String> {
    if file == Path::new("-") {
        let mut text = String::new();
        std::io::stdin().read_to_string(&mut text)?;
        return Ok(text);
    }
    std::fs::read_to_string(file).with_context(|| format!("reading {}", file.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::args::{Cli, Command};
    use clap::Parser;

    fn fake(name: &str, dir: &Path) -> Target {
        Target::import(&format!(
            r#"{{"name":{name:?},"app":{app:?},"mod_dir":{mods:?}}}"#,
            app = dir.join("gone"),
            mods = dir.join("mods"),
        ))
        .unwrap()
    }

    #[test]
    fn targets_check_parses_with_or_without_a_name() {
        let parse = |line: &str| match Cli::try_parse_from(line.split(' ')).unwrap().command {
            Command::Target(TargetCommand::Check { name }) => name,
            _ => panic!("{line}"),
        };
        assert_eq!(parse("zootr targets check"), None);
        assert_eq!(parse("zootr target check FakeA").as_deref(), Some("FakeA"));
    }

    #[test]
    fn check_lists_each_targets_findings_or_only_the_named_ones() {
        let dir = scratch::dir("zootr-cli-check");
        std::fs::create_dir_all(&*dir).unwrap();
        let targets = [fake("FakeA", &dir), fake("FakeB", &dir)];
        let all = check_lines(&targets, None).unwrap();
        let gone = format!("  ⚠️ Can't find the app at {}", dir.join("gone").display());
        assert_eq!(
            all,
            [
                "FakeA",
                &gone,
                "  ✅ The mod folder can be written",
                "  ℹ️ Playthroughs here share one save folder, swapped in and out",
                "FakeB",
                &gone,
                "  ✅ The mod folder can be written",
                "  ℹ️ Playthroughs here share one save folder, swapped in and out",
            ]
        );
        assert_eq!(check_lines(&targets, Some("FakeB")).unwrap(), all[4..]);
        let err = check_lines(&targets, Some("FakeC")).unwrap_err();
        assert_eq!(err.to_string(), "no target named FakeC");
        assert!(check_lines(&[], None).is_err());
    }
}
