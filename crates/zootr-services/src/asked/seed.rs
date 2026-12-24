//! `shuffle`'s options that make the seed, and the settings and extras
//! they ask for.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use super::Asked;
use super::parsers::worded;
use zootr_cosmetics::{audio, colors, season};
use zootr_game::game::Release;
use zootr_game::{checks, savefile};
use zootr_ids::settings::Settings;
use zootr_seed::generate::{Drafts, Extras};

/// What a seed is made of, as `shuffle` asks for it.
#[derive(Clone, Debug, Default, clap::Args)]
pub struct SeedArgs {
    /// Same seed, same shuffle. Random when omitted.
    #[arg(long)]
    pub seed: Option<u64>,
    /// Plando: put an item in a chest, by its hash from `census` or a
    /// spoiler. The rest are shuffled around it. With progressive items
    /// on, a line's id (`Rando_Progressive_Hookshot`) or any of its levels
    /// pins the line. Repeatable.
    #[arg(long, value_name = "HASH=ITEM", value_parser = placement)]
    pub place: Vec<(u64, String)>,
    /// Set one placement field by hand for a test, e.g.
    /// `HASH.Gyaml=ACTOR` or
    /// `HASH.Dynamic.Drop__DropActor=ITEM`, or `+=` to raise a
    /// number: `HASH.Translate.1+=0.2` lifts it 0.2. Repeatable.
    #[arg(long, value_name = "HASH.PATH=VALUE", value_parser = field)]
    pub field: Vec<String>,
    /// Shuffle nothing: only `--place` changes chests, and
    /// every other check keeps its own item.
    #[arg(long)]
    pub vanilla: bool,
    /// A mod: a folder of files in romfs layout (or holding a `romfs/`;
    /// `model import` writes one), laid over the seed. Repeat it to stack
    /// mods, the first on top: where two change the same file or line,
    /// the first wins. The seed wins over every mod.
    #[arg(long, value_name = "DIR")]
    pub overlay: Vec<PathBuf>,
    /// A folder of your own songs (WAV, Ogg Vorbis, FLAC, music packs),
    /// which join the music pools beside the game's. Each folder's
    /// `songs.toml` names its songs' pools; `audio songs DIR` lists what
    /// it finds. Repeat it for more folders: a song in two is the first's.
    #[arg(long, value_name = "DIR")]
    pub music_folder: Vec<PathBuf>,
    /// Your Ocarina of Time N64 ROM (.z64, .n64 or .v64), whose
    /// instruments play the N64 sequences in the music folders' packs.
    #[arg(long, value_name = "FILE")]
    pub n64_rom: Option<PathBuf>,
    /// The N64 game's own songs join the music pools, each in the pool of
    /// its role there, rendered with `--n64-rom`.
    #[arg(long)]
    pub n64_music: bool,
    /// Put an N64 song in other pools, as `PATH=POOL[,POOL]`, its path as
    /// `audio songs` lists it (`N64/Kokiri Forest=battle`). Repeatable.
    #[arg(long, value_name = "PATH=POOLS", value_parser = audio::parse_n64_pool)]
    pub n64_pool: Vec<(String, Vec<audio::Pool>)>,
    /// Leave the − menu's Randomizer tab out of the code patch, for a game
    /// whose other mods (a co-op mod) hook the same − menu. A game that
    /// builds the patch in rebuilds when this changes.
    #[arg(long)]
    pub no_randomizer_tab: bool,
    /// Pin a shuffled exit, as `EXIT=TARGET`: the exit leads where the
    /// target does in vanilla. Each is an exit id from `exits` (`from>to`,
    /// plus `@start` where two share their maps) or a dungeon's id for its
    /// front door: `deku-tree=fire-temple` leads the Deku Tree's door into
    /// the Fire Temple. Both must be shuffled. The rest are rolled.
    /// Repeatable.
    #[arg(long, value_name = "EXIT=TARGET")]
    pub door: Vec<String>,
    /// Start a new game here instead of Link's house, as `MAP/SPOT` from
    /// `spawns`, adult on an `_Adult` map. For setting up a test.
    #[arg(long, value_name = "MAP/SPOT")]
    pub spawn: Option<String>,
    /// Build a test course in the Iron Knuckle's arena for measuring
    /// Link's limits: a deck of stone blocks one block over its floor, with
    /// a ladder of rungs whose tops stand FROM to TO metres over the deck
    /// (at most 5: two blocks stacked past 2.5), STEP apart, at most 16.
    /// The arena's fight and its timer go. `spawns` lists the arena's spot.
    #[arg(long, value_name = "FROM:TO:STEP")]
    pub course: Option<String>,
    /// Build the test course with gaps instead of a ladder: each lane a 5 m
    /// run-up, then a gap FROM to TO metres wide, STEP apart, and a block
    /// past it level with the deck. 6 lanes run east, south to north, up to
    /// 7.5 m; wider, 4 lanes run north, west to east, up to 12.5 m. Every
    /// third line holds a 1.5 m step up from the floor instead.
    #[arg(long, value_name = "FROM:TO:STEP")]
    pub gaps: Option<String>,
    /// Stand each gap's landing this many metres over the deck: up to 5,
    /// or under it, down to 1.25 (`--rise -1.0`).
    #[arg(
        long,
        value_name = "METRES",
        allow_hyphen_values = true,
        requires = "gaps"
    )]
    pub rise: Option<String>,
    /// Hand a new game this pouch item, by actor from `items`. Chests keep
    /// theirs. A line's id (`Rando_Progressive_Hookshot`) hands its next
    /// level each time it repeats. Repeatable.
    #[arg(long, value_name = "ITEM")]
    pub give: Vec<String>,
    /// Move a quest on in a new game's opening, as `CHALLENGE=STEP` like
    /// `SageOfSpirit=Step02`. Run in order. Repeatable.
    #[arg(long, value_name = "CHALLENGE=STEP")]
    pub progress: Vec<String>,
    /// Make the seed for this build of the game, reading that package of
    /// the dump: for a dump that holds both. Without it, the dump's own:
    /// the 1.1.1 update if it has one, else the base. 1.0.0 is
    /// experimental and not verified in game.
    #[arg(long, value_name = "BUILD", value_parser = worded::<Release>())]
    pub release: Option<Release>,
    /// Paint a palette (`colors list` names them) as `ID=#rrggbb`, or
    /// `ID=random` for a color drawn from the seed. `ID=#rrggbb,#rrggbb`
    /// gives each slot its own. Repeatable.
    #[arg(long, value_name = "ID=COLOR", value_parser = colors::parse_arg)]
    pub color: Vec<(String, colors::Pick)>,
    /// A set of colors, as JSON: palette id to `"random"` or
    /// `{"hex": "#rrggbb"}`, as the app keeps one. `--color` wins over it.
    #[arg(long, value_name = "FILE")]
    pub colors: Option<PathBuf>,
    /// Shuffle a pool of music (`audio list` shows them) as
    /// `POOL=shuffle`, `POOL=random` or `POOL=vanilla`. Repeatable.
    #[arg(long, value_name = "POOL=MODE", value_parser = audio::parse_pool)]
    pub audio: Vec<(audio::Pool, audio::PoolMode)>,
    /// Give one track another's song as `SLOT=SONG`, both track ids, or
    /// keep it as `SLOT=vanilla` whatever its pool does. Repeatable.
    #[arg(long, value_name = "SLOT=SONG", value_parser = audio::parse_track)]
    pub track: Vec<(String, String)>,
    /// A set of music choices, as JSON, as the app keeps one: `{"pools":
    /// {"area": "shuffle"}, "tracks": {"market": "vanilla"}}`. `--audio`
    /// and `--track` win over it.
    #[arg(long, value_name = "FILE")]
    pub audio_set: Option<PathBuf>,
    /// Put the world in a season: `winter` lays snow on the ground and the
    /// trees, and it falls outdoors. `autumn` turns the leaves and the grass
    /// orange and brown. `random` draws one from the seed.
    #[arg(long, value_name = "SEASON", default_value = "vanilla", value_parser = worded::<season::Pick>())]
    pub season: season::Pick,
    /// Winter's snow as a storm, with a gray sky and thick fog. It hides the
    /// far view and a sky color. Needs `--season winter`.
    #[arg(long)]
    pub snowstorm: bool,
    /// Hang Christmas lights in the towns, whatever the season.
    #[arg(long)]
    pub christmas_lights: bool,
    #[command(flatten)]
    pub new_game: Asked,
}

fn field(arg: &str) -> Result<String> {
    checks::parse_field(arg)?;
    Ok(arg.to_owned())
}

fn placement(arg: &str) -> Result<(u64, String)> {
    let (hash, item) = savefile::split(arg)?;
    Ok((hash.parse()?, item.to_owned()))
}

/// What the JSON `file` holds.
fn read<T: serde::de::DeserializeOwned>(file: &Path) -> Result<T> {
    let text = std::fs::read(file).with_context(|| format!("reading {}", file.display()))?;
    serde_json::from_slice(&text).with_context(|| format!("reading {}", file.display()))
}

impl SeedArgs {
    pub fn settings(&self) -> Settings {
        self.new_game.settings()
    }

    /// The music asked for, not dealt yet: the file's, then each `--audio`
    /// and `--track`.
    pub fn audio_draft(&self) -> Result<audio::Draft> {
        let mut draft = match &self.audio_set {
            None => audio::Draft::default(),
            Some(file) => read(file)?,
        };
        draft.pools.extend(self.audio.iter().copied());
        draft.tracks.extend(self.track.iter().cloned());
        draft.n64 |= self.n64_music;
        draft.n64_pools.extend(self.n64_pool.iter().cloned());
        Ok(draft)
    }

    /// The colors asked for, Random not drawn yet: the file's, then each
    /// `--color`.
    pub fn color_draft(&self) -> Result<colors::Draft> {
        let mut draft = match &self.colors {
            None => colors::Draft::new(),
            Some(file) => read(file)?,
        };
        draft.extend(self.color.iter().cloned());
        Ok(draft)
    }

    pub fn extras(&self) -> Extras {
        Extras {
            defaults: self.new_game.edits.clone(),
            place: self.place.iter().cloned().collect(),
            spawn: self.spawn.clone(),
            course: self.course.clone(),
            gaps: self.gaps.clone(),
            rise: self.rise.clone(),
            give: zootr_ids::progressive::leveled(&self.give),
            progress: self.progress.clone(),
            fields: self.field.clone(),
            doors: self.door.clone(),
            release: self.release,
            vanilla: self.vanilla,
            overlays: self.overlay.clone(),
            music_folders: self.music_folder.clone(),
            n64_rom: self.n64_rom.clone(),
            no_randomizer_tab: self.no_randomizer_tab,
            ..Default::default()
        }
    }

    /// The season, a storm with it.
    pub fn season(&self) -> Result<season::Pick> {
        self.season.stormy(self.snowstorm)
    }

    /// The colors, music, season and lights asked for, Random not drawn yet.
    pub fn drafts(&self) -> Result<Drafts> {
        Ok(Drafts {
            colors: self.color_draft()?,
            audio: self.audio_draft()?,
            season: self.season()?,
            christmas_lights: self.christmas_lights,
        })
    }

    /// The extras for the seed numbered `seed`, painted and scored as the
    /// colors and music ask.
    pub fn styled(&self, seed: u64) -> Result<Extras> {
        self.extras().styled(self.drafts()?, seed)
    }
}
