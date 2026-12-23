//! The flags for how a new save starts, shared by the commands that make
//! one: the library's, by the names the commands here call them.

pub(super) use crate::asked::Asked as NewGame;

#[cfg(test)]
use crate::asked::setting;
#[cfg(test)]
use crate::settings::{
    At, Bridge, DoorOfTime, GerudoFortress, OpenForest, Setting, Settings, Trials,
};
#[cfg(test)]
use crate::{presets, settings};

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::super::args::{Cli, Command};
    use super::*;
    use crate::sweep::night::{BASE, MIXES};

    #[test]
    fn every_mix_entry_is_a_setting_the_cli_takes() {
        let entries = MIXES
            .iter()
            .flat_map(|(_, extra)| BASE.iter().chain(*extra));
        for entry in entries {
            let arg = match entry {
                At::On(id) => format!("{id}=true"),
                other => other.to_string(),
            };
            setting(&arg).unwrap();
        }
    }

    /// A command taking only the new game's flags.
    #[derive(Parser)]
    struct Flags {
        #[command(flatten)]
        new_game: NewGame,
    }

    #[test]
    fn the_old_bridge_and_trials_names_become_the_win_condition() {
        let settings = |extra: &[&str]| {
            let args = [&["zootr"], extra].concat();
            Flags::try_parse_from(args).unwrap().new_game.settings()
        };
        let bridge = |pick: Bridge| Settings::new().with(Setting::RainbowBridge, pick);
        assert_eq!(
            settings(&["--preset", "rainbow-bridge"]),
            bridge(Bridge::Open)
        );
        let trials = settings(&["--preset", "trials-done"]);
        let done = Settings::new().with(Setting::GanonsTrials, Trials::Done);
        assert_eq!(trials, done);
        let six = settings(&["--setting", "bridge-medallions=true"]);
        assert_eq!(six, bridge(Bridge::SixMedallions));
        assert!(setting("bridge-medallions=maybe").is_err());
        let open = settings(&["--setting", "rainbow-bridge=open"]);
        assert_eq!(open, bridge(Bridge::Open));
        let save = ["zootr", "save", "set", "1", "--preset", "trials-done"];
        let Command::Save(_) = Cli::try_parse_from(save).unwrap().command else {
            panic!()
        };
        let err = presets::for_save(&["trials-done".into()], &[]).unwrap_err();
        assert!(
            err.to_string().contains(&*Trials::Done.at().word()),
            "{err}"
        );
    }

    #[test]
    fn the_old_preset_and_toggle_names_become_their_settings() {
        let settings = |extra: &[&str]| {
            let args = [&["zootr"], extra].concat();
            Flags::try_parse_from(args).unwrap().new_game.settings()
        };
        let is = |door: DoorOfTime| Settings::new().with(Setting::DoorOfTime, door);
        assert_eq!(
            settings(&["--preset", "door-of-time"]),
            is(DoorOfTime::Open)
        );
        let closed = settings(&["--setting", "open-door-of-time=false"]);
        assert_eq!(closed, is(DoorOfTime::Closed));
        assert_eq!(
            settings(&["--setting", "door-of-time=closed"]),
            is(DoorOfTime::Closed)
        );
        let fortress = |mode: GerudoFortress| Settings::new().with(Setting::GerudoFortress, mode);
        let both = [
            "--preset",
            "carpenters-fast",
            "--preset",
            "carpenters-freed",
        ];
        assert_eq!(settings(&both), fortress(GerudoFortress::Freed));
        assert_eq!(
            settings(&["--preset", "carpenters-fast"]),
            fortress(GerudoFortress::Fast)
        );
        assert_eq!(settings(&["--preset", "claim-check"]), Settings::new());
        let met = Settings::from([(Setting::MetZelda, true.into())]);
        assert_eq!(settings(&["--preset", "zelda-done"]), met);
    }

    #[test]
    fn every_other_flag_lays_over_the_favorite() {
        let settings = |extra: &[&str]| {
            let args = [&["zootr"], extra].concat();
            Flags::try_parse_from(args).unwrap().new_game.settings()
        };
        let mut want = settings::favorites::randomizer();
        assert_eq!(settings(&["--favorite", "randomizer"]), want);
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
        assert_eq!(settings(&over), want);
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
        assert!(error.contains("singles"), "{error}");
        let error = setting("chests=maybe").unwrap_err().to_string();
        assert!(error.contains("true or false"), "{error}");
        assert!(setting("keys=singles").is_ok());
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
