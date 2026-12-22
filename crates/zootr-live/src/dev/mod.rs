//! The dev panel's commands for the running game. A teleport, an age
//! switch, the time of day, a quest step, an item to give, an event to
//! start and a warp beside an actor are left in the hook's mailbox, which runs them on Link's next
//! update (see `zootr_hook::Mailbox`). The state, set and an actor's hide are plain reads and
//! writes through [`live`].

use std::fmt;
use std::mem::offset_of;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail, ensure};
use serde::Serialize;
use zootr_hook::rescue::ARRIVAL;
use zootr_hook::{Ask, GUARD, Mailbox, NAME, Notice, Outcome, Shared, switches};

use crate::ammo;
use crate::checks::Swap;
use crate::game::Release;
use crate::gamedata::GameData;
use crate::known::{Name, field, flag, item, scene};
use crate::live::{self, Game, Main, Memory};
use crate::patch;

pub mod aged;
pub mod aim;
mod arrivals;
pub mod arrive;
pub mod body;
pub mod checked;
pub mod climb;
pub mod clock;
pub mod collect;
mod common;
pub mod event;
pub mod evidence;
pub mod fight;
mod give;
mod here;
mod hide;
pub mod hold;
mod items;
pub mod moves;
pub mod ocarina;
mod place;
pub mod push;
pub mod quest;
mod redirect;
mod rescue;
mod setup;
pub mod shortcut;
pub mod slay;
pub mod stand;
pub mod status;
mod switch;
pub use status::Switch;
pub mod teleport;
pub mod timing;
mod warp;

pub use arrivals::{Arrival, arrivals};
pub use common::{Common, CommonGroup, CommonName, common};
pub use event::Started;
pub use give::Ungiven;
use give::{Grant, KeyCounter, gift, grants, key_counter};
pub use hide::Near;
pub use place::{Place, UnknownPlace, known, other_age, places, spots, twin};
pub use redirect::REDIRECT_WAIT;
pub use setup::{
    APPLY, Applied, Goal, Halted, NoSpot, Value, goal_line, near, refusals, refused, value,
    value_shown,
};
pub(crate) use slay::distance;
pub use slay::{BUDGET, Fate, Foe, Lines, Quarry, Slain, WITHIN, enemies, hunted};
pub use switch::{Stick, Switches};

// The mark on an error that came after a give reached Link, which is the
// AP client's to read.
pub use crate::ap::client::Landed;

/// The arrival event a teleport plays. Some areas may want their own.
const ARRIVE: &Name = scene::SY_BANC_CHANGE_ARRIVE;
/// Link's yaw (GameData, unnamed).
const LINK_YAW: u32 = 0x1ea93bd8;
/// The Iron Boots on (a Bool): Link sinks, and the HUD shows them. A
/// member of `PlayerStatus` no name table names, found by putting them on
/// from the menu (Mac, 2026-11-17).
const BOOTS_ON: &str = "#a6719419";
/// How long Link has to pick a request up.
const WAIT: Duration = Duration::from_secs(3);
/// How long a played event has to start before it's reported as not.
const PLAY_WAIT: Duration = Duration::from_secs(3);
/// An age swap in place takes about 2 s, 20 at worst (made, given up,
/// made again).
const SWAP_WAIT: Duration = Duration::from_secs(25);
/// The least time between looks for the hook's answer.
const POLL: Duration = Duration::from_millis(20);
/// GameData names the state reads.
const MAP: &Name = flag::SEQUENCE_CURRENT_BANC;
const IS_CHILD: &Name = flag::SEQUENCE_IS_CHILDHOOD;
const LOADING: &Name = flag::SEQUENCE_IS_LOADING_BANC;
/// Set as the title's menu opens.
const TITLE: &Name = flag::UI_DEBUG_IS_OPENED_TITLE;
/// The item the last get window named.
const SHOWN: &Name = flag::UI_MESSAGE_TARGET_ACTOR_NAME;
/// The event manager's playing event.
const PLAYING: u64 = 104;
/// How long a quest step's or grant's event gets to finish, and how often to look. The
/// first look waits a little, since the event starts after the request.
const SETTLE: Duration = Duration::from_secs(10);
/// How long a teleport gets to land and its arrival to end.
const LAND: Duration = Duration::from_secs(30);
const TICK: Duration = Duration::from_millis(100);

/// What the game is doing, as far as a teleport cares, and the dev
/// switches it holds.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename = "DevState")]
pub struct State {
    pub map: String,
    pub child: bool,
    pub loading: bool,
    /// An event is playing.
    pub event: bool,
    pub switches: Switches,
}

/// A request for the hook.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    /// Land at a place, playing an arrival event there, else the usual one.
    Teleport(Place, Option<String>),
    /// Switch age and land at a place, as [`Request::Teleport`] does.
    Age(Place, Option<String>),
    /// Switch age where Link stands, with no area load.
    AgeHere,
    Time(u32),
    /// Move a quest to one of its steps.
    Step(String, String),
    /// Grant an item actor, equipped or not, as the game does.
    Give(String, bool),
    /// Take one of an item actor, as the game takes a sold mask.
    Take(String),
    /// Grant the level of the actor's progressive line Link needs next, or
    /// with a swap, its `then` until Link owns what fires it.
    GiveLevel(String, Option<Swap>),
    /// Start an event by name, with Link as its starter.
    Play(String),
    /// Move Link to a point of the current map, and turn him to a yaw.
    Warp([f32; 3], Option<f32>),
    /// Where Link stands.
    Where,
    /// A received item's banner, with the popup for the item actor of a
    /// [`Notice::Item`]. Its words are GameData: see [`Dev::notice`].
    Notice(String, Notice),
}

/// Why the hook refused a request while an event plays.
pub const EVENT_PLAYING: &str = "an event is playing";

/// The hook refused a request because an event is playing: a typed
/// failure of [`Dev::ask`], its words [`EVENT_PLAYING`].
#[derive(Debug)]
pub struct EventPlaying;

impl fmt::Display for EventPlaying {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(EVENT_PLAYING)
    }
}

impl std::error::Error for EventPlaying {}

/// Link never picked a request up, as in a paused game or a menu: a typed
/// failure of [`Dev::ask`].
#[derive(Debug)]
pub struct Unpicked;

impl fmt::Display for Unpicked {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("Link didn't pick the request up. Is the game paused or in a menu?")
    }
}

impl std::error::Error for Unpicked {}
/// What a request the event manager answered 0 to did.
const UNANSWERED: &str = "sent, but the event manager answered 0";
/// How [`Dev::go_as`] fails when the game ignores the teleport, as it
/// does right after a save loads.
pub const NOT_TAKEN: &str = "the game didn't take the teleport";
/// How [`Dev::land`] fails: the game took the teleport and never moved,
/// as it does after some scenes a `Play` request started.
pub const NEVER_LANDED: &str = "the teleport never landed";

/// The error for a refusal, or `None` when the hook did it.
fn refusal(outcome: Outcome) -> Option<anyhow::Error> {
    let why = match outcome {
        Outcome::Done | Outcome::Unanswered => return None,
        Outcome::Event => return Some(EventPlaying.into()),
        Outcome::Soon => format!("another teleport in the last {GUARD} s"),
        Outcome::NoGame => "the game isn't up yet".into(),
        Outcome::Loading => "a map is loading".into(),
        Outcome::NotBuilt => "the request didn't take its arguments".into(),
        Outcome::NoAge => "the game has no age flag yet".into(),
        Outcome::NoClock => "there's no clock here".into(),
        Outcome::NoController => "Link's character controller isn't where the warp looks".into(),
        Outcome::NoResident => {
            "no area has loaded since the game started: go through a door".into()
        }
        Outcome::Stuck => "the new Link never came, so Link went back to his age".into(),
        Outcome::Unknown => {
            "the installed seed's hook is older than this request: install a seed built since"
                .into()
        }
    };
    Some(anyhow!(why))
}

/// The request's three names, each NUL padded to the mailbox's size.
fn names(texts: [&str; 3]) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(3 * NAME);
    for (i, name) in texts.into_iter().enumerate() {
        ensure!(name.len() < NAME, "{name} is over {} bytes", NAME - 1);
        out.extend(name.bytes());
        out.resize((i + 1) * NAME, 0);
    }
    Ok(out)
}

/// The running game, with our hook in it.
pub struct Dev<M = Game> {
    game: M,
    global: u64,
    main: Main,
    /// Held while a request is in the mailbox: the app asks from several
    /// threads (the maps' polls, the dev panel), and two at once would
    /// each count the other's answer as theirs.
    asking: Mutex<()>,
}

impl Dev<Game> {
    pub fn new(game: Game) -> Result<Self> {
        let (global, release) = (game.global(), game.release());
        Self::with(game, global, release)
    }
}

impl<M: Memory> Dev<M> {
    /// The game in `game`, built as `release`, whose GameData global is at
    /// `global`.
    pub fn with(game: M, global: u64, release: Release) -> Result<Self> {
        let hook = patch::Hook::of(release);
        // The GameData global sits at a fixed place in `main`.
        let main = Main::new(global - u64::from(hook.build.got.gamedata), release);
        let (at, _) = (hook.into_hook(hook.build.entries.link_update))
            .context("Link's update has no hook")?;
        let want = hook.site(at).context("Link's update has no hook site")?;
        ensure!(
            game.read(main.at(at), want.len())? == want,
            "the dev panel's hook isn't in this {} game. Reinstall the seed, then restart the game",
            release.name()
        );
        Ok(Self::unchecked(game, main))
    }

    /// The game in `game` with `main` at `main`, its hook taken on trust.
    fn unchecked(game: M, main: Main) -> Self {
        Self {
            game,
            global: main.at(main.build.got.gamedata),
            main,
            asking: Mutex::new(()),
        }
    }

    /// Where the hook's mailbox sits.
    fn mailbox(&self) -> u64 {
        self.main.shared(offset_of!(Shared, dev))
    }

    pub fn game(&self) -> &M {
        &self.game
    }

    pub fn global(&self) -> u64 {
        self.global
    }

    fn value(&self, name: &str) -> Result<Vec<u8>> {
        self.value_of(live::hash(name)?)
    }

    fn value_of(&self, hash: u32) -> Result<Vec<u8>> {
        live::value(&self.game, self.global, hash)
    }

    /// Link's yaw in radians: he faces `(sin, 0, cos)` of it.
    pub fn yaw(&self) -> Result<f32> {
        let bytes = self.value_of(LINK_YAW)?;
        ensure!(bytes.len() == 4, "Link's yaw is {} bytes", bytes.len());
        Ok(floats::<1>(&bytes)[0])
    }

    /// Whether Link wears the Iron Boots.
    pub fn boots(&self) -> Result<bool> {
        self.flag(BOOTS_ON)
    }

    /// Link's hearts now, in quarters.
    pub fn hearts(&self) -> Result<i32> {
        let bytes = self.value_of(switches::HEARTS)?;
        let quarters = bytes.get(..4).context("Link's hearts are under 4 bytes")?;
        Ok(i32::from_le_bytes(quarters.try_into()?))
    }

    /// The dungeons with a map whose map Link hasn't found, by their
    /// `DungeonInfo` member (also their map's name).
    pub fn maps_unfound(&self) -> Result<Vec<&'static str>> {
        let mut unfound = vec![];
        for dungeon in crate::map_copies::DUNGEONS {
            let flag = crate::keys::dungeon_flag(dungeon, crate::keys::IS_GET_MAP);
            if !self.flag(&flag)? {
                unfound.push(dungeon.get());
            }
        }
        Ok(unfound)
    }

    /// Those of `areas`, by location name, that Link hasn't visited: the
    /// pause map leaves them out. An area with no visit flag (a boss's
    /// stage) is left out of the answer.
    pub fn unvisited<'a>(&self, areas: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
        let visited = |area: &str| self.flag(&format!("{}.{area}", field::IS_VISIT_LOCATION));
        (areas.into_iter())
            .filter(|area| matches!(visited(area), Ok(false)))
            .collect()
    }

    /// Whether Link holds what `key` (`inventory::held_key`'s) counts.
    pub fn holds(&self, gd: &GameData, key: u32) -> Result<bool> {
        let value = live::read(&self.game, gd, self.global, key)?;
        Ok(!matches!(value.as_str(), "false" | "0" | ""))
    }

    fn flag(&self, name: &str) -> Result<bool> {
        Ok(self.value(name)?[0] & 1 == 1)
    }

    /// The item the last get window named, until another names one.
    pub fn shown(&self) -> Result<String> {
        let shown = self.value(SHOWN)?;
        let shown = shown.split(|&b| b == 0).next().unwrap_or_default();
        Ok(String::from_utf8_lossy(shown).into())
    }

    /// Whether the title's menu has opened, so it takes buttons.
    pub fn title_open(&self) -> Result<bool> {
        self.flag(TITLE)
    }

    /// Whether Link is a child.
    pub fn child(&self) -> Result<bool> {
        self.flag(IS_CHILD)
    }

    /// The map Link is in.
    pub fn map(&self) -> Result<String> {
        let map = self.value(MAP)?;
        let map = map.split(|&b| b == 0).next().unwrap_or_default();
        Ok(String::from_utf8_lossy(map).into())
    }

    pub fn state(&self) -> Result<State> {
        Ok(State {
            map: self.map()?,
            child: self.child()?,
            loading: self.flag(LOADING)?,
            event: self.event()?,
            switches: self.switches()?,
        })
    }

    /// Loading, in an event or arriving, so not in play: [`Dev::state`]'s
    /// two flags and the arrival, without the rest, for a look made often.
    /// The loading flag and the event slot are read in one pass.
    pub fn busy(&self) -> Result<bool> {
        let slot = [(self.events_slot(), 8)];
        let (loading, slot) =
            live::value_with(&self.game, self.global, live::hash(LOADING)?, &slot)?;
        Ok(loading[0] & 1 == 1 || self.event_under(u64::from_le_bytes(slot[0][..].try_into()?))?)
    }

    /// Where `main` keeps the pointer to the event manager's slot.
    fn events_slot(&self) -> u64 {
        self.main.at(self.main.build.got.events)
    }

    /// An event plays, or the event manager isn't up yet.
    fn event(&self) -> Result<bool> {
        self.event_under(self.game.u64(self.events_slot())?)
    }

    /// [`Dev::event`], given the word the events slot holds. An arrival
    /// still waiting to start counts: its black outlives the map load, by
    /// ~130 ms on a fast drive and seconds on a slow one, and a request
    /// sent in it reaches the event manager before the arrival does (#1090).
    fn event_under(&self, slot: u64) -> Result<bool> {
        let events = self.game.u64(slot)?;
        if events == 0 || self.game.u64(events + PLAYING)? != 0 {
            return Ok(true);
        }
        let arrival = self.game.u64(events + ARRIVAL as u64)?;
        Ok(arrival != 0 && self.game.read(arrival, 1)?[0] != 0)
    }

    /// Spring an ice trap on Link: he freezes once he's free to. How many
    /// were waiting before it.
    pub fn freeze(&self) -> Result<u32> {
        let at = self.main.shared(offset_of!(Shared, traps));
        let waiting = self.game.u32(at)?;
        self.game.write(at, &(waiting + 1).to_le_bytes())?;
        Ok(waiting)
    }

    /// Leave `request` for the hook and wait for its answer: what it did,
    /// or an error in the words of its refusal.
    pub fn ask(&self, request: &Request) -> Result<&'static str> {
        let mut outcome = self.send(request)?;
        if outcome == Outcome::Soon {
            // The hook keeps teleports `GUARD` s apart: wait it out once.
            std::thread::sleep(Duration::from_secs(GUARD));
            outcome = self.send(request)?;
        }
        if let Some(refused) = refusal(outcome) {
            return Err(refused);
        }
        Ok(match (request, outcome) {
            (_, Outcome::Unanswered) => UNANSWERED,
            (Request::Time(_), _) => "set",
            (Request::Step(..) | Request::Give(..) | Request::GiveLevel(..), _) => "ran",
            (Request::Warp(..), _) => "warped",
            (Request::Where, _) => "found",
            (Request::Notice(..), _) => "shown",
            (Request::AgeHere, _) => "swapped in place",
            _ => "sent",
        })
    }

    /// Hand `request` to the hook and wait for its answer.
    fn send(&self, request: &Request) -> Result<Outcome> {
        let _one = self.asking.lock().unwrap_or_else(PoisonError::into_inner);
        let mail = self.mailbox();
        let field = |off: usize| mail + off as u64;
        let (ask, hour, texts) = match request {
            Request::Teleport(p, arrive) | Request::Age(p, arrive) => {
                let ask = match request {
                    Request::Age(..) => Ask::Age,
                    _ => Ask::Teleport,
                };
                let arrive = arrive.as_deref().unwrap_or(ARRIVE);
                (ask, 0, Some([&*p.map, &p.spot, arrive]))
            }
            Request::Time(h) => {
                ensure!(*h < 24, "an hour is 0 to 23");
                (Ask::Time, *h, None)
            }
            Request::Step(challenge, step) => (Ask::Step, 0, Some([&**challenge, step, ""])),
            Request::Give(actor, equip) => (Ask::Give, u32::from(*equip), Some([&**actor, "", ""])),
            Request::Take(actor) => (Ask::Take, 0, Some([&**actor, "", ""])),
            Request::GiveLevel(actor, swap) => {
                let (check, then) = swap.map_or(("", ""), |s| (s.check, ammo::WITHOUT.get()));
                (Ask::GiveLevel, 0, Some([&**actor, check, then]))
            }
            Request::Play(event) => (Ask::Play, 0, Some([&**event, "", ""])),
            Request::Warp(..) => (Ask::Warp, 0, None),
            Request::Where => (Ask::Where, 0, None),
            Request::AgeHere => (Ask::AgeHere, 0, None),
            Request::Notice(actor, kind) => (Ask::Notice, *kind as u32, Some([&**actor, "", ""])),
        };
        // The request's fields go in with the read of `asked`, then
        // `asked` alone, since that write is what tells the hook to act.
        let mut writes = Vec::new();
        if let Some(texts) = texts {
            writes.push((field(offset_of!(Mailbox, map)), names(texts)?));
        }
        if let Request::Warp(at, yaw) = request {
            writes.push((
                field(offset_of!(Mailbox, at)),
                at.map(f32::to_le_bytes).concat(),
            ));
            let facing = yaw.map_or([f32::NAN; 2], |y| [y.sin(), y.cos()]);
            writes.push((
                field(offset_of!(Mailbox, facing)),
                facing.map(f32::to_le_bytes).concat(),
            ));
        }
        let words = [ask as u32, hour].map(u32::to_le_bytes).concat();
        writes.push((field(offset_of!(Mailbox, ask)), words));
        let writes: Vec<_> = writes.iter().map(|(at, b)| (*at, &b[..])).collect();
        let read = self
            .game
            .batch(&writes, &[(field(offset_of!(Mailbox, asked)), 4)])?;
        let asked = u32::from_le_bytes(read[0][..].try_into()?) + 1;
        self.game
            .write(field(offset_of!(Mailbox, asked)), &asked.to_le_bytes())?;
        // `answered` and `outcome` sit side by side: one read for both.
        let (answered, outcome) = (offset_of!(Mailbox, answered), offset_of!(Mailbox, outcome));
        let start = Instant::now();
        let wait = match request {
            // The new Link's model loads first, and he may be made twice.
            Request::AgeHere => SWAP_WAIT,
            _ => WAIT,
        };
        loop {
            let polled = Instant::now();
            let both = self.game.read(field(answered), outcome + 4 - answered)?;
            let word =
                |at: usize| u32::from_le_bytes(both[at - answered..][..4].try_into().unwrap());
            if word(answered) == asked {
                return Outcome::from_word(word(outcome))
                    .context("the hook gave an unknown answer");
            }
            if start.elapsed() > wait {
                // Should Link pick it up later, the hook refuses it.
                self.game.write(field(offset_of!(Mailbox, ask)), &[0; 4])?;
                return Err(Unpicked.into());
            }
            // A read over a bridge waits a frame already.
            std::thread::sleep(POLL.saturating_sub(polled.elapsed()));
        }
    }

    /// Teleport to `place`, switching age first when it's the other age's.
    pub fn go(&self, place: &Place) -> Result<&'static str> {
        self.go_as(place, None)
    }

    /// Go to `place` as `child` when given, else as its map's age. A map
    /// that names no age (a dungeon) keeps Link's unless `child` says.
    /// A teleport the event manager answers 0 to leaves Link where he is,
    /// and an age switch's flag flipped (the hook keeps it), so the flag
    /// goes back and it fails as [`NOT_TAKEN`].
    pub fn go_as(&self, place: &Place, child: Option<bool>) -> Result<&'static str> {
        self.arrive(place, child, None)
    }

    /// [`Dev::go_as`], playing the event `arrive` names as Link lands, else
    /// the usual one.
    pub fn arrive(
        &self,
        place: &Place,
        child: Option<bool>,
        arrive: Option<&str>,
    ) -> Result<&'static str> {
        let was = self.child()?;
        let arrive = arrive.map(str::to_owned);
        let request = match child.or(place.child()) {
            Some(child) if child != was => Request::Age(place.clone(), arrive),
            _ => Request::Teleport(place.clone(), arrive),
        };
        let done = self.ask(&request)?;
        if done == UNANSWERED {
            if matches!(request, Request::Age(..)) {
                live::set(
                    &self.game,
                    self.global,
                    live::hash(IS_CHILD)?,
                    &was.to_string(),
                )?;
            }
            bail!("{NOT_TAKEN} to {place}");
        }
        Ok(done)
    }

    /// Give Link `count` of an item, as `zootr give` does: the game's own
    /// grant once, then the count written over its stock. The Scarecrow's
    /// Song comes with a melody and its take ([`ocarina::tune`]).
    /// A dungeon key given in its dungeon is also counted there, as a
    /// chest's would be ([`setup::key_counter`]). A line's id
    /// (`Rando_Progressive_Hookshot`) or word gives `count` levels, each the
    /// one Link needs next, and a start word the item it stands for.
    pub fn give(&self, gd: &GameData, actor: &str, count: i32) -> Result<()> {
        let gift = gift(gd, actor, count)?;
        if gift.level {
            // A line gives the level Link needs next, as a chest does.
            return self.grant(gift.grants, true).map(drop);
        }
        let counter = key_counter(&self.state()?.map, actor);
        let before = match &counter {
            Some(KeyCounter::Small(name)) => self.int(name)?,
            _ => 0,
        };
        self.grant(gift.grants, false)?;
        let (name, value) = match counter {
            None => return Ok(()),
            Some(KeyCounter::Boss(name)) => (name, "true".to_owned()),
            // Only what the grant didn't count already.
            Some(KeyCounter::Small(name)) if self.int(&name)? >= before + count => return Ok(()),
            Some(KeyCounter::Small(name)) => (name, (before + count).to_string()),
        };
        live::set(&self.game, self.global, live::hash(&name)?, &value)
    }

    /// The Int named `name`.
    fn int(&self, name: &str) -> Result<i32> {
        Ok(i32::from_le_bytes(self.value(name)?[..4].try_into()?))
    }

    /// One of an item a seed deals, as a chest gives it: a progressive
    /// line's at the level Link needs next, ammo as a red rupee until Link
    /// owns what fires it. The deal vouches for the item, so unlike
    /// [`Dev::give`] it isn't checked against the pouch. Says what Link
    /// got: the level, or the swap's item.
    pub fn give_level(&self, actor: &str) -> Result<String> {
        let got = self.grant(grants(actor), true)?;
        Ok(got.unwrap_or_else(|| actor.to_owned()))
    }

    /// Run `jobs`, and say what the first game grant gave. An error after
    /// one reached Link is marked [`Landed`].
    fn grant(&self, jobs: Vec<Grant>, level: bool) -> Result<Option<String>> {
        let (mut got, mut landed) = (None, false);
        let ran = (jobs.into_iter())
            .try_for_each(|job| self.grant_one(job, level, &mut got, &mut landed));
        match ran {
            Err(e) if landed => Err(e.context(Landed)),
            ran => ran.map(|()| got),
        }
    }

    /// One of [`Dev::grant`]'s jobs. Sets `landed` once the hook runs it.
    fn grant_one(
        &self,
        job: Grant,
        level: bool,
        got: &mut Option<String>,
        landed: &mut bool,
    ) -> Result<()> {
        let (actor, equip) = match job {
            Grant::Game(actor, equip) => (actor, equip),
            Grant::Stock(hash, count) => {
                return live::set(&self.game, self.global, hash, &count.to_string());
            }
        };
        let leveled = level && !equip;
        let request = match leveled {
            true => Request::GiveLevel(actor.clone(), ammo::swap(&actor, Default::default())),
            false => Request::Give(actor.clone(), equip),
        };
        self.ask(&request)?;
        *landed = true;
        // Every path that gives the Scarecrow's Song records its melody,
        // and the take the card replays.
        if actor == item::MELODY_SCARECROW_SONG.get() {
            use zootr_hook::ui::songs::{SCARECROW_MELODY, SCARECROW_TAKE};
            live::set(&self.game, self.global, SCARECROW_MELODY, &ocarina::tune())?;
            live::set(&self.game, self.global, SCARECROW_TAKE, &ocarina::take())?;
        }
        let given = match leveled {
            true => self.given()?,
            false => None,
        };
        got.get_or_insert(given.unwrap_or(actor));
        self.settle()
    }

    /// The item a level give gave, as the hook wrote it back, or `None`
    /// when it wrote nothing (a hook from before the write-back).
    fn given(&self) -> Result<Option<String>> {
        let at = self.mailbox() + offset_of!(Mailbox, arrive) as u64;
        let raw = self.game.read(at, NAME)?;
        let name = raw.split(|&b| b == 0).next().unwrap_or_default();
        Ok((!name.is_empty()).then(|| String::from_utf8_lossy(name).into_owned()))
    }

    /// Show `shown`'s banner: write the GameData its words read, then ask
    /// the hook for it.
    pub fn notice(&self, shown: &crate::notice::Shown) -> Result<()> {
        for (name, value) in shown.gamedata() {
            live::set(&self.game, self.global, live::hash(name)?, &value)?;
        }
        self.ask(&Request::Notice(shown.item.clone(), shown.kind))
            .map(drop)
    }

    /// Wait for a teleport to land in `map` and its arrival event to end.
    /// The flags alone read quiet for a moment while the screen fades out,
    /// so the map has to be the new one too.
    pub fn land(&self, map: &str) -> Result<()> {
        self.land_holding(map, || Ok(()))
    }

    /// [`Dev::land`], running `hold` at every look until Link lands. A value
    /// the load resets, written again while it loads, is there when the
    /// map's actors spawn and read it.
    pub fn land_holding(&self, map: &str, mut hold: impl FnMut() -> Result<()>) -> Result<()> {
        std::thread::sleep(Duration::from_secs(1));
        let mut last = None;
        let busy = || {
            hold()?;
            let s = self.state()?;
            let busy = s.loading || s.event || s.map != map;
            last = Some(s);
            Ok(busy)
        };
        let landed = wait_while(busy, LAND, TICK);
        landed.with_context(|| match &last {
            Some(s) => format!("{NEVER_LANDED} in {map}: {}", busy_with(s, map)),
            None => format!("{NEVER_LANDED} in {map}"),
        })
    }

    /// Where Link stands.
    pub fn link(&self) -> Result<[f32; 3]> {
        self.ask(&Request::Where)?;
        let at = self.mailbox() + offset_of!(Mailbox, link) as u64;
        Ok(floats(&self.game.read(at, 12)?))
    }

    /// Wait for the event a quest step or a grant started to end, so the
    /// next request isn't refused for it.
    fn settle(&self) -> Result<()> {
        std::thread::sleep(TICK);
        wait_while(|| self.event(), SETTLE, TICK).context("the request's event never ended")
    }

    /// Run quest `challenge`'s `step` through the quest system, and wait
    /// for its event to end. The hook's word for it.
    pub fn step(&self, challenge: &str, step: &str) -> Result<&'static str> {
        let done = self.ask(&Request::Step(challenge.into(), step.into()))?;
        self.settle()?;
        Ok(done)
    }
}

/// The first `N` little endian floats of `bytes`, which holds at least
/// that many.
fn floats<const N: usize>(bytes: &[u8]) -> [f32; N] {
    core::array::from_fn(|i| f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap()))
}

/// What still holds a teleport to `map` off, by the last look.
fn busy_with(s: &State, map: &str) -> String {
    let mut why = Vec::new();
    if s.loading {
        why.push("loading".to_owned());
    }
    if s.event {
        why.push("an event playing".to_owned());
    }
    if s.map != map {
        why.push(format!("Link in {}", s.map));
    }
    why.join(", ")
}

/// Poll `busy` every `tick` until it's false, or fail after `limit`.
fn wait_while(
    mut busy: impl FnMut() -> Result<bool>,
    limit: Duration,
    tick: Duration,
) -> Result<()> {
    let start = Instant::now();
    while busy()? {
        ensure!(start.elapsed() <= limit, "still busy after {limit:?}");
        std::thread::sleep(tick);
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::known::{item, map};
    use crate::live::tests::Fake;
    use oot_api::GotoHyruleCastle;

    /// A mailbox the fake hook answers once `asked` is written, noting
    /// each write's field. A write below the mailbox (a GameData value) is
    /// noted by nothing.
    pub(super) struct Hook(
        pub(super) Fake,
        pub(super) u64,
        pub(super) std::cell::RefCell<Vec<usize>>,
    );

    impl Memory for Hook {
        fn read(&self, at: u64, len: usize) -> Result<Vec<u8>> {
            self.0.read(at, len)
        }

        fn write(&self, at: u64, data: &[u8]) -> Result<()> {
            let Some(field) = at.checked_sub(self.1).map(|f| f as usize) else {
                return self.0.write(at, data);
            };
            self.2.borrow_mut().push(field);
            self.0.write(at, data)?;
            if field == offset_of!(Mailbox, asked) {
                let outcome = self.1 + offset_of!(Mailbox, outcome) as u64;
                self.0
                    .write(outcome, &(Outcome::Done as u32).to_le_bytes())?;
                self.0
                    .write(self.1 + offset_of!(Mailbox, answered) as u64, data)?;
            }
            Ok(())
        }
    }

    /// A dev whose hook answers every request, over a fake game.
    pub(super) fn hooked() -> Dev<Hook> {
        hooked_with(|_| Vec::new())
    }

    /// Where the fakes load `main`, built as `release`.
    pub(super) fn fake_main(release: Release) -> Main {
        Main::new(0x10_0000, release)
    }

    /// [`hooked`] over `game`, a fake game whose GameData global is at
    /// `global`.
    pub(super) fn hooked_game(game: Fake, global: u64) -> Dev<Hook> {
        Dev {
            global,
            ..hooked_with(|_| game.blocks())
        }
    }

    /// [`hooked`], with the blocks of memory `blocks` gives from `main`
    /// beside the mailbox.
    pub(super) fn hooked_with(blocks: impl FnOnce(Main) -> Vec<(u64, Vec<u8>)>) -> Dev<Hook> {
        hooked_on(Release::V111, blocks)
    }

    /// [`hooked_with`] on a game built as `release`.
    fn hooked_on(release: Release, blocks: impl FnOnce(Main) -> Vec<(u64, Vec<u8>)>) -> Dev<Hook> {
        let main = fake_main(release);
        let mail = main.shared(offset_of!(Shared, dev));
        let mut blocks = blocks(main);
        blocks.insert(0, (mail, vec![0; size_of::<Mailbox>()]));
        Dev::unchecked(Hook(Fake::new(blocks), mail, Default::default()), main)
    }

    /// A game holding `release`'s hook at its own site, or zeros there
    /// without it, and its GameData global.
    pub(crate) fn with_hook(release: Release, hooked: bool) -> (Fake, u64) {
        let hook = patch::Hook::of(release);
        let main = fake_main(release);
        let (at, _) = hook.into_hook(hook.build.entries.link_update).unwrap();
        let mut site = hook.site(at).unwrap();
        if !hooked {
            site.fill(0);
        }
        let fake = Fake::new(vec![(main.at(at), site)]);
        (fake, main.at(hook.build.got.gamedata))
    }

    #[test]
    fn a_1_0_0_game_is_read_with_1_0_0s_offsets() {
        let (fake, global) = with_hook(Release::V100, true);
        let dev = Dev::with(fake, global, Release::V100).unwrap();
        assert_eq!(dev.main.base, 0x10_0000);
        let v100 = &patch::Hook::of(Release::V100).build;
        assert_eq!(
            dev.events_slot(),
            dev.main.base + u64::from(v100.got.events)
        );
        let (fake, global) = with_hook(Release::V100, true);
        assert!(Dev::with(fake, global, Release::V111).is_err());
    }

    #[test]
    fn a_game_without_the_hook_names_its_build() {
        let (fake, global) = with_hook(Release::V100, false);
        let err = Dev::with(fake, global, Release::V100).err().unwrap();
        assert!(err.to_string().contains("in this 1.0.0 game"), "{err}");
    }

    #[test]
    fn a_request_is_asked_only_once_its_fields_are_in() {
        let dev = hooked();
        let mail = dev.mailbox();
        let give = Request::Give("Item_FakeSword".into(), false);
        assert_eq!(dev.send(&give).unwrap(), Outcome::Done);
        assert_eq!(dev.send(&give).unwrap(), Outcome::Done);
        let fields = [
            offset_of!(Mailbox, map),
            offset_of!(Mailbox, ask),
            offset_of!(Mailbox, asked),
        ];
        assert_eq!(*dev.game.2.borrow(), [fields, fields].concat());
        assert_eq!(dev.game.u32(mail).unwrap(), 2);
    }

    /// A grant the hook ran, whose wait for its event fails after (here,
    /// the event manager can't be read), says it landed.
    #[test]
    fn an_error_after_a_grant_runs_says_it_landed() {
        let dev = hooked();
        let err =
            (dev.grant(vec![Grant::Game("Item_FakeSword".into(), false)], false)).unwrap_err();
        assert!(err.is::<Landed>(), "{err:#}");
    }

    #[test]
    fn names_fill_their_slots_and_refuse_overflow() {
        let bytes = names(["Map", "Spot", ARRIVE]).unwrap();
        assert_eq!(bytes.len(), 3 * NAME);
        assert_eq!(&bytes[..4], b"Map\0");
        assert_eq!(&bytes[NAME..NAME + 5], b"Spot\0");
        assert!(bytes[2 * NAME..].starts_with(ARRIVE.as_bytes()));
        let long = "M".repeat(NAME);
        assert!(names([&long, "Spot", ARRIVE]).is_err());
        let (quest, name) = crate::steps::named(GotoHyruleCastle::Step02);
        let step = names([&quest, &name, ""]).unwrap();
        assert_eq!(
            step[NAME..2 * NAME].split(|&b| b == 0).next(),
            Some(name.as_bytes())
        );
        assert!(step[2 * NAME..].iter().all(|&b| b == 0));
    }

    #[test]
    fn only_refusals_have_words() {
        assert!(refusal(Outcome::Done).is_none());
        assert!(refusal(Outcome::Unanswered).is_none());
    }

    #[test]
    fn a_teleport_that_never_lands_says_what_held_it() {
        let state = |map: &str, loading, event| State {
            map: map.into(),
            child: true,
            loading,
            event,
            switches: Switches::default(),
        };
        let home = state(map::KOKIRI_FOREST_CHILD, false, false);
        assert_eq!(
            busy_with(&home, map::GERUDO_FORTRESS_ADULT),
            format!("Link in {}", map::KOKIRI_FOREST_CHILD)
        );
        let there = state(map::GERUDO_FORTRESS_ADULT, true, true);
        assert_eq!(
            busy_with(&there, map::GERUDO_FORTRESS_ADULT),
            "loading, an event playing"
        );
        let event = refusal(Outcome::Event).unwrap();
        assert!(event.is::<EventPlaying>(), "{event}");
        assert_eq!(event.to_string(), "an event is playing");
        assert_eq!(
            refusal(Outcome::Soon).unwrap().to_string(),
            "another teleport in the last 8 s"
        );
    }

    #[test]
    fn a_request_nobody_picks_up_fails_as_unpicked() {
        let main = fake_main(Release::V111);
        let mail = main.shared(offset_of!(Shared, dev));
        let dev = Dev::unchecked(Fake::new(vec![(mail, vec![0; size_of::<Mailbox>()])]), main);
        let err = dev.link().unwrap_err();
        assert!(err.is::<Unpicked>(), "{err:#}");
        assert!(err.to_string().contains("paused or in a menu"), "{err}");
    }

    #[test]
    fn a_give_request_names_its_actor_and_flags_the_equip() {
        for release in [Release::V100, Release::V111] {
            a_give_request_on(release);
        }
    }

    fn a_give_request_on(release: Release) {
        let dev = hooked_on(release, |_| Vec::new());
        let mail = dev.mailbox();
        let give = Request::Give(item::SWORD_KOKIRI.to_string(), true);
        assert_eq!(dev.send(&give).unwrap(), Outcome::Done);
        let named = dev
            .game
            .read(mail + offset_of!(Mailbox, map) as u64, NAME)
            .unwrap();
        assert!(named.starts_with(format!("{}\0", item::SWORD_KOKIRI).as_bytes()));
        // The equip flag rides in the hour's word.
        let equip = mail + offset_of!(Mailbox, hour) as u64;
        assert_eq!(dev.game.u32(equip).unwrap(), 1);
    }

    #[test]
    fn waiting_ends_when_idle_and_fails_when_it_never_is() {
        let mut left = 3;
        let idle = || {
            left -= 1;
            Ok(left > 0)
        };
        wait_while(idle, Duration::from_secs(1), Duration::ZERO).unwrap();
        assert_eq!(left, 0);
        let err = wait_while(|| Ok(true), Duration::ZERO, Duration::from_millis(1));
        assert!(err.is_err());
        let err = wait_while(|| Err(anyhow!("gone")), Duration::ZERO, Duration::ZERO);
        assert_eq!(err.unwrap_err().to_string(), "gone");
    }
}
