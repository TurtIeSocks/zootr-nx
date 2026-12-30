//! The dev panel's commands for the running game. A teleport, an age
//! switch, the time of day, a quest step, an item to give, an event to
//! start and a warp beside an actor are left in the hook's mailbox, which runs them on Link's next
//! update (see `zootr_hook::Mailbox`). The state, set and an actor's hide are plain reads and
//! writes through [`live`].

use std::fmt;
use std::mem::offset_of;
use std::sync::Mutex;
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use serde::Serialize;
use zootr_hook::layout::At;
use zootr_hook::layout::world::EventManager;
use zootr_hook::{Mailbox, NAME, Shared};

use crate::live::{self, Game, Main, Memory};
use zootr_game::game::Release;
use zootr_game::gamedata::{self, GameData};
use zootr_game::known::{FlagName, ItemName, MapName, flag, item};
use zootr_game::saved::{self, Reads, Saved, Writes};
use zootr_ids::ammo;
use zootr_ids::pouch::Pouch;
use zootr_patch::patch;

pub mod aged;
pub mod aim;
mod arrivals;
pub mod arrive;
pub mod body;
pub(crate) mod calm;
pub mod camera;
pub mod checked;
pub mod climb;
pub mod clock;
pub mod collect;
mod common;
pub mod death;
pub mod event;
pub mod evidence;
pub mod fight;
mod give;
mod here;
mod hide;
pub mod hold;
mod items;
mod land;
pub mod looking;
mod mailbox;
pub mod moves;
pub mod ocarina;
pub mod on_map;
pub mod parts;
mod place;
mod poll;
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
mod to_check;
mod warp;

pub use arrivals::{Arrival, arrivals};
pub use common::{Common, CommonGroup, CommonName, common};
pub use event::Started;
pub use give::Ungiven;
use give::{Grant, KeyCounter, Named, grants, key_counter, levels, named, plan_give};
pub use hide::Near;
pub use land::NEVER_LANDED;
use mailbox::SWAP_WAIT;
pub use mailbox::{Declined, EVENT_PLAYING, EventPlaying, Request, Unpicked};
pub use place::{
    Place, UnknownPlace, Way, known, nearest_first, other_age, places, spots, twin, way_to,
};
pub(crate) use poll::poll;
pub use redirect::{REDIRECT_WAIT, Reserved};
pub use setup::{
    APPLY, Applied, Goal, Halted, NoSpot, Value, goal_line, near, refusals, refused, value,
    value_shown,
};
pub use slay::{
    BUDGET, Fate, Foe, Followed, Lines, Quarry, Slain, Sought, WITHIN, enemies, hunted,
};
pub use switch::{Stick, Switches};

// The mark on an error that came after a give reached Link, which is the
// AP client's to read.
pub use zootr_ap::client::Landed;

/// How long to leave the event manager after it declines a request.
const DECLINED: Duration = Duration::from_millis(100);

/// How long a played event has to start before it's reported as not.
const PLAY_WAIT: Duration = Duration::from_secs(3);
/// GameData names the state reads.
/// Set as the title's menu opens.
const TITLE: &FlagName = flag::UI_DEBUG_IS_OPENED_TITLE;
/// The item the last get window named.
const SHOWN: &FlagName = flag::UI_MESSAGE_TARGET_ACTOR_NAME;
/// How long a quest step's or grant's event gets to finish, and how often to look. The
/// first look waits a little, since the event starts after the request.
const SETTLE: Duration = Duration::from_secs(10);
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

/// How [`Dev::go_as`] fails when the game ignores the teleport, as it
/// does right after a save loads.
pub const NOT_TAKEN: &str = "the game didn't take the teleport";

/// The failure [`NOT_TAKEN`] words, with the place asked for.
#[derive(Debug)]
pub struct NotTaken(String);

impl fmt::Display for NotTaken {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{NOT_TAKEN} to {}", self.0)
    }
}

impl std::error::Error for NotTaken {}

/// The running game, with our hook in it.
pub struct Dev<M = Game> {
    game: M,
    global: u64,
    main: Main,
    /// Held while a request is in the mailbox: the app asks from several
    /// threads (the maps' polls, the dev panel), and two at once would
    /// each count the other's answer as theirs.
    asking: Mutex<()>,
    /// The camera and Link, where they were last found.
    found: Mutex<looking::Found>,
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
        let main = Main::new(global - u64::from(hook.build.got.gamedata.at()), release);
        let (at, _) = (hook.run_bounds(hook.build.entries.link_update))
            .context("Link's update has no hook")?;
        let want = hook.site(at).context("Link's update has no hook site")?;
        ensure!(
            game.read(main.at(at), want.len())? == want,
            "the dev panel's hook isn't in this {} game. Reinstall the seed, then restart the game",
            release.name()
        );
        let layout = hook.layout();
        ensure!(
            game.read(main.at(layout.at), layout.bytes.len())? == layout.bytes,
            live::OtherHook
        );
        Ok(Self::unchecked(game, main))
    }

    /// The game in `game` with `main` at `main`, its hook taken on trust.
    fn unchecked(game: M, main: Main) -> Self {
        Self {
            game,
            global: main.at(main.build.got.gamedata.at()),
            main,
            asking: Mutex::new(()),
            found: Mutex::default(),
        }
    }

    pub fn game(&self) -> &M {
        &self.game
    }

    pub fn global(&self) -> u64 {
        self.global
    }

    /// What `id` holds now.
    pub fn read<K: Reads>(&self, id: Saved<K>) -> Result<K::Value> {
        live::read_as(&self.game, self.global, id)
    }

    /// Set what `id` holds.
    pub fn write<K: Writes>(&self, id: Saved<K>, value: K::Value) -> Result<()> {
        live::write_as(&self.game, self.global, id, value)
    }

    fn value(&self, name: &str) -> Result<Vec<u8>> {
        live::value(&self.game, self.global, live::hash(name)?)
    }

    /// Link's yaw in radians: he faces `(sin, 0, cos)` of it.
    pub fn yaw(&self) -> Result<f32> {
        self.read(saved::YAW)
    }

    /// The dungeons with a map whose map Link hasn't found, by their
    /// `DungeonInfo` member (also their map's name).
    pub fn maps_unfound(&self) -> Result<Vec<&'static str>> {
        let mut unfound = vec![];
        for dungeon in zootr_content::map_copies::dungeons() {
            let map = dungeon.name();
            let flag = zootr_logic::keys::dungeon_flag(map, zootr_logic::keys::IS_GET_MAP);
            if !self.flag(&flag)? {
                unfound.push(map.get());
            }
        }
        Ok(unfound)
    }

    /// Those of `areas`, by location name, that Link hasn't visited: the
    /// pause map leaves them out. An area with no visit flag (a boss's
    /// stage) is left out of the answer.
    pub fn unvisited<'a>(&self, areas: impl IntoIterator<Item = &'a str>) -> Result<Vec<&'a str>> {
        let mut unvisited = vec![];
        for area in areas {
            match self.flag(&format!("{}.{area}", flag::IS_VISIT_LOCATION)) {
                Ok(false) => unvisited.push(area),
                Ok(true) => {}
                Err(e) if e.is::<live::Unheld>() => {}
                Err(e) => return Err(e),
            }
        }
        Ok(unvisited)
    }

    /// Whether Link holds what `key` (`gamedata::held_key`'s) counts.
    pub fn holds(&self, gd: &GameData, key: u32) -> Result<bool> {
        let value = live::read(&self.game, gd, self.global, key)?;
        Ok(!matches!(value.as_str(), "false" | "0" | ""))
    }

    pub(crate) fn flag(&self, name: &str) -> Result<bool> {
        Ok(self.value(name)?[0] & 1 == 1)
    }

    /// The item the last get window named, until another names one.
    pub fn shown(&self) -> Result<String> {
        Ok(live::cstr(&self.value(SHOWN)?).into())
    }

    /// The shelf spot a shop's cursor points at, -1 before a first look.
    pub fn shelf(&self) -> Result<i32> {
        self.int(flag::SHOP_SELECT_ITEM_INDEX)
    }

    /// Whether the title's menu has opened, so it takes buttons.
    pub fn title_open(&self) -> Result<bool> {
        self.flag(TITLE)
    }

    /// Whether Link is a child.
    pub fn child(&self) -> Result<bool> {
        self.read(saved::CHILDHOOD)
    }

    /// The map Link is in.
    pub fn map(&self) -> Result<MapName> {
        Ok(MapName::of(&self.read(saved::MAP)?))
    }

    pub fn state(&self) -> Result<State> {
        Ok(State {
            map: self.read(saved::MAP)?,
            child: self.child()?,
            loading: self.read(saved::LOADING)?,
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
            live::value_with(&self.game, self.global, saved::LOADING.id(), &slot)?;
        Ok(loading[0] & 1 == 1 || self.event_under(u64::from_le_bytes(slot[0][..].try_into()?))?)
    }

    /// Where `main` keeps the pointer to the event manager's slot.
    fn events_slot(&self) -> u64 {
        self.main.at(self.main.build.got.events.at())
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
        let events = At::from(self.game.u64(slot)?);
        if events.is_null() || !self.game.get(events, EventManager::PLAYING)?.is_null() {
            return Ok(true);
        }
        let arrival = self.game.get(events, EventManager::ARRIVAL)?;
        Ok(!arrival.is_null() && self.game.read(arrival.addr(), 1)?[0] != 0)
    }

    /// Spring an ice trap on Link: he freezes once he's free to. How many
    /// were waiting before it.
    pub fn freeze(&self) -> Result<u32> {
        let at = self.main.shared(offset_of!(Shared, traps));
        let waiting = self.game.u32(at)?;
        self.game.write(at, &(waiting + 1).to_le_bytes())?;
        Ok(waiting)
    }

    /// Teleport to `place`, switching age first when it's the other age's.
    pub fn go(&self, place: &Place) -> Result<&'static str> {
        self.go_as(place, None)
    }

    /// Go to `place` as `child` when given, else as its map's age. A map
    /// that names no age (a dungeon) keeps Link's unless `child` says.
    /// A teleport the event manager answers 0 to leaves Link where he is,
    /// and an age switch's flag flipped (the hook keeps it), so the flag
    /// goes back and it fails as [`NotTaken`].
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
        match self.ask_run(&request) {
            Err(e) if e.is::<Declined>() => {
                if matches!(request, Request::Age(..)) {
                    self.write(saved::CHILDHOOD, was)?;
                }
                Err(NotTaken(place.to_string()).into())
            }
            done => done,
        }
    }

    /// Give Link `count` of what `word` names, as `zootr give` does. A
    /// line's id (`Rando_Progressive_Hookshot`) or word gives `count`
    /// levels, each the one Link needs next as a chest does, and a start
    /// word the item it stands for ([`Dev::give_item`]). A count over what
    /// Link's bags hold stops there: that count comes back.
    pub fn give(
        &self,
        gd: &GameData,
        pouch: &Pouch,
        word: &str,
        count: i32,
    ) -> Result<Option<i32>> {
        match named(word)? {
            Named::Line(line) => self.grant(levels(line, count)?, true).map(|_| None),
            Named::Item(item) => {
                self.give_item(gd, &item, count)?;
                self.keep_to_bag(gd, pouch, &item, count)
            }
        }
    }

    /// Brings `item`'s count down to what Link's bags hold, when `count` is
    /// more, and says what that is. Read after the give, whose grant may
    /// bring his first bag.
    fn keep_to_bag(
        &self,
        gd: &GameData,
        pouch: &Pouch,
        item: &ItemName,
        count: i32,
    ) -> Result<Option<i32>> {
        if count < 2 || pouch.cap_from(item).is_none() {
            return Ok(None);
        }
        let texts = live::texts(&live::snapshot(&self.game, self.global)?);
        let cap = pouch.cap(item, &texts);
        // No bag at all is left as the give left it.
        let Some(cap) = cap.filter(|cap| (1..count).contains(cap)) else {
            return Ok(None);
        };
        if let Some(stock) = gamedata::stock(gd, item)? {
            live::set(&self.game, self.global, stock, &cap.to_string())?;
        }
        Ok(Some(cap))
    }

    /// Give Link `count` of `item`: the game's own grant once, then the
    /// count written over its stock. The Scarecrow's Song comes with a
    /// melody and its take ([`ocarina::tune`]). A dungeon key given in its
    /// dungeon is also counted there, as a chest's would be
    /// ([`give::key_counter`]).
    pub fn give_item(&self, gd: &GameData, item: &ItemName, count: i32) -> Result<()> {
        let grants = plan_give(gd, item, count)?;
        let counter = key_counter(&self.map()?, item);
        let before = match &counter {
            Some(KeyCounter::Small(name)) => self.int(name)?,
            _ => 0,
        };
        self.grant(grants, false)?;
        let (name, value) = match counter {
            None => return Ok(()),
            Some(KeyCounter::Boss(name)) => (name, "true".to_owned()),
            // Only what the grant didn't count already.
            Some(KeyCounter::Small(name)) if self.int(&name)? >= before + count => return Ok(()),
            Some(KeyCounter::Small(name)) => (name, (before + count).to_string()),
        };
        live::set(&self.game, self.global, live::hash(&name)?, &value)
    }

    /// The first four bytes of the value `hash` names.
    fn word(&self, hash: u32) -> Result<[u8; 4]> {
        let value = live::value(&self.game, self.global, hash)?;
        let word = value.first_chunk().copied();
        word.with_context(|| format!("{hash:#010x} is no four-byte value"))
    }

    /// The Int named `name`.
    fn int(&self, name: &str) -> Result<i32> {
        live::int(&self.game, self.global, live::hash(name)?)
    }

    /// One of an item a seed deals, as a chest gives it: a progressive
    /// line's at the level Link needs next, ammo as a red rupee until Link
    /// owns what fires it. The deal vouches for the item, so unlike
    /// [`Dev::give`] it isn't checked against the pouch. Says what Link
    /// got: the level, or the swap's item.
    pub fn give_level(&self, item: &ItemName) -> Result<ItemName> {
        let got = self.grant(grants(item), true)?;
        Ok(got.unwrap_or(*item))
    }

    /// Run `jobs`, and say what the first game grant gave. An error after
    /// one reached Link is marked [`Landed`].
    fn grant(&self, jobs: Vec<Grant>, level: bool) -> Result<Option<ItemName>> {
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
        got: &mut Option<ItemName>,
        landed: &mut bool,
    ) -> Result<()> {
        let (item, equip) = match job {
            Grant::Game(item, equip) => (item, equip),
            Grant::Stock(hash, count) => {
                return live::set(&self.game, self.global, hash, &count.to_string());
            }
        };
        let leveled = level && !equip;
        let request = match leveled {
            true => {
                let swap = ammo::swap(&item, Default::default());
                Request::GiveLevel(item.to_string(), swap)
            }
            false => Request::Give(item.to_string(), equip),
        };
        // Nobody offers what comes with an item again once the item's there.
        let within = if *landed { PLAY_WAIT } else { Duration::ZERO };
        let given = || match self.ask_run(&request) {
            Err(e) if e.is::<Declined>() => Ok(false),
            ran => ran.map(|_| true),
        };
        ensure!(poll(within, DECLINED, given)?, Declined);
        *landed = true;
        // Every path that gives the Scarecrow's Song records its melody,
        // and the take the card replays.
        if item == *item::MELODY_SCARECROW_SONG {
            use zootr_game::saved::{SCARECROW_MELODY, SCARECROW_TAKE};
            live::set(
                &self.game,
                self.global,
                SCARECROW_MELODY.id(),
                &ocarina::tune(),
            )?;
            live::set(
                &self.game,
                self.global,
                SCARECROW_TAKE.id(),
                &ocarina::take(),
            )?;
        }
        let given = match leveled {
            true => self.given()?,
            false => None,
        };
        got.get_or_insert(given.unwrap_or(item));
        self.settle()
    }

    /// The item a level give gave, as the hook wrote it back, or `None`
    /// when it wrote nothing (a hook from before the write-back).
    fn given(&self) -> Result<Option<ItemName>> {
        let at = self.mailbox() + offset_of!(Mailbox, arrive) as u64;
        let raw = self.game.read(at, NAME)?;
        let name = live::cstr(&raw);
        Ok((!name.is_empty()).then(|| ItemName::of(&name)))
    }

    /// Show `shown`'s banner: write the GameData its words read, then ask
    /// the hook for it.
    pub fn notice(&self, shown: &zootr_content::notice::Shown) -> Result<()> {
        for (name, value) in shown.gamedata() {
            live::set(&self.game, self.global, live::hash(name)?, &value)?;
        }
        self.ask_run(&Request::Notice(shown.item_text(), shown.kind))
            .map(drop)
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
        let done = self.ask_run(&Request::Step(challenge.into(), step.into()))?;
        self.settle()?;
        Ok(done)
    }
}

/// The first `N` little endian floats of `bytes`, which holds at least
/// that many.
fn floats<const N: usize>(bytes: &[u8]) -> [f32; N] {
    core::array::from_fn(|i| f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap()))
}

/// How [`wait_while`] fails when its limit runs out.
#[derive(Debug)]
struct StillBusy(Duration);

impl fmt::Display for StillBusy {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "still busy after {:?}", self.0)
    }
}

impl std::error::Error for StillBusy {}

/// A point as `x,y,z`, to a hundredth: [`zootr_game::checks::xyz`] with one
/// digit more.
fn xyz_fine(at: [f32; 3]) -> String {
    format!("{:.2},{:.2},{:.2}", at[0], at[1], at[2])
}

/// Poll `busy` every `tick` until it's false, or fail with [`StillBusy`]
/// after `limit`.
fn wait_while(
    mut busy: impl FnMut() -> Result<bool>,
    limit: Duration,
    tick: Duration,
) -> Result<()> {
    let idle = poll(limit, tick, || Ok(!busy()?))?;
    ensure!(idle, StillBusy(limit));
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::live::tests::{Fake, holding};
    use anyhow::anyhow;
    use zootr_game::known::field;
    use zootr_hook::Outcome;

    /// A mailbox the fake hook answers once `asked` is written, noting
    /// each write's field. A write below the mailbox (a GameData value) is
    /// noted by nothing.
    pub(super) struct Hook(
        pub(super) Fake,
        pub(super) u64,
        pub(super) std::cell::RefCell<Vec<usize>>,
        /// What it answers each request with, the last from then on.
        pub(super) Vec<Outcome>,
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
                let asked = u32::from_le_bytes(data.try_into()?) as usize;
                let answer = self.3[(asked - 1).min(self.3.len() - 1)];
                self.0.write(outcome, &(answer as u32).to_le_bytes())?;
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
    pub(super) fn hooked_on(
        release: Release,
        blocks: impl FnOnce(Main) -> Vec<(u64, Vec<u8>)>,
    ) -> Dev<Hook> {
        let main = fake_main(release);
        let mail = main.shared(offset_of!(Shared, dev));
        let mut blocks = blocks(main);
        blocks.insert(0, (mail, vec![0; size_of::<Mailbox>()]));
        let hook = Hook(
            Fake::new(blocks),
            mail,
            Default::default(),
            vec![Outcome::Done],
        );
        Dev::unchecked(hook, main)
    }

    /// The blocks of an event manager with no event playing and no arrival
    /// waiting.
    pub(super) fn no_event(main: Main) -> Vec<(u64, Vec<u8>)> {
        let (slot, events) = (0x9000_0000u64, 0x9100_0000u64);
        vec![
            (
                main.at(main.build.got.events.at()),
                slot.to_le_bytes().into(),
            ),
            (slot, events.to_le_bytes().into()),
            (events, vec![0; 0x4000]),
        ]
    }

    #[test]
    fn a_give_take_or_step_the_event_manager_answers_0_to_fails() {
        let mut dev = hooked_with(no_event);
        dev.game.3 = vec![Outcome::Unanswered];
        let sword = ItemName::of("Item_FakeSword");
        let answers = [
            dev.grant(vec![Grant::Game(sword, false)], false).map(drop),
            dev.take_item(&sword),
            dev.step("FakeQuest", "FakeStep").map(drop),
        ];
        for answer in answers {
            let err = answer.unwrap_err();
            assert!(!err.is::<Landed>(), "{err:#}");
            assert!(err.is::<Declined>(), "{err:#}");
        }
    }

    #[test]
    fn what_comes_with_an_item_is_asked_for_again_when_its_declined() {
        let mut dev = hooked_with(no_event);
        dev.game.3 = vec![Outcome::Done, Outcome::Unanswered, Outcome::Done];
        let both = ["Item_FakeSling", "Item_FakeBag"].map(|i| Grant::Game(ItemName::of(i), false));
        dev.grant(both.into(), false).unwrap();
        let asked = dev.mailbox() + offset_of!(Mailbox, asked) as u64;
        assert_eq!(dev.game.u32(asked).unwrap(), 3);
    }

    #[test]
    fn a_count_over_what_links_bag_holds_stops_at_the_bag() {
        needs_names!();
        let (bombs, bag) = ("Item_FakeBomb", "Item_FakeBombBag");
        let (bombs_name, bag_name) = (ItemName::of(bombs), ItemName::of(bag));
        let pouch = Pouch::of(&[(&bag_name, "FakeBomb", 20)], &[(&bombs_name, "FakeBomb")]);
        let gd = GameData::default()
            .with_struct("PouchData", &[bombs])
            .with_struct(bombs, &[field::STOCK_NUM.get()]);
        let stock = gamedata::stock(&gd, &bombs_name).unwrap().unwrap();
        for (asked, held, stopped) in [(999, 20, Some(20)), (7, 7, None)] {
            let dev = playing(
                "FakeHill",
                &[
                    ("Int", stock, &[0; 4]),
                    ("String64", Pouch::expansion("FakeBomb"), bag.as_bytes()),
                ],
            );
            assert_eq!(dev.give(&gd, &pouch, bombs, asked).unwrap(), stopped);
            assert_eq!(
                live::value(&dev.game, dev.global, stock).unwrap(),
                [held, 0, 0, 0]
            );
        }
    }

    /// [`hooked`] in play in `map`, with no event and no switch on, holding
    /// `values` beside where Link is (see [`holding`]).
    pub(super) fn playing(map: &str, values: &[(&str, u32, &[u8])]) -> Dev<Hook> {
        let mut held = vec![
            ("String64", saved::MAP.id(), map.as_bytes()),
            ("Bool", saved::CHILDHOOD.id(), &[1]),
            ("Bool", saved::LOADING.id(), &[0]),
        ];
        held.extend_from_slice(values);
        let game = holding(&held);
        let dev = hooked_with(|main| {
            let mut blocks = game.blocks();
            blocks.extend(no_event(main));
            blocks.push((main.shared(0), vec![0; size_of::<Shared>()]));
            blocks
        });
        Dev {
            global: 0x1000,
            ..dev
        }
    }

    /// A game holding `release`'s hook at its own site, or zeros there
    /// without it, and its GameData global.
    pub(crate) fn with_hook(release: Release, hooked: bool) -> (Fake, u64) {
        let hook = patch::Hook::of(release);
        let main = fake_main(release);
        let (at, _) = hook.run_bounds(hook.build.entries.link_update).unwrap();
        let mut site = hook.site(at).unwrap();
        if !hooked {
            site.fill(0);
        }
        let layout = hook.layout();
        let fake = Fake::new(vec![
            (main.at(at), site),
            (main.at(layout.at), layout.bytes),
        ]);
        (fake, main.at(hook.build.got.gamedata.at()))
    }

    #[test]
    fn a_1_0_0_game_is_read_with_1_0_0s_offsets() {
        let (fake, global) = with_hook(Release::V100, true);
        let dev = Dev::with(fake, global, Release::V100).unwrap();
        assert_eq!(dev.main.base, 0x10_0000);
        let v100 = &patch::Hook::of(Release::V100).build;
        assert_eq!(
            dev.events_slot(),
            dev.main.base + u64::from(v100.got.events.at())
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

    /// The Items page crash: an app writing where its own hook keeps its
    /// switches, into a game whose hook keeps that page's pointer there.
    #[test]
    fn a_game_whose_hook_lays_its_memory_out_another_way_is_refused() {
        for release in [Release::V100, Release::V111] {
            let (fake, global) = with_hook(release, true);
            let layout = patch::Hook::of(release).layout();
            let at = fake_main(release).at(layout.at);
            fake.write(at, &[0; 4]).unwrap();
            let err = Dev::with(fake, global, release).err().unwrap();
            assert!(live::never_attaches(&err), "{err}");
            assert!(err.to_string().contains("Reinstall the seed"), "{err}");
        }
    }

    /// A grant the hook ran, whose wait for its event fails after (here,
    /// the event manager can't be read), says it landed.
    #[test]
    fn an_error_after_a_grant_runs_says_it_landed() {
        let dev = hooked();
        let sword = ItemName::of("Item_FakeSword");
        let err = (dev.grant(vec![Grant::Game(sword, false)], false)).unwrap_err();
        assert!(err.is::<Landed>(), "{err:#}");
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
