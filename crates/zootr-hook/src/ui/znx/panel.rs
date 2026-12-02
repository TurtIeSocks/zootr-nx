//! The detail panel beside the area list (znx menu spec, step 3): for a
//! dungeon, its small keys, boss key, map, compass and reward, then the
//! hints Link has read that name the area. Its lines are worked out from
//! the data labels each time one is filled, so it keeps no state.

use super::{BOOL, COUNT, Digits, Flag, KIND, Label};
#[cfg(not(target_os = "none"))]
use super::{encode_check, put};

/// The data labels the panel reads: each dungeon's keys and flags, and
/// each stone's read flag and the area its hint names.
pub const DUNGEONS: &[u8] = b"Dungeons\0";
pub const STONES: &[u8] = b"Stones\0";
/// Lines in the panel, top down: one beside each row, which the check
/// view fills with the row's item.
pub const LINES: usize = super::ROWS;

/// The panel's words, as (label, text).
pub const SMALL_KEYS: (&str, &str) = ("WordKeys", "Small Keys");
pub const BOSS_KEY: (&str, &str) = ("WordBossKey", "Boss Key");
pub const MAP: (&str, &str) = ("WordMap", "Map");
pub const COMPASS: (&str, &str) = ("WordCompass", "Compass");
pub const REWARD: (&str, &str) = ("WordReward", "Reward");
pub const HINT: (&str, &str) = ("WordHint", "Hint");
pub const HAS: (&str, &str) = ("Has", "Yes");
pub const LACKS: (&str, &str) = ("Lacks", "No");
pub const UNKNOWN: (&str, &str) = ("Unknown", "?");
pub const WORDS: [(&str, &str); 9] = [
    SMALL_KEYS, BOSS_KEY, MAP, COMPASS, REWARD, HINT, HAS, LACKS, UNKNOWN,
];
/// The labels of each dungeon's reward, by its place in `Dungeons`, and
/// of each stone's hinted item, by stone.
pub const REWARD_NAME: &[u8] = b"R";
pub const HINT_ITEM: &[u8] = b"H";

/// A panel line's panes, each named its kind's name then its line's
/// number in two digits. Only the first line has the key numbers: the
/// keys come first when a dungeon has any.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Word,
    Value,
    Held,
    Of,
    Total,
}

impl Side {
    pub const ALL: [Self; 5] = [Self::Word, Self::Value, Self::Held, Self::Of, Self::Total];

    #[cfg_attr(target_os = "none", unsafe(link_section = ".far5"))]
    const fn kind(self) -> &'static [u8] {
        match self {
            Self::Word => b"ZnxWord",
            Self::Value => b"ZnxValue",
            Self::Held => b"ZnxHeld",
            Self::Of => b"ZnxOf",
            Self::Total => b"ZnxKeys",
        }
    }

    /// Its pane on line `line`.
    #[cfg_attr(target_os = "none", unsafe(link_section = ".far5"))]
    pub fn pane(self, line: usize) -> Label {
        Label::new(self.kind(), line as u32, 2)
    }
}

/// A dungeon's three things Link holds or not, in `Dungeons` order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    BossKey,
    Map,
    Compass,
}

impl Part {
    const ALL: [Self; 3] = [Self::BossKey, Self::Map, Self::Compass];
}

/// One line of the panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    /// The small keys Link holds, of the dungeon's total.
    Keys { held: u32, total: u32 },
    /// Whether he holds the boss key, map or compass.
    Has(Part, bool),
    /// The reward, by the dungeon's place in `Dungeons`, once he has it.
    Reward(Option<u16>),
    /// A read hint naming the area, by stone.
    Hint(u16),
}

impl Line {
    /// The word on its left.
    #[cfg_attr(target_os = "none", unsafe(link_section = ".far5"))]
    pub fn word(self) -> Label {
        let (label, _) = match self {
            Self::Keys { .. } => SMALL_KEYS,
            Self::Has(Part::BossKey, _) => BOSS_KEY,
            Self::Has(Part::Map, _) => MAP,
            Self::Has(Part::Compass, _) => COMPASS,
            Self::Reward(_) => REWARD,
            Self::Hint(_) => HINT,
        };
        Label::word(label.as_bytes())
    }

    /// What it says beside the word, if anything: the keys are numbers of
    /// their own.
    #[cfg_attr(target_os = "none", unsafe(link_section = ".far5"))]
    pub fn value(self) -> Option<Label> {
        let word = |(label, _): (&str, &str)| Label::word(label.as_bytes());
        match self {
            Self::Keys { .. } => None,
            Self::Has(_, true) => Some(word(HAS)),
            Self::Has(_, false) => Some(word(LACKS)),
            Self::Reward(Some(d)) => Some(Label::new(REWARD_NAME, d.into(), 1)),
            Self::Reward(None) => Some(word(UNKNOWN)),
            Self::Hint(s) => Some(Label::new(HINT_ITEM, s.into(), 1)),
        }
    }
}

/// What the panel reads from the game. A trait, not closures: a
/// closure's code lands outside the far room its function is in.
pub trait Reads {
    /// The GameData Int `hash`.
    fn int(&mut self, hash: u32) -> u32;
    /// Whether `flag` is set.
    fn done(&mut self, flag: Flag) -> bool;
}

/// The panel's lines for `area`, into `out`, and how many there are:
/// its dungeon's (from `dungeons`, the `Dungeons` label), then each read
/// hint naming it (from `stones`).
#[cfg_attr(target_os = "none", unsafe(link_section = ".far5"))]
#[inline(never)]
pub fn lines(
    (dungeons, stones): (&[u8], &[u8]),
    area: usize,
    game: &mut dyn Reads,
    out: &mut [Line; LINES],
) -> usize {
    let mut n = 0;
    let mut push = |line| {
        if let Some(slot) = out.get_mut(n) {
            *slot = line;
            n += 1;
        }
    };
    let mut d = Digits::new(dungeons);
    let mut dungeon = 0;
    while let (Some(a), Some(total), Some(held)) = (d.take(COUNT), d.take(KIND), d.take(BOOL)) {
        let ours = a as usize == area;
        if ours && total > 0 {
            push(Line::Keys {
                held: game.int(held as u32),
                total: total as u32,
            });
        }
        for part in Part::ALL {
            if let Some(Some(has)) = d.check(ours, game).filter(|_| ours) {
                push(Line::Has(part, has));
            }
        }
        if let Some(Some(has)) = d.check(ours, game).filter(|_| ours) {
            push(Line::Reward(has.then_some(dungeon)));
        }
        dungeon += 1;
    }
    let mut s = Digits::new(stones);
    let mut stone = 0;
    while let (Some(read), Some(a)) = (s.take(BOOL), s.take(COUNT)) {
        if a as usize == area && game.done(Flag::Bool(read as u32)) {
            push(Line::Hint(stone));
        }
        stone += 1;
    }
    n
}

impl Digits<'_> {
    /// The next flag group: none past the end, `Some(None)` for an empty
    /// one (a thing the dungeon doesn't have), else whether any of its
    /// flags is set, asked only when `ask`.
    #[cfg_attr(target_os = "none", unsafe(link_section = ".far5"))]
    fn check(&mut self, ask: bool, game: &mut dyn Reads) -> Option<Option<bool>> {
        let flags = self.flags()?;
        let mut set = false;
        for _ in 0..flags {
            let flag = self.flag()?;
            set |= ask && game.done(flag);
        }
        Some((flags > 0).then_some(set))
    }
}

/// One dungeon of the `Dungeons` label: its area, its small key total
/// and the hash of the Int counting them, then the flags of its boss key,
/// map, compass and reward, each empty when it has none.
#[cfg(not(target_os = "none"))]
pub fn encode_dungeon(out: &mut String, area: usize, keys: (u8, u32), groups: [&[Flag]; 4]) {
    put(out, area as u64, COUNT);
    put(out, keys.0.into(), KIND);
    put(out, keys.1.into(), BOOL);
    groups.iter().for_each(|g| encode_check(out, g));
}

/// One stone of the `Stones` label: its read flag's hash and the area
/// its hint names, [`super::MAX_AREAS`] or past for none.
#[cfg(not(target_os = "none"))]
pub fn encode_stone(out: &mut String, read: u32, area: usize) {
    put(out, read.into(), BOOL);
    put(out, area as u64, COUNT);
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOREST: usize = 3;
    const KEYS: u32 = 0x1234;
    const BOSS: Flag = Flag::Bool(0x10);
    const MAP_GOT: Flag = Flag::Bool(0x11);
    const COMPASS_GOT: Flag = Flag::Bool(0x12);
    const REWARD_GOT: Flag = Flag::Key(0x13);

    fn label(text: String) -> Vec<u8> {
        text.into_bytes()
    }

    fn panel(set: &[Flag], area: usize) -> Vec<Line> {
        let mut dungeons = String::new();
        // A dungeon with no keys, no boss key and a map only, first.
        encode_dungeon(&mut dungeons, 0, (0, 0), [&[], &[MAP_GOT], &[], &[]]);
        encode_dungeon(
            &mut dungeons,
            FOREST,
            (5, KEYS),
            [&[BOSS], &[MAP_GOT], &[COMPASS_GOT], &[REWARD_GOT]],
        );
        let mut stones = String::new();
        encode_stone(&mut stones, 0x20, FOREST);
        encode_stone(&mut stones, 0x21, 0);
        encode_stone(&mut stones, 0x22, FOREST);
        let (dungeons, stones) = (label(dungeons), label(stones));
        let mut out = [Line::Hint(0); LINES];
        let mut game = Game { keys: 2, set };
        let n = lines((&dungeons, &stones), area, &mut game, &mut out);
        out[..n].to_vec()
    }

    /// A game whose key counters all read `keys` and whose `set` flags
    /// are set.
    pub(crate) struct Game<'a> {
        pub keys: u32,
        pub set: &'a [Flag],
    }

    impl Reads for Game<'_> {
        fn int(&mut self, _: u32) -> u32 {
            self.keys
        }
        fn done(&mut self, flag: Flag) -> bool {
            self.set.contains(&flag)
        }
    }

    #[test]
    fn a_dungeon_shows_its_keys_things_and_reward_then_its_read_hints() {
        let set = [MAP_GOT, REWARD_GOT, Flag::Bool(0x22), Flag::Bool(0x21)];
        assert_eq!(
            panel(&set, FOREST),
            [
                Line::Keys { held: 2, total: 5 },
                Line::Has(Part::BossKey, false),
                Line::Has(Part::Map, true),
                Line::Has(Part::Compass, false),
                Line::Reward(Some(1)),
                Line::Hint(2),
            ],
            "the first stone isn't read, the second names another area"
        );
    }

    #[test]
    fn a_dungeon_lacking_things_shows_only_what_it_has() {
        assert_eq!(panel(&[], 0), [Line::Has(Part::Map, false)]);
        assert_eq!(panel(&[], 7), [], "not a dungeon, no hints read");
    }

    #[test]
    fn a_reward_is_a_question_until_found_and_lines_stop_at_the_panel() {
        let reward = panel(&[], FOREST)[4];
        assert_eq!(reward, Line::Reward(None));
        assert_eq!(reward.value().unwrap().text(), "Unknown");
        assert_eq!(Line::Reward(Some(4)).value().unwrap().text(), "R4");
        assert_eq!(Line::Hint(31).value().unwrap().text(), "H31");
        assert!(Line::Keys { held: 0, total: 1 }.value().is_none());
        assert_eq!(Line::Has(Part::Compass, true).word().text(), "WordCompass");
        assert_eq!(Side::Value.pane(9).text(), "ZnxValue09");
        assert_eq!(Side::Total.pane(0).text(), "ZnxKeys00");

        let mut stones = String::new();
        (0..LINES + 3).for_each(|i| encode_stone(&mut stones, i as u32, 0));
        let mut out = [Line::Hint(0); LINES];
        let all: Vec<Flag> = (0..LINES as u32 + 3).map(Flag::Bool).collect();
        let mut game = Game { keys: 0, set: &all };
        let n = lines((b"", stones.as_bytes()), 0, &mut game, &mut out);
        assert_eq!((n, out[LINES - 1]), (LINES, Line::Hint(LINES as u16 - 1)));
    }
}
