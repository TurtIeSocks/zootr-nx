//! One-tap songs: with the ocarina out and the songbook open (ZL held), Y
//! on a song plays it, while A still plays its preview. The hook keeps ZL
//! from the game so the book
//! closes, then enters the song's notes itself, so the game's own matcher
//! hears the song and does what it does. See
//! `docs/superpowers/specs/2026-11-25-one-tap-songs-design.md`.

use super::Buttons;

/// An ocarina note, by pitch. The N64 buttons, low to high: A, C-down,
/// C-right, C-left, C-up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Note {
    #[default]
    D4,
    F4,
    A4,
    B4,
    D5,
}

impl Note {
    /// The button that plays the note. Y, X and A are from Epona's Song
    /// and Zelda's Lullaby played live (`research/audio-sanity.md`).
    pub const fn button(self) -> Buttons {
        match self {
            Self::D4 => Buttons::L,
            Self::F4 => Buttons::R,
            Self::A4 => Buttons::A,
            Self::B4 => Buttons::Y,
            Self::D5 => Buttons::X,
        }
    }

    /// The note the game stores as `pitch`, in its entered notes and the
    /// Scarecrow's melody: semitones, live (`research/songbook.md`).
    pub const fn from_pitch(pitch: u32) -> Option<Self> {
        Some(match pitch {
            4 => Self::D4,
            7 => Self::F4,
            11 => Self::A4,
            13 => Self::B4,
            16 => Self::D5,
            _ => return None,
        })
    }
}

/// The button that plays the hovered song. A stays the game's preview.
pub const TAP: Buttons = Buttons::Y;
/// The songbook guide strip's message file and the tap's line in it,
/// which the seed adds, nul-terminated for the game's lookup.
pub const GUIDE_FILE: &str = "LayoutMsg/Ocarina_00\0";
pub const GUIDE: &str = "PlayMelody\0";

/// GameData's UIntArray of the melody the Scarecrow learned: pitches
/// ([`Note::from_pitch`]), 0 past its end, all 0 with none.
pub const SCARECROW_MELODY: u32 = 0xcc53_5536;

/// The most notes a song has: Bolero, and any melody the Scarecrow learns.
pub const MAX_NOTES: usize = 8;

/// GameData's Binary of the take the Scarecrow recorded, which the "You
/// played" card and Pierre replay: the pad's notes and the frames between
/// (`main` `0x3296840` writes it, `0x11344e0` reads it). Without it the
/// card's staff stays blank.
pub const SCARECROW_TAKE: u32 = 0x3339_df55;
/// That Binary's size: the game fills it all, zeros past the take.
pub const TAKE_BYTES: usize = 376;

/// The melody a Scarecrow's Song comes with when no Bonooru taught it (a
/// seed's start, a give): L R L R L R L R, as [`SCARECROW_MELODY`] holds it.
pub const GIVEN_MELODY: [u32; MAX_NOTES] = [4, 7, 4, 7, 4, 7, 4, 7];

/// [`GIVEN_MELODY`]'s take, as Bonooru recorded it live (a slot,
/// 2026-12-08): each note-on word (bit 1 L, bit 2 R) then the frames it's
/// held, each release then the frames to the next note, both doubled.
#[rustfmt::skip]
pub const GIVEN_TAKE: [u32; 30] = [
    0x0280_8003, 0x18, 0x0180_8001, 0x26,
    0x0280_8005, 0x18, 0x0180_8001, 0x24,
    0x0280_8003, 0x18, 0x0180_8001, 0x24,
    0x0280_8005, 0x18, 0x0180_8001, 0x28,
    0x0280_8003, 0x18, 0x0180_8001, 0x24,
    0x0280_8005, 0x18, 0x0180_8001, 0x28,
    0x0280_8003, 0x18, 0x0180_8001, 0x28,
    0x0280_8005, 0x18,
];
const _: () = assert!(GIVEN_TAKE.len() * 4 <= TAKE_BYTES);

/// Fill `take`, a Binary's bytes, with [`GIVEN_TAKE`] and zeros past it.
/// False, with `take` untouched, when it doesn't fit.
pub fn fill_take(take: &mut [u8]) -> bool {
    if take.len() < GIVEN_TAKE.len() * 4 {
        return false;
    }
    take.fill(0);
    for (out, word) in take.as_chunks_mut::<4>().0.iter_mut().zip(GIVEN_TAKE) {
        out.copy_from_slice(&word.to_le_bytes());
    }
    true
}

/// A song's notes. All zeros is no notes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
pub struct Notes {
    len: u8,
    notes: [Note; MAX_NOTES],
}

impl Notes {
    /// `notes`, cut to [`MAX_NOTES`].
    pub const fn new(notes: &[Note]) -> Self {
        let mut out = Self {
            len: 0,
            notes: [Note::D4; MAX_NOTES],
        };
        while (out.len as usize) < notes.len() && (out.len as usize) < MAX_NOTES {
            out.notes[out.len as usize] = notes[out.len as usize];
            out.len += 1;
        }
        out
    }

    pub fn get(&self, i: usize) -> Option<Note> {
        self.notes[..usize::from(self.len)].get(i).copied()
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The notes the game stores as `pitches`, up to the first 0 (an
    /// unused place), or `None` if one isn't a note.
    pub fn from_pitches(pitches: &[u32]) -> Option<Self> {
        let mut out = Self::default();
        for (note, &pitch) in out.notes.iter_mut().zip(pitches) {
            if pitch == 0 {
                break;
            }
            *note = Note::from_pitch(pitch)?;
            out.len += 1;
        }
        Some(out)
    }
}

/// A song the songbook lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Song {
    ZeldasLullaby,
    EponasSong,
    SariasSong,
    SunsSong,
    SongOfTime,
    SongOfStorms,
    Minuet,
    Bolero,
    Serenade,
    Requiem,
    Nocturne,
    Prelude,
    /// Its notes are the melody this save recorded.
    Scarecrow,
}

impl Song {
    /// Each song, in the songbook's order: its index in the hovered
    /// song's GameData value and the ocarina's owned flags.
    const ALL: [Self; 13] = [
        Self::ZeldasLullaby,
        Self::EponasSong,
        Self::SariasSong,
        Self::SunsSong,
        Self::SongOfTime,
        Self::SongOfStorms,
        Self::Minuet,
        Self::Bolero,
        Self::Serenade,
        Self::Requiem,
        Self::Nocturne,
        Self::Prelude,
        Self::Scarecrow,
    ];

    /// The song at the songbook's `index`, or `None` past them (13 is no
    /// song).
    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    /// The song's notes, or `None` for the Scarecrow's, which live in
    /// the save.
    pub const fn notes(self) -> Option<Notes> {
        MELODIES[self as usize]
    }
}

/// Each song's notes, by [`Song`]: plain data, as a match on slices
/// would build a table of pointers the hook can't relocate.
const MELODIES: [Option<Notes>; Song::ALL.len()] = {
    use Note::*;
    [
        Some(Notes::new(&[B4, D5, A4, B4, D5, A4])),
        Some(Notes::new(&[D5, B4, A4, D5, B4, A4])),
        Some(Notes::new(&[F4, A4, B4, F4, A4, B4])),
        Some(Notes::new(&[A4, F4, D5, A4, F4, D5])),
        Some(Notes::new(&[A4, D4, F4, A4, D4, F4])),
        Some(Notes::new(&[D4, F4, D5, D4, F4, D5])),
        Some(Notes::new(&[D4, D5, B4, A4, B4, A4])),
        Some(Notes::new(&[F4, D4, F4, D4, A4, F4, A4, F4])),
        Some(Notes::new(&[D4, F4, A4, A4, B4])),
        Some(Notes::new(&[D4, F4, D4, A4, F4, D4])),
        Some(Notes::new(&[B4, A4, A4, D4, B4, A4, F4])),
        Some(Notes::new(&[D5, A4, D5, A4, B4, D5])),
        None,
    ]
};

/// The songbook as the hook read it this frame. All zeros is `Shut`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C, u8)]
pub enum Book {
    #[default]
    Shut,
    /// Open, with the notes of the song the cursor is on, if any. A
    /// Scarecrow's Song with no melody recorded has none.
    Open(Option<Notes>),
}

/// The songbook as the ocarina's input last saw it, at `ms`. That input
/// runs only while the ocarina is out, so a sighting goes stale once it's
/// put away. All zeros is a shut book.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
pub struct Seen {
    pub book: Book,
    pub ms: u64,
}

/// How old a sighting may be and still count.
pub const FRESH_MS: u64 = 100;

impl Seen {
    /// The book at `ms`: as seen if that's recent, else shut.
    pub fn at(&self, ms: u64) -> Book {
        if ms.saturating_sub(self.ms) <= FRESH_MS {
            self.book
        } else {
            Book::Shut
        }
    }
}

/// What the hook tells the one-tap songs this frame, with the setting on.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub book: Book,
    /// The system clock, in milliseconds.
    pub ms: u64,
}

/// What the hook does for the one-tap songs this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Out {
    /// Buttons the game mustn't see until they're released.
    pub swallow: Buttons,
    /// The note to press for the game.
    pub press: Buttons,
}

/// How long after the book closes the first note waits.
pub const SETTLE_MS: u64 = 150;
/// How long each note is held, then let go.
pub const HOLD_MS: u64 = 100;
pub const GAP_MS: u64 = 100;
/// How long the book may take to close before the hook gives up.
pub const CLOSE_MS: u64 = 1000;

/// Every button: none reaches the game while the notes go in.
const ALL: Buttons = Buttons(u32::MAX);

/// Waiting for a press, waiting for the book to close since `since`, or
/// entering `notes`, the first at `start`. All zeros is `Idle`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C, u8)]
pub enum OneTap {
    #[default]
    Idle,
    Closing {
        notes: Notes,
        since: u64,
    },
    Playing {
        notes: Notes,
        start: u64,
    },
}

impl OneTap {
    /// Moves on one controller read, with this read's `pressed` buttons
    /// and the `frame`, or `None` with the setting off.
    pub fn step(&mut self, pressed: Buttons, frame: Option<Frame>) -> Out {
        let Some(Frame { book, ms }) = frame else {
            *self = Self::Idle;
            return Out::default();
        };
        match *self {
            Self::Idle => {
                let Book::Open(hovered) = book else {
                    return Out::default();
                };
                if !pressed.any(TAP) {
                    return Out::default();
                }
                let Some(notes) = hovered.filter(|n| !n.is_empty()) else {
                    return Out {
                        swallow: TAP,
                        ..Out::default()
                    };
                };
                *self = Self::Closing { notes, since: ms };
                Out {
                    swallow: TAP | Buttons::ZL,
                    ..Out::default()
                }
            }
            Self::Closing { notes, since } => {
                if book == Book::Shut {
                    let start = ms + SETTLE_MS;
                    *self = Self::Playing { notes, start };
                } else if ms.saturating_sub(since) > CLOSE_MS {
                    *self = Self::Idle;
                }
                Out {
                    swallow: Buttons::ZL,
                    ..Out::default()
                }
            }
            Self::Playing { notes, start } => {
                let Some(t) = ms.checked_sub(start) else {
                    return Out {
                        swallow: ALL,
                        ..Out::default()
                    };
                };
                let period = HOLD_MS + GAP_MS;
                let note = usize::try_from(t / period).ok().and_then(|i| notes.get(i));
                if note.is_none() {
                    *self = Self::Idle;
                }
                let press = note
                    .filter(|_| t % period < HOLD_MS)
                    .map_or(Buttons::NONE, Note::button);
                Out {
                    swallow: ALL,
                    press,
                }
            }
        }
    }

    /// Whether a song is on its way, from the press to its last note.
    pub fn busy(&self) -> bool {
        !matches!(self, Self::Idle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the card replays: the take's notes, by the buttons its
    /// note-on words hold (bit 1 L, bit 2 R, `main` `0x3296840`).
    #[test]
    fn the_given_take_plays_the_given_melody() {
        let ons = GIVEN_TAKE.iter().filter(|w| *w & 0x300_0001 == 0x200_0001);
        let buttons: Vec<_> = ons
            .map(|w| match w & 0b110 {
                0b010 => "L",
                0b100 => "R",
                _ => "?",
            })
            .collect();
        assert_eq!(buttons, ["L", "R"].repeat(4));
        let melody = Notes::from_pitches(&GIVEN_MELODY).unwrap();
        let keys: Vec<_> = (0..MAX_NOTES).map_while(|i| melody.get(i)).collect();
        assert_eq!(keys, [Note::D4, Note::F4].repeat(4));
    }

    #[test]
    fn a_take_fills_its_binary_with_zeros_past_it() {
        let mut take = [0xee; TAKE_BYTES];
        assert!(fill_take(&mut take));
        assert_eq!(take[..8], [3, 0x80, 0x80, 2, 0x18, 0, 0, 0]);
        assert!(take[GIVEN_TAKE.len() * 4..].iter().all(|&b| b == 0));
        assert!(!fill_take(&mut [0; 8]));
    }

    const LULLABY: Notes = match Song::ZeldasLullaby.notes() {
        Some(n) => n,
        None => panic!(),
    };

    fn at(book: Book, ms: u64) -> Option<Frame> {
        Some(Frame { book, ms })
    }

    /// A tap on the Lullaby at 0 ms, the book shut at 50 ms.
    fn tapped() -> OneTap {
        let mut tap = OneTap::default();
        tap.step(TAP, at(Book::Open(Some(LULLABY)), 0));
        tap.step(Buttons::NONE, at(Book::Shut, 50));
        tap
    }

    /// What's pressed for the game at `ms`.
    fn press(tap: &mut OneTap, ms: u64) -> Buttons {
        tap.step(Buttons::NONE, at(Book::Shut, ms)).press
    }

    #[test]
    fn every_song_but_the_scarecrow_s_has_its_notes() {
        assert_eq!(Song::Bolero.notes().map(|n| n.len), Some(8));
        assert_eq!(Song::Serenade.notes().map(|n| n.len), Some(5));
        assert_eq!(Song::Scarecrow.notes(), None);
        assert_eq!(Notes::new(&[Note::D4; 9]).len, 8, "cut to the most");
    }

    #[test]
    fn y_in_the_book_keeps_y_and_zl_and_waits_for_the_book_to_close() {
        let mut tap = OneTap::default();
        let out = tap.step(TAP, at(Book::Open(Some(LULLABY)), 0));
        assert_eq!(out.swallow, TAP | Buttons::ZL);
        assert_eq!(out.press, Buttons::NONE);
        assert_eq!(
            tap,
            OneTap::Closing {
                notes: LULLABY,
                since: 0
            }
        );
        let out = tap.step(Buttons::NONE, at(Book::Open(Some(LULLABY)), 20));
        assert_eq!(out.swallow, Buttons::ZL, "ZL stays kept");
        assert!(tap.busy());
    }

    #[test]
    fn the_notes_go_in_one_by_one_after_the_book_closes() {
        let mut tap = tapped();
        assert_eq!(
            press(&mut tap, 50 + SETTLE_MS - 1),
            Buttons::NONE,
            "settling"
        );
        let start = 50 + SETTLE_MS;
        let period = HOLD_MS + GAP_MS;
        let heard: Vec<Buttons> = (0..6)
            .map(|i| press(&mut tap, start + i * period))
            .collect();
        let lullaby: Vec<Buttons> = (0..6).map(|i| LULLABY.get(i).unwrap().button()).collect();
        assert_eq!(heard, lullaby);
        assert_eq!(
            press(&mut tap, start + HOLD_MS),
            Buttons::NONE,
            "let go between notes"
        );
    }

    #[test]
    fn a_repeated_note_is_let_go_between_its_presses() {
        let serenade = Song::Serenade.notes().unwrap();
        let mut tap = OneTap::default();
        tap.step(TAP, at(Book::Open(Some(serenade)), 0));
        tap.step(Buttons::NONE, at(Book::Shut, 0));
        let third = SETTLE_MS + 2 * (HOLD_MS + GAP_MS);
        assert_eq!(press(&mut tap, third), Buttons::A);
        assert_eq!(press(&mut tap, third + HOLD_MS), Buttons::NONE);
        assert_eq!(press(&mut tap, third + HOLD_MS + GAP_MS), Buttons::A);
    }

    #[test]
    fn every_real_button_is_kept_while_the_notes_go_in_then_the_tap_ends() {
        let mut tap = tapped();
        let out = tap.step(Buttons::B, at(Book::Shut, 60));
        assert_eq!(out.swallow, ALL);
        let end = 50 + SETTLE_MS + 6 * (HOLD_MS + GAP_MS);
        let out = tap.step(Buttons::NONE, at(Book::Shut, end));
        assert_eq!(
            out,
            Out {
                swallow: ALL,
                press: Buttons::NONE
            }
        );
        assert_eq!(tap, OneTap::Idle);
        assert_eq!(press(&mut tap, end + 1), Buttons::NONE);
        assert_eq!(
            tap.step(TAP, at(Book::Shut, end + 2)),
            Out::default(),
            "Y is the game's again"
        );
    }

    #[test]
    fn a_book_that_never_closes_gives_up() {
        let mut tap = OneTap::default();
        let open = Book::Open(Some(LULLABY));
        tap.step(TAP, at(open, 0));
        tap.step(Buttons::NONE, at(open, CLOSE_MS));
        assert!(tap.busy());
        tap.step(Buttons::NONE, at(open, CLOSE_MS + 1));
        assert_eq!(tap, OneTap::Idle);
    }

    #[test]
    fn y_with_no_song_or_no_melody_does_nothing_but_keeps_its_note_off() {
        let mut tap = OneTap::default();
        let out = tap.step(TAP, at(Book::Open(None), 0));
        assert_eq!(
            out,
            Out {
                swallow: TAP,
                press: Buttons::NONE
            }
        );
        assert_eq!(tap, OneTap::Idle);
        let empty = Book::Open(Some(Notes::default()));
        assert_eq!(tap.step(TAP, at(empty, 1)).swallow, TAP);
        assert_eq!(tap, OneTap::Idle);
    }

    #[test]
    fn y_outside_the_book_and_a_in_it_are_the_game_s() {
        let mut tap = OneTap::default();
        assert_eq!(tap.step(TAP, at(Book::Shut, 0)), Out::default());
        let open = Book::Open(Some(LULLABY));
        assert_eq!(
            tap.step(Buttons::A, at(open, 1)),
            Out::default(),
            "A plays the preview, only Y taps"
        );
        assert_eq!(tap, OneTap::Idle);
    }

    #[test]
    fn with_the_setting_off_nothing_is_kept_or_pressed() {
        let mut tap = OneTap::default();
        assert_eq!(tap.step(TAP, None), Out::default());
        let mut tap = tapped();
        assert_eq!(tap.step(Buttons::NONE, None), Out::default());
        assert_eq!(tap, OneTap::Idle, "a tap under way stops");
    }

    #[test]
    fn a_melody_reads_up_to_its_first_unused_place() {
        let lullaby = [13, 16, 11, 13, 16, 11, 0, 0];
        assert_eq!(Notes::from_pitches(&lullaby), Some(LULLABY));
        assert_eq!(Notes::from_pitches(&[0; 8]), Some(Notes::default()));
        let eight = Notes::from_pitches(&[4, 7, 11, 13, 16, 4, 7, 11]).unwrap();
        assert_eq!(eight.get(7), Some(Note::A4));
        assert_eq!(Notes::from_pitches(&[4, 5]), None, "5 is no note");
    }

    #[test]
    fn the_songbook_s_index_names_its_song() {
        assert_eq!(Song::from_index(0), Some(Song::ZeldasLullaby));
        assert_eq!(Song::from_index(6), Some(Song::Minuet));
        assert_eq!(Song::from_index(12), Some(Song::Scarecrow));
        assert_eq!(Song::from_index(13), None, "no song");
    }

    #[test]
    fn a_sighting_of_the_book_goes_stale() {
        let seen = Seen {
            book: Book::Open(None),
            ms: 1000,
        };
        assert_eq!(seen.at(1000 + FRESH_MS), Book::Open(None));
        assert_eq!(seen.at(1001 + FRESH_MS), Book::Shut);
        assert_eq!(seen.at(999), Book::Open(None), "a read racing the sighting");
        assert_eq!(Seen::default().at(0), Book::Shut);
    }

    #[test]
    fn each_song_s_place_is_its_number() {
        for (i, song) in Song::ALL.into_iter().enumerate() {
            assert_eq!(song as usize, i, "{song:?}");
        }
        assert_eq!(Song::Bolero.notes().unwrap().get(7), Some(Note::F4));
        assert_eq!(Song::Scarecrow.notes(), None);
    }
}
