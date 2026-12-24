//! The command tree: the arguments each command takes and what they mean,
//! with the value parsers and the settings they resolve to. A developer's
//! commands are `developer`'s, each tree's `Developer` arm.

use std::path::PathBuf;

use clap::{Parser, Subcommand};

use zootr_cosmetics::audio::Pool;
use zootr_services::asked::parsers;
use zootr_services::install;

#[derive(Parser)]
#[command(
    version,
    about = "Randomizer generator for Ocarina of Time on Switch 2"
)]
pub(super) struct Cli {
    /// Your game dump: a `.nup` holding the 1.1.1 update (or the base game,
    /// 1.0.0, without one), or a folder of its extracted romfs. Defaults to
    /// the app's, then `dump/oot.nup`.
    #[arg(long, global = true, alias = "romfs")]
    pub(super) game: Option<PathBuf>,
    #[command(subcommand)]
    pub(super) command: Command,
}

#[derive(Subcommand)]
pub(super) enum Command {
    /// Extract the game files zootr reads from the dump into the cache,
    /// and print where they are.
    Extract,
    /// List every placed actor that drops an item.
    Census,
    /// A model of the game's out to glTF, for editing outside it.
    #[command(subcommand)]
    Model(super::ModelCommand),
    /// List every scene exit: from node, era, to node, arrival point.
    Exits,
    /// Every `MAP/SPOT` that `shuffle --spawn` can start a new game at. An
    /// `_Adult` map starts him adult.
    Spawns,
    /// List every item Link can own (actors with a PouchContentParam),
    /// grouped by pouch category, with how many placements drop each.
    Items,
    /// Archipelago: open a slot's seed, and connect it to its server.
    #[command(subcommand)]
    Ap(ApCommand),
    /// Read, compare or edit a save slot by flag name.
    #[command(subcommand)]
    Save(SaveCommand),
    /// Shuffle the items and write the seed as a mod.
    Shuffle(Box<Shuffle>),
    /// The palettes a seed can recolor with `shuffle --color`.
    #[command(subcommand)]
    Colors(ColorsCommand),
    /// The music tracks a seed can shuffle with `shuffle --audio`.
    #[command(subcommand)]
    Audio(AudioCommand),
    /// Add a target from a shared preset, print one to share, or check one.
    #[command(subcommand, visible_alias = "targets")]
    Target(TargetCommand),
    #[cfg(feature = "developer")]
    #[command(flatten)]
    Developer(Box<super::developer::Command>),
}

#[derive(Subcommand)]
pub(super) enum TargetCommand {
    /// Add the target in a preset file (`-` reads stdin) and print its name.
    /// A name already taken gets a number.
    Import { file: PathBuf },
    /// Print a target's preset JSON, with the home folder as `~`.
    Export { name: String },
    /// Print the preset JSON a target filled in from FOLDER would have, as
    /// the app's folder pick fills it, and say on stderr what it was taken
    /// for. Pipe it to `target import -` to add it.
    Detect { folder: PathBuf },
    /// Run a target's rebuild command, for a game that bakes the hook
    /// patch in when it's built, then say whether its build has the
    /// installed patch.
    Rebuild { name: String },
    /// Test each target's setup, or only NAME's, and say what's wrong:
    /// its app, mod folder, save folder and patch list.
    Check { name: Option<String> },
    #[cfg(feature = "developer")]
    #[command(flatten)]
    Developer(super::developer::TargetCommand),
}

#[derive(Subcommand)]
pub(super) enum ApCommand {
    /// Install the mod for one slot of a multiworld, from the `.apznx`
    /// Archipelago generated for it.
    Open {
        file: PathBuf,
        #[command(flatten)]
        install: Install,
    },
    /// Connect the running game to an Archipelago server as the installed
    /// seed's slot: send its checks, give Link what other worlds find for
    /// him, and report the goal. Runs until stopped.
    Connect {
        /// `host[:port]` (port 38281 by default), or a `ws://`/`wss://` url.
        server: String,
        /// Defaults to the seed's own slot.
        #[arg(long)]
        slot: Option<String>,
        #[arg(long)]
        password: Option<String>,
        /// Also write the sends, the server's confirmations and the
        /// gives as JSON lines, timed from the start, to this file.
        #[arg(long)]
        timings: Option<PathBuf>,
    },
    #[cfg(feature = "developer")]
    #[command(flatten)]
    Developer(super::developer::ApCommand),
}

#[derive(clap::Args)]
pub(super) struct Shuffle {
    #[command(flatten)]
    pub(super) asked: zootr_services::asked::SeedArgs,
    /// Then the next N seed numbers too, one after another in this same
    /// process, as the app makes its seeds: for timing a seed once the
    /// process has read the dump.
    #[arg(long, value_name = "N", default_value_t = 0, hide = true)]
    pub(super) again: u64,
    #[command(flatten)]
    pub(super) install: Install,
}

#[derive(Subcommand)]
pub(super) enum AudioCommand {
    /// Every track: its id, pool, band, length and name.
    List {
        #[arg(long, value_parser = parsers::worded::<Pool>())]
        pool: Option<Pool>,
    },
    /// Write a song as a stereo WAV: a track's id (its song) or a
    /// stream's name.
    Play { song: String, out: PathBuf },
    /// The songs custom music folders hold: each one's id (for
    /// `--track SLOT=ID`), pools, length, loop and path, and each file
    /// left out with why. A song in two folders is the first's.
    Songs {
        dirs: Vec<PathBuf>,
        /// Your N64 ROM, whose instruments play the packs' N64 sequences.
        #[arg(long, value_name = "FILE")]
        n64_rom: Option<PathBuf>,
        /// List the N64 game's own songs after the folder's.
        #[arg(long)]
        n64_music: bool,
    },
}

#[derive(Subcommand)]
pub(super) enum ColorsCommand {
    /// Every palette: its id, group, name and vanilla colors.
    List,
    /// Write the preview the app shows: one of a palette's textures or materials,
    /// painted as a seed paints it, as a PNG.
    Preview {
        id: String,
        /// `#rrggbb` (`#a,#b` for a color per slot), or `vanilla`.
        color: String,
        out: PathBuf,
        /// Which of the palette's textures, then materials, from 0.
        #[arg(long, default_value_t = 0)]
        texture: usize,
        /// Grey every texel the palette leaves alone.
        #[arg(long)]
        changes: bool,
        /// Write the Model tab's view number N instead (`colors::model::mesh`),
        /// drawing each albedo it names.
        #[arg(long, value_name = "N")]
        view: Option<usize>,
        /// A mod to read through, as `shuffle --overlay` takes it: repeat
        /// it, the first on top.
        #[arg(long, value_name = "DIR")]
        overlay: Vec<PathBuf>,
    },
}

/// Where a seed's mod goes, and how the history shows it.
#[derive(Clone, clap::Args)]
pub(super) struct Install {
    #[command(flatten)]
    pub(super) out: ModDir,
    /// What the seed is for, shown in the app's history.
    #[arg(long, default_value = "")]
    pub(super) name: String,
    /// A longer note under the name in the app's history.
    #[arg(long, default_value = "")]
    pub(super) note: String,
    /// With `--mod-dir`, still add the seed to the app's history, without
    /// installing it. An installed seed is always added, and so is one held
    /// back because the game is open.
    #[arg(long)]
    pub(super) history: bool,
    /// Build the seed and add it to the app's history, writing no mod
    /// anywhere. Install it from the history later, even while the game
    /// is open now.
    #[arg(long, conflicts_with_all = ["mod_dir", "history"])]
    pub(super) no_install: bool,
    /// Hand the seed to the maintainer: install it onto her game (the
    /// app's picked target) instead of the harness's, make it a run, and
    /// open it as her Play does, her last run's save kept. Takes her game
    /// in the turn queue, then waits for it to quit and copies its save
    /// back to the run. Run it in the background.
    #[cfg(feature = "developer")]
    #[arg(long, conflicts_with_all = ["mod_dir", "history", "no_install"])]
    hand: bool,
}

#[derive(Subcommand)]
pub(super) enum SaveCommand {
    /// Every value that differs from its GameData default.
    Show {
        /// Slot number (under the picked target's save folder) or a path to a progress.sav.
        slot: String,
        /// Only names containing this.
        #[arg(long)]
        grep: Option<String>,
        /// Every entry, including defaults and types shown by size.
        #[arg(long)]
        all: bool,
    },
    /// Every value that differs between two saves.
    Diff {
        a: String,
        b: String,
        #[arg(long)]
        grep: Option<String>,
    },
    /// Print what each write to a save changes, as the game autosaves.
    /// Every slot in the save folder unless one is given.
    Watch {
        slot: Option<String>,
        #[arg(long)]
        grep: Option<String>,
    },
    /// Set scalar values, e.g. `IsGet.ITEM=true`. Close the game
    /// first. The old file is kept next to it as a timestamped backup.
    Set {
        slot: String,
        /// NAME=VALUE pairs. Enums take a value name.
        #[arg(required_unless_present = "presets")]
        edits: Vec<String>,
        /// Flag sets to apply too. Repeatable.
        #[arg(long = "preset", value_parser = parsers::preset())]
        presets: Vec<String>,
    },
    /// Give a save items as `--start` names them (`longshot`, `bombs=20`,
    /// or `arsenal` for all of Link's gear), on top of what it holds.
    /// Close the game first. The old file is kept next to it as a
    /// timestamped backup.
    Give {
        slot: String,
        #[arg(required = true, value_name = "WORD[=N]", value_parser = zootr_ids::starting::parse)]
        words: Vec<(String, i32)>,
    },
    #[cfg(feature = "developer")]
    #[command(flatten)]
    Developer(super::developer::SaveCommand),
}

#[derive(Clone, clap::Args)]
pub(super) struct ModDir {
    /// Write only this mod folder, instead of installing to every target.
    #[arg(long)]
    mod_dir: Option<PathBuf>,
}

impl ModDir {
    /// Where the mod goes: `--mod-dir`, in the history too when `history`,
    /// else every target.
    pub(super) fn to(self, history: bool) -> install::Out {
        match self.mod_dir {
            Some(dir) => install::Out::Folder { dir, history },
            None => install::Out::Targets,
        }
    }
}

impl Install {
    /// Whether the seed is handed over to be played: `--hand`, which only
    /// a developer's build takes.
    pub(super) fn hands_over(&self) -> bool {
        #[cfg(feature = "developer")]
        return self.hand;
        #[cfg(not(feature = "developer"))]
        false
    }

    /// Where the seed goes: nowhere with `--no-install`, else as
    /// [`ModDir::to`].
    pub(super) fn to(&self) -> install::Out {
        match self.no_install {
            true => install::Out::Nowhere,
            false => self.out.clone().to(self.history),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_game::known::{field, item, map};
    use zootr_ids::settings::{ChestSize, Setting, Settings, Skip};

    #[test]
    fn start_none_starts_with_nothing_and_no_start_leaves_the_default() {
        let start = |extra: &[&str]| {
            let args = [&["zootr", "shuffle"], extra].concat();
            let Command::Shuffle(s) = Cli::try_parse_from(args).unwrap().command else {
                panic!()
            };
            s.asked
                .new_game
                .settings()
                .get(Setting::StartInventory)
                .cloned()
        };
        assert_eq!(start(&[]), None);
        assert_eq!(start(&["--start", "none"]), Some(serde_json::json!({})));
    }

    /// A release's `zootr`, and what a developer's adds to it.
    #[test]
    fn a_release_takes_the_players_commands() {
        use clap::CommandFactory;
        #[cfg(feature = "developer")]
        let ours = crate::cli::developer::Command::augment_subcommands(clap::Command::new("ours"));
        #[cfg(not(feature = "developer"))]
        let ours = clap::Command::new("ours");
        let whole = Cli::command();
        let mut players: Vec<_> = (whole.get_subcommands().map(clap::Command::get_name))
            .filter(|name| ours.find_subcommand(name).is_none())
            .collect();
        players.sort_unstable();
        assert_eq!(
            players,
            [
                "ap", "audio", "census", "colors", "exits", "extract", "items", "model", "save",
                "shuffle", "spawns", "target"
            ]
        );
        let has_probe = whole.find_subcommand("probe").is_some();
        assert_eq!(has_probe, cfg!(feature = "developer"));
    }

    #[test]
    fn arguments_are_read_before_a_dump_is_open() {
        let words = zootr_ids::starting::word_list();
        let starts = words.iter().map(|word| ["--start", word]);
        let favorites = [["--favorite", "randomizer"], ["--favorite", "vanilla-plus"]];
        for [flag, value] in starts.chain(favorites) {
            let args = ["zootr", "shuffle", flag, value];
            let read = zootr_game::known::unopened(|| Cli::try_parse_from(args).map(|_| ()));
            assert!(read.is_ok(), "{flag} {value}: {read:?}");
        }
    }

    #[test]
    fn shuffle_flags_become_app_settings_and_extras() {
        needs_names!();
        let args = [
            "zootr",
            "shuffle",
            "--preset",
            "kakariko-gate",
            "--start",
            "longshot",
            "--start",
            "bombs=20",
            "--keep-intro",
            "--skip",
            "owl",
            "--skip",
            "all",
            "--default",
            "A=1",
            "--chest-size",
            "small",
            "--spawn",
            &format!("{}/{}", map::BOTTOM_OF_THE_WELL, field::WELL_KAKARIKO_SIDE),
            "--give",
            item::GLASS_TRUTH,
            "--give",
            item::FAIRY_BLESS_MP,
        ];
        let Command::Shuffle(s) = Cli::try_parse_from(args).unwrap().command else {
            panic!()
        };
        assert_eq!(
            s.asked.new_game.settings(),
            Settings::from([
                (Setting::KakarikoGate, true.into()),
                (
                    Setting::StartInventory,
                    serde_json::json!({ "hookshot": 1, "longshot": 1, "bombs": 20 }),
                ),
                (Setting::Skip(Skip::Intro), false.into()),
                (Setting::Skip(Skip::Owl), true.into()),
                (Setting::Skip(Skip::All), true.into()),
                (Setting::ChestSize, ChestSize::Small.into()),
            ])
        );
        assert_eq!(
            s.asked.new_game.resolve().unwrap().defaults.last().unwrap(),
            "A=1"
        );
        assert_eq!(
            s.asked.spawn.as_deref(),
            Some(format!("{}/{}", map::BOTTOM_OF_THE_WELL, field::WELL_KAKARIKO_SIDE).as_str())
        );
        assert_eq!(s.asked.give, [item::GLASS_TRUTH, item::FAIRY_BLESS_MP]);
        let bad = Cli::try_parse_from(["zootr", "shuffle", "--start", "hookshoot"]);
        assert!(bad.is_err());
    }
}
