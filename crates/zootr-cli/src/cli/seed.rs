//! The commands that write a seed as a mod: `shuffle`, and opening an
//! Archipelago slot's.

use std::path::Path;

use anyhow::{Result, bail, ensure};

use super::args::{Install, Shuffle};
use zootr_game::progress::{self, Run};
use zootr_ids::settings::Settings;
use zootr_seed::generate;
use zootr_services::config::Side;
use zootr_services::history::Label;
use zootr_services::install;
use zootr_services::playthroughs;

pub(super) fn shuffle(game: &Path, args: Shuffle) -> Result<()> {
    ensure!(
        !(args.install.hands_over() && args.again > 0),
        "--hand hands over one seed: leave --again off"
    );
    let first = args.asked.seed.unwrap_or_else(zootr_game::rng::time_seed);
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
    let ap = zootr_ap::ApSeed::read(file)?;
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
    if args.hands_over() {
        zootr_services::turn::hold(&zootr_services::turn::session())?;
        // The one command that takes her side: every load from here on.
        Side::Player.take();
    }
    let label = Label {
        name: args.name.clone(),
        note: args.note.clone(),
    };
    let run = Run::silent().with(progress::print);
    let order = install::Order {
        game,
        seed,
        settings,
        extras,
        label,
        out: args.to(),
    };
    let (placed, behind) = install::place_warned(order, run)?;
    behind.iter().for_each(|line| eprintln!("{line}"));
    println!("{placed}");
    if let Some(e) = placed.unrecorded {
        return Err(e);
    }
    match (
        args.hands_over(),
        placed.history.filter(|_| placed.installed),
    ) {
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
    playthroughs::wait_back(&id, &opened.target, opened.launching, || ())?;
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
    use clap::Parser;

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
            --color kokiri-tunic=#123456 --audio area=shuffle --track market=vanilla --season winter --snowstorm";
        let Command::Shuffle(s) = Cli::try_parse_from(line.split_whitespace())
            .unwrap()
            .command
        else {
            panic!()
        };
        let drafts = generate::Drafts {
            colors: s.asked.color_draft().unwrap(),
            audio: s.asked.audio_draft().unwrap(),
            season: s.asked.season().unwrap(),
        };
        let read = (s.asked.settings(), s.asked.extras(), s.asked.seed, drafts);
        let read = serde_json::to_string(&read).unwrap();
        let settings = r#"{"anju-cucco-count":1,"big-poe-count":1,"biggoron-no-clock":true,"bombchus":"free","bowling-all-prizes":true,"bunny-hood-speed":150,"chest-game-sure-win":true,"chest-size":"small","chests":false,"dampe-first-dig":true,"door-of-time":"open","early-granny":true,"fast-fishing":true,"fishing-any-size":true,"kakariko-gate":true,"keep-progress":true,"key-colors":true,"memory-game-one-round":true,"menu-cycling":true,"menus":true,"no-pickup-texts":true,"no-tutorials":true,"open-forest":"open","owl-always-flies":true,"progressive-items":true,"quiet-navi":true,"randomizer-tab":true,"return-to-start":true,"scrubs":"all","shuffle-magic-meter":true,"skip-arrivals":true,"skip-cutscenes":true,"skip-intro":false,"skip-owl":true,"start-inventory":{"bombs":20,"kokiri-sword":1},"talon-one-cucco":true}"#;
        let extras = r#"{"defaults":["FakeFlag=1"],"place":{"7":"Item_FakeHammer"},"spawn":"FakeMap_Child/FakeSpot","course":"0.90:1.50:0.05","gaps":"2.50:3.20:0.10","rise":"-1.0","give":["Item_FakeHammer"],"progress":["FakeQuest=Step02"],"fields":["7.Gyaml=FakeActor"],"doors":["FakeDoor=FakeDungeon"],"release":"1.0.0","vanilla":true,"overlays":["fake-mod"],"no_randomizer_tab":true}"#;
        let drafts = r##"{"colors":{"kokiri-tunic":{"hex":"#123456"}},"audio":{"pools":{"area":"shuffle"},"tracks":{"market":"vanilla"}},"season":"snowstorm"}"##;
        assert_eq!(read, format!("[{settings},{extras},7,{drafts}]"));
    }
}
