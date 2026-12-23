//! The commands that write a seed as a mod: `shuffle`, and the command line
//! the app shows for a seed it built.

use std::path::Path;

use anyhow::{Result, bail, ensure};

use super::args::{Install, Shuffle};
use crate::config::{Config, Side, Target};
use crate::history::Label;
use crate::playthroughs::{self, Runs};
use crate::progress::{self, Run};
use crate::settings::{Id, Setting, Settings, Skip};
use crate::{generate, install, presets, settings, starting};

/// `arg` as the shell reads it back.
fn quote(arg: &str) -> String {
    let plain = !arg.is_empty()
        && arg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./=:,".contains(c));
    if plain {
        arg.into()
    } else {
        format!("'{}'", arg.replace('\'', "'\\''"))
    }
}

/// The `zootr shuffle` command that builds a seed from `settings` and
/// `extras`, with a random seed. Settings at their default are left out.
pub fn shuffle_command(settings: &Settings, extras: &generate::Extras) -> String {
    let schema = settings::schema();
    let preset = |id: Setting| presets::PRESETS.iter().any(|p| p.name == id);
    let mut args = vec!["zootr".to_owned(), "shuffle".into()];
    let mut flag = |name: &str, value: Option<String>| {
        args.push(format!("--{name}"));
        args.extend(value);
    };
    for (id, value) in settings.known() {
        let Some(def) = schema.iter().find(|d| Id::from(d.id) == id) else {
            continue;
        };
        let default: serde_json::Value = match &def.kind {
            settings::Kind::Inventory { default } => {
                let start = starting::Start::from_settings(settings).unwrap_or_default();
                if start == *default {
                    continue;
                }
                if start.0.is_empty() {
                    flag("start", Some(starting::NONE.into()));
                }
                for (word, n) in &start.0 {
                    let arg = match n {
                        1 => word.clone(),
                        n => format!("{word}={n}"),
                    };
                    flag("start", Some(arg));
                }
                continue;
            }
            kind => kind.default_value(),
        };
        if *value == default {
            continue;
        }
        let on = *value == true;
        let text = value.as_str().map_or(value.to_string(), str::to_owned);
        match def.id {
            id if on && preset(id) => flag("preset", Some(id.word().into())),
            Setting::Skip(Skip::Intro) if !on => flag("keep-intro", None),
            Setting::Skip(skip) if on => flag("skip", Some(skip.name().into())),
            Setting::ChestSize => flag("chest-size", Some(text)),
            id => flag("setting", Some(format!("{id}={text}"))),
        }
    }
    let generate::Extras {
        defaults,
        place,
        spawn,
        course,
        gaps,
        rise,
        give,
        progress,
        fields,
        release,
        colors,
        audio,
        vanilla,
        overlays,
        music_folders,
        n64_rom,
        no_randomizer_tab,
        drafts,
        ..
    } = extras;
    if *vanilla {
        flag("vanilla", None);
    }
    if *no_randomizer_tab {
        flag("no-randomizer-tab", None);
    }
    spawn.iter().for_each(|s| flag("spawn", Some(s.clone())));
    course.iter().for_each(|c| flag("course", Some(c.clone())));
    gaps.iter().for_each(|g| flag("gaps", Some(g.clone())));
    rise.iter().for_each(|r| flag("rise", Some(r.clone())));
    give.iter().for_each(|g| flag("give", Some(g.clone())));
    progress
        .iter()
        .for_each(|p| flag("progress", Some(p.clone())));
    defaults
        .iter()
        .for_each(|d| flag("default", Some(d.clone())));
    place
        .iter()
        .for_each(|(h, i)| flag("place", Some(format!("{h}={i}"))));
    fields.iter().for_each(|f| flag("field", Some(f.clone())));
    let colors = crate::colors::args(&crate::colors::draft(colors));
    colors.into_iter().for_each(|c| flag("color", Some(c)));
    let audio = crate::audio::Draft {
        n64_pools: drafts.audio.n64_pools.clone(),
        ..crate::audio::draft(audio)
    };
    let audio = crate::audio::args(&audio);
    audio.into_iter().for_each(|(f, v)| flag(f, Some(v)));
    release
        .iter()
        .for_each(|r| flag("release", Some(r.name().into())));
    (overlays.iter()).for_each(|o| flag("overlay", Some(o.display().to_string())));
    (music_folders.iter()).for_each(|m| flag("music-folder", Some(m.display().to_string())));
    (n64_rom.iter()).for_each(|r| flag("n64-rom", Some(r.display().to_string())));
    args.iter().map(|a| quote(a)).collect::<Vec<_>>().join(" ")
}

pub(super) fn shuffle(game: &Path, args: Shuffle) -> Result<()> {
    ensure!(
        !(args.install.hand && args.again > 0),
        "--hand hands over one seed: leave --again off"
    );
    let first = args.asked.seed.unwrap_or_else(zootr::rng::time_seed);
    for seed in first..=first.saturating_add(args.again) {
        let extras = args.asked.styled(seed)?;
        install(
            game,
            seed,
            args.asked.settings(),
            extras,
            args.install.clone(),
            None,
        )?;
    }
    Ok(())
}

/// The mod for one slot of an Archipelago multiworld.
pub(super) fn ap_open(game: &Path, file: &Path, args: Install) -> Result<()> {
    let ap = crate::ap::ApSeed::read(file)?;
    let extras = generate::Extras::ap(ap.clone());
    install(game, ap.seed, ap.full_settings(), extras, args, Some(file))
}

/// Builds the seed and installs it, or writes `--mod-dir`, then records it.
/// With `--hand`, onto the maintainer's game and played there ([`hand`]).
fn install(
    game: &Path,
    seed: u64,
    settings: Settings,
    extras: generate::Extras,
    args: Install,
    file: Option<&Path>,
) -> Result<()> {
    if args.hand {
        crate::turn::hold(&crate::turn::session())?;
        // The one command that takes her side: every load from here on.
        Side::Player.take();
    }
    let label = Label {
        name: args.name.clone(),
        note: args.note.clone(),
    };
    let run = Run::silent().with(progress::print);
    let (placed, behind) =
        install::place_warned(game, seed, settings, extras, label, args.to(), run)?;
    behind.iter().for_each(|line| eprintln!("{line}"));
    println!("{placed}");
    if let Some(e) = placed.unrecorded {
        return Err(e);
    }
    match (args.hand, placed.history.filter(|_| placed.installed)) {
        (false, _) => Ok(()),
        (true, Some(id)) => hand(id, file),
        (true, None) => bail!("not installed, so not handed over"),
    }
}

/// `--hand`: plays History entry `seed`, just installed, on the
/// maintainer's game as her Play does, then waits for the game to quit
/// and copies its save back to the run, as the app's watch would.
fn hand(seed: u32, file: Option<&Path>) -> Result<()> {
    let id = playthroughs::hand_run(seed, file)?;
    let opened = playthroughs::play(&id, || Ok(()), || ())?;
    println!(
        "{} is open on {}, and the game is the maintainer's now",
        opened.run.name, opened.target.name
    );
    crate::turn::quits(|| opened.target.game_up());
    drop(opened.launching);
    let config = Config::load()?;
    Runs::edit(|runs| runs.returned(&config, &id, Target::running))?;
    if let Some(queue) = opened.queue {
        let _ = queue.join();
    }
    println!(
        "The game quit: {}'s save is back in its run",
        opened.run.name
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::args::{Cli, Command};
    use crate::game;
    use crate::known::{field, item, map};
    use crate::settings::{ChestSize, OpenForest};
    use clap::Parser;
    use oot_api::{GotoHyruleCastle, SageOfSpirit};

    #[test]
    fn no_install_writes_nowhere_so_it_takes_no_mod_dir() {
        let parse = |line: &str| Cli::try_parse_from(line.split(' '));
        let Command::Shuffle(s) = parse("zootr shuffle --no-install").unwrap().command else {
            panic!("not a shuffle");
        };
        assert!(s.install.no_install);
        assert!(parse("zootr shuffle --no-install --mod-dir out").is_err());
        assert!(parse("zootr shuffle --no-install --history").is_err());
    }

    #[test]
    fn a_shuffle_command_parses_back_to_its_settings_and_extras() {
        needs_names!();
        let expected = Settings::from([
            (Setting::KakarikoGate, true.into()),
            (Setting::Skip(Skip::Intro), true.into()),
            (Setting::Skip(Skip::Owl), true.into()),
            (Setting::ChestSize, ChestSize::Small.into()),
            (Setting::ProgressiveItems, true.into()),
            (
                Setting::StartInventory,
                serde_json::json!({ "bomb-bag": 1, "bombs": 20 }),
            ),
        ]);
        // A setting at its default is left out, and one nobody knows.
        let mut settings = Settings::spelled([("not-a-setting", true.into())]);
        settings.lay(expected.clone());
        settings.set(Setting::OpenForest, OpenForest::Closed);
        let extras = generate::Extras {
            defaults: vec!["A=1".into()],
            place: crate::shuffle::Fixed::from([(7, "Item_B".into())]),
            spawn: Some(format!(
                "{}/{}",
                map::BOTTOM_OF_THE_WELL,
                field::WELL_KAKARIKO_SIDE
            )),
            course: Some("0.90:1.50:0.05".into()),
            gaps: Some("2.50:3.20:0.10".into()),
            rise: Some("-1.0".into()),
            give: vec![item::GLASS_TRUTH.to_string()],
            progress: vec![
                zootr::steps::line(SageOfSpirit::Step02),
                zootr::steps::line(GotoHyruleCastle::Step02),
            ],
            release: Some(game::Release::V100),
            no_randomizer_tab: true,
            ..Default::default()
        };
        let line = shuffle_command(&settings, &extras);
        assert!(
            line.starts_with("zootr shuffle --chest-size small"),
            "{line}"
        );
        assert!(line.contains("--setting progressive-items=true"), "{line}");
        let Command::Shuffle(s) = Cli::try_parse_from(line.split(' ')).unwrap().command else {
            panic!()
        };
        assert_eq!(s.asked.settings(), expected);
        assert_eq!(s.asked.extras(), extras);
        assert_eq!(
            shuffle_command(&Settings::new(), &Default::default()),
            "zootr shuffle"
        );
    }

    /// Every new-game flag at once, read to the settings and extras a seed
    /// is built from.
    #[test]
    fn a_shuffle_line_reads_to_its_settings_and_extras() {
        let line = "zootr shuffle --favorite randomizer --preset open-forest \
            --preset kakariko-gate --start kokiri-sword --start bombs=20 \
            --keep-intro --skip all --skip owl --chest-size small \
            --setting chests=false --default FakeFlag=1 \
            --spawn FakeMap_Child/FakeSpot --course 0.90:1.50:0.05 --gaps 2.50:3.20:0.10 --rise -1.0 \
            --give Item_FakeHammer \
            --progress FakeQuest=Step02 --vanilla --overlay fake-mod --no-randomizer-tab \
            --seed 7 --place 7=Item_FakeHammer --field 7.Gyaml=FakeActor \
            --door FakeDoor=FakeDungeon --release 1.0.0 \
            --color kokiri-tunic=#123456 --audio area=shuffle --track market=vanilla";
        let Command::Shuffle(s) = Cli::try_parse_from(line.split_whitespace())
            .unwrap()
            .command
        else {
            panic!()
        };
        let drafts = generate::Drafts {
            colors: s.asked.draft().unwrap(),
            audio: s.asked.audio_draft().unwrap(),
        };
        let read = (s.asked.settings(), s.asked.extras(), s.asked.seed, drafts);
        let read = serde_json::to_string(&read).unwrap();
        let settings = r#"{"anju-cucco-count":1,"big-poe-count":1,"biggoron-no-clock":true,"bombchus":"free","bowling-all-prizes":true,"bunny-hood-speed":150,"chest-game-sure-win":true,"chest-size":"small","chests":false,"dampe-first-dig":true,"door-of-time":"open","early-granny":true,"fast-fishing":true,"fishing-any-size":true,"kakariko-gate":true,"keep-progress":true,"key-colors":true,"memory-game-one-round":true,"menu-cycling":true,"menus":true,"no-pickup-texts":true,"no-tutorials":true,"open-forest":"open","owl-always-flies":true,"progressive-items":true,"quiet-navi":true,"randomizer-tab":true,"return-to-start":true,"scrubs":"all","shuffle-magic-meter":true,"skip-arrivals":true,"skip-cutscenes":true,"skip-intro":false,"skip-owl":true,"start-inventory":{"bombs":20,"kokiri-sword":1},"talon-one-cucco":true}"#;
        let extras = r#"{"defaults":["FakeFlag=1"],"place":{"7":"Item_FakeHammer"},"spawn":"FakeMap_Child/FakeSpot","course":"0.90:1.50:0.05","gaps":"2.50:3.20:0.10","rise":"-1.0","give":["Item_FakeHammer"],"progress":["FakeQuest=Step02"],"fields":["7.Gyaml=FakeActor"],"doors":["FakeDoor=FakeDungeon"],"release":"1.0.0","vanilla":true,"overlays":["fake-mod"],"no_randomizer_tab":true}"#;
        let drafts = r##"{"colors":{"kokiri-tunic":{"hex":"#123456"}},"audio":{"pools":{"area":"shuffle"},"tracks":{"market":"vanilla"}}}"##;
        assert_eq!(read, format!("[{settings},{extras},7,{drafts}]"));
    }

    #[test]
    fn quoting_leaves_plain_args_alone() {
        assert_eq!(quote("Map/Spot"), "Map/Spot");
        assert_eq!(quote("a b"), "'a b'");
        assert_eq!(quote("it's"), "'it'\\''s'");
    }
}
