//! `zootr-mcp check`: a start read, each name in it found in the dump, and
//! its seed built where nothing plays it.

use std::fmt;
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde::Serialize;
use zootr_game::gamedata::GameData;
use zootr_game::known::MapName;
use zootr_game::progress::Run;
use zootr_game::world::Era;
use zootr_ids::settings::Settings;
use zootr_live::dev::Switches;
use zootr_seed::generate::{self, Extras};
use zootr_services::asked::SeedArgs;
use zootr_services::config::{Config, TestSetup};
use zootr_services::history::Label;
use zootr_services::install::{self, Order, Out, Placed};
use zootr_services::kept;

use crate::build::Build;
use crate::start::{Question, Start, numbered};

/// A start whose every name is real: what a run starts from.
#[derive(Debug, Serialize)]
pub struct Checked {
    pub name: String,
    /// The build the start is written for. Main when `None`.
    pub build: Option<String>,
    /// The game the run waits for. `serve --on`'s, else any, when `None`.
    pub on: Option<String>,
    pub note: String,
    /// The seed's number, when the start names one.
    pub seed: Option<u64>,
    /// The seed's settings, as resolved.
    pub settings: Settings,
    /// The seed's extras, the setup's new-game parts among them on a new
    /// file.
    pub extras: Extras,
    /// A kept save's name. A new file without one.
    pub save: Option<String>,
    /// What's applied once Link is in play.
    pub live: TestSetup,
    pub age: Option<Era>,
    pub switches: Switches,
    pub questions: Vec<Question>,
    /// The run's minutes.
    pub minutes: u32,
}

impl Checked {
    /// The start's seed as an install builds it from the dump `game`, bound
    /// for `out`, its number drawn if the start names none.
    pub fn order<'a>(&self, game: &'a Path, out: Out) -> Result<Order<'a>> {
        let (seed, extras) = numbered(self.seed, &self.extras)?;
        Ok(Order {
            game,
            seed,
            settings: self.settings.clone(),
            extras,
            label: Label {
                name: self.name.clone(),
                note: self.note.clone(),
            },
            out,
        })
    }

    /// `start`, each name in it found in the dump at `game`. Refuses with
    /// every bad name at once, each offered the real names nearest it.
    pub fn new(game: &Path, start: &Start) -> Result<Checked> {
        let mut bad = Vec::new();
        let options = start.options().unwrap_or_else(|e| {
            bad.extend(e);
            Default::default()
        });
        // The names of the build the seed is made from.
        let config = Config::load()?;
        let (romfs, _) = config.seed_romfs(game, options.release, &Run::silent())?;
        let gd = GameData::named(&romfs)?;
        let asked = &options.new_game;
        let save = start.save.as_deref();
        let save_ok = match save.map(kept::path) {
            Some(Err(e)) => {
                bad.push(format!("{e:#}"));
                false
            }
            _ => true,
        };
        // The seed's values and the questions' goals are checked with the
        // setup's own.
        let test = start.setup.test();
        let goals = start.questions.iter().flat_map(|q| q.yes.clone());
        // Without its save, no map is known to look beside.
        let near = test
            .near
            .clone()
            .filter(|_| save_ok || test.spawn.is_some());
        let setup = TestSetup {
            defaults: [test.defaults.clone(), asked.edits.clone()].concat(),
            goals: goals.collect(),
            near,
            ..test
        };
        let map = || -> Result<MapName> {
            let name = save.context("on a new file, near needs a spawn to name its map")?;
            let kept = kept::list()?.into_iter().find(|(n, _)| n == name);
            let map = kept.map(|(_, k)| k.map).filter(|m| !m.is_empty());
            let map = map
                .with_context(|| format!("kept save {name} names no map, so near needs a spawn"))?;
            Ok(MapName::of(&map))
        };
        bad.extend(zootr_live::dev::refusals(
            &romfs,
            &gd,
            &setup,
            save.is_some(),
            map,
        ));
        let switches = Switches::named(&start.setup.switches()).unwrap_or_else(|e| {
            bad.push(format!("{e:#}"));
            Switches::default()
        });
        if !bad.is_empty() {
            bail!("start {} is refused:\n{}", start.name, bad.join("\n"));
        }
        Self::of(start, &options, switches)
    }

    /// `start` with its seed's `options` and its `switches` read, its names
    /// not looked at.
    pub(crate) fn of(start: &Start, options: &SeedArgs, switches: Switches) -> Result<Checked> {
        let (settings, extras) = start.seed_of(options)?;
        Ok(Checked {
            name: start.name.clone(),
            build: start.build.clone(),
            on: start.on.clone(),
            note: start.note.clone(),
            seed: options.seed,
            settings,
            extras,
            save: start.save.clone(),
            live: start.live(),
            age: start.setup.age,
            switches,
            questions: start.questions.clone(),
            minutes: start.minutes,
        })
    }
}

/// Read the start `starts/NAME.toml`, refuse it when it is for another
/// build than `build`, and only then check its names against the dump at
/// `game`: a start for another build is wrong whatever else is in it.
pub fn read(game: &Path, starts: &Path, name: &str, build: &Build) -> Result<Checked> {
    let start = Start::read(starts, name)?;
    // No `.context()` here: the read step tells the refusals apart by the error's type.
    build.allows(name, start.build.as_deref())?;
    Checked::new(game, &start)
}

/// [`read`] the start `starts/NAME.toml`, then build its seed into a
/// folder gone after: no slot, game or turn is touched, and no history.
pub fn check(game: &Path, starts: &Path, name: &str, build: &Build) -> Result<(Checked, Placed)> {
    let checked = read(game, starts, name, build)?;
    let placed = generate::throwaway(|dir| {
        let out = Out::Folder {
            dir: dir.join("mod"),
            history: false,
        };
        let run = Run::silent().in_log_dir(&dir.join("logs"));
        install::place(checked.order(game, out)?, run)
    })?;
    Ok((checked, placed))
}

impl fmt::Display for Checked {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        writeln!(f, "{}: {}", self.name, self.note)?;
        let settings = (self.settings.iter())
            .map(|(id, v)| format!("{id}={}", v.as_str().map_or(v.to_string(), str::to_owned)));
        if let Some(number) = self.seed {
            writeln!(f, "seed number: {number}")?;
        }
        writeln!(f, "seed: {}", settings.collect::<Vec<_>>().join(", "))?;
        if !self.extras.is_empty() {
            writeln!(f, "seed extras: {}", json(&self.extras)?)?;
        }
        if let Some(on) = &self.on {
            writeln!(f, "on: {on}")?;
        }
        match &self.save {
            Some(save) => writeln!(f, "save: {save}")?,
            None => writeln!(f, "save: a new file")?,
        }
        if !self.live.is_empty() {
            writeln!(f, "applied in play: {}", json(&self.live)?)?;
        }
        if let Some(age) = self.age {
            writeln!(f, "age: {age}")?;
        }
        writeln!(f, "switches: {}", self.switches)?;
        for (n, question) in self.questions.iter().enumerate() {
            let Question {
                ask,
                minutes,
                yes,
                guide,
            } = question;
            writeln!(f, "question {} ({minutes} min): {ask}", n + 1)?;
            if !yes.is_empty() {
                writeln!(f, "  yes: {}", yes.join(", "))?;
            }
            if !guide.is_empty() {
                writeln!(f, "  guide: {guide}")?;
            }
        }
        write!(f, "box: {} min", self.minutes)
    }
}

/// `value` as one line of JSON, without the fields it leaves unset: null,
/// false, an empty list or an empty object.
fn json(value: &impl Serialize) -> Result<String, fmt::Error> {
    let mut value = serde_json::to_value(value).map_err(|_| fmt::Error)?;
    if let serde_json::Value::Object(fields) = &mut value {
        fields.retain(|_, v| match v {
            serde_json::Value::Null | serde_json::Value::Bool(false) => false,
            serde_json::Value::Array(list) => !list.is_empty(),
            serde_json::Value::Object(map) => !map.is_empty(),
            _ => true,
        });
    }
    serde_json::to_string(&value).map_err(|_| fmt::Error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_game::game::DEV_DUMP;
    use zootr_game::known::{flag, flow, item};

    /// The vanilla adult start, as `MAP/SPOT`.
    fn adult_start() -> String {
        zootr_logic::entrances::Spawns::default().adult.spawn()
    }

    /// A start with a spawn, an item and a goal, its names as given.
    fn start(spawn: &str, give: &str, goal: &str) -> String {
        format!(
            r#"
note = "a fake test of the check"
[setup]
spawn = "{spawn}"
give = ["{give}"]
[[question]]
ask = "Does the fake hookshot reach?"
minutes = 5
yes = ["{goal}=0"]
"#
        )
    }

    #[test]
    fn a_start_with_bad_names_is_refused_once_naming_each_with_the_nearest() {
        if zootr_game::game::dev_dump().is_none() {
            return;
        }
        let (spot, hookshot, rupees) = (
            adult_start(),
            item::HOOKSHOT.get(),
            flag::PLAYER_STATUS_CURRENT_RUPEE.get(),
        );
        let cut = |name: &str| name[..name.len() - 1].to_owned();
        let text = start(&cut(&spot), &cut(hookshot), &cut(rupees));
        let start = Start::parse(&text).unwrap();
        let said = format!(
            "{:#}",
            Checked::new(Path::new(DEV_DUMP), &start).unwrap_err()
        );
        assert_eq!(said.matches(". Nearest: ").count(), 3, "{said}");
        for real in [spot.as_str(), hookshot, rupees] {
            assert!(said.contains(real), "{real} isn't offered: {said}");
        }
    }

    #[test]
    fn a_give_takes_the_words_apply_takes_and_refuses_the_rest_with_the_nearest() {
        if zootr_game::game::dev_dump().is_none() {
            return;
        }
        let rupees = flag::PLAYER_STATUS_CURRENT_RUPEE.get();
        let give = |word: &str| start(&adult_start(), word, rupees);
        let start = Start::parse(&give("zeldas-lullaby")).unwrap();
        let checked = Checked::new(Path::new(DEV_DUMP), &start).unwrap();
        assert_eq!(checked.extras.give, [item::MELODY_ZELDA_LULLABY.get()]);
        let said = refused(&give("zeldas-lulaby"));
        assert_eq!(said.len(), 1, "{said:#?}");
        let (miss, nearest) = said[0].split_once(". Nearest: ").expect("names offered");
        assert!(miss.contains("zeldas-lulaby"), "{said:#?}");
        assert!(!nearest.trim().is_empty(), "{said:#?}");
        for word in ["rupees", "heart-containers", "none", "arsenal"] {
            let said = refused(&give(word));
            assert_eq!(said.len(), 1, "{word}: {said:#?}");
            assert!(said[0].starts_with(&format!("{word} is ")), "{said:#?}");
        }
    }

    #[test]
    fn what_is_applied_in_play_shows_only_what_is_set() {
        let live = TestSetup {
            hour: Some(7),
            ..Default::default()
        };
        assert_eq!(json(&live).unwrap(), r#"{"hour":7}"#);
    }

    /// The lines `text` is refused with, one per bad name.
    fn refused(text: &str) -> Vec<String> {
        let start = Start::parse(text).unwrap();
        let said = Checked::new(Path::new(DEV_DUMP), &start).unwrap_err();
        format!("{said:#}")
            .lines()
            .skip(1)
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn a_bad_spawn_is_refused_once_by_the_list_its_path_uses() {
        if zootr_game::game::dev_dump().is_none() {
            return;
        }
        let near = |spawn: &str| {
            start(
                spawn,
                item::HOOKSHOT.get(),
                flag::PLAYER_STATUS_CURRENT_RUPEE.get(),
            )
            .replace("[setup]\n", "[setup]\nnear = \"FakeActor\"\n")
        };
        let unread = refused(&near("FakeMap"));
        assert_eq!(unread.len(), 1, "{unread:#?}");
        assert!(unread[0].contains("MAP/SPOT"), "{unread:#?}");
        let new_file = refused(&near("FakeMap/FakeSpot"));
        assert_eq!(new_file.len(), 1, "{new_file:#?}");
        assert!(new_file[0].contains("never sends Link"), "{new_file:#?}");
        let kept = refused(&format!(
            "save = \"FakeSave\"\n{}",
            near("FakeMap/FakeSpot")
        ));
        assert_eq!(kept.len(), 2, "{kept:#?}");
        assert!(kept[0].contains("no kept save FakeSave"), "{kept:#?}");
        assert!(kept[1].contains("isn't an arrival point"), "{kept:#?}");
    }

    #[test]
    fn a_missing_save_is_one_refusal_even_with_a_near() {
        if zootr_game::game::dev_dump().is_none() {
            return;
        }
        let text = start(
            "",
            item::HOOKSHOT.get(),
            flag::PLAYER_STATUS_CURRENT_RUPEE.get(),
        )
        .replace("spawn = \"\"\n", "near = \"FakeActor\"\n");
        let said = refused(&format!("save = \"FakeSave\"\n{text}"));
        assert_eq!(said.len(), 1, "{said:#?}");
        assert!(said[0].contains("no kept save FakeSave"), "{said:#?}");
    }

    #[test]
    fn each_part_of_the_setup_is_checked() {
        if zootr_game::game::dev_dump().is_none() {
            return;
        }
        let quest = flow::SAGE_OF_SPIRIT.to_string();
        let good = start(
            &adult_start(),
            item::HOOKSHOT.get(),
            flag::PLAYER_STATUS_CURRENT_RUPEE.get(),
        );
        for (line, says) in [
            (format!("progress = [\"{quest}=FakeStep\"]"), "isn't a step"),
            ("near = \"FakeActor\"".to_owned(), "FakeActor"),
            (
                "switches = [\"fake\"]".to_owned(),
                "no switch is called fake",
            ),
            ("hour = 24".to_owned(), "0 to 23"),
        ] {
            let text = good.replace("[setup]\n", &format!("[setup]\n{line}\n"));
            let said = refused(&text);
            assert_eq!(said.len(), 1, "{line}: {said:#?}");
            assert!(said[0].contains(says), "{line}: {said:#?}");
        }
    }

    #[test]
    fn a_misspelled_quest_is_offered_the_nearest() {
        if zootr_game::game::dev_dump().is_none() {
            return;
        }
        let quest = flow::SAGE_OF_SPIRIT.to_string();
        let typo = &quest[..quest.len() - 1];
        let text = start(
            &adult_start(),
            item::HOOKSHOT.get(),
            flag::PLAYER_STATUS_CURRENT_RUPEE.get(),
        )
        .replace(
            "[setup]\n",
            &format!("[setup]\nprogress = [\"{typo}=Step02\"]\n"),
        );
        let said = refused(&text);
        assert_eq!(said.len(), 1, "{said:#?}");
        assert!(said[0].contains(&format!("Nearest: {quest}")), "{said:#?}");
    }

    #[test]
    fn a_value_its_entry_cant_hold_is_refused_as_a_default_and_as_a_goal() {
        if zootr_game::game::dev_dump().is_none() {
            return;
        }
        let rupees = flag::PLAYER_STATUS_CURRENT_RUPEE.get();
        let text = start(&adult_start(), item::HOOKSHOT.get(), rupees)
            .replace(
                "[setup]\n",
                &format!("[setup]\ndefaults = [\"{rupees}=abc\"]\n"),
            )
            .replace("=0\"]", "=notanumber\"]");
        let start = Start::parse(&text).unwrap();
        let said = format!(
            "{:#}",
            Checked::new(Path::new(DEV_DUMP), &start).unwrap_err()
        );
        let refused = format!("isn't a value of {rupees} (Int)");
        assert_eq!(said.matches(&refused).count(), 2, "{said}");
        assert!(
            said.contains("abc") && said.contains("notanumber"),
            "{said}"
        );
    }

    #[test]
    fn a_start_for_one_game_prints_which() {
        let on =
            "on = \"FakeGame\"\nnote = \"fake\"\n[[question]]\nask = \"Is it?\"\nminutes = 1\n";
        let start = Start::parse(on).unwrap();
        let checked = Checked::of(&start, &start.options().unwrap(), Switches::default()).unwrap();
        assert!(
            checked.to_string().contains("\non: FakeGame\n"),
            "{checked}"
        );
    }

    #[test]
    fn a_good_start_builds_its_seed_and_prints_its_questions() {
        if zootr_game::game::dev_dump().is_none() {
            return;
        }
        let spot = adult_start();
        let text = start(
            &spot,
            item::HOOKSHOT.get(),
            flag::PLAYER_STATUS_CURRENT_RUPEE.get(),
        );
        let dir = scratch::dir("zootr-mcp-check");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("fake-reach.toml"), text).unwrap();
        let checked = check(Path::new(DEV_DUMP), &dir, "fake-reach", &Build::default());
        let (checked, placed) = checked.unwrap();
        // The real logs are every session's: only this build's folder is
        // looked for in them.
        let wrote = placed.wrote.as_deref().and_then(Path::parent).unwrap();
        let wrote = wrote.file_name().unwrap().to_str().unwrap();
        let logs = std::fs::read_dir(zootr_game::logging::logs().unwrap());
        for log in logs.into_iter().flatten().flatten() {
            let text = std::fs::read(log.path()).unwrap_or_default();
            assert!(
                !String::from_utf8_lossy(&text).contains(wrote),
                "the check's build logged among the real ones"
            );
        }
        let said = checked.to_string();
        assert!(
            said.contains("question 1 (5 min): Does the fake hookshot reach?"),
            "{said}"
        );
        assert!(said.contains("save: a new file") && said.contains("box: 60 min"));
        assert_eq!(checked.extras.spawn.as_deref(), Some(spot.as_str()));
        assert!(placed.chests > 0, "{placed:?}");
        assert!(!placed.installed && placed.history.is_none());
    }
}
