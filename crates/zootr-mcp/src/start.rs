//! Start files: what a lead writes before a run, `NAME.toml` in the
//! starts folder, read into one [`Start`].

use std::path::Path;

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use zootr_game::warp::Side;
use zootr_game::world::Era;
use zootr_ids::settings::Settings;
use zootr_ids::starting::{Given, given};
use zootr_seed::generate::Extras;
use zootr_services::asked::{self, Asked, SeedArgs};
use zootr_services::config::TestSetup;

/// The seed every start gets unless its `[seed]` says `defaults = false`:
/// the Randomizer favorite, every cutscene skipped, the forest and the
/// Kakariko gate open, and a child's kit.
const STANDARD: &str = r#"
favorite = "randomizer"
setting = ["skip-cutscenes=true", "open-forest=open"]
preset = ["open-forest-adult", "kakariko-gate"]
start = ["kokiri-sword", "deku-shield", "slingshot", "bomb-bag", "fairy-ocarina", "boomerang"]
"#;

/// Why a `[seed]` can't name a file.
const A_FILE: &str = "names a file, and a start travels alone to another machine";

/// `shuffle`'s options a `[seed]` can't take, and why.
const NOT_SEED: [(&str, &str); 14] = [
    ("spawn", "goes in [setup]"),
    ("give", "goes in [setup]"),
    ("progress", "goes in [setup]"),
    ("name", "is the start's own: its file's name"),
    ("note", "is the start's own: its note"),
    ("mod-dir", "is the server's to decide"),
    ("history", "is the server's to decide"),
    ("no-install", "is the server's to decide"),
    ("again", "is the server's to decide"),
    ("overlay", A_FILE),
    ("colors", A_FILE),
    ("audio-set", A_FILE),
    ("skip", "is gone: setting = \"skip-cutscenes=true\""),
    ("keep-intro", "is gone: setting = \"skip-cutscenes=false\""),
];

/// The dev switches a setup holds on when it names none.
const SWITCHES: [&str; 1] = ["health"];

/// A run's minutes when its start doesn't say.
const BOX: u32 = 60;

/// A prepared start: what the run is for, its seed, its save, where Link
/// stands, the questions it asks and its minutes.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Start {
    /// The file's name, without `.toml`. It names the seed.
    #[serde(skip)]
    pub name: String,
    /// The build the start is written for: one plain word. Main when left
    /// out.
    pub build: Option<String>,
    /// The game the run waits for, by its name in the turn queue: one
    /// plain word. `serve --on`'s when left out, else any free one.
    pub on: Option<String>,
    /// What the run is for. It becomes the seed's note.
    #[serde(default)]
    pub note: String,
    /// `shuffle`'s options by their long names, over the standard seed.
    #[serde(default)]
    pub seed: toml::Table,
    /// A kept save's name. A new file without one.
    pub save: Option<String>,
    #[serde(default)]
    pub setup: Setup,
    #[serde(default, rename = "question")]
    pub questions: Vec<Question>,
    /// The run's minutes.
    #[serde(default = "minutes", rename = "box")]
    pub minutes: u32,
}

/// Refuse a setup's `side` with no `near`: it's a side of nothing.
pub(crate) fn beside(near: Option<&str>, side: Option<Side>) -> Result<()> {
    ensure!(
        near.is_some() || side.is_none(),
        "side is which side of near to land on, and there's no near"
    );
    Ok(())
}

fn minutes() -> u32 {
    BOX
}

/// Where Link starts and what he holds: the app's test setup, his age and
/// the dev switches.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Setup {
    /// `MAP/SPOT`.
    pub spawn: Option<String>,
    /// Items, each by a start's word, an item's name or a progressive
    /// line's.
    pub give: Vec<String>,
    /// `NAME=VALUE` values.
    pub defaults: Vec<String>,
    /// `CHALLENGE=STEP` quest steps, in order.
    pub progress: Vec<String>,
    /// A placed actor of the spawn's map to warp beside.
    pub near: Option<String>,
    pub side: Option<Side>,
    pub hour: Option<u32>,
    pub age: Option<Era>,
    /// The dev switches held on, by name. Health when left out.
    pub switches: Option<Vec<String>>,
}

/// One question a run answers, in order.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Question {
    pub ask: String,
    /// Its minutes, from the answer before it.
    pub minutes: u32,
    /// Goal lines read beside a yes: `NAME=VALUE` (or `>`, `<`, `>=`,
    /// `<=`), or a goal such as `3 of medallions`.
    #[serde(default)]
    pub yes: Vec<String>,
    /// The guide's lines the lead quoted, with their file and lines.
    #[serde(default)]
    pub guide: String,
}

impl Start {
    /// The start `dir/NAME.toml`.
    pub fn read(dir: &Path, name: &str) -> Result<Start> {
        ensure!(
            zootr_services::kept::plain(name),
            "a start's name is one plain word, not {name:?}"
        );
        let path = dir.join(format!("{name}.toml"));
        let read = || -> Result<Start> {
            let start = Self::parse(&std::fs::read_to_string(&path)?)?;
            Ok(Start {
                name: name.into(),
                ..start
            })
        };
        read().with_context(|| format!("reading {}", path.display()))
    }

    pub(crate) fn parse(text: &str) -> Result<Start> {
        let start: Start = toml::from_str(text)?;
        for (what, word) in [("build", &start.build), ("game", &start.on)] {
            if let Some(word) = word {
                ensure!(
                    zootr_services::kept::plain(word),
                    "a {what} is one plain word, not {word:?}"
                );
            }
        }
        ensure!(
            !start.note.trim().is_empty(),
            "a start says what the run is for in its note"
        );
        ensure!(
            !start.questions.is_empty(),
            "a start asks at least one [[question]]"
        );
        beside(start.setup.near.as_deref(), start.setup.side)?;
        ensure!(start.minutes > 0, "a start's box is at least a minute");
        for question in &start.questions {
            ensure!(
                !question.ask.trim().is_empty(),
                "a [[question]] asks nothing"
            );
            ensure!(
                question.minutes > 0,
                "question {:?} takes at least a minute",
                question.ask
            );
        }
        Ok(start)
    }

    /// The seed's options: `[seed]`'s over the standard seed's, or alone
    /// with `defaults = false`. Each one that can't be read is one line
    /// of the error.
    pub fn options(&self) -> Result<SeedArgs, Vec<String>> {
        let mut seed = self.seed.clone();
        let mut options = match seed.remove("defaults") {
            None | Some(toml::Value::Boolean(true)) => STANDARD.parse().expect("a TOML table"),
            Some(toml::Value::Boolean(false)) => toml::Table::new(),
            Some(v) => return Err(vec![format!("[seed] defaults is true or false, not {v}")]),
        };
        let mut bad = Vec::new();
        seed.retain(|key, _| match taken(key) {
            Ok(()) => true,
            Err(why) => {
                bad.push(why);
                false
            }
        });
        join(&mut options, seed);
        let (options, unread) = flags(&options);
        bad.extend(unread);
        let read = asked::read_options::<SeedArgs>(&options).and_then(|args| {
            match args.styled(args.seed.unwrap_or_default()) {
                Ok(_) => Ok(args),
                Err(e) => Err(vec![format!("[seed] {e:#}")]),
            }
        });
        match (read, bad.is_empty()) {
            (Ok(args), true) => Ok(args),
            (Ok(_), false) => Err(bad),
            (Err(more), _) => Err([bad, more].concat()),
        }
    }

    /// The new game the seed's options ask for.
    pub fn asked(&self) -> Result<Asked, Vec<String>> {
        self.options().map(|args| args.new_game)
    }

    /// The seed's settings and extras from its options `args`, and on a
    /// new file the setup's new-game parts, as `--spawn`, `--give`,
    /// `--progress` and `--default` carry them. The colors and music are
    /// asked, not drawn: [`numbered`] draws them.
    pub fn seed_of(&self, args: &SeedArgs) -> Result<(Settings, Extras)> {
        let extras = Extras {
            drafts: args.drafts()?,
            ..args.extras()
        };
        let rides = match self.save {
            Some(_) => Extras::default(),
            None => self.setup.test().extras(),
        };
        let extras = Extras {
            defaults: [extras.defaults.clone(), rides.defaults].concat(),
            spawn: rides.spawn,
            give: zootr_ids::starting::seed_gives(&rides.give)?,
            progress: rides.progress,
            ..extras
        };
        Ok((args.settings(), extras))
    }

    /// What's applied once Link is in play: all of the setup on a kept
    /// save, else what a new game's seed can't carry. That includes the
    /// Scarecrow's Song's melody and take, which no GameData default holds:
    /// the song is given again in play, and a give in play records both.
    pub fn live(&self) -> TestSetup {
        let test = self.setup.test();
        let song = zootr_game::known::item::MELODY_SCARECROW_SONG;
        let is_song = |word: &String| match given(word) {
            Given::Pouch(actor) => actor == song,
            Given::Actor(actor) => *song == *actor,
            _ => false,
        };
        match self.save {
            Some(_) => test,
            None => TestSetup {
                give: test.give.iter().filter(|w| is_song(w)).cloned().collect(),
                near: test.near,
                side: test.side,
                hour: test.hour,
                ..Default::default()
            },
        }
    }
}

/// The number a seed is built with, `seed` or else the clock's, and
/// `extras` with their random colors and music drawn from it, as
/// `shuffle` draws them.
pub fn numbered(seed: Option<u64>, extras: &Extras) -> Result<(u64, Extras)> {
    let number = seed.unwrap_or_else(zootr_game::rng::time_seed);
    let drawn = extras.clone().styled(extras.drafts.clone(), number)?;
    Ok((number, drawn))
}

impl Setup {
    /// The app's test setup this holds.
    pub fn test(&self) -> TestSetup {
        TestSetup {
            spawn: self.spawn.clone(),
            give: self.give.clone(),
            defaults: self.defaults.clone(),
            progress: self.progress.clone(),
            near: self.near.clone(),
            side: self.side,
            hour: self.hour,
            ..Default::default()
        }
    }

    /// The dev switches held on, by name.
    pub fn switches(&self) -> Vec<String> {
        let held = self.switches.clone();
        held.unwrap_or_else(|| SWITCHES.map(str::to_owned).to_vec())
    }
}

/// Whether `[seed]` takes the option `key`, and why not.
fn taken(key: &str) -> Result<(), String> {
    if let Some((_, why)) = NOT_SEED.iter().find(|(name, _)| *name == key) {
        return Err(format!("[seed] {key} {why}"));
    }
    let takes = std::iter::once("defaults".to_owned()).chain(
        (asked::option_names::<SeedArgs>().into_iter())
            .filter(|name| NOT_SEED.iter().all(|(out, _)| out != name)),
    );
    let takes: Vec<String> = takes.collect();
    match takes.iter().any(|name| name == key) {
        true => Ok(()),
        false => Err(format!(
            "no option is called {key}: [seed] takes {}",
            takes.join(", ")
        )),
    }
}

/// `over` laid on `base`: an option that takes a list joins its own, a
/// single value as a list of one, and anything else replaces it.
fn join(base: &mut toml::Table, over: toml::Table) {
    let lists = asked::list_names::<SeedArgs>();
    for (key, value) in over {
        let value = match value {
            toml::Value::Array(_) => value,
            one if lists.contains(&key) => toml::Value::Array(vec![one]),
            one => one,
        };
        match (base.get_mut(&key), value) {
            (Some(toml::Value::Array(list)), toml::Value::Array(more)) => list.extend(more),
            (_, value) => {
                base.insert(key, value);
            }
        }
    }
}

/// Each option as a flag's long name and a value, a list's once per
/// value, and the ones that aren't a word, a number or a list of them.
fn flags(options: &toml::Table) -> (Vec<(String, String)>, Vec<String>) {
    let (mut out, mut bad) = (Vec::new(), Vec::new());
    for (key, value) in options {
        let values = match value {
            toml::Value::Array(list) => list.iter().collect(),
            one => vec![one],
        };
        for value in values {
            match value {
                toml::Value::String(text) => out.push((key.clone(), text.clone())),
                toml::Value::Array(_) | toml::Value::Table(_) => bad.push(format!(
                    "[seed] {key} is a word, a number or a list of them, not {value}"
                )),
                plain => out.push((key.clone(), plain.to_string())),
            }
        }
    }
    (out, bad)
}

#[cfg(test)]
mod tests {
    use clap::Parser;
    use zootr_game::known::item;
    use zootr_ids::vocab::Item;

    use super::*;

    /// The spec's example, its names made up.
    const EXAMPLE: &str = r#"
note = "FakeTemple key 8: does the hammer reach the rusty switch"

[seed]
start = ["megaton-hammer"]

[setup]
age = "adult"
spawn = "FakeTemple/FakeEntrance"
give = ["Item_FakeKey"]

[[question]]
ask = "Does one hammer swing from the ledge press the rusty switch?"
minutes = 20
yes = ["FakeTemple_FakeSwitch=true"]
guide = "fake-temple.md:212-218: (the quoted lines)"
"#;

    /// `shuffle` taking only the seed's flags, as the command line
    /// flattens them.
    #[derive(Parser)]
    struct Shuffle {
        #[command(flatten)]
        asked: SeedArgs,
    }

    fn shuffle(args: &str) -> SeedArgs {
        let args = ["zootr"].into_iter().chain(args.split_whitespace());
        Shuffle::try_parse_from(args).unwrap().asked
    }

    fn line(args: &str) -> Asked {
        shuffle(args).new_game
    }

    const STANDARD_LINE: &str = "--favorite randomizer \
        --setting skip-cutscenes=true --setting open-forest=open --preset open-forest-adult --preset kakariko-gate \
        --start kokiri-sword --start deku-shield --start slingshot \
        --start bomb-bag --start fairy-ocarina --start boomerang";

    #[test]
    fn a_start_names_its_build_or_leaves_it_out() {
        let with = |line: &str| Start::parse(&format!("{line}\n{EXAMPLE}")).unwrap().build;
        assert_eq!(with(""), None);
        assert_eq!(with("build = \"main\""), Some("main".into()));
        assert_eq!(with("build = \"fake-branch\""), Some("fake-branch".into()));
    }

    #[test]
    fn a_build_that_is_not_one_plain_word_is_refused() {
        let said = refused(&format!("build = \"fake branch/1\"\n{EXAMPLE}"));
        assert!(
            said.contains("a build is one plain word, not \"fake branch/1\""),
            "{said}"
        );
    }

    #[test]
    fn a_start_names_its_game_or_leaves_it_out() {
        let with = |line: &str| Start::parse(&format!("{line}\n{EXAMPLE}")).unwrap().on;
        assert_eq!(with(""), None);
        assert_eq!(with("on = \"FakeGame-2\""), Some("FakeGame-2".into()));
    }

    #[test]
    fn a_game_that_is_not_one_plain_word_is_refused() {
        let said = refused(&format!("on = \"fake/game\"\n{EXAMPLE}"));
        assert!(
            said.contains("a game is one plain word, not \"fake/game\""),
            "{said}"
        );
    }

    fn refused(text: &str) -> String {
        format!("{:#}", Start::parse(text).unwrap_err())
    }

    #[test]
    fn the_example_reads_with_the_standard_seed_under_its_own() {
        let start = Start::parse(EXAMPLE).unwrap();
        assert!(start.note.starts_with("FakeTemple key 8"));
        assert_eq!(start.save, None);
        assert_eq!(start.setup.age, Some(Era::Adult));
        assert_eq!(start.setup.switches(), ["health"]);
        assert_eq!(start.questions.len(), 1);
        let question = &start.questions[0];
        assert_eq!(question.minutes, 20);
        assert_eq!(question.yes, ["FakeTemple_FakeSwitch=true"]);
        assert!(question.guide.starts_with("fake-temple.md:212-218"));
        assert_eq!(start.minutes, 60);
        let asked = start.asked().unwrap();
        let hammer = line(&format!("{STANDARD_LINE} --start megaton-hammer"));
        assert_eq!(asked.settings(), hammer.settings());
        let (_, extras) = start.seed_of(&start.options().unwrap()).unwrap();
        assert_eq!(extras.spawn.as_deref(), Some("FakeTemple/FakeEntrance"));
        assert_eq!(extras.give, ["Item_FakeKey"]);
        assert_eq!(start.live(), TestSetup::default());
    }

    #[test]
    fn a_new_files_scarecrows_song_is_given_again_in_play() {
        let start =
            |words: &str| Start::parse(&EXAMPLE.replace("[\"Item_FakeKey\"]", words)).unwrap();
        let song = item::MELODY_SCARECROW_SONG.get();
        let both = start(&format!(r#"["hookshot", "{song}"]"#));
        assert_eq!(both.live().give, [song], "only the song, for its melody");
        let word = Item::ScarecrowsSong.word();
        let named = start(&format!(r#"["hookshot", "{word}"]"#));
        assert_eq!(named.live().give, [word], "by its word too");
        assert!(start(r#"["hookshot"]"#).live().give.is_empty());
    }

    #[test]
    fn a_new_files_give_takes_the_words_apply_takes() {
        let give = |words: &str| {
            let text = EXAMPLE.replace("[\"Item_FakeKey\"]", words);
            let start = Start::parse(&text).unwrap();
            start.seed_of(&start.options().unwrap())
        };
        let (_, extras) = give(r#"["zeldas-lullaby", "bombs", "Item_FakeKey"]"#).unwrap();
        let actors = [item::MELODY_ZELDA_LULLABY, item::BOMB].map(|n| n.get());
        assert_eq!(extras.give, [actors[0], actors[1], "Item_FakeKey"]);
        let (_, lines) = give(r#"["progressive-hookshot", "progressive-hookshot"]"#).unwrap();
        assert_eq!(lines.give, [item::HOOKSHOT.get(), item::LONGSHOT.get()]);
        for word in ["rupees", "heart-containers", "none", "arsenal"] {
            let said = give(&format!("[\"{word}\"]")).unwrap_err();
            assert!(format!("{said:#}").starts_with(word), "{said:#}");
        }
    }

    #[test]
    fn a_start_without_a_seed_gets_the_standard_one() {
        let start = Start::parse(&EXAMPLE.replace("[seed]\nstart", "[fake]\nstart"));
        assert!(start.is_err(), "[fake] isn't a part of a start");
        let without = EXAMPLE.replace("[seed]\nstart = [\"megaton-hammer\"]\n", "");
        let asked = Start::parse(&without).unwrap().asked().unwrap();
        assert_eq!(asked.settings(), line(STANDARD_LINE).settings());
        assert!(!asked.settings().is_empty());
    }

    #[test]
    fn defaults_false_drops_the_standard_seed() {
        let vanilla = EXAMPLE.replace("[seed]\n", "[seed]\ndefaults = false\n");
        let asked = Start::parse(&vanilla).unwrap().asked().unwrap();
        assert_eq!(asked.settings(), line("--start megaton-hammer").settings());
    }

    #[test]
    fn a_list_joins_the_standard_ones_and_a_single_value_replaces_its_own() {
        let over = EXAMPLE.replace(
            "[seed]\n",
            "[seed]\nfavorite = \"vanilla-plus\"\npreset = [\"open-waterfall\"]\n",
        );
        let asked = Start::parse(&over).unwrap().asked().unwrap();
        let want = STANDARD_LINE.replace("randomizer", "vanilla-plus");
        let want = line(&format!(
            "{want} --preset open-waterfall --start megaton-hammer"
        ));
        assert_eq!(asked.presets, want.presets);
        assert_eq!(asked.settings(), want.settings());
    }

    #[test]
    fn a_single_value_for_a_list_joins_it() {
        let over = EXAMPLE.replace(
            "[seed]\nstart = [\"megaton-hammer\"]\n",
            "[seed]\nstart = \"bombs=20\"\npreset = \"open-waterfall\"\n",
        );
        let asked = Start::parse(&over).unwrap().asked().unwrap();
        let want = line(&format!(
            "{STANDARD_LINE} --preset open-waterfall --start bombs=20"
        ));
        assert_eq!(asked.presets, want.presets);
        assert_eq!(asked.settings(), want.settings());
    }

    #[test]
    fn a_shuffle_line_and_the_same_seed_read_the_same() {
        let shuffle = line(
            "--favorite vanilla-plus --preset open-forest --start longshot \
            --start bombs=20 --chest-size small \
            --setting chests=false --default FakeFlag=1",
        );
        let text = r#"
note = "the same seed"
[seed]
defaults = false
favorite = "vanilla-plus"
preset = ["open-forest"]
start = ["longshot", "bombs=20"]
chest-size = "small"
setting = ["chests=false"]
default = ["FakeFlag=1"]
[[question]]
ask = "Is it the same?"
minutes = 1
"#;
        let start = Start::parse(text).unwrap();
        let extras = Extras {
            defaults: shuffle.edits.clone(),
            ..Default::default()
        };
        let seed = start.seed_of(&start.options().unwrap()).unwrap();
        assert_eq!(seed, (shuffle.settings(), extras));
    }

    #[test]
    fn none_in_a_starts_start_list_drops_nothing_as_on_the_command_line() {
        let none = EXAMPLE.replace("[\"megaton-hammer\"]", "[\"none\", \"megaton-hammer\"]");
        let asked = Start::parse(&none).unwrap().asked().unwrap();
        let hammer = line(&format!("{STANDARD_LINE} --start megaton-hammer"));
        let with_none = line(&format!(
            "{STANDARD_LINE} --start none --start megaton-hammer"
        ));
        assert_eq!(asked.settings(), with_none.settings());
        assert_eq!(asked.settings(), hammer.settings());
    }

    #[test]
    fn a_kept_save_takes_the_whole_setup_live() {
        let kept = format!("save = \"FakeSave\"\n{EXAMPLE}");
        let start = Start::parse(&kept).unwrap();
        let (_, extras) = start.seed_of(&start.options().unwrap()).unwrap();
        assert_eq!(extras, Extras::default());
        assert_eq!(start.live(), start.setup.test());
        let off = EXAMPLE.replace("age = \"adult\"", "switches = []");
        assert!(Start::parse(&off).unwrap().setup.switches().is_empty());
    }

    #[test]
    fn a_start_is_read_only_from_its_own_folder() {
        let dir = Path::new("fake-starts");
        for name in ["../fake", "/fake", "fake/start", ".fake", "C:fake", ""] {
            let said = format!("{:#}", Start::read(dir, name).unwrap_err());
            assert!(said.contains("one plain word"), "{name}: {said}");
        }
    }

    #[test]
    fn a_start_without_a_note_or_a_question_is_refused() {
        let no_note = EXAMPLE.replace("note = ", "# note = ");
        assert!(refused(&no_note).contains("note"));
        let no_question = &EXAMPLE[..EXAMPLE.find("[[question]]").unwrap()];
        assert!(refused(no_question).contains("[[question]]"));
    }

    #[test]
    fn a_side_of_nothing_and_a_question_that_asks_nothing_are_refused() {
        let side = EXAMPLE.replace("[setup]\n", "[setup]\nside = \"back\"\n");
        assert!(refused(&side).contains("near"));
        let beside = "[setup]\nside = \"back\"\nnear = \"FakeDoor\"\n";
        assert!(Start::parse(&EXAMPLE.replace("[setup]\n", beside)).is_ok());
        let text = format!("{EXAMPLE}\n[[question]]\nask = \" \"\nminutes = 1\n");
        assert!(refused(&text).contains("asks nothing"));
    }

    #[test]
    fn a_box_or_a_question_of_no_minutes_is_refused() {
        assert!(refused(&format!("box = 0\n{EXAMPLE}")).contains("box"));
        let none = EXAMPLE.replace("minutes = 20", "minutes = 0");
        assert!(refused(&none).contains("at least a minute"));
    }

    #[test]
    fn a_key_the_file_doesnt_know_is_refused_with_the_ones_it_does() {
        let typo = EXAMPLE.replace("[setup]\n", "[setup]\nspwan = \"FakeMap/FakeSpot\"\n");
        let said = refused(&typo);
        assert!(said.contains("spwan") && said.contains("`spawn`"), "{said}");
        let top = refused(&format!("boxx = 30\n{EXAMPLE}"));
        assert!(top.contains("boxx") && top.contains("`box`"), "{top}");
        let asked = EXAMPLE.replace("minutes = 20", "minutes = 20\nanswer = \"yes\"");
        let said = refused(&asked);
        assert!(
            said.contains("answer") && said.contains("`guide`"),
            "{said}"
        );
        let seed = EXAMPLE.replace("[seed]\n", "[seed]\npresets = [\"open-forest\"]\n");
        let bad = Start::parse(&seed).unwrap().asked().unwrap_err();
        assert_eq!(bad.len(), 1, "{bad:?}");
        assert!(
            bad[0].contains("presets") && bad[0].contains("preset,"),
            "{bad:?}"
        );
    }

    #[test]
    fn a_seed_takes_every_option_that_makes_it() {
        let options = r##"[seed]
seed = 7
place = ["7=Item_FakeHammer"]
field = ["7.Gyaml=FakeActor"]
door = ["FakeDoor=FakeDungeon"]
release = "1.0.0"
vanilla = true
color = ["kokiri-tunic=#123456"]
audio = ["area=shuffle"]
track = ["market=vanilla"]
"##;
        let text = EXAMPLE.replace("[seed]\n", options);
        let start = Start::parse(&text).unwrap();
        let shuffle = shuffle(&format!(
            "{STANDARD_LINE} --start megaton-hammer --seed 7 \
            --place 7=Item_FakeHammer --field 7.Gyaml=FakeActor \
            --door FakeDoor=FakeDungeon --release 1.0.0 --vanilla \
            --color kokiri-tunic=#123456 --audio area=shuffle \
            --track market=vanilla --spawn FakeTemple/FakeEntrance \
            --give Item_FakeKey"
        ));
        let options = start.options().unwrap();
        let (settings, extras) = start.seed_of(&options).unwrap();
        assert_eq!(settings, shuffle.settings());
        let drawn = numbered(options.seed, &extras).unwrap();
        assert_eq!(drawn, (7, shuffle.styled(7).unwrap()));
    }

    #[test]
    fn random_colors_are_drawn_from_the_number_the_seed_is_built_with() {
        let random = "[seed]\ncolor = [\"kokiri-tunic=random\"]\n";
        let painted = |seed: &str| {
            let text = EXAMPLE.replace("[seed]\n", &format!("{random}{seed}"));
            let start = Start::parse(&text).unwrap();
            let options = start.options().unwrap();
            let (_, extras) = start.seed_of(&options).unwrap();
            numbered(options.seed, &extras).unwrap()
        };
        let line = |n: u64| {
            let line = format!("{STANDARD_LINE} --color kokiri-tunic=random --seed {n}");
            shuffle(&line).styled(n).unwrap().colors
        };
        let (seven, extras) = painted("seed = 7\n");
        assert_eq!((seven, extras.colors), (7, line(7)));
        let (drawn, extras) = painted("");
        assert_eq!(extras.colors, line(drawn), "drawn from {drawn}");
        // Two numbers can draw one color, so only the number tells them apart.
        assert_ne!(drawn, 0, "a number was drawn");
    }

    #[test]
    fn an_option_a_seed_cant_take_says_why() {
        let options = "[seed]\nspawn = \"FakeMap/FakeSpot\"\nname = \"fake\"\n\
            again = 2\noverlay = [\"fake-mod\"]\nfake-option = 1\n";
        let text = EXAMPLE.replace("[seed]\n", options);
        let bad = Start::parse(&text).unwrap().options().unwrap_err();
        assert_eq!(bad.len(), 5, "{bad:#?}");
        let said = |key: &str| bad.iter().find(|b| b.contains(key)).unwrap().clone();
        assert!(said("spawn").contains("[setup]"));
        assert!(said("name").contains("start's own"));
        assert!(said("again").contains("server's"));
        assert!(said("overlay").contains("travels alone"));
        let takes = said("fake-option");
        assert!(takes.contains("takes defaults, seed, place"), "{takes}");
        assert!(!takes.contains("spawn"), "{takes}");
    }
}
