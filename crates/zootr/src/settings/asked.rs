//! How a new save starts, as `shuffle`'s flags ask for it, and the
//! settings they resolve to.

use anyhow::{Context, Result};
use clap::{CommandFactory, Parser};

use super::Settings;
use crate::{presets, savefile, settings, starting};

/// How a new save starts: GameData defaults, and the cutscenes skipped.
#[derive(Clone, Debug, Default, clap::Args)]
pub struct Asked {
    /// Start from a favorite's settings, built in (`randomizer`,
    /// `vanilla-plus`) or one saved in the app, then lay every other flag
    /// over it.
    #[arg(long, value_name = "NAME", value_parser = favorite)]
    pub favorite: Option<Settings>,
    /// Flag sets for a new game. Repeatable.
    #[arg(long = "preset", value_parser = presets::parser())]
    pub presets: Vec<String>,
    /// A new game's starting value for one flag, e.g.
    /// `IsGet.ITEM=true`. Repeatable.
    #[arg(long = "default", value_name = "NAME=VALUE")]
    pub edits: Vec<String>,
    /// Play the opening movie and Navi's wake-up cutscene, as a new game
    /// does by default. Over a favorite that skips them, this keeps them.
    #[arg(long)]
    pub keep_intro: bool,
    /// Cutscenes to skip: `all`, or a name or area. Repeatable.
    #[arg(long = "skip", value_name = "NAME", value_parser = settings::skip_parser())]
    pub skips: Vec<String>,
    /// How big each chest is.
    #[arg(long, value_enum)]
    pub chest_size: Option<settings::ChestSize>,
    /// What a new game starts with, as `WORD` or `WORD=N`: `kokiri-sword`,
    /// `longshot` (which brings the Hookshot), `bombs=20`, `heart-pieces=8`,
    /// `heart-containers=5`, `rupees=99`. Repeatable. Without it, a new game
    /// starts with nothing, or the favorite's, and `none` starts it with
    /// nothing either way.
    #[arg(long = "start", value_name = "WORD[=N]", value_parser = starting::parse)]
    pub start: Vec<(String, i32)>,
    /// Any app setting by id, for those without a flag of their own, e.g.
    /// `progressive-items=false`. Repeatable.
    #[arg(long = "setting", value_name = "ID=VALUE", value_parser = setting)]
    pub raw: Vec<(String, serde_json::Value)>,
}

/// The settings of the favorite called `name`, built in or the app's.
/// A built-in never reads the config.
pub fn favorite(name: &str) -> Result<Settings> {
    let find = settings::favorites::find;
    find(name, &[]).or_else(|_| find(name, &crate::config::Config::load()?.favorites))
}

/// `ID=VALUE`, where `true` and `false` (or `on` and `off`) are toggles
/// and anything else a choice. The id must be one of the app's settings and the value one it
/// takes: an unknown choice would quietly read as the default.
pub fn setting(arg: &str) -> Result<(String, serde_json::Value)> {
    let (id, value) = savefile::split(arg)?;
    // An old toggle id, read as the setting it became.
    if settings::OLD_TOGGLES.contains(&id) {
        let on = value.parse::<bool>();
        let on = on.with_context(|| format!("{id} is true or false, not {value}"))?;
        let new = settings::renamed_as(id, on).or_else(|| settings::renamed(id));
        let new = new.expect("an old toggle has a new form");
        if !QUIET.get() {
            eprintln!("--setting {id} is now {new}");
        }
        return Ok((id.to_owned(), on.into()));
    }
    let schema = settings::schema();
    let def = schema.iter().find(|def| def.id == id);
    let def = def.with_context(|| {
        let near = crate::nearest::offer(id, schema.iter().map(|def| def.id.as_str()));
        format!("no setting is called {id}{near}")
    })?;
    match &def.kind {
        settings::Kind::Toggle { .. } => {
            let on = match value {
                "on" => Ok(true),
                "off" => Ok(false),
                _ => value.parse::<bool>(),
            };
            let on = on.map_err(|_| anyhow::anyhow!("{id} is true or false, not {value}"))?;
            return Ok((id.to_owned(), on.into()));
        }
        settings::Kind::Choice {
            options, hidden, ..
        } => {
            let ids: Vec<&str> = options.iter().map(|o| o.id.as_str()).collect();
            anyhow::ensure!(
                ids.contains(&value) || hidden.iter().any(|h| h == value),
                "{id} takes {}, not {value}",
                ids.join(", ")
            );
        }
        settings::Kind::Inventory { .. } => anyhow::bail!("{id} is set with --start"),
        settings::Kind::Number { min, max, step, .. } => {
            let n = value.parse::<i64>();
            let n = n.map_err(|_| anyhow::anyhow!("{id} is a whole number, not {value}"))?;
            let n = settings::snap(n, *min, *max, *step);
            let n = n.with_context(|| format!("{id} is from {min} to {max}, not {value}"))?;
            return Ok((id.to_owned(), n.into()));
        }
    }
    let value = value.parse::<bool>().map_or(value.into(), Into::into);
    Ok((id.to_owned(), value))
}

impl Asked {
    /// The favorite, then the presets and the skips over it, as the app's
    /// settings. `--default` edits
    /// have no setting, so they stay apart.
    pub fn settings(&self) -> Settings {
        let mut out = self.favorite.clone().unwrap_or_default();
        out.extend(self.presets.iter().map(|p| (p.clone(), true.into())));
        if self.keep_intro {
            out.insert(settings::SKIP_INTRO.into(), false.into());
        }
        if let Some(size) = self.chest_size {
            out.insert(
                settings::CHEST_SIZE.into(),
                settings::choice_id(size).into(),
            );
        }
        out.extend(
            self.skips
                .iter()
                .map(|s| (settings::skip_id(s), true.into())),
        );
        let mut start = starting::Start::default();
        for (word, n) in self.start.iter().filter(|(w, _)| w != starting::NONE) {
            start.add(word, *n).expect("--start checks its words");
        }
        if !self.start.is_empty() {
            out.insert(
                starting::SETTING.into(),
                serde_json::to_value(start).expect("a map"),
            );
        }
        out.extend(self.raw.iter().cloned());
        // Old preset names and toggle ids, as the settings they became.
        settings::upgrade(&mut out, settings::SettingsVersion::CURRENT);
        out
    }

    pub fn resolve(&self) -> Result<settings::NewGame> {
        settings::NewGame::from_settings(&self.settings(), &self.edits)
    }
}

/// The long names of `T`'s flags.
pub fn option_names<T: clap::Args>() -> Vec<String> {
    longs::<T>(|_| true)
}

/// The long names of `T`'s flags that can repeat.
pub fn list_names<T: clap::Args>() -> Vec<String> {
    longs::<T>(|arg| matches!(arg.get_action(), clap::ArgAction::Append))
}

fn longs<T: clap::Args>(keep: impl Fn(&clap::Arg) -> bool) -> Vec<String> {
    let command = Line::<T>::command();
    let args = command.get_arguments().filter(|a| keep(a));
    args.filter_map(|a| a.get_long())
        .map(str::to_owned)
        .collect()
}

/// What `options` ask of `T`'s flags, each a flag's long name and a value
/// as the flag takes it, `true` or `false` for one that takes none. Each
/// option that can't be read is one line of the error.
pub fn read_options<T: clap::Args + clap::FromArgMatches>(
    options: &[(String, String)],
) -> Result<T, Vec<String>> {
    let command = Line::<T>::command();
    let (mut line, mut bad) = (Vec::new(), Vec::new());
    for (name, value) in options {
        let arg = command.get_arguments().find(|a| a.get_long() == Some(name));
        let Some(arg) = arg else {
            let names = option_names::<T>().join(", ");
            bad.push(format!("no option is called {name}: there's {names}"));
            continue;
        };
        let flag = match (arg.get_action().takes_values(), value.as_str()) {
            (true, _) => vec![format!("--{name}={value}")],
            (false, "true") => vec![format!("--{name}")],
            (false, "false") => vec![],
            (false, _) => {
                bad.push(format!("{name} is true or false, not {value}"));
                continue;
            }
        };
        match Line::<T>::try_parse_from(&flag) {
            Ok(_) => line.extend(flag),
            Err(e) => bad.push(said(&e)),
        }
    }
    if !bad.is_empty() {
        return Err(bad);
    }
    QUIET.set(true);
    let read = Line::<T>::try_parse_from(line);
    QUIET.set(false);
    read.map(|l| l.asked).map_err(|e| vec![said(&e)])
}

thread_local! {
    /// Set while [`read_options`] reads its options a second time, so a
    /// note is said once.
    static QUIET: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A line of nothing but these flags.
#[derive(clap::Parser)]
#[command(no_binary_name = true, disable_help_flag = true)]
struct Line<T: clap::Args> {
    #[command(flatten)]
    asked: T,
}

/// A refusal of clap's on one line, without its usage and pointer to help.
fn said(e: &clap::Error) -> String {
    let text = e.render().to_string();
    let lines = text.lines().map(str::trim).filter(|l| {
        !l.is_empty() && !l.starts_with("Usage:") && !l.starts_with("For more information")
    });
    let lines: Vec<_> = lines
        .map(|l| l.strip_prefix("error: ").unwrap_or(l))
        .collect();
    lines.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(options: &[(&str, &str)]) -> Result<Asked, Vec<String>> {
        let options: Vec<_> = (options.iter())
            .map(|(n, v)| (n.to_string(), v.to_string()))
            .collect();
        read_options(&options)
    }

    #[test]
    fn options_read_as_their_flags_do() {
        let asked = read(&[
            ("preset", presets::OPEN_FOREST),
            ("start", "bombs=20"),
            ("keep-intro", "true"),
            ("skip", "owl"),
            ("default", "FakeFlag=1"),
        ])
        .unwrap();
        assert_eq!(asked.presets, [presets::OPEN_FOREST]);
        assert_eq!(asked.start, [("bombs".to_string(), 20)]);
        assert!(asked.keep_intro);
        assert_eq!(asked.skips, ["owl"]);
        assert_eq!(asked.edits, ["FakeFlag=1"]);
        assert!(!read(&[("keep-intro", "false")]).unwrap().keep_intro);
    }

    #[test]
    fn an_unknown_setting_is_offered_the_nearest() {
        let said = setting("chest=false").unwrap_err().to_string();
        assert!(said.contains("chest. Nearest: chests"), "{said}");
    }

    #[test]
    fn every_option_that_cant_be_read_is_refused_at_once() {
        let bad = read(&[
            ("preset", "open-forrest"),
            ("start", "hookshoot"),
            ("keep-intro", "maybe"),
            ("presets", presets::OPEN_FOREST),
        ])
        .unwrap_err();
        assert_eq!(bad.len(), 4, "{bad:#?}");
        assert!(bad[0].contains(presets::OPEN_FOREST), "{}", bad[0]);
        assert!(bad[1].contains("Nearest: hookshot"), "{}", bad[1]);
        assert!(bad[2].contains("true or false"), "{}", bad[2]);
        assert!(bad[3].contains("preset, default, keep-intro"), "{}", bad[3]);
    }
}
