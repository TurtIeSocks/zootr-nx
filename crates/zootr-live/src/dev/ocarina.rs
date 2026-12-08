//! `dev ocarina`: take the ocarina out, play a song's notes, and say from
//! evidence whether the game heard the song.
//!
//! The notes are the hook's table (`zootr_hook::ui::songs`, the one-tap
//! songs'), which the game's own songbook data matches (the test below).
//! The Scarecrow's Song has none there: its notes are the melody the save
//! recorded, GameData's [`songs::SCARECROW_MELODY`], read when it's played.
//! The remake's buttons by pitch: L, R, A, Y, X (`research/songbook.md`).
//!
//! Live (other machine, 2026-12-02): d-pad Left on a plain screen takes the
//! ocarina out, turning the screen Enum `#578d41e1` from `None` to
//! `Ocarina`. Notes held 0.1 s with 0.1 s between go in. A song in the
//! songbook closes the prompt by itself once its scene ends, 10.5 to 11 s
//! after the last note on a slot (2026-12-05): the screen goes back to
//! `None`. One that sets something off keeps it up through the scene
//! (Storms on the Kokiri Forest hole's cover, 14 s and more), so a flag it
//! set counts too. One the songbook lacks leaves the prompt open, and B
//! puts the ocarina away.

use std::fmt;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use zootr_hook::ui::Buttons;
use zootr_hook::ui::songs::{self, Note, Notes};

use super::Dev;
use super::evidence::{self, Watch};
use crate::gamedata::GameData;
use crate::known::{Name, item};
use crate::live::{self, Memory};
use crate::nav::trace::{self, Step};
use crate::play::Input;
use crate::savefile::Change;

/// The screen Enum (GameData, unnamed): `Ocarina` while the ocarina takes
/// notes, `None` in play.
const SCREEN: u32 = 0x578d_41e1;
/// Its value while the ocarina is out.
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
/// longer wait and the scene a heard song set off.
pub const BUDGET: Duration = OUT
    .saturating_add(Duration::from_secs(2))
    .saturating_add(HEARD_HELD)
    .saturating_add(SCENE);

/// The melody a given Scarecrow's Song comes with, so Pierre answers it
/// without a visit to Bonooru: L R L R L R L R, as the pitches
/// [`songs::SCARECROW_MELODY`] holds.
pub(super) const SCARECROW_TUNE: &str = "4,7,4,7,4,7,4,7";

/// GameData's Binary of the take the Scarecrow recorded, which the "You
/// played" card and Pierre replay: the pad's notes and the frames between
/// (`main` `0x3296840` writes it, `0x11344e0` reads it). Without it the
/// card's staff stays blank.
pub(super) const SCARECROW_TAKE_HASH: u32 = 0x3339_df55;
/// That Binary's size: the game fills it all, zeros past the take.
const TAKE_BYTES: usize = 376;

/// The take a given Scarecrow's Song comes with: [`SCARECROW_TUNE`] as
/// Bonooru recorded it live (a slot, 2026-12-08), each note-on word
/// (bit 1 L, bit 2 R) then its frames held, each release then the frames
/// to the next note, both doubled.
#[rustfmt::skip]
const SCARECROW_TAKE: [u32; 30] = [
    0x0280_8003, 0x18, 0x0180_8001, 0x26,
    0x0280_8005, 0x18, 0x0180_8001, 0x24,
    0x0280_8003, 0x18, 0x0180_8001, 0x24,
    0x0280_8005, 0x18, 0x0180_8001, 0x28,
    0x0280_8003, 0x18, 0x0180_8001, 0x24,
    0x0280_8005, 0x18, 0x0180_8001, 0x28,
    0x0280_8003, 0x18, 0x0180_8001, 0x28,
    0x0280_8005, 0x18,
];
const _: () = assert!(SCARECROW_TAKE.len() * 4 <= TAKE_BYTES);

/// [`SCARECROW_TAKE`] as the hex [`live::set`] writes a Binary from.
pub(super) fn take() -> String {
    (SCARECROW_TAKE.iter())
        .flat_map(|w| w.to_le_bytes())
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// How long the game gets to close the prompt after the last note.
const fn heard(in_songbook: bool) -> Duration {
    match in_songbook {
        true => HEARD_HELD,
        false => HEARD_UNHELD,
    }
}

/// A song, as `--start` names it, in the songbook's order.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
#[schemars(
    description = "One of the thirteen songs, in the songbook's order. The Scarecrow's Song plays the melody the save recorded."
)]
pub enum Song {
    ZeldasLullaby,
    EponasSong,
    SariasSong,
    SunsSong,
    SongOfTime,
    SongOfStorms,
    MinuetOfForest,
    BoleroOfFire,
    SerenadeOfWater,
    RequiemOfSpirit,
    NocturneOfShadow,
    PreludeOfLight,
    // Its notes are the melody the save recorded ([`recorded`]).
    ScarecrowsSong,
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
    pub fn item(self) -> &'static Name {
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
        songs::SCARECROW_MELODY,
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
        let word = clap::ValueEnum::to_possible_value(&self.song)
            .map(|v| v.get_name().to_owned())
            .unwrap_or_default();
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
fn out<M: Memory>(dev: &Dev<M>, gd: &GameData) -> Result<bool> {
    Ok(live::read(dev.game(), gd, dev.global(), SCREEN)? == OCARINA)
}

/// Wait up to `within` for the ocarina to be `want` (out or away).
fn until<M: Memory>(dev: &Dev<M>, gd: &GameData, want: bool, within: Duration) -> Result<bool> {
    let start = Instant::now();
    loop {
        if out(dev, gd)? == want {
            return Ok(true);
        }
        if start.elapsed() >= within {
            return Ok(false);
        }
        std::thread::sleep(TICK);
    }
}

/// Whether the game heard the notes just played, and the changes seen while
/// it decided: `away` waits for the ocarina to go, `put_away` presses B.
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
    let registered = !evidence::flags(&changes).is_empty();
    match registered {
        true => away(SCENE)?,
        false => {
            put_away()?;
            away(OUT)?
        }
    };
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
    let key = crate::inventory::held_key(gd)?(song.item());
    let in_songbook = dev.holds(gd, key)?;
    let notes = match song.notes() {
        Some(notes) => notes,
        None => recorded(dev, gd)?,
    };
    let map = dev.state()?.map;
    if !out(dev, gd)? {
        input.press("Left")?;
        if !until(dev, gd, true, OUT)? {
            let screen = live::read(dev.game(), gd, dev.global(), SCREEN)?;
            bail!(
                "the ocarina didn't come out (the screen reads {screen}): Link needs one, and a plain screen"
            )
        }
    }
    let mut watch = Watch::start(dev, gd)?;
    trace::trace(dev, input, &steps(&notes), 0.0, None)?;
    let (registered, mut changes) = listen(
        in_songbook,
        |within| until(dev, gd, false, within),
        || watch.changes(),
        || input.press("B"),
    )?;
    changes.extend(watch.changes()?);
    let (flags, changed) = evidence::split(&changes);
    let now = dev.state()?.map;
    Ok(Played {
        song,
        notes: buttons(&notes),
        in_songbook,
        registered,
        map: (now != map).then_some(now),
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

    /// What the card replays: the take's notes, by the buttons its
    /// note-on words hold (bit 1 L, bit 2 R, `main` `0x3296840`).
    #[test]
    fn the_scarecrow_take_plays_l_r_four_times() {
        let ons = SCARECROW_TAKE
            .iter()
            .filter(|w| *w & 0x300_0001 == 0x200_0001);
        let buttons: Vec<_> = ons
            .map(|w| match w & 0b110 {
                0b010 => "L",
                0b100 => "R",
                _ => "?",
            })
            .collect();
        assert_eq!(buttons, ["L", "R"].repeat(4));
        let take = take();
        assert_eq!(take.len(), SCARECROW_TAKE.len() * 8);
        assert!(take.starts_with("03808002"), "{take}");
    }

    #[test]
    fn the_scarecrow_tune_is_l_r_four_times() {
        let pitches: Vec<u32> = (SCARECROW_TUNE.split(','))
            .map(|p| p.parse().unwrap())
            .collect();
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
        let given = format!("[{}]", SCARECROW_TUNE.replace(',', ", "));
        let notes = melody(&given).unwrap();
        assert_eq!(buttons(&notes), ["L", "R"].repeat(4));
        let short = melody("[16, 13, 11, 0, 0, 0, 0, 0]").unwrap();
        assert_eq!(buttons(&short), ["X", "Y", "A"]);
        assert!(melody("[0, 0, 0, 0, 0, 0, 0, 0]").unwrap().is_empty());
        assert!(melody("[5, 0]").is_err(), "a pitch no note plays");
    }

    #[test]
    fn a_song_reads_as_the_command_line_writes_it() {
        crate::world::same_words::<Song>();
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
    /// a clock of its own: a test sleeps for none of the waits.
    struct Prompt {
        now: Cell<Duration>,
        closes: Cell<Option<Duration>>,
        asked: RefCell<Vec<Duration>>,
        pressed: Cell<u32>,
    }

    impl Prompt {
        fn closing(after: Option<u64>) -> Self {
            Self {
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
                    self.closes.set(Some(self.now.get()));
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

    /// The songbook's data: each song's notes by pitch name, in the
    /// songbook's order.
    const BOOK: &str = "GameParameter/MelodyScoreBook/Default.game__ocarina__MelodyScoreBook.bgyml";

    #[test]
    fn the_notes_are_the_games_own() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let data = crate::game::read_any(&romfs, BOOK).unwrap();
        let book = Byml::from_binary(&data).unwrap();
        let scores = book.as_map().unwrap()["MelodyScores"].as_array().unwrap();
        let pitch = |hash: u32| {
            let names = ["D", "F", "A", "B", "HighD"];
            let notes = [Note::D4, Note::F4, Note::A4, Note::B4, Note::D5];
            let at = names.iter().position(|n| murmur3(n.as_bytes()) == hash);
            notes[at.expect("a pitch name")]
        };
        let all = <Song as clap::ValueEnum>::value_variants();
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
