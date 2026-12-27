//! What a command line asks for: how a new save starts, as `shuffle`'s
//! flags say it, the settings they resolve to, and the seed made of them
//! ([`SeedArgs`]).

use anyhow::{Context, Result};
use clap::{CommandFactory, Parser};

use crate::config::{Config, favorites};
use zootr_game::savefile;
use zootr_ids::settings::{Setting, Settings, Skip};
use zootr_ids::{settings, starting};

pub mod parsers;
mod seed;

pub use seed::SeedArgs;

/// How a new save starts: GameData defaults, and the cutscenes skipped.
#[derive(Clone, Debug, Default, clap::Args)]
pub struct Asked {
    /// Start from a favorite's settings, built in (`randomizer`,
    /// `vanilla-plus`) or one saved in the app, then lay every other flag
    /// over it.
    #[arg(long, value_name = "NAME", value_parser = favorite)]
    pub favorite: Option<Settings>,
    /// Flag sets for a new game. Repeatable.
    #[arg(long = "preset", value_parser = parsers::preset())]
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
    #[arg(long = "skip", value_name = "NAME", value_parser = parsers::skip())]
    pub skips: Vec<Skip>,
    /// How big each chest is.
    #[arg(long, value_parser = parsers::worded::<settings::ChestSize>())]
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
    let find = favorites::find;
    find(name, &[]).or_else(|_| find(name, &Config::load()?.favorites))
}

/// `ID=VALUE`, where `true` and `false` (or `on` and `off`) are toggles
/// and anything else a choice. The id must be one of the app's settings and
/// the value one it takes: an unknown choice would quietly read as the
/// default.
pub fn setting(arg: &str) -> Result<(String, serde_json::Value)> {
    let (id, value) = savefile::split(arg)?;
    // An old toggle id, read as the setting it became.
    if settings::OLD_TOGGLES.contains(&id) {
        let on = value.parse::<bool>();
        let on = on.with_context(|| format!("{id} is true or false, not {value}"))?;
        let new = settings::renamed_as(id, on).or_else(|| settings::renamed(id));
        let new = new.expect("an old toggle has a new form");
        eprintln!("--setting {id} is now {new}");
        return Ok((id.to_owned(), on.into()));
    }
    let schema = settings::schema();
    let def = schema.iter().find(|def| def.id.word() == id);
    let def = def.with_context(|| {
        let near = zootr_game::nearest::offer(id, schema.iter().map(|def| def.id.word()));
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
                ids.contains(&value) || hidden.iter().any(|h| h.id == value),
                "{id} takes {}, not {value}",
                ids.join(", ")
            );
        }
        settings::Kind::Inventory { .. } => anyhow::bail!("{id} is set with --start"),
        // Its words name game things, and the dump isn't open while the
        // command line parses: the seed checks it (`start_edits::new_game`).
        settings::Kind::Goal { .. } => return Ok((id.to_owned(), value.into())),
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
        // By name, as an old one is still taken.
        let presets = self.presets.iter().map(|p| (p.clone(), true.into()));
        out.lay(Settings::spelled(presets));
        if self.keep_intro {
            out.set(Setting::Skip(Skip::Intro), false);
        }
        if let Some(size) = self.chest_size {
            out.set(Setting::ChestSize, size);
        }
        out.extend((self.skips.iter()).map(|&s| (Setting::Skip(s), true.into())));
        let mut start = starting::Start::default();
        (start.add_words(&self.start)).expect("--start checks its words");
        if !self.start.is_empty() {
            out.set(Setting::StartInventory, &start);
        }
        out.lay(Settings::spelled(self.raw.iter().cloned()));
        // Old preset names and toggle ids, as the settings they became.
        settings::upgrade(&mut out, settings::SettingsVersion::CURRENT);
        out
    }

    pub fn resolve(&self) -> Result<settings::NewGame> {
        let mut new_game = zootr_edits::start_edits::new_game(&self.settings())?;
        new_game.defaults.extend(self.edits.iter().cloned());
        Ok(new_game)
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
    // Each option as its flag, or why it can't be one, in order.
    let flags: Vec<Result<Vec<String>, String>> = (options.iter())
        .map(|(name, value)| {
            let arg = command.get_arguments().find(|a| a.get_long() == Some(name));
            let Some(arg) = arg else {
                let names = option_names::<T>().join(", ");
                return Err(format!("no option is called {name}: there's {names}"));
            };
            match (arg.get_action().takes_values(), value.as_str()) {
                (true, _) => Ok(vec![format!("--{name}={value}")]),
                (false, "true") => Ok(vec![format!("--{name}")]),
                (false, "false") => Ok(vec![]),
                (false, _) => Err(format!("{name} is true or false, not {value}")),
            }
        })
        .collect();
    // The line is parsed once; only a refused one is parsed flag by flag,
    // to name each option it can't read.
    let refused = match flags.iter().cloned().collect::<Result<Vec<_>, _>>() {
        Ok(line) => match Line::<T>::try_parse_from(line.concat()) {
            Ok(line) => return Ok(line.asked),
            Err(e) => Some(said(&e)),
        },
        Err(_) => None,
    };
    let mut bad: Vec<String> = (flags.into_iter())
        .filter_map(|flag| match flag {
            Ok(flag) => Line::<T>::try_parse_from(flag).err().map(|e| said(&e)),
            Err(why) => Some(why),
        })
        .collect();
    if bad.is_empty() {
        bad.extend(refused);
    }
    Err(bad)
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
    use zootr_ids::settings::{Bridge, DoorOfTime, GerudoFortress, OpenForest, Trials};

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
            ("preset", Setting::OpenForest.word()),
            ("start", "bombs=20"),
            ("keep-intro", "true"),
            ("skip", "owl"),
            ("default", "FakeFlag=1"),
        ])
        .unwrap();
        assert_eq!(asked.presets, [Setting::OpenForest.word()]);
        assert_eq!(asked.start, [("bombs".to_string(), 20)]);
        assert!(asked.keep_intro);
        assert_eq!(asked.skips, [Skip::Owl]);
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
            ("presets", Setting::OpenForest.word()),
        ])
        .unwrap_err();
        assert_eq!(bad.len(), 4, "{bad:#?}");
        assert!(bad[0].contains(Setting::OpenForest.word()), "{}", bad[0]);
        assert!(bad[1].contains("Nearest: hookshot"), "{}", bad[1]);
        assert!(bad[2].contains("true or false"), "{}", bad[2]);
        assert!(bad[3].contains("preset, default, keep-intro"), "{}", bad[3]);
    }

    /// A command taking only the new game's flags.
    #[derive(Parser)]
    struct Flags {
        #[command(flatten)]
        new_game: Asked,
    }

    /// The settings the flags `extra` ask for.
    fn flagged(extra: &[&str]) -> Settings {
        let args = [&["zootr"], extra].concat();
        Flags::try_parse_from(args).unwrap().new_game.settings()
    }

    #[test]
    fn the_old_bridge_and_trials_names_become_the_win_condition() {
        let bridge = |pick: Bridge| Settings::new().with(Setting::RainbowBridge, pick);
        assert_eq!(
            flagged(&["--preset", "rainbow-bridge"]),
            bridge(Bridge::Open)
        );
        let trials = flagged(&["--preset", "trials-done"]);
        let done = Settings::new().with(Setting::GanonsTrials, Trials::Done);
        assert_eq!(trials, done);
        let six = flagged(&["--setting", "bridge-medallions=true"]);
        assert_eq!(six, bridge(Bridge::SixMedallions));
        assert!(setting("bridge-medallions=maybe").is_err());
        let open = flagged(&["--setting", "rainbow-bridge=open"]);
        assert_eq!(open, bridge(Bridge::Open));
        let err = zootr_edits::presets::for_save(&["trials-done".into()], &[]).unwrap_err();
        assert!(
            err.to_string().contains(&*Trials::Done.at().word()),
            "{err}"
        );
    }

    #[test]
    fn the_old_preset_and_toggle_names_become_their_settings() {
        let is = |door: DoorOfTime| Settings::new().with(Setting::DoorOfTime, door);
        assert_eq!(flagged(&["--preset", "door-of-time"]), is(DoorOfTime::Open));
        let closed = flagged(&["--setting", "open-door-of-time=false"]);
        assert_eq!(closed, is(DoorOfTime::Closed));
        assert_eq!(
            flagged(&["--setting", "door-of-time=closed"]),
            is(DoorOfTime::Closed)
        );
        let fortress = |mode: GerudoFortress| Settings::new().with(Setting::GerudoFortress, mode);
        let both = [
            "--preset",
            "carpenters-fast",
            "--preset",
            "carpenters-freed",
        ];
        assert_eq!(flagged(&both), fortress(GerudoFortress::Freed));
        assert_eq!(
            flagged(&["--preset", "carpenters-fast"]),
            fortress(GerudoFortress::Fast)
        );
        assert_eq!(flagged(&["--preset", "claim-check"]), Settings::new());
        let met = Settings::from([(Setting::MetZelda, true.into())]);
        assert_eq!(flagged(&["--preset", "zelda-done"]), met);
    }

    #[test]
    fn every_other_flag_lays_over_the_favorite() {
        let mut want = settings::favorites::randomizer();
        assert_eq!(flagged(&["--favorite", "randomizer"]), want);
        want.set(Setting::OpenForest, OpenForest::Open);
        want.set(Setting::Chests, false);
        let over = [
            "--favorite",
            "Randomizer",
            "--preset",
            "open-forest",
            "--setting",
            "chests=false",
        ];
        assert_eq!(flagged(&over), want);
    }

    #[test]
    fn an_items_trick_is_still_asked_by_its_own_id() {
        for item in settings::tricks::ITEMS {
            let line = format!("{}=true", item.everywhere);
            let want = Settings::from([(item.everywhere, true.into())]);
            assert_eq!(flagged(&["--setting", &line]), want);
        }
    }

    #[test]
    fn a_setting_must_be_one_the_app_knows() {
        assert!(setting("keys=start").is_ok());
        let error = setting("minigames=true").unwrap_err().to_string();
        assert!(error.contains("minigames"), "{error}");
    }

    #[test]
    fn a_value_must_be_one_the_setting_takes() {
        let error = setting("keys=keysanity").unwrap_err().to_string();
        assert!(error.contains("anywhere"), "{error}");
        let error = setting("chests=maybe").unwrap_err().to_string();
        assert!(error.contains("true or false"), "{error}");
        assert!(setting("keys=anywhere").is_ok());
        assert!(setting("chests=false").is_ok());
    }

    /// A toggle also takes `on` and `off`, as rules name its values.
    #[test]
    fn a_toggle_takes_on_and_off() {
        let on = (Setting::TrickNoLens.to_string(), true.into());
        assert_eq!(setting("trick-no-lens=on").unwrap(), on);
        assert_eq!(setting("chests=off").unwrap().1, false);
        assert!(setting("keys=on").is_err());
    }
}
