//! Which of the seed's spots Link has checked: chests by their opened flag,
//! gifts by the played flag of their event, scrubs by their sold flag, cows
//! and Gerudo thieves by their own, and Gold Skulltulas, heart pieces and
//! the like by their per-placement flag (Bool64bitKey) that never resets.
//! Pots, rocks, boxes, hives and Gold Skulltulas dealt anything but their
//! own token by the seed's Bool the hook sets once their drop is picked up
//! (`picked`). See `docs/research/chests.md` and
//! `docs/research/tracker-flags.md`.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use anyhow::Result;
use ounce_formats::{BOOL, Save, murmur3};
use serde::Serialize;

use crate::ap::client::RoomHint;
use crate::entrances::{DUNGEONS, reveal};
use crate::gamedata::GameData;
use crate::generate::{Door, DoorKind, Report, Spot};
use crate::history::{Entry, Mark};
use crate::inventory::Glyph;
use crate::savefile::Change;
use crate::standing::{Age, CheckStatus, Standing};

mod flags;
pub mod stones;

pub use flags::Flag;
pub(crate) use flags::{CHESTS, chest_flags};

#[derive(Default)]
pub struct Tracker {
    /// Spot to what's set once it's checked.
    flags: HashMap<u64, Flag>,
    /// Spot to the Bool set once Link reveals it out in the world, before
    /// he collects it (`picked::known_flag`). Only the known-able checks: a
    /// breakable's break or a pickup lying in the open's reach.
    known: HashMap<u64, Flag>,
    /// Flags that check a spot beside its own: its stand-ins' taken Bools,
    /// set without the hook (`pickups::taken`), and for one given at the
    /// start, the opening's ([`flags::started`]).
    taken: Vec<(u64, Flag)>,
    /// Tracked flags that are set.
    on: HashSet<Flag>,
    checked: BTreeSet<u64>,
    /// Spots a known flag in the game has marked.
    known_on: BTreeSet<u64>,
    /// Each shuffled door, by id, and the Bool set once Link has been
    /// through it.
    doors: Vec<(String, u32)>,
    /// Doors Link has been through.
    revealed: BTreeSet<String>,
    /// Each gossip stone, by name, and the Bool set once it's read.
    stones: Vec<(String, u32)>,
    /// Stones read in the game.
    read: BTreeSet<String>,
    /// Spots an Archipelago room marked checked, which no flag in the game
    /// shows (another player's `!collect`, our `!release`).
    room: BTreeSet<u64>,
    /// Spots the player marked got by hand ([`Mark::Got`]).
    hand: BTreeSet<u64>,
    /// Spots a flag in the game has checked.
    game: BTreeSet<u64>,
    /// The room's hints at our spots.
    hints: HashMap<u64, RoomHint>,
}

/// Spots that changed since the last look.
#[derive(Debug, Default, PartialEq)]
pub struct Flips {
    pub checked: Vec<u64>,
    /// After loading an older save, say.
    pub unchecked: Vec<u64>,
    /// Whether a spot became known ([`Tracker::known`]), or after loading
    /// an older save no longer is.
    pub known: bool,
    /// Whether a door was revealed, or hidden again.
    pub doors: bool,
    /// Already checked by the room or by hand, now by the game too.
    pub claimed: Vec<u64>,
    /// Gossip stones read in the game.
    pub stones: Vec<String>,
}

/// One shuffled door on the Checks tab.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct DoorRow {
    /// The exit, by `--door`'s id: a dungeon door by the dungeon behind it
    /// in vanilla. The rows' ids are also every target an exit can take.
    pub id: String,
    pub name: String,
    /// Where it leads in vanilla, by name.
    pub vanilla: String,
    /// `id` as a target, by name: the dungeon, or the arrival and its map.
    pub label: String,
    pub kind: DoorKind,
    /// The dungeon behind it by id, once Link has been through.
    pub found: Option<String>,
    /// The dungeon behind it by id, seen or not: the map's dev mode shows
    /// it.
    pub behind: String,
    /// What a gossip stone the player read says is behind it, by id, until
    /// the door is revealed.
    pub hinted: Option<String>,
    /// The player's guess, by id, until the door is revealed.
    pub pick: Option<String>,
}

impl DoorRow {
    /// What the player knows or guesses is behind it, by id: what Link
    /// found, else what a stone said, else the pick.
    pub fn known(&self) -> Option<&str> {
        (self.found.as_deref())
            .or(self.hinted.as_deref())
            .or(self.pick.as_deref())
    }
}

/// Who checked a spot the game hasn't.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum By {
    /// An Archipelago room.
    Room,
    /// The player, marking it got.
    Hand,
}

/// What Link got at a spot, as the map draws it once it's checked.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Got {
    /// An item the Items grid draws, with its cell's art.
    Item { icon: String, glyph: Glyph },
    /// An ice trap.
    Trap,
    /// Another player's item.
    Elsewhere,
}

impl Got {
    /// None for what the grid has no art for.
    pub fn of(item: &str) -> Option<Self> {
        if crate::ice_traps::is_trap(item) {
            return Some(Self::Trap);
        }
        if crate::foreign::is_foreign(item) {
            return Some(Self::Elsewhere);
        }
        let (icon, glyph) = crate::inventory::art(item)?;
        Some(Self::Item {
            icon: icon.into(),
            glyph,
        })
    }
}

/// One row of the Checks tab.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Row {
    pub spot: Spot,
    pub checked: bool,
    /// Whether Link saw its item out in the world, got or not
    /// ([`Tracker::known`]).
    pub known: bool,
    /// Whether the tracker watches a flag for it, so it ticks once Link
    /// gets it.
    pub tracked: bool,
    /// The spot's Bool, which the tab can label. A spot ticked by its
    /// per-placement flag has none, though it's tracked.
    pub flag: Option<u32>,
    /// The user's label for the flag, which wins over the spot's names.
    pub label: Option<String>,
    pub mark: Option<Mark>,
    pub status: CheckStatus,
    /// The one age that can get it, when only one can.
    pub age: Option<Age>,
    /// The other age, when Link must do something as that age first.
    pub first: Option<Age>,
    /// Who checked it, when Link's game hasn't.
    pub by: Option<By>,
    /// When the app first saw it checked, in Unix seconds.
    pub ticked: Option<u32>,
    /// The room's hint at it, until it's checked.
    pub hint: Option<RoomHint>,
    pub got: Option<Got>,
}

impl Tracker {
    /// Spots with no known flag are left out, never checked.
    pub fn new(gd: &GameData, spots: &[Spot]) -> Result<Self> {
        let chests = chest_flags(gd)?;
        let flags = spots
            .iter()
            .filter_map(|s| Some((s.hash, flags::at(gd, &chests, s)?)))
            .collect();
        let known = spots
            .iter()
            .filter(|s| crate::picked::known_at(&s.holder))
            .map(|s| {
                (
                    s.hash,
                    Flag::Bool(murmur3(crate::picked::known_flag(s.hash).as_bytes())),
                )
            })
            .collect();
        let given = spots.iter().filter(|s| s.given);
        let taken = (spots.iter())
            .flat_map(|s| {
                s.taken
                    .iter()
                    .map(|t| (s.hash, Flag::Bool(murmur3(t.as_bytes()))))
            })
            .chain(spots.iter().flat_map(|s| flags::seat_keys(gd, s)))
            .chain(given.map(|s| (s.hash, flags::started())))
            .collect();
        Ok(Self {
            flags,
            known,
            taken,
            ..Default::default()
        })
    }

    /// Watches `doors`, each revealed by its target's arrival Bool: the
    /// row's own, or in an older report its dungeon's.
    pub fn with_doors(mut self, doors: &[Door]) -> Self {
        self.doors = (doors.iter())
            .filter_map(|d| {
                let flag = match d.flag.is_empty() {
                    false => d.flag.clone(),
                    true => reveal::flag(DUNGEONS.iter().position(|x| x.id == d.dungeon)?),
                };
                Some((d.id.clone(), murmur3(flag.as_bytes())))
            })
            .collect();
        self
    }

    /// Every flag it watches.
    pub fn flags(&self) -> impl Iterator<Item = Flag> + '_ {
        let doors = self.doors.iter().map(|(_, f)| Flag::Bool(*f));
        let stones = self.stones.iter().map(|(_, f)| Flag::Bool(*f));
        let taken = self.taken.iter().map(|(_, f)| *f);
        (self.flags.values().copied())
            .chain(self.known.values().copied())
            .chain(taken)
            .chain(doors)
            .chain(stones)
    }

    /// The spots whose item Link saw out in the world, got or not: a
    /// breakable broke, or he came near a pickup.
    pub fn known(&self) -> &BTreeSet<u64> {
        &self.known_on
    }

    /// What's set once spot `hash` is checked, if known.
    pub fn flag(&self, hash: u64) -> Option<Flag> {
        self.flags.get(&hash).copied()
    }

    /// Whether any flag it watches ticks spot `hash`.
    fn tracks(&self, hash: u64) -> bool {
        self.ticks(hash).next().is_some()
    }

    /// Every flag that ticks spot `hash`: its own, then the rest
    /// ([`Tracker::taken`]).
    pub fn ticks(&self, hash: u64) -> impl Iterator<Item = Flag> + '_ {
        let taken = self.taken.iter().filter(move |&&(s, _)| s == hash);
        self.flag(hash).into_iter().chain(taken.map(|&(_, f)| f))
    }

    /// Takes every flag from `set`, a save or values read live.
    pub fn load(&mut self, set: impl Fn(Flag) -> bool) -> Flips {
        self.on = self.flags().filter(|&f| set(f)).collect();
        self.flips()
    }

    /// Takes what a live session finds as it attaches, or as a save comes
    /// into play. A save `in_play` holds its own values, which replace the
    /// last save's: a new game's start ticks nothing. The title screen
    /// holds defaults rather than the save, so its flags only add to those
    /// already on.
    pub fn attach(&mut self, set: impl Fn(Flag) -> bool, in_play: bool) -> Flips {
        if in_play {
            return self.load(set);
        }
        let on: Vec<Flag> = self.flags().filter(|&f| set(f)).collect();
        self.on.extend(on);
        self.flips()
    }

    /// Takes one change the watcher saw.
    pub fn change(&mut self, c: &Change) -> Flips {
        let flag = match c.key() {
            Some(key) => Flag::Key(key),
            None if c.kind == BOOL => Flag::Bool(c.hash),
            None => return Flips::default(),
        };
        if !self.flags().any(|f| f == flag) {
            return Flips::default();
        }
        if c.turned_on() == Some(true) {
            self.on.insert(flag);
        } else {
            self.on.remove(&flag);
        }
        self.flips()
    }

    fn flips(&mut self) -> Flips {
        let game: BTreeSet<u64> = (self.flags.iter().map(|(&s, &f)| (s, f)))
            .chain(self.taken.iter().copied())
            .filter(|(_, f)| self.on.contains(f))
            .map(|(s, _)| s)
            .collect();
        let known: BTreeSet<u64> = self
            .known
            .iter()
            .filter(|(_, f)| self.on.contains(f))
            .map(|(&s, _)| s)
            .collect();
        let claimed = (game.difference(&self.game))
            .filter(|s| self.checked.contains(s))
            .copied()
            .collect();
        let mut now = game.clone();
        now.extend(&self.room);
        now.extend(&self.hand);
        let revealed: BTreeSet<String> = (self.doors.iter())
            .filter(|(_, f)| self.on.contains(&Flag::Bool(*f)))
            .map(|(d, _)| d.clone())
            .collect();
        let read: BTreeSet<String> = (self.stones.iter())
            .filter(|(_, f)| self.on.contains(&Flag::Bool(*f)))
            .map(|(s, _)| s.clone())
            .collect();
        let flips = Flips {
            checked: now.difference(&self.checked).copied().collect(),
            unchecked: self.checked.difference(&now).copied().collect(),
            known: known != self.known_on,
            doors: revealed != self.revealed,
            claimed,
            stones: read.difference(&self.read).cloned().collect(),
        };
        self.game = game;
        self.checked = now;
        self.known_on = known;
        self.revealed = revealed;
        self.read = read;
        flips
    }

    /// The Checks tab's door rows for a seed's history entry and report.
    pub fn door_rows(&self, entry: &Entry, report: &Report) -> Vec<DoorRow> {
        // Each target is one row's, and the row taking it names it.
        let label = |id: &str| {
            let taker = report.entrances.iter().find(|d| d.dungeon == id);
            taker.map_or_else(|| id.to_owned(), |d| d.dungeon_name.clone())
        };
        let hinted = self.hinted(entry, report);
        let row = |d: &Door| {
            let found = self.revealed.contains(&d.id).then(|| d.dungeon.clone());
            DoorRow {
                id: d.id.clone(),
                name: d.name(),
                vanilla: d.vanilla.clone(),
                label: label(&d.id),
                kind: d.kind,
                // A revealed door ignores its hint and its pick.
                hinted: (found.is_none())
                    .then(|| hinted.get(d.id.as_str()).map(|t| t.to_string()))
                    .flatten(),
                pick: (found.is_none())
                    .then(|| entry.picks.get(&d.id).cloned())
                    .flatten(),
                found,
                behind: d.dungeon.clone(),
            }
        };
        report.entrances.iter().map(row).collect()
    }

    /// Where each way the read stones tell of leads, by id: the way back
    /// too, when one stone tells of both.
    fn hinted<'a>(&self, entry: &Entry, report: &'a Report) -> BTreeMap<&'a str, &'a str> {
        (report.stones.iter())
            .filter(|s| entry.read.contains(&s.name) || self.read.contains(&s.name))
            .filter_map(|s| Some(&s.way.as_ref()?.way))
            .flat_map(|w| {
                let back = (w.back.as_ref()).map(|(exit, to)| (exit.as_str(), to.as_str()));
                std::iter::once((w.exit.as_str(), w.target.as_str())).chain(back)
            })
            .collect()
    }

    /// The Checks tab's rows for a seed's history entry and report, with
    /// `label` giving each flag's label. Checks left out as impossible
    /// have none.
    pub fn rows(
        &self,
        entry: &Entry,
        report: &Report,
        standing: Option<&Standing>,
        label: impl Fn(u32) -> Option<String>,
    ) -> Vec<Row> {
        let row = |spot: &Spot| {
            // Only a Bool can be labelled.
            let flag = match self.flags.get(&spot.hash) {
                Some(Flag::Bool(f)) => Some(*f),
                _ => None,
            };
            let checked = self.checked.contains(&spot.hash);
            Row {
                spot: spot.clone(),
                checked,
                known: self.known_on.contains(&spot.hash),
                tracked: self.tracks(spot.hash),
                flag,
                label: flag.and_then(&label),
                mark: entry.marks.get(&spot.hash).cloned(),
                status: match standing {
                    Some(s) => s.status(spot.hash, checked),
                    None if checked => CheckStatus::Done,
                    None => CheckStatus::Unknown,
                },
                age: standing.and_then(|s| s.age(spot.hash)),
                first: standing.and_then(|s| s.first(spot.hash)),
                by: self.by(spot.hash),
                ticked: entry.ticks.get(&spot.hash).copied(),
                hint: (!checked)
                    .then(|| self.hints.get(&spot.hash).cloned())
                    .flatten(),
                got: Got::of(&spot.item),
            }
        };
        // A check generation left as impossible is no row.
        let shown = report.spots.iter().filter(|s| !s.impossible);
        shown.map(row).collect()
    }

    pub fn checked(&self) -> &BTreeSet<u64> {
        &self.checked
    }

    /// Takes spots an Archipelago room marked checked. They stay checked
    /// whatever save loads.
    pub fn room(&mut self, spots: impl IntoIterator<Item = u64>) -> Flips {
        self.room.extend(spots);
        self.flips()
    }

    /// Takes spots got by hand, or drops them when not `got`.
    pub fn hand(&mut self, spots: impl IntoIterator<Item = u64>, got: bool) -> Flips {
        for spot in spots {
            if got {
                self.hand.insert(spot);
            } else {
                self.hand.remove(&spot);
            }
        }
        self.flips()
    }

    /// Who checked `spot` when the game hasn't: the room before the player.
    fn by(&self, spot: u64) -> Option<By> {
        if self.in_game(spot) {
            None
        } else if self.room.contains(&spot) {
            Some(By::Room)
        } else if self.hand.contains(&spot) {
            Some(By::Hand)
        } else {
            None
        }
    }

    /// Takes the room's hints, the whole list.
    pub fn hints(&mut self, hints: impl IntoIterator<Item = RoomHint>) {
        self.hints = hints.into_iter().map(|h| (h.hash, h)).collect();
    }

    /// Whether a flag in the game has `spot` checked.
    fn in_game(&self, spot: u64) -> bool {
        self.game.contains(&spot)
    }
}

/// Flags set in a save.
pub fn in_save(save: &Save) -> impl Fn(Flag) -> bool + '_ {
    let keys = save.keys();
    set_in(
        |h| save.get(h).and_then(|e| save.scalar(e)),
        move |k| keys.contains(&k),
    )
}

/// Flags set among one-word values `value` and placement flags `key`.
pub fn set_in(
    value: impl Fn(u32) -> Option<u32>,
    key: impl Fn(u64) -> bool,
) -> impl Fn(Flag) -> bool {
    move |f| match f {
        Flag::Bool(h) => value(h).is_some_and(|v| v != 0),
        Flag::Key(k) => key(k),
    }
}

#[cfg(test)]
mod tests {
    use oot_api::placement;

    use super::*;
    use crate::known::{actor, item};

    /// Mido's House, front left to far right, and each chest's flag.
    pub(super) const MIDO: [(u64, u32); 4] = [
        (placement!(4555665598794293658).hash, 0xc8643846),
        (placement!(12786193094758345086).hash, 0x467020fd),
        (placement!(10831981390482426294).hash, 0x316d8a20),
        (placement!(9725242744547055868).hash, 0xf870d00b),
    ];

    pub(super) fn spot(hash: u64) -> Spot {
        Spot {
            hash,
            ..Default::default()
        }
    }

    /// A history holding one seed with `spots`, and its report.
    fn one_entry(spots: Vec<Spot>) -> (crate::history::History, Report) {
        let mut history = crate::history::History::default();
        let report = Report {
            spots,
            ..crate::history::tests::report(0)
        };
        let none = (Default::default(), Default::default(), Default::default());
        history.add(none.0, none.1, none.2, report);
        let report = history.report(1).unwrap();
        (history, report)
    }

    fn mido() -> Tracker {
        Tracker {
            flags: MIDO.map(|(s, f)| (s, Flag::Bool(f))).into(),
            ..Default::default()
        }
    }

    pub(super) fn bool_(hash: u32, change: &str) -> Change {
        Change::new(&GameData::default(), hash, BOOL, change)
    }

    /// Kokiri Forest's door holding the Fire Temple, and the Fire Temple's
    /// door holding the Deku Tree.
    fn swapped() -> Vec<Door> {
        let door = |id: &str, vanilla: &str, dungeon: &str, name: &str| Door {
            id: id.into(),
            area: "FakeArea".into(),
            vanilla: vanilla.into(),
            dungeon: dungeon.into(),
            dungeon_name: name.into(),
            ..Default::default()
        };
        vec![
            door("deku-tree", "Deku Tree", "fire-temple", "Fire Temple"),
            door("fire-temple", "Fire Temple", "deku-tree", "Deku Tree"),
        ]
    }

    fn arrived(dungeon: &str) -> u32 {
        let i = DUNGEONS.iter().position(|d| d.id == dungeon).unwrap();
        murmur3(reveal::flag(i).as_bytes())
    }

    #[test]
    fn a_door_is_revealed_by_the_bool_of_the_dungeon_behind_it() {
        let mut t = Tracker::default().with_doors(&swapped());
        let mut history = crate::history::History::default();
        let report = crate::generate::Report {
            entrances: swapped(),
            ..crate::history::tests::report(7)
        };
        let none = (Default::default(), Default::default(), Default::default());
        history.add(none.0, none.1, none.2, report);
        history.pick(1, "deku-tree", Some("deku-tree")).unwrap();
        let (entry, report) = (history.get(1).unwrap(), history.report(1).unwrap());
        let rows = t.door_rows(entry, &report);
        assert_eq!(rows[0].found, None);
        assert_eq!(rows[0].behind, "fire-temple", "dev mode sees past it");
        assert_eq!(rows[0].pick.as_deref(), Some("deku-tree"));
        let flips = t.change(&bool_(arrived("fire-temple"), "false -> true"));
        assert!(flips.doors && flips.checked.is_empty());
        let rows = t.door_rows(entry, &report);
        assert_eq!(rows[0].found.as_deref(), Some("fire-temple"));
        assert_eq!(rows[0].pick, None, "a revealed door ignores its pick");
        assert_eq!(rows[1].found, None);
        assert!(
            !t.change(&bool_(arrived("fire-temple"), "false -> true"))
                .doors
        );
    }

    #[test]
    fn a_read_stone_says_where_a_door_leads_until_link_goes_through() {
        use crate::generate::{StoneHint, StoneWay};
        use crate::hints::{Kind, door::Way};
        let way = Way {
            exit: "deku-tree".into(),
            target: "fire-temple".into(),
            back: Some(("fire-temple".into(), "deku-tree".into())),
            from: "FakeForest".into(),
            vanilla: "FakeTree".into(),
            to: "FakeFire".into(),
        };
        let stone = StoneHint {
            kind: Kind::Door,
            name: "FakeStone_01".into(),
            area: "FakeForest".into(),
            area_name: "Fake Forest".into(),
            place: String::new(),
            item: String::new(),
            item_name: String::new(),
            hash: None,
            way: Some(StoneWay {
                way,
                vanilla_name: "Fake Tree".into(),
                to_name: "Fake Fire".into(),
            }),
        };
        let report = crate::generate::Report {
            entrances: swapped(),
            stones: vec![stone],
            ..crate::history::tests::report(7)
        };
        let mut t = Tracker::default()
            .with_doors(&report.entrances)
            .with_stones(&report.stones);
        let mut history = crate::history::History::default();
        let none = (Default::default(), Default::default(), Default::default());
        history.add(none.0, none.1, none.2, report);
        history.pick(1, "deku-tree", Some("deku-tree")).unwrap();
        let rows = |t: &Tracker, h: &crate::history::History| {
            t.door_rows(h.get(1).unwrap(), &h.report(1).unwrap())
        };
        let unread = rows(&t, &history);
        assert!(unread.iter().all(|r| r.hinted.is_none()));
        assert_eq!(unread[0].known(), Some("deku-tree"), "the pick");
        // Read by a click: the way and its way back.
        history.read_stone(1, "FakeStone_01", true).unwrap();
        let read = rows(&t, &history);
        assert_eq!(read[0].hinted.as_deref(), Some("fire-temple"));
        assert_eq!(read[0].known(), Some("fire-temple"), "over the pick");
        assert_eq!(read[1].hinted.as_deref(), Some("deku-tree"));
        history.read_stone(1, "FakeStone_01", false).unwrap();
        assert!(rows(&t, &history)[0].hinted.is_none());
        // Read in the game.
        let bool = murmur3(crate::hints::read_flag("FakeStone_01").as_bytes());
        assert_eq!(t.change(&bool_(bool, "false -> true")).stones.len(), 1);
        assert!(rows(&t, &history)[0].hinted.is_some());
        t.change(&bool_(arrived("fire-temple"), "false -> true"));
        let found = rows(&t, &history);
        assert_eq!(found[0].hinted, None, "a revealed door ignores its hint");
        assert_eq!(found[0].known(), Some("fire-temple"));
    }

    #[test]
    fn a_save_reveals_the_doors_link_has_been_through() {
        let mut t = Tracker::default().with_doors(&swapped());
        let deku = arrived("deku-tree");
        assert!(t.load(|f| f == Flag::Bool(deku)).doors);
        assert_eq!(t.revealed, BTreeSet::from(["fire-temple".to_string()]));
    }

    #[test]
    fn a_flip_is_reported_once() {
        let mut t = mido();
        let flips = t.change(&bool_(MIDO[1].1, "false -> true"));
        assert_eq!(flips.checked, [MIDO[1].0]);
        assert!(
            t.change(&bool_(MIDO[1].1, "false -> true"))
                .checked
                .is_empty()
        );
        assert_eq!(t.checked().iter().copied().collect::<Vec<_>>(), [MIDO[1].0]);
        let flips = t.change(&bool_(MIDO[1].1, "true -> false"));
        assert_eq!(flips.unchecked, [MIDO[1].0]);
        assert!(t.checked().is_empty());
    }

    #[test]
    fn a_placement_ticks_by_its_own_key() {
        let mut t = Tracker {
            flags: [(7, Flag::Key(7))].into(),
            ..Default::default()
        };
        assert_eq!(t.change(&Change::keyed(8, true)), Flips::default());
        assert_eq!(t.change(&Change::keyed(7, true)).checked, [7]);
        assert_eq!(t.change(&Change::keyed(7, false)).unchecked, [7]);
        // A Bool that happens to share the key's low bits is another flag.
        assert_eq!(t.change(&bool_(7, "false -> true")), Flips::default());
    }

    #[test]
    fn other_changes_are_ignored() {
        let mut t = mido();
        assert_eq!(t.change(&bool_(1, "false -> true")), Flips::default());
        let int = Change::new(&GameData::default(), MIDO[0].1, "Int", "0 -> 1");
        assert_eq!(t.change(&int), Flips::default());
    }

    #[test]
    fn a_save_marks_its_set_flags() {
        let (on, off) = (MIDO[3].1, MIDO[0].1);
        let save = Save::parse(Save::fixture(&[(0, 0), (on, 1), (off, 0)])).unwrap();
        let mut t = mido();
        t.change(&bool_(off, "false -> true"));
        let flips = t.load(in_save(&save));
        assert_eq!(
            (flips.checked, flips.unchecked),
            (vec![MIDO[3].0], vec![MIDO[0].0])
        );
    }

    #[test]
    fn a_new_game_in_play_unticks_the_last_saves_checks() {
        let (old, new) = (MIDO[0], MIDO[1]);
        let mut t = mido();
        t.change(&bool_(old.1, "false -> true"));
        t.hand([MIDO[2].0], true);
        // The title screen's defaults keep what the last save ticked.
        let title = t.attach(|f| f == Flag::Bool(new.1), false);
        assert_eq!((title.checked, title.unchecked), (vec![new.0], vec![]));
        // A new game in play holds none of it; a check got by hand stays.
        let fresh = t.attach(|_| false, true);
        assert_eq!(fresh.unchecked, [old.0, new.0]);
        assert_eq!(t.checked().iter().copied().collect::<Vec<_>>(), [MIDO[2].0]);
    }

    #[test]
    fn rows_carry_checked_flags_labels_and_marks() {
        let mut t = mido();
        // A spot ticked by its key is tracked, with no Bool to label.
        t.flags.insert(9, Flag::Key(9));
        t.change(&bool_(MIDO[2].1, "false -> true"));
        let (mut history, _) = one_entry(vec![spot(MIDO[2].0), spot(1), spot(9)]);
        history.mark(1, 1, Some(Mark::Skipped)).unwrap();
        let label = |f| (f == MIDO[2].1).then(|| "by the bed".to_owned());
        let rows = t.rows(
            history.get(1).unwrap(),
            &history.report(1).unwrap(),
            None,
            label,
        );
        let got: Vec<_> = rows
            .iter()
            .map(|r| {
                (
                    r.checked,
                    r.tracked,
                    r.flag,
                    r.label.as_deref(),
                    r.mark.clone(),
                )
            })
            .collect();
        assert_eq!(
            got,
            [
                (true, true, Some(MIDO[2].1), Some("by the bed"), None),
                (false, false, None, None, Some(Mark::Skipped)),
                (false, true, None, None, None)
            ]
        );
    }

    #[test]
    fn rows_say_what_link_got_checked_or_not() {
        // Matching an actor to its cell needs the game's names.
        if crate::game::dev_dump().is_none() {
            return;
        }
        let t = mido();
        let trap = format!("{}001", crate::ice_traps::POOLED);
        let items = [
            item::HOOKSHOT.get(),
            &trap,
            &crate::foreign::actor(1),
            actor::OBJ_RUPEE_GREEN.get(),
        ];
        let spots = (items.iter().enumerate())
            .map(|(n, item)| Spot {
                item: item.to_string(),
                ..spot(n as u64 + 1)
            })
            .collect();
        let (history, report) = one_entry(spots);
        let rows = t.rows(history.get(1).unwrap(), &report, None, |_| None);
        let got: Vec<_> = rows.into_iter().map(|r| r.got).collect();
        let hookshot = Got::Item {
            icon: item::HOOKSHOT.to_string(),
            glyph: Glyph::Hookshot,
        };
        assert_eq!(
            got,
            [Some(hookshot), Some(Got::Trap), Some(Got::Elsewhere), None]
        );
    }

    #[test]
    fn a_check_generation_left_as_impossible_is_no_row() {
        let gone = Spot {
            impossible: true,
            ..spot(2)
        };
        let (history, report) = one_entry(vec![spot(1), gone]);
        let rows = mido().rows(history.get(1).unwrap(), &report, None, |_| None);
        let hashes: Vec<u64> = rows.iter().map(|r| r.spot.hash).collect();
        assert_eq!(hashes, [1]);
    }

    #[test]
    fn a_room_check_counts_once_and_says_so_unless_the_game_has_it() {
        let mut t = mido();
        t.change(&bool_(MIDO[2].1, "false -> true"));
        assert_eq!(t.room([MIDO[2].0, 1]).checked, [1]);
        assert!(t.room([1]).checked.is_empty());
        // A save without it keeps the room's checks.
        let flips = t.load(|_| false);
        assert!(flips.unchecked.is_empty());
        t.change(&bool_(MIDO[2].1, "false -> true"));
        t.hints([
            RoomHint {
                hash: 1,
                item: "Hookshot".into(),
                player: "FakeZelda".into(),
            },
            RoomHint {
                hash: 9,
                item: "Bow".into(),
                player: "you".into(),
            },
        ]);
        let (history, report) = one_entry(vec![spot(MIDO[2].0), spot(1), spot(9)]);
        let rows = t.rows(history.get(1).unwrap(), &report, None, |_| None);
        let got: Vec<_> = (rows.iter())
            .map(|r| (r.checked, r.by, r.hint.as_ref().map(|h| h.item.as_str())))
            .collect();
        assert_eq!(
            got,
            [
                (true, None, None),
                (true, Some(By::Room), None),
                (false, None, Some("Bow"))
            ]
        );
    }

    #[test]
    fn a_got_check_counts_once_and_says_so_until_the_game_has_it() {
        let mut t = mido();
        assert_eq!(t.hand([MIDO[2].0], true).checked, [MIDO[2].0]);
        assert!(t.hand([MIDO[2].0], true).checked.is_empty());
        // A save without it keeps it got.
        assert!(t.load(|_| false).unchecked.is_empty());
        let (mut history, report) = one_entry(vec![spot(MIDO[2].0)]);
        history.tick(1, &[MIDO[2].0], &[], 100).unwrap();
        let row = |t: &Tracker| {
            let r = &t.rows(history.get(1).unwrap(), &report, None, |_| None)[0];
            (r.by, r.ticked)
        };
        assert_eq!(row(&t), (Some(By::Hand), Some(100)));
        let flips = t.change(&bool_(MIDO[2].1, "false -> true"));
        assert!(flips.checked.is_empty());
        // The page hears the game took it over, so its tag goes.
        assert_eq!(flips.claimed, [MIDO[2].0]);
        assert_eq!(row(&t), (None, Some(100)));
        // Dropped while the game has it, it stays checked; then it goes.
        assert!(t.hand([MIDO[2].0], false).unchecked.is_empty());
        let flips = t.change(&bool_(MIDO[2].1, "true -> false"));
        assert_eq!(flips.unchecked, [MIDO[2].0]);
    }

    #[test]
    fn a_known_bool_maps_the_check_and_a_flip_marks_its_row() {
        // Matching an actor to its cell needs the game's names.
        if crate::game::dev_dump().is_none() {
            return;
        }
        let gd = GameData::load(&crate::game::dev_dump().unwrap()).unwrap();
        let pot = Spot {
            hash: 1,
            holder: actor::OBJ_POT_A_01.get().into(),
            ..Default::default()
        };
        let chest = Spot {
            hash: 2,
            ..Default::default()
        };
        let spots = [pot, chest];
        let mut t = Tracker::new(&gd, &spots).unwrap();
        let known = |hash| Flag::Bool(murmur3(crate::picked::known_flag(hash).as_bytes()));
        // A pot is known-able; a chest is not.
        assert_eq!(t.known.get(&1), Some(&known(1)));
        assert!(!t.known.contains_key(&2));
        // The known Bool is watched, so the pot's break reaching it marks
        // the check known, once.
        let hash = murmur3(crate::picked::known_flag(1).as_bytes());
        let flips = t.change(&bool_(hash, "false -> true"));
        assert!(flips.known && t.known().iter().eq([&1]));
        assert!(!t.change(&bool_(hash, "false -> true")).known);
        // The row shows it known, and the chest's never is.
        let (history, report) = one_entry(spots.to_vec());
        let rows = t.rows(history.get(1).unwrap(), &report, None, |_| None);
        let known: Vec<bool> = rows.iter().map(|r| r.known).collect();
        assert_eq!(known, [true, false]);
        // An older save, from before the break, takes the mark back.
        assert!(t.load(|_| false).known && t.known().is_empty());
    }
}
