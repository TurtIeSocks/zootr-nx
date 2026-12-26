//! The dev requests, run on Link's update. Each one proven first from
//! outside the game.

use core::sync::atomic::Ordering;

use super::rt::{memcpy, memset};
use super::{at, level_for, name, owned, shared};
use crate::build::{Getter, Global};
use crate::layout::actor::{
    Actor, ActorLink, Buffer, Components, Controller, Movement, Player, Resource, Text,
};
use crate::layout::data::GameData;
use crate::layout::world::{Argument, EventManager, EventRequest, World};
use crate::layout::{At, InRows, Pointers};
use crate::saved::{self, Bool, BoolExp, Saved, UInt64};
use crate::{
    ARG_ACTOR, ARG_CHALLENGE, ARG_EQUIP, ARG_GIVE, ARG_MIXED, ARG_NOTICE, ARG_STEP_NAME,
    ARG_SUMMARY, ARG_TAKE, Ask, Cursor, DEV_EVENT, GUARD, Mailbox, NAME, Notice, Offsets, Outcome,
    Spot, fnv, play_event, rotation,
};

/// The event an entrance asks for to change maps.
pub(super) const EVENT: &[u8] = b"Dm_SY_BancChangeGo\0";
/// What the request is given: its size, with room to spare after it.
const BLOCK: usize = EventRequest::SIZE + 256;
/// Argument kinds: a string pointer, a bool.
const TEXT: u32 = 1;
const BOOL: u32 = 4;

/// Run the request the app left in the mailbox. Only a dev seed calls
/// it, and most calls find no request.
pub unsafe fn serve(main: usize, o: &Offsets, actor: At<Actor>) {
    let mail = &shared(main).dev;
    let asked = mail.asked.load(Ordering::Acquire);
    if asked == mail.answered.load(Ordering::Relaxed)
        || !unsafe { is_player(main, o, actor) }
        || mail.taken.swap(asked, Ordering::AcqRel) == asked
    {
        return;
    }
    let outcome = match Ask::from_word(mail.ask) {
        Some(Ask::Where) => unsafe { locate(mail, actor) },
        // A request in an arrival's black beats the arrival to the event
        // manager, and the arrival never starts (#1090).
        _ if unsafe { arriving(main, o) } => Outcome::Loading,
        // Answered by the swap's last step, frames later.
        Some(Ask::AgeHere) => match unsafe { super::swap::start(main, o, mail, actor) } {
            Some(refused) => refused,
            None => return,
        },
        Some(Ask::Teleport) => unsafe { teleport(main, o, mail, actor) },
        Some(Ask::Age) => unsafe { age(main, o, mail, actor) },
        Some(Ask::Time) => unsafe { time(main, o, mail.hour) },
        Some(Ask::Step) => unsafe { step(main, o, mail, actor) },
        Some(Ask::Give) => unsafe { give(main, o, mail, actor, false) },
        Some(Ask::GiveLevel) => unsafe { give(main, o, mail, actor, true) },
        Some(Ask::Take) => unsafe { take(main, o, mail, actor) },
        Some(Ask::Play) => unsafe { play(main, o, mail, actor) },
        Some(Ask::Warp) => unsafe { warp(main, o, mail, actor) },
        Some(Ask::Notice) => unsafe { notice(main, o, mail, actor) },
        None => Outcome::Unknown,
    };
    mail.answer(asked, outcome);
}

/// The event manager's reserved arrival name, empty once it starts.
pub(super) unsafe fn arrival(events: At<EventManager>) -> Option<*mut u8> {
    unsafe { events.to(EventManager::ARRIVAL) }.map(At::ptr)
}

/// An arrival is reserved and hasn't started: the black after a load.
unsafe fn arriving(main: usize, o: &Offsets) -> bool {
    let name = unsafe { single(main, o.events) }.and_then(|e| unsafe { arrival(e) });
    name.is_some_and(|p| unsafe { *p } != 0)
}

/// Whether `actor` is Link. See [`player`].
pub(super) unsafe fn is_player(main: usize, o: &Offsets, actor: At<Actor>) -> bool {
    unsafe { player(main, o, actor) }.is_some()
}

/// Link's player object, when `actor` is Link: the player's vtable, a
/// movement component that points back at it, and the resource `Player`.
pub(super) unsafe fn player(main: usize, o: &Offsets, actor: At<Actor>) -> Option<At<Player>> {
    let vtable = |v: u32| main + v as usize;
    unsafe {
        if actor.get(Actor::VTABLE) != vtable(o.player_vtable) {
            return None;
        }
        let movement = actor.part(Components::MOVEMENT)?;
        let owner = movement.outer(Player::MOVEMENT);
        let resource = owner.to(Player::RESOURCE)?;
        let ok = movement.to(Movement::ACTOR)? == actor
            && owner.get(Player::VTABLE) == vtable(o.move_vtable)
            && name(resource.within(Resource::NAME).chars()) == Some(&b"Player"[..]);
        ok.then_some(owner)
    }
}

/// The one `T` that `slot` leads to.
#[inline(always)]
pub(super) unsafe fn single<T>(main: usize, slot: Global<Pointers<T>>) -> Option<At<T>> {
    unsafe { unique(main, slot.at()) }.map(At::new)
}

/// `[[main + slot]]`: one function for every type.
unsafe fn unique(main: usize, slot: u32) -> Option<usize> {
    unsafe { At::<Pointers<()>>::new(at(main, slot as usize)?).pick(0) }.map(|it| it.0)
}

/// What `get`, one of GameData's getters, finds at `hash`.
unsafe fn read(main: usize, get: Getter, gd: At<GameData>, hash: u32) -> Option<u64> {
    let mut out = 0;
    (unsafe { get.of(main)(gd, &mut out, hash) } & 1 == 1).then_some(out)
}

pub(super) unsafe fn get_bool(
    main: usize,
    o: &Offsets,
    gd: At<GameData>,
    id: Saved<Bool>,
) -> Option<bool> {
    unsafe { read(main, o.get_bool, gd, id.id()) }.map(|v| v & 1 == 1)
}

/// The condition `id`'s value, its program run now.
pub(super) unsafe fn get_bool_exp(
    main: usize,
    o: &Offsets,
    gd: At<GameData>,
    id: Saved<BoolExp>,
) -> Option<bool> {
    unsafe { read(main, o.get_bool_exp, gd, id.id()) }.map(|v| v & 1 == 1)
}

pub(super) unsafe fn get_u64(
    main: usize,
    o: &Offsets,
    gd: At<GameData>,
    id: Saved<UInt64>,
) -> Option<u64> {
    unsafe { read(main, o.get_u64, gd, id.id()) }
}

/// Cursor entry `i` of those the seed wrote to GameData.
pub(super) unsafe fn cursor(main: usize, o: &Offsets, gd: At<GameData>, i: u32) -> Option<Cursor> {
    let at = unsafe { get_u64(main, o, gd, Cursor::key(i, 0)) }?;
    let by = unsafe { get_u64(main, o, gd, Cursor::key(i, 1)) }?;
    Some(Cursor::from_words([at, by]))
}

/// Spot `i` of those the seed wrote to GameData.
pub(super) unsafe fn spot(main: usize, o: &Offsets, gd: At<GameData>, i: u32) -> Option<Spot> {
    let word = |w| unsafe { get_u64(main, o, gd, Spot::key(i, w)) };
    Some(Spot::from_words([
        word(0)?,
        word(1)?,
        word(2)?,
        word(3)?,
        word(4)?,
    ]))
}

/// Keeps the game's minimap hidden while the app's stands in for it, in
/// any seed (not only a dev one): the app sets the switch, and gives the
/// minimap back itself. Every actor's update comes here, and the game
/// crashes on too many flag writes in a frame: Link's alone writes it, and
/// only while it's off.
///
/// # Safety
/// Only the hooked function's entry calls this.
pub(super) unsafe fn hide_minimap(main: usize, o: &Offsets, actor: At<Actor>) {
    if shared(main).switches.load(Ordering::Relaxed) & crate::switches::HIDE_MINIMAP != 0
        && unsafe { is_player(main, o, actor) }
        && let Some(gd) = unsafe { single(main, o.gamedata) }
        && unsafe { get_bool(main, o, gd, saved::NO_MINIMAP) } == Some(false)
    {
        unsafe { set_bool(main, o, gd, saved::NO_MINIMAP, true) };
    }
}

pub(super) unsafe fn set_bool(
    main: usize,
    o: &Offsets,
    gd: At<GameData>,
    id: Saved<Bool>,
    value: bool,
) {
    super::returned(unsafe { o.set_bool.of(main)(gd, value as u32, id.id()) })
}

/// Make Link `child` or adult. Adult also marks the Temple of Time scene he
/// sees on his first walk in played: a dev age change skips that walk, and
/// his map page and minimap stay hidden until then (`docs/research/menus.md`).
pub(super) unsafe fn set_child(main: usize, o: &Offsets, gd: At<GameData>, child: bool) {
    unsafe { set_bool(main, o, gd, saved::CHILDHOOD, child) };
    if !child {
        unsafe { set_bool(main, o, gd, saved::ADULT_MAP, true) };
    }
}

unsafe extern "C" {
    /// The game's `nn::os::GetSystemTick` and `GetSystemTickFrequency`,
    /// through the hook's slots.
    fn tick_stub() -> u64;
    fn tick_frequency_stub() -> u64;
}

/// The system tick and its ticks per second, as the game reads them. Not
/// the counter registers: a runner may keep those out of step (one's
/// counter ran 1.6 times its frequency, #966), but never the game's own
/// clock.
pub(super) fn clock() -> (u64, u64) {
    // SAFETY: the game's functions, which take nothing and touch no state.
    unsafe { (tick_stub(), tick_frequency_stub()) }
}

/// The system clock, in milliseconds.
pub(super) fn now() -> u64 {
    let (now, rate) = clock();
    now / (rate / 1000).max(1)
}

/// Copy `text` to `to`, NUL included, if it fits in `room`.
unsafe fn put(to: At<Text>, room: u32, text: &[u8]) -> bool {
    let fits = !to.is_null() && text.len() <= room as usize;
    if fits {
        unsafe { memcpy(to.0 as *mut u8, text.as_ptr(), text.len()) };
    }
    fits
}

/// Add an argument to the block, as an entrance does.
unsafe fn add(block: At<EventRequest>, key: &[u8], kind: u32, value: usize) -> bool {
    unsafe {
        let room = block.get(EventRequest::ARGUMENT_ROOM);
        let n = block.get(EventRequest::ARGUMENT_COUNT);
        let Some(args) = block.to(EventRequest::ARGUMENTS).filter(|_| n < room) else {
            return false;
        };
        let arg = args.nth(n as usize);
        let to = arg.within(Argument::KEY);
        if !put(to.get(Buffer::TEXT), to.get(Buffer::ROOM) as u32, key) {
            return false;
        }
        match kind {
            BOOL => arg.set(Argument::BOOL, value as u8),
            _ => arg.set(Argument::TEXT, value),
        }
        arg.set(Argument::KIND, kind);
        block.set(EventRequest::ARGUMENT_COUNT, n + 1);
        true
    }
}

/// Whether an event plays, or `None` before the game is up.
///
/// # Safety
/// The offsets are this build's.
pub(super) unsafe fn playing(main: usize, o: &Offsets) -> Option<bool> {
    let events = unsafe { single(main, o.events) }?;
    Some(unsafe { events.to(EventManager::PLAYING) }.is_some())
}

/// One argument of an event request: a name in `texts` (by index)
/// or a bool.
#[derive(Clone, Copy)]
pub(super) enum Arg {
    Text(&'static [u8], usize),
    Bool(&'static [u8], bool),
}

/// The event manager, refusing while the game isn't up, an event plays
/// or a map loads.
pub(super) unsafe fn idle(main: usize, o: &Offsets) -> Result<At<EventManager>, Outcome> {
    let (Some(events), Some(gd)) = (unsafe { (single(main, o.events), single(main, o.gamedata)) })
    else {
        return Err(Outcome::NoGame);
    };
    if unsafe { events.to(EventManager::PLAYING) }.is_some() {
        return Err(Outcome::Event);
    }
    if unsafe { get_bool(main, o, gd, saved::LOADING) } == Some(true) {
        return Err(Outcome::Loading);
    }
    Ok(events)
}

/// Ask the event manager for `event`, NUL ended, with `args` and
/// Link as its starter, refusing while an event plays or a map
/// loads. Every dev event starts here, not only the teleport's map
/// change. The game reads the block and its strings after the
/// request returns, so both go in one allocation that's never
/// freed.
pub(super) unsafe fn request_event(
    main: usize,
    o: &Offsets,
    actor: At<Actor>,
    event: &[u8],
    texts: &[&[u8; NAME]],
    args: &[Arg],
) -> Outcome {
    let events = match unsafe { idle(main, o) } {
        Ok(events) => events,
        Err(busy) => return busy,
    };
    unsafe {
        let malloc = o.malloc.of(main);
        let make = o.make_arg.of(main);
        let request = o.request.of(main);
        let set_link = o.set_link.of(main);
        let release = o.release_link.of(main);
        let block = malloc(BLOCK + texts.len() * NAME);
        if block == 0 {
            return Outcome::NotBuilt;
        }
        memset(block as *mut u8, 0, BLOCK);
        make(At::new(block));
        let strings = block + BLOCK;
        let block = At::<EventRequest>::new(block);
        for (i, text) in texts.iter().enumerate() {
            memcpy((strings + i * NAME) as *mut u8, text.as_ptr(), NAME);
            *((strings + (i + 1) * NAME - 1) as *mut u8) = 0;
        }
        let to = block.within(EventRequest::EVENT);
        let mut built = put(to.get(Buffer::TEXT), to.get(Buffer::ROOM) as u32, event);
        for arg in args {
            built = built
                && match *arg {
                    Arg::Text(key, i) => add(block, key, TEXT, strings + i * NAME),
                    Arg::Bool(key, value) => add(block, key, BOOL, value as usize),
                };
        }
        let mut answer = 0;
        if built {
            set_link(block.within(EventRequest::STARTER), actor, 0);
            answer = request(events, block);
        }
        for link in [EventRequest::OTHER.at(), EventRequest::STARTER.at()] {
            let link = At::<ActorLink>::new(block.0 + link);
            link.set(ActorLink::VTABLE, main + o.link_empty as usize);
            release(link);
        }
        if !built {
            return Outcome::NotBuilt;
        }
        if answer == 0 {
            Outcome::Unanswered
        } else {
            Outcome::Done
        }
    }
}

/// A map change's arguments, as an entrance asks: the map, the spot and
/// the boot event (texts 0 to 2), from the ground. Built in place: as a
/// `const` its names' addresses would need relocating.
#[inline(always)]
pub(super) fn map_change() -> [Arg; 4] {
    [
        Arg::Text(b"NextBanc\0", 0),
        Arg::Text(b"NextStartPos\0", 1),
        Arg::Text(b"BootEventName\0", 2),
        Arg::Bool(b"IsCheckAir\0", false),
    ]
}

/// A teleport: the map change an entrance asks for, held back for
/// [`GUARD`] seconds after the last.
unsafe fn teleport(main: usize, o: &Offsets, mail: &Mailbox, actor: At<Actor>) -> Outcome {
    let (now, rate) = clock();
    let last = mail.last.load(Ordering::Relaxed);
    if last != 0 && now.wrapping_sub(last) < GUARD * rate {
        return Outcome::Soon;
    }
    let texts = [&mail.map, &mail.spot, unsafe { &*mail.arrive.get() }];
    let outcome = unsafe { request_event(main, o, actor, EVENT, &texts, &map_change()) };
    if outcome == Outcome::Done {
        mail.last.store(now, Ordering::Relaxed);
        if let Some(gd) = unsafe { single(main, o.gamedata) } {
            unsafe { set_bool(main, o, gd, saved::NO_MINIMAP, false) };
        }
    }
    outcome
}

/// A quest step: [`DEV_EVENT`] with `ZootrNotice` and `ZootrGive` false,
/// which a seed's flow answers by running the step, `map` the quest and
/// `spot` its step, and ending. It changes no map, so the teleport guard
/// doesn't apply. Each dev request names every switch the flow asks
/// before its own: one left out keeps the value the last request gave it.
unsafe fn step(main: usize, o: &Offsets, mail: &Mailbox, actor: At<Actor>) -> Outcome {
    let texts = [&mail.map, &mail.spot];
    let args = [
        Arg::Bool(ARG_NOTICE, false),
        Arg::Bool(ARG_GIVE, false),
        Arg::Text(ARG_CHALLENGE, 0),
        Arg::Text(ARG_STEP_NAME, 1),
    ];
    unsafe { request_event(main, o, actor, DEV_EVENT, &texts, &args) }
}

/// An item: [`DEV_EVENT`] with `ZootrGive` set, which a seed's
/// flow answers by granting the actor `map` names, equipped when
/// `ZootrEquip` is, and ending. The game's own grant sets what a
/// bare write of the item's flags leaves out. With `level`, an item of a
/// progressive line is swapped for the level Link needs next, as a chest
/// picks it.
unsafe fn give(main: usize, o: &Offsets, mail: &Mailbox, actor: At<Actor>, level: bool) -> Outcome {
    let mut picked = [0; NAME];
    let item = match level {
        true => unsafe { pick(main, mail, &mut picked) },
        false => &mail.map,
    };
    let texts = [item];
    let args = [
        Arg::Bool(ARG_NOTICE, false),
        Arg::Bool(ARG_GIVE, true),
        Arg::Text(ARG_ACTOR, 0),
        Arg::Bool(ARG_TAKE, false),
        Arg::Bool(ARG_EQUIP, mail.hour != 0),
    ];
    // Copied first: `item` may be `arrive` itself.
    let given = *item;
    let outcome = unsafe { request_event(main, o, actor, DEV_EVENT, &texts, &args) };
    if level {
        unsafe { *mail.arrive.get() = given };
    }
    outcome
}

/// One of an item taken: [`DEV_EVENT`] with `ZootrGive` and `ZootrTake`
/// set, which a seed's flow answers by running the game's own take of
/// the actor `map` names, the grant with `Num=-1`, as a mask sale does.
unsafe fn take(main: usize, o: &Offsets, mail: &Mailbox, actor: At<Actor>) -> Outcome {
    let texts = [&mail.map];
    let args = [
        Arg::Bool(ARG_NOTICE, false),
        Arg::Bool(ARG_GIVE, true),
        Arg::Text(ARG_ACTOR, 0),
        Arg::Bool(ARG_TAKE, true),
    ];
    unsafe { request_event(main, o, actor, DEV_EVENT, &texts, &args) }
}

/// A received item's notice: [`DEV_EVENT`] with `ZootrNotice` set, which
/// a seed's flow answers by showing the banner `hour` picks, and for an
/// item the popup for the actor `map` names. Neither stops Link.
unsafe fn notice(main: usize, o: &Offsets, mail: &Mailbox, actor: At<Actor>) -> Outcome {
    let Some(kind) = Notice::from_word(mail.hour) else {
        return Outcome::Unknown;
    };
    if kind == Notice::Item
        && let Some(item) = unsafe { name(mail.map.as_ptr()) }
    {
        shared(main).with(|l| l.notice(fnv(item)));
    }
    let texts = [&mail.map];
    let args = [
        Arg::Bool(ARG_NOTICE, true),
        Arg::Text(ARG_ACTOR, 0),
        Arg::Bool(ARG_SUMMARY, kind != Notice::Item),
        Arg::Bool(ARG_MIXED, kind == Notice::Mixed),
    ];
    unsafe { request_event(main, o, actor, DEV_EVENT, &texts, &args) }
}

/// What a [`Ask::GiveLevel`] gives: `arrive` when `spot` names what fires
/// the item and Link owns no level of it, as a chest's swap does. Else the
/// level of the item's line Link needs next, written into `picked`.
/// Outside every line, or with no table, the item as it is.
///
/// # Safety
/// The table's offsets are this build's.
unsafe fn pick<'a>(main: usize, mail: &'a Mailbox, picked: &'a mut [u8; NAME]) -> &'a [u8; NAME] {
    let item = &mail.map;
    let Some((_, table)) = super::table() else {
        return item;
    };
    let fires = unsafe { name(mail.spot.as_ptr()) }.filter(|f| !f.is_empty());
    if let Some(fires) = fires {
        let Some(owns) = (unsafe { owned(main, table.offsets) }) else {
            return item;
        };
        let has = match table.find(fires) {
            Some((_, mut levels, _)) => levels.any(|l| owns(l.pouch)),
            None => owns(fires),
        };
        return if has {
            item
        } else {
            unsafe { &*mail.arrive.get() }
        };
    }
    let now = unsafe { name(item.as_ptr()) };
    let Some(level) = now.and_then(|now| unsafe { level_for(main, &table, now, false) }) else {
        return item;
    };
    if level.len() >= NAME {
        return item;
    }
    unsafe { memcpy(picked.as_mut_ptr(), level.as_ptr(), level.len()) };
    picked
}

/// A warp: Link's character controller moved to `at`, the way the game
/// moves him itself, then turned to `facing` if it has one. Not during an
/// event, which holds him.
unsafe fn warp(main: usize, o: &Offsets, mail: &Mailbox, actor: At<Actor>) -> Outcome {
    if let Err(busy) = unsafe { idle(main, o) } {
        return busy;
    }
    let Some(controller) = (unsafe { controller(main, o, actor) }) else {
        return Outcome::NoController;
    };
    // Read as a 16 byte vector.
    let [x, y, z] = mail.at;
    let point = [x, y, z, 0.0];
    unsafe {
        o.move_to.of(main)(controller, &point);
        // After the move, which it keeps.
        if let Some(turn) = rotation(mail.facing) {
            o.turn_to.of(main)(controller, &turn);
        }
    }
    Outcome::Done
}

/// Link's character controller, checked by its vtable. The warp and the
/// swim hook both read it.
pub(super) unsafe fn controller(
    main: usize,
    o: &Offsets,
    actor: At<Actor>,
) -> Option<At<Controller>> {
    let parts = unsafe { actor.to(Actor::COMPONENTS) };
    let controller = parts.and_then(|p| unsafe { p.along(Components::CONTROLLER) });
    let vtable = main + o.controller_vtable as usize;
    controller.filter(|&c| unsafe { c.get(Controller::VTABLE) } == vtable)
}

/// Where Link stands, for the host to check a warp held.
unsafe fn locate(mail: &Mailbox, actor: At<Actor>) -> Outcome {
    unsafe { *mail.link.get() = actor.get(Actor::POSITION) };
    Outcome::Done
}

/// The event `map` names, with no arguments, as a trigger would start
/// it.
unsafe fn play(main: usize, o: &Offsets, mail: &Mailbox, actor: At<Actor>) -> Outcome {
    match play_event(&mail.map) {
        Some(event) => unsafe { start(main, o, actor, event) },
        None => Outcome::NotBuilt,
    }
}

/// Start `event`, NUL ended, with no arguments, as a trigger would.
pub(super) unsafe fn start(main: usize, o: &Offsets, actor: At<Actor>, event: &[u8]) -> Outcome {
    unsafe { request_event(main, o, actor, event, &[], &[]) }
}

/// Flip the age and teleport. The flag goes back if the teleport
/// is refused.
unsafe fn age(main: usize, o: &Offsets, mail: &Mailbox, actor: At<Actor>) -> Outcome {
    let Some(gd) = (unsafe { single(main, o.gamedata) }) else {
        return Outcome::NoGame;
    };
    let Some(child) = (unsafe { get_bool(main, o, gd, saved::CHILDHOOD) }) else {
        return Outcome::NoAge;
    };
    unsafe { set_child(main, o, gd, !child) };
    let outcome = unsafe { teleport(main, o, mail, actor) };
    if outcome != Outcome::Done {
        unsafe { set_child(main, o, gd, child) };
    }
    outcome
}

unsafe fn time(main: usize, o: &Offsets, hour: u32) -> Outcome {
    if hour >= 24 {
        return Outcome::Unknown;
    }
    let world = unsafe { single(main, o.world) };
    let Some(world) = world.filter(|w| unsafe { w.to(World::CLOCK) }.is_some()) else {
        return Outcome::NoClock;
    };
    unsafe { o.set_time.of(main)(world, hour * 3600) };
    Outcome::Done
}
