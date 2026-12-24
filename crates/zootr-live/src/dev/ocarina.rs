//! `dev ocarina`: take the ocarina out, play a song's notes, and say from
//! evidence whether the game heard the song.
//!
//! The notes are the hook's table (`zootr_hook::ui::songs`, the one-tap
//! songs'), which the game's own songbook data matches (the test below).
//! The Scarecrow's Song has none there: its notes are the melody the save
//! recorded, GameData's [`SCARECROW_MELODY`], read when it's played.
//! The remake's buttons by pitch: L, R, A, Y, X (`research/songbook.md`).
//!
//! Live (other machine, 2026-12-02): d-pad Left on a plain screen takes the
//! ocarina out, turning [`SCREEN`] from `None` to
//! `Ocarina`. Notes held 0.1 s with 0.1 s between go in. A song in the
//! songbook closes the prompt by itself once its scene ends, 10.5 to 11 s
//! after the last note on a slot (2026-12-05): the screen goes back to
//! `None`. One that sets something off keeps it up through the scene
//! (Storms on the Kokiri Forest hole's cover, 14 s and more), so a flag it
//! set counts too. One the songbook lacks leaves the prompt open, and B
//! puts the ocarina away.

use std::fmt;
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{hex, murmur3};
use serde::{Deserialize, Serialize};
use zootr_hook::ui::Buttons;
use zootr_hook::ui::songs::{self, Note, Notes};

use super::evidence::{self, Watch};
use super::{Dev, poll};
use crate::live::{self, Memory};
use crate::nav::trace::{self, Step};
use crate::play::Input;
use zootr_game::gamedata::GameData;
use zootr_game::known::{ItemName, item};
use zootr_game::saved::{SCARECROW_MELODY, SCREEN};
use zootr_game::savefile::Change;

/// [`SCREEN`]'s value while the ocarina takes notes.
const OCARINA: &str = "Ocarina";
/// How long each note is held, and the rest after it, in s.
const HOLD: f32 = 0.1;
const GAP: f32 = 0.1;
/// How long the ocarina gets to come out or go away.
const OUT: Duration = Duration::from_secs(3);
/// How long the game gets to close the prompt after a song Link holds.
/// Measured on a slot (2026-12-05): the heard song's scene ended 10.5 to
/// 11 s after the last note, so 10 s cut it short.
const HEARD_HELD: Duration = Duration::from_secs(20);
/// How long a song Link doesn't hold gets before B puts the ocarina away.
/// Measured on a slot (2026-12-05): its prompt never closed by itself, and
/// was still up 25 s after the last note.
const HEARD_UNHELD: Duration = Duration::from_secs(10);
/// How long the scene a heard song set off gets to end.
const SCENE: Duration = Duration::from_secs(30);
const TICK: Duration = Duration::from_millis(100);
/// How long a [`play`] takes at most: the ocarina out, the notes, the
/// longer wait, the ocarina away and the scene a heard song set off.
pub const BUDGET: Duration = OUT
    .saturating_add(Duration::from_secs(2))
    .saturating_add(HEARD_HELD)
    .saturating_add(OUT)
    .saturating_add(SCENE);

/// The melody a given Scarecrow's Song comes with, so Pierre answers it
/// without a visit to Bonooru ([`songs::GIVEN_MELODY`]), as [`live::set`]
/// writes a number array.
pub(super) fn tune() -> String {
    songs::GIVEN_MELODY.map(|p| p.to_string()).join(",")
}

/// [`songs::GIVEN_TAKE`], the take the "You played" card replays, as the
/// hex [`live::set`] writes a Binary from.
pub(super) fn take() -> String {
    let bytes: Vec<u8> = (songs::GIVEN_TAKE.iter())
        .flat_map(|w| w.to_le_bytes())
        .collect();
    hex(&bytes)
}

/// How long the game gets to close the prompt after the last note.
const fn heard(in_songbook: bool) -> Duration {
    match in_songbook {
        true => HEARD_HELD,
        false => HEARD_UNHELD,
    }
}

zootr_game::worded! {
    /// A song, as `--start` names it, in the songbook's order.
    #[derive(
        Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema,
    )]
    #[serde(rename_all = "kebab-case")]
    #[schemars(
        description = "One of the thirteen songs, in the songbook's order. The Scarecrow's Song plays the melody the save recorded."
    )]
    pub enum Song {
        ZeldasLullaby = "zeldas-lullaby";
        EponasSong = "eponas-song";
        SariasSong = "sarias-song";
        SunsSong = "suns-song";
        SongOfTime = "song-of-time";
        SongOfStorms = "song-of-storms";
        MinuetOfForest = "minuet-of-forest";
        BoleroOfFire = "bolero-of-fire";
        SerenadeOfWater = "serenade-of-water";
        RequiemOfSpirit = "requiem-of-spirit";
        NocturneOfShadow = "nocturne-of-shadow";
        PreludeOfLight = "prelude-of-light";
        // Its notes are the melody the save recorded ([`recorded`]).
        ScarecrowsSong = "scarecrows-song";
    }
}

/// Each note's harness button, by the button the hook presses for it.
const BUTTONS: [(Buttons, &str); 5] = [
    (Buttons::L, "L"),
    (Buttons::R, "R"),
    (Buttons::A, "A"),
    (Buttons::Y, "Y"),
    (Buttons::X, "X"),
];

/// The harness button that plays `note`.
fn button(note: Note) -> &'static str {
    let at = BUTTONS.iter().find(|(b, _)| *b == note.button());
    at.map(|(_, name)| *name).expect("every note has a button")
}

impl Song {
    /// The song as the hook's table has it.
    fn hook(self) -> songs::Song {
        songs::Song::from_index(self as usize).expect("every song is in the songbook")
    }

    /// Its notes, low D to high D: `None` for the Scarecrow's Song, whose
    /// notes are the save's ([`recorded`]).
    pub fn notes(self) -> Option<Vec<Note>> {
        self.hook().notes().map(listed)
    }

    /// The item that puts it in the songbook.
    pub fn item(self) -> &'static ItemName {
        match self {
            Song::ZeldasLullaby => item::MELODY_ZELDA_LULLABY,
            Song::EponasSong => item::MELODY_EPONA_SONG,
            Song::SariasSong => item::MELODY_SARIA_SONG,
            Song::SunsSong => item::MELODY_SUN_SONG,
            Song::SongOfTime => item::MELODY_TIME_SONG,
            Song::SongOfStorms => item::MELODY_STORM_SONG,
            Song::MinuetOfForest => item::MELODY_FOREST_MINUET,
            Song::BoleroOfFire => item::MELODY_FIRE_BOLERO,
            Song::SerenadeOfWater => item::MELODY_WATER_SERENADE,
            Song::RequiemOfSpirit => item::MELODY_SPIRIT_REQUIEM,
            Song::NocturneOfShadow => item::MELODY_SHADOW_NOCTURNE,
            Song::PreludeOfLight => item::MELODY_LIGHT_PRELUDE,
            Song::ScarecrowsSong => item::MELODY_SCARECROW_SONG,
        }
    }
}

/// `notes` as a list, low D to high D.
fn listed(notes: Notes) -> Vec<Note> {
    (0..songs::MAX_NOTES).map_while(|i| notes.get(i)).collect()
}

/// `notes` as the buttons that play them.
pub fn buttons(notes: &[Note]) -> Vec<&'static str> {
    notes.iter().map(|&n| button(n)).collect()
}

/// The control steps that play `notes`, the ocarina already out.
fn steps(notes: &[Note]) -> Vec<Step> {
    (buttons(notes).into_iter())
        .flat_map(|b| [Step::Hold(b.into(), HOLD), Step::Wait(GAP)])
        .collect()
}

/// The melody the save recorded, from its value as [`live::read`] gives
/// it (`[4, 7, 0, ...]`): empty when none is.
fn melody(read: &str) -> Result<Vec<Note>> {
    let inner = read.trim().trim_start_matches('[').trim_end_matches(']');
    let pitches = (inner.split(','))
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| {
            p.parse()
                .with_context(|| format!("the melody reads {read}"))
        })
        .collect::<Result<Vec<u32>>>()?;
    let notes = Notes::from_pitches(&pitches);
    Ok(listed(notes.with_context(|| {
        format!("the melody reads {read}, not notes")
    })?))
}

/// The Scarecrow's Song's notes: the melody this save recorded, refused
/// when it recorded none.
pub fn recorded<M: Memory>(dev: &Dev<M>, gd: &GameData) -> Result<Vec<Note>> {
    let notes = melody(&live::read(
        dev.game(),
        gd,
        dev.global(),
        SCARECROW_MELODY.id(),
    )?)?;
    ensure!(
        !notes.is_empty(),
        "the Scarecrow's Song has no melody on this save: Bonooru at Lake Hylia records one, \
         or a give of the song comes with L R L R L R L R"
    );
    Ok(notes)
}

/// What playing a song did.
#[derive(Debug, Serialize)]
pub struct Played {
    pub song: Song,
    pub notes: Vec<&'static str>,
    pub in_songbook: bool,
    /// The prompt closed by itself after the last note: the game heard it.
    pub registered: bool,
    /// The map Link stands in after, when the song took him elsewhere.
    pub map: Option<String>,
    pub flags: Vec<String>,
    pub changed: Vec<String>,
}

impl fmt::Display for Played {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let word = self.song.word();
        let heard = match (self.registered, self.in_songbook) {
            (true, _) => "registered",
            (false, true) => "not registered",
            (false, false) => "not registered (not in songbook)",
        };
        write!(f, "{word} ({}): {heard}", self.notes.join(" "))?;
        if let Some(map) = &self.map {
            write!(f, "\nnow in {map}")?;
        }
        for line in &self.flags {
            write!(f, "\nflag {line}")?;
        }
        for line in &self.changed {
            write!(f, "\nchanged {line}")?;
        }
        Ok(())
    }
}

/// Whether the ocarina is out, taking notes.
fn out<M: Memory>(dev: &Dev<M>) -> Result<bool> {
    Ok(dev.read(SCREEN)? == murmur3(OCARINA))
}

/// Wait up to `within` for the ocarina to be `want` (out or away).
fn until<M: Memory>(dev: &Dev<M>, want: bool, within: Duration) -> Result<bool> {
    poll(within, TICK, || Ok(out(dev)? == want))
}

/// Whether the game heard the notes just played, and the changes seen while
/// it decided: `away` waits for the ocarina to go, `put_away` presses B.
/// B closes the prompt after a song that wasn't heard, so one still up
/// after it is a scene the song started: the Song of Time at the Door of
/// Time showed the three stones past the wait, with no flag set yet
/// (2026-12-22).
fn listen(
    in_songbook: bool,
    mut away: impl FnMut(Duration) -> Result<bool>,
    mut changes: impl FnMut() -> Result<Vec<Change>>,
    mut put_away: impl FnMut() -> Result<()>,
) -> Result<(bool, Vec<Change>)> {
    if away(heard(in_songbook))? {
        return Ok((true, vec![]));
    }
    // A song that sets something off (a hole's cover going) keeps the
    // prompt up through its scene: a flag it set says it was heard.
    let changes = changes()?;
    let mut registered = changes.iter().any(|c| c.turned_on() == Some(true));
    if !registered {
        put_away()?;
        registered = !away(OUT)? && in_songbook;
    }
    if registered {
        away(SCENE)?;
    }
    Ok((registered, changes))
}

/// Take the ocarina out, play `song`, and say whether the game heard it.
/// One it didn't hear is put away with B.
pub fn play<M: Memory, I: Input>(
    dev: &Dev<M>,
    gd: &GameData,
    input: &mut I,
    song: Song,
) -> Result<Played> {
    let key = zootr_game::gamedata::held_key(gd)?(song.item());
    let in_songbook = dev.holds(gd, key)?;
    let notes = match song.notes() {
        Some(notes) => notes,
        None => recorded(dev, gd)?,
    };
    let map = dev.map()?;
    if !out(dev)? {
        input.press("Left")?;
        if !until(dev, true, OUT)? {
            let screen = gd.name(dev.read(SCREEN)?);
            bail!(
                "the ocarina didn't come out (the screen reads {screen}): Link needs one, and a plain screen"
            )
        }
    }
    let heard = Watch::start(dev, gd).and_then(|mut watch| {
        trace::trace(dev, input, &steps(&notes), 0.0, None)?;
        let (registered, changes) = listen(
            in_songbook,
            |within| until(dev, false, within),
            || watch.changes(),
            || input.press("B"),
        )?;
        Ok((registered, changes, watch))
    });
    // Never left out in Link's hands by an error, which stays the one said.
    let (registered, mut changes, mut watch) = heard.inspect_err(|_| drop(input.press("B")))?;
    changes.extend(watch.changes()?);
    let (flags, changed) = evidence::split(&changes);
    let now = dev.map()?;
    Ok(Played {
        song,
        notes: buttons(&notes),
        in_songbook,
        registered,
        map: (now != map).then(|| now.to_string()),
        flags,
        changed,
    })
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use ounce_formats::Byml;
    use ounce_formats::murmur3;

    use super::*;
    use crate::dev::tests::playing;
    use std::path::Path;

    #[test]
    fn the_given_take_is_written_whole_as_hex() {
        let take = take();
        assert_eq!(take.len(), songs::GIVEN_TAKE.len() * 8);
        assert!(take.starts_with("03808002"), "{take}");
    }

    #[test]
    fn the_scarecrow_tune_is_l_r_four_times() {
        let pitches: Vec<u32> = (tune().split(',')).map(|p| p.parse().unwrap()).collect();
        let notes = songs::Notes::from_pitches(&pitches).unwrap();
        let buttons: Vec<_> = (0..songs::MAX_NOTES)
            .map_while(|i| notes.get(i))
            .map(button)
            .collect();
        assert_eq!(buttons, ["L", "R"].repeat(4));
    }

    /// A song's notes as the buttons that play them.
    fn keys(song: Song) -> Vec<&'static str> {
        buttons(&song.notes().unwrap())
    }

    /// A run in Zora's Fountain found no Scarecrow's Song on the ocarina
    /// tool. Its notes are the save's, and its place in the songbook is the
    /// hook's.
    #[test]
    fn the_scarecrows_song_plays_the_melody_the_save_recorded() {
        assert_eq!(Song::ScarecrowsSong.notes(), None);
        assert_eq!(Song::ScarecrowsSong.hook(), songs::Song::Scarecrow);
        assert_eq!(Song::ScarecrowsSong.item(), item::MELODY_SCARECROW_SONG);
        let given = format!("[{}]", tune().replace(',', ", "));
        let notes = melody(&given).unwrap();
        assert_eq!(buttons(&notes), ["L", "R"].repeat(4));
        let short = melody("[16, 13, 11, 0, 0, 0, 0, 0]").unwrap();
        assert_eq!(buttons(&short), ["X", "Y", "A"]);
        assert!(melody("[0, 0, 0, 0, 0, 0, 0, 0]").unwrap().is_empty());
        assert!(melody("[5, 0]").is_err(), "a pitch no note plays");
    }

    #[test]
    fn a_song_reads_as_the_command_line_writes_it() {
        zootr_game::world::same_words::<Song>();
    }

    #[test]
    fn songs_play_the_notes_live_play_confirmed() {
        // Live: Epona's Song and Zelda's Lullaby by hand, Storms by `dev
        // trace` (2026-12-02).
        assert_eq!(keys(Song::EponasSong), ["X", "Y", "A", "X", "Y", "A"]);
        assert_eq!(keys(Song::ZeldasLullaby), ["Y", "X", "A", "Y", "X", "A"]);
        assert_eq!(keys(Song::SongOfStorms), ["L", "R", "X", "L", "R", "X"]);
        assert_eq!(keys(Song::SongOfTime), ["A", "L", "R", "A", "L", "R"]);
        assert_eq!(Song::BoleroOfFire.notes().unwrap().len(), 8);
        let steps: Vec<_> = steps(&Song::SongOfTime.notes().unwrap())
            .iter()
            .map(Step::to_string)
            .collect();
        assert_eq!(steps[..4], ["A~0.1", "wait~0.1", "L~0.1", "wait~0.1"]);
    }

    #[test]
    fn a_song_reports_what_the_game_did() {
        let played = Played {
            song: Song::SariasSong,
            notes: keys(Song::SariasSong),
            in_songbook: false,
            registered: false,
            map: None,
            flags: vec![],
            changed: vec![],
        };
        assert_eq!(
            played.to_string(),
            "sarias-song (R A Y R A Y): not registered (not in songbook)"
        );
    }

    /// A game whose prompt closes `closes` after the last note, or never, on
    /// a clock of its own: a test sleeps for none of the waits. In a scene
    /// B doesn't close it.
    struct Prompt {
        scene: bool,
        now: Cell<Duration>,
        closes: Cell<Option<Duration>>,
        asked: RefCell<Vec<Duration>>,
        pressed: Cell<u32>,
    }

    impl Prompt {
        fn closing(after: Option<u64>) -> Self {
            Self {
                scene: false,
                now: Cell::new(Duration::ZERO),
                closes: Cell::new(after.map(Duration::from_secs)),
                asked: RefCell::default(),
                pressed: Cell::new(0),
            }
        }

        /// [`listen`] on this game, `flags` being what the watch sees.
        fn listen(&self, in_songbook: bool, flags: Vec<Change>) -> Result<(bool, Vec<Change>)> {
            listen(
                in_songbook,
                |within| {
                    self.asked.borrow_mut().push(within);
                    let end = self.now.get() + within;
                    match self.closes.get().filter(|&at| at <= end) {
                        Some(at) => {
                            self.now.set(self.now.get().max(at));
                            Ok(true)
                        }
                        None => {
                            self.now.set(end);
                            Ok(false)
                        }
                    }
                },
                || Ok(flags.clone()),
                || {
                    self.pressed.set(self.pressed.get() + 1);
                    if !self.scene {
                        self.closes.set(Some(self.now.get()));
                    }
                    Ok(())
                },
            )
        }
    }

    #[test]
    fn a_held_song_is_heard_when_its_scene_ends_past_the_old_wait() {
        // Live (a slot, 2026-12-05): Zelda's Lullaby held, the prompt gone
        // 10.5 to 11 s after the last note.
        let prompt = Prompt::closing(Some(11));
        let (registered, changes) = prompt.listen(true, vec![]).unwrap();
        assert!(registered);
        assert!(changes.is_empty());
        assert_eq!(prompt.pressed.get(), 0, "B cut the scene short");
    }

    #[test]
    fn a_song_not_held_waits_a_little_then_is_put_away() {
        // Live (a slot, 2026-12-05): the Sun's Song's notes without the
        // song left the prompt up 25 s later, and B closed it.
        let prompt = Prompt::closing(None);
        let (registered, _) = prompt.listen(false, vec![]).unwrap();
        assert!(!registered);
        assert_eq!(prompt.pressed.get(), 1);
        assert_eq!(*prompt.asked.borrow(), [heard(false), OUT]);
    }

    #[test]
    fn a_flag_a_song_set_keeps_the_prompt_through_its_scene() {
        let prompt = Prompt::closing(Some(25));
        let flag = Change::keyed(77, true);
        let (registered, changes) = prompt.listen(true, vec![flag]).unwrap();
        assert!(registered);
        assert_eq!(changes.len(), 1);
        assert_eq!(prompt.pressed.get(), 0);
        assert_eq!(*prompt.asked.borrow(), [heard(true), SCENE]);
    }

    #[test]
    fn a_flag_that_went_off_says_nothing_of_the_song() {
        let prompt = Prompt::closing(None);
        let flag = Change::keyed(77, false);
        let (registered, _) = prompt.listen(true, vec![flag]).unwrap();
        assert!(!registered);
        assert_eq!(prompt.pressed.get(), 1);
    }

    /// Takes buttons and no control lines, so the notes can't be queued.
    #[derive(Default)]
    struct Deaf(Vec<String>);

    impl Input for Deaf {
        fn running(&self) -> bool {
            true
        }
        fn launch(&mut self, _: Option<&Path>) -> Result<()> {
            unreachable!()
        }
        fn keys(&self) -> Result<()> {
            Ok(())
        }
        fn hold(&mut self, button: &str, _: u64) -> Result<()> {
            self.0.push(button.to_owned());
            Ok(())
        }
        fn stick(&mut self, _: &str, _: u64) -> Result<()> {
            unreachable!()
        }
        fn shot(&mut self, _: &Path) -> Result<()> {
            unreachable!()
        }
    }

    #[test]
    fn an_error_while_the_notes_play_puts_the_ocarina_away() {
        needs_names!();
        let gd = GameData::default().with_struct("PouchData", &[]);
        let song = Song::SariasSong;
        let key = zootr_game::gamedata::held_key(&gd).unwrap()(song.item());
        let dev = playing(
            "FakeHill",
            &[
                ("Bool", key, &[1]),
                ("Enum", SCREEN.id(), &murmur3(OCARINA).to_le_bytes()),
            ],
        );
        let mut pad = Deaf::default();
        assert!(play(&dev, &gd, &mut pad, song).is_err());
        assert_eq!(pad.0, ["B"]);
    }

    #[test]
    fn a_prompt_b_doesnt_close_is_the_scene_a_held_song_started() {
        let scene = || Prompt {
            scene: true,
            ..Prompt::closing(Some(45))
        };
        let door = scene();
        assert!(door.listen(true, vec![]).unwrap().0);
        assert_eq!(*door.asked.borrow(), [heard(true), OUT, SCENE]);
        // One the songbook lacks sets nothing off.
        assert!(!scene().listen(false, vec![]).unwrap().0);
    }

    /// The songbook's data: each song's notes by pitch name, in the
    /// songbook's order.
    const BOOK: &str = "GameParameter/MelodyScoreBook/Default.game__ocarina__MelodyScoreBook.bgyml";

    #[test]
    fn the_notes_are_the_games_own() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let data = romfs.read(BOOK).unwrap();
        let book = Byml::from_binary(&data).unwrap();
        let scores = book.as_map().unwrap()["MelodyScores"].as_array().unwrap();
        let pitch = |hash: u32| {
            let names = ["D", "F", "A", "B", "HighD"];
            let notes = [Note::D4, Note::F4, Note::A4, Note::B4, Note::D5];
            let at = names.iter().position(|n| murmur3(n) == hash);
            notes[at.expect("a pitch name")]
        };
        let all = <Song as zootr_game::worded::Worded>::ALL;
        let fixed: Vec<_> = all.iter().filter(|s| s.notes().is_some()).collect();
        assert_eq!(
            fixed.len(),
            all.len() - 1,
            "the Scarecrow's alone is the save's"
        );
        assert_eq!(scores.len(), fixed.len());
        for (song, score) in fixed.into_iter().zip(scores) {
            let notes: Vec<Note> = (score.as_map().unwrap()["MelodyScore"].as_array().unwrap())
                .iter()
                .map(|n| pitch(n.as_u32().unwrap()))
                .collect();
            assert_eq!(Some(notes), song.notes(), "{song:?}");
        }
    }
}
