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

use crate::dungeon::Dungeon;
use crate::entrances::reveal;
use crate::gamedata::{self, GameData};
use crate::generate::{Door, DoorKind, Report, Spot};
use crate::known::ItemName;
use crate::savefile::Change;
use crate::standing::{Age, CheckStatus, Standing};

mod flags;
pub mod hints;
mod noted;
mod room;

pub use flags::Flag;
pub use noted::{Mark, Noted};
pub use room::RoomHint;

pub use crate::inventory::Got;

#[derive(Default)]
pub struct Tracker {
    /// Spot to what's set once it's checked.
    flags: HashMap<u64, Flag>,
    /// Spot to the Bool set once Link reveals it out in the world, before
    /// he collects it (`picked::known_flag`). Only the known-able checks: a
    /// breakable's break, a pickup lying in the open's reach, or a shop
    /// slot's shelf, which stands in front of him when he talks to its
    /// keeper (`shops::sold::known`).
    known: HashMap<u64, Flag>,
    /// Flags that check a spot beside its own, by spot: its stand-ins'
    /// taken Bools, set without the hook (`pickups::taken`), and for one
    /// given at the start, the opening's ([`flags::started`]).
    taken: HashMap<u64, Vec<Flag>>,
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
    /// Each hint, by its stone's or teller's name, and the Bool set once
    /// it's heard.
    told: Vec<(String, u32)>,
    /// Hints heard in the game.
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
    /// Hints heard in the game, by their stone's or teller's name.
    pub read: Vec<String>,
}

impl Flips {
    /// Whether a spot was checked or unchecked.
    pub fn ticked(&self) -> bool {
        !self.checked.is_empty() || !self.unchecked.is_empty()
    }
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
    /// The seed leaves it unshuffled ([`crate::unshuffled`]): it holds what
    /// the game gives there.
    pub unshuffled: bool,
}

impl Row {
    /// The row of a check no tracker follows, unchecked, in `status`.
    pub fn untracked(spot: Spot, status: CheckStatus) -> Self {
        Self {
            got: Got::of(&ItemName::of(&spot.item)),
            spot,
            status,
            checked: false,
            known: false,
            tracked: false,
            flag: None,
            label: None,
            mark: None,
            age: None,
            first: None,
            by: None,
            ticked: None,
            hint: None,
            unshuffled: false,
        }
    }
}

/// Whether the check of `holder` has a Bool that marks it known: what
/// breaks, or lies in the open, gives its item out in the world, and a
/// shop's shelf stands in front of Link once he talks to its keeper.
fn has_known_flag(holder: &str) -> bool {
    crate::picked::known_at(holder) || crate::shops::is_holder(holder)
}

impl Tracker {
    /// Spots with no known flag are left out, never checked.
    pub fn new(gd: &GameData, spots: &[Spot]) -> Result<Self> {
        let chests = gamedata::chest_flags(gd)?;
        let flags = spots
            .iter()
            .filter_map(|s| Some((s.hash, flags::at(gd, &chests, s)?)))
            .collect();
        let known = spots
            .iter()
            .filter(|s| has_known_flag(&s.holder))
            .map(|s| {
                (
                    s.hash,
                    Flag::Bool(murmur3(crate::picked::known_flag(s.hash))),
                )
            })
            .collect();
        let given = spots.iter().filter(|s| s.given);
        let mut taken: HashMap<u64, Vec<Flag>> = HashMap::new();
        for (spot, flag) in (spots.iter())
            .flat_map(|s| s.taken.iter().map(|t| (s.hash, Flag::Bool(murmur3(t)))))
            .chain(spots.iter().flat_map(|s| flags::seat_keys(gd, s)))
            .chain(given.map(|s| (s.hash, flags::started())))
        {
            taken.entry(spot).or_default().push(flag);
        }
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
                    true => reveal::flag(Dungeon::from_word(&d.dungeon)?),
                };
                Some((d.id.clone(), murmur3(flag)))
            })
            .collect();
        self
    }

    /// Every flag it watches.
    pub fn flags(&self) -> impl Iterator<Item = Flag> + '_ {
        let doors = self.doors.iter().map(|(_, f)| Flag::Bool(*f));
        let told = self.told.iter().map(|(_, f)| Flag::Bool(*f));
        let taken = self.taken.values().flatten().copied();
        (self.flags.values().copied())
            .chain(self.known.values().copied())
            .chain(taken)
            .chain(doors)
            .chain(told)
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
        let taken = self.taken.get(&hash).into_iter().flatten();
        self.flag(hash).into_iter().chain(taken.copied())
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

    /// The spots checked where `set` says which flags are set.
    pub fn ticked(&self, set: impl Fn(Flag) -> bool) -> BTreeSet<u64> {
        (self.flags.iter().map(|(&s, &f)| (s, f)))
            .chain((self.taken.iter()).flat_map(|(&s, fs)| fs.iter().map(move |&f| (s, f))))
            .filter(|&(_, f)| set(f))
            .map(|(s, _)| s)
            .collect()
    }

    fn flips(&mut self) -> Flips {
        let game = self.ticked(|f| self.on.contains(&f));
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
        let read: BTreeSet<String> = (self.told.iter())
            .filter(|(_, f)| self.on.contains(&Flag::Bool(*f)))
            .map(|(s, _)| s.clone())
            .collect();
        let flips = Flips {
            checked: now.difference(&self.checked).copied().collect(),
            unchecked: self.checked.difference(&now).copied().collect(),
            known: known != self.known_on,
            doors: revealed != self.revealed,
            claimed,
            read: read.difference(&self.read).cloned().collect(),
        };
        self.game = game;
        self.checked = now;
        self.known_on = known;
        self.revealed = revealed;
        self.read = read;
        flips
    }

    /// The Checks tab's door rows for a seed's report and what's `noted` on it.
    pub fn door_rows(&self, noted: &Noted, report: &Report) -> Vec<DoorRow> {
        // Each target is one row's, and the row taking it names it.
        let label = |id: &str| {
            let taker = report.entrances.iter().find(|d| d.dungeon == id);
            taker.map_or_else(|| id.to_owned(), |d| d.dungeon_name.clone())
        };
        let hinted = self.hinted(noted, report);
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
                    .then(|| noted.picks.get(&d.id).cloned())
                    .flatten(),
                found,
                behind: d.dungeon.clone(),
            }
        };
        report.entrances.iter().map(row).collect()
    }

    /// Where each way the read stones tell of leads, by id: the way back
    /// too, when one stone tells of both.
    fn hinted<'a>(&self, noted: &Noted, report: &'a Report) -> BTreeMap<&'a str, &'a str> {
        (report.stones.iter())
            .filter(|s| noted.read.contains(&s.name) || self.read.contains(&s.name))
            .filter_map(|s| Some(&s.way.as_ref()?.way))
            .flat_map(|w| {
                let back = (w.back.as_ref()).map(|(exit, to)| (exit.as_str(), to.as_str()));
                std::iter::once((w.exit.as_str(), w.target.as_str())).chain(back)
            })
            .collect()
    }

    /// The Checks tab's rows for a seed's `spots` and what's `noted` on it,
    /// with `label` giving each flag's label. Checks left out as impossible
    /// have none.
    pub fn rows(
        &self,
        noted: &Noted,
        spots: &[Spot],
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
                mark: noted.marks.get(&spot.hash).cloned(),
                status: match standing {
                    Some(s) => s.status(spot.hash, checked),
                    None if checked => CheckStatus::Done,
                    None => CheckStatus::Unknown,
                },
                age: standing.and_then(|s| s.age(spot.hash)),
                first: standing.and_then(|s| s.first(spot.hash)),
                by: self.by(spot.hash),
                ticked: noted.ticks.get(&spot.hash).copied(),
                hint: (!checked)
                    .then(|| self.hints.get(&spot.hash).cloned())
                    .flatten(),
                got: Got::of(&ItemName::of(&spot.item)),
                unshuffled: false,
            }
        };
        // A check generation left as impossible is no row.
        let shown = spots.iter().filter(|s| !s.impossible);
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
    use oot_api::Check;

    use super::*;
    use crate::inventory::Glyph;
    use crate::known::{actor, item};

    /// Mido's House, front left to far right, and each chest's flag.
    pub(super) const MIDO: [(u64, u32); 4] = [
        (Check::KFMidosTopRightChest.hash(), 0xc8643846),
        (Check::KFMidosBottomRightChest.hash(), 0x467020fd),
        (Check::KFMidosBottomLeftChest.hash(), 0x316d8a20),
        (Check::KFMidosTopLeftChest.hash(), 0xf870d00b),
    ];

    pub(super) fn spot(hash: u64) -> Spot {
        Spot {
            hash,
            ..Default::default()
        }
    }

    /// A seed's report with `spots`.
    fn holding(spots: Vec<Spot>) -> Report {
        Report {
            spots,
            ..crate::generate::fixture::report(0)
        }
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

    fn arrived(dungeon: Dungeon) -> u32 {
        murmur3(reveal::flag(dungeon))
    }

    #[test]
    fn a_door_is_revealed_by_the_bool_of_the_dungeon_behind_it() {
        let mut t = Tracker::default().with_doors(&swapped());
        let report = crate::generate::Report {
            entrances: swapped(),
            ..crate::generate::fixture::report(7)
        };
        let picks = BTreeMap::from([("deku-tree".into(), "deku-tree".into())]);
        let noted = &Noted {
            picks: &picks,
            ..Noted::NONE
        };
        let rows = t.door_rows(noted, &report);
        assert_eq!(rows[0].found, None);
        assert_eq!(rows[0].behind, "fire-temple", "dev mode sees past it");
        assert_eq!(rows[0].pick.as_deref(), Some("deku-tree"));
        let flips = t.change(&bool_(arrived(Dungeon::FireTemple), "false -> true"));
        assert!(flips.doors && flips.checked.is_empty());
        let rows = t.door_rows(noted, &report);
        assert_eq!(rows[0].found.as_deref(), Some("fire-temple"));
        assert_eq!(rows[0].pick, None, "a revealed door ignores its pick");
        assert_eq!(rows[1].found, None);
        assert!(
            !t.change(&bool_(arrived(Dungeon::FireTemple), "false -> true"))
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
            ..crate::generate::fixture::report(7)
        };
        let mut t = Tracker::default()
            .with_doors(&report.entrances)
            .with_hints(&report);
        let picks = BTreeMap::from([("deku-tree".into(), "deku-tree".into())]);
        let rows = |t: &Tracker, read: &BTreeSet<String>| {
            let noted = Noted {
                picks: &picks,
                read,
                ..Noted::NONE
            };
            t.door_rows(&noted, &report)
        };
        let none = BTreeSet::new();
        let unread = rows(&t, &none);
        assert!(unread.iter().all(|r| r.hinted.is_none()));
        assert_eq!(unread[0].known(), Some("deku-tree"), "the pick");
        // Read by a click: the way and its way back.
        let read = rows(&t, &BTreeSet::from(["FakeStone_01".into()]));
        assert_eq!(read[0].hinted.as_deref(), Some("fire-temple"));
        assert_eq!(read[0].known(), Some("fire-temple"), "over the pick");
        assert_eq!(read[1].hinted.as_deref(), Some("deku-tree"));
        // Read in the game.
        let bool = murmur3(crate::hints::read_flag("FakeStone_01"));
        assert_eq!(t.change(&bool_(bool, "false -> true")).read.len(), 1);
        assert!(rows(&t, &none)[0].hinted.is_some());
        t.change(&bool_(arrived(Dungeon::FireTemple), "false -> true"));
        let found = rows(&t, &none);
        assert_eq!(found[0].hinted, None, "a revealed door ignores its hint");
        assert_eq!(found[0].known(), Some("fire-temple"));
    }

    #[test]
    fn a_save_reveals_the_doors_link_has_been_through() {
        let mut t = Tracker::default().with_doors(&swapped());
        let deku = arrived(Dungeon::DekuTree);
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
        let report = holding(vec![spot(MIDO[2].0), spot(1), spot(9)]);
        let marks = BTreeMap::from([(1, Mark::Skipped)]);
        let noted = Noted {
            marks: &marks,
            ..Noted::NONE
        };
        let label = |f| (f == MIDO[2].1).then(|| "by the bed".to_owned());
        let rows = t.rows(&noted, &report.spots, None, label);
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
            item::OBJ_RUPEE_GREEN.get(),
        ];
        let spots = (items.iter().enumerate())
            .map(|(n, item)| Spot {
                item: item.to_string(),
                ..spot(n as u64 + 1)
            })
            .collect();
        let report = holding(spots);
        let rows = t.rows(&Noted::NONE, &report.spots, None, |_| None);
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
        let report = holding(vec![spot(1), gone]);
        let rows = mido().rows(&Noted::NONE, &report.spots, None, |_| None);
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
        let report = holding(vec![spot(MIDO[2].0), spot(1), spot(9)]);
        let rows = t.rows(&Noted::NONE, &report.spots, None, |_| None);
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
        let report = holding(vec![spot(MIDO[2].0)]);
        let ticks = BTreeMap::from([(MIDO[2].0, 100)]);
        let noted = Noted {
            ticks: &ticks,
            ..Noted::NONE
        };
        let row = |t: &Tracker| {
            let r = &t.rows(&noted, &report.spots, None, |_| None)[0];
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
        let known = |hash| Flag::Bool(murmur3(crate::picked::known_flag(hash)));
        // A pot is known-able; a chest is not.
        assert_eq!(t.known.get(&1), Some(&known(1)));
        assert!(!t.known.contains_key(&2));
        // The known Bool is watched, so the pot's break reaching it marks
        // the check known, once.
        let hash = murmur3(crate::picked::known_flag(1));
        let flips = t.change(&bool_(hash, "false -> true"));
        assert!(flips.known && t.known().iter().eq([&1]));
        assert!(!t.change(&bool_(hash, "false -> true")).known);
        // The row shows it known, and the chest's never is.
        let report = holding(spots.to_vec());
        let rows = t.rows(&Noted::NONE, &report.spots, None, |_| None);
        let known: Vec<bool> = rows.iter().map(|r| r.known).collect();
        assert_eq!(known, [true, false]);
        // An older save, from before the break, takes the mark back.
        assert!(t.load(|_| false).known && t.known().is_empty());
    }

    #[test]
    fn a_shop_slot_is_known_by_its_own_bool() {
        // Matching a holder to its cell needs the game's names.
        if crate::game::dev_dump().is_none() {
            return;
        }
        let romfs = crate::game::dev_dump().unwrap();
        let gd = GameData::load(&romfs).unwrap();
        let slot = crate::shops::slots(&romfs)
            .unwrap()
            .into_iter()
            .find(|s| s.number == 1)
            .unwrap();
        let shelf = Spot {
            hash: slot.hash(),
            holder: slot.holder(),
            ..Default::default()
        };
        let spots = [shelf];
        // Nothing breaks and nothing lies in the open at a shelf, so a shop
        // slot is known only by a Bool of its own.
        assert!(!crate::picked::known_at(&slot.holder()));
        let mut t = Tracker::new(&gd, &spots).unwrap();
        // A shop slot is known-able, so its Bool is watched and marks its row.
        let hash = murmur3(crate::picked::known_flag(slot.hash()));
        assert_eq!(
            t.known.get(&slot.hash()),
            Some(&Flag::Bool(hash)),
            "{}",
            slot.holder()
        );
        let flips = t.change(&bool_(hash, "false -> true"));
        assert!(flips.known && t.known().iter().eq([&slot.hash()]));
        let report = holding(spots.to_vec());
        let rows = t.rows(&Noted::NONE, &report.spots, None, |_| None);
        assert!(rows[0].known);
    }
}
