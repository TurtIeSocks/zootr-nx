//! The game's functions, each with what it takes and gives back, and what
//! our code puts on the stack for them.

use super::typed::{Func, typed};
use crate::layout::At;
use crate::layout::actor::{
    Actor, ActorLink, Component, Controller, Drawn, EquipmentUser, Messenger, MoveState, Node,
    PlayerComponent, Residents, Shape,
};
use crate::layout::chest::{HolderSlot, Owner};
use crate::layout::data::GameData;
use crate::layout::menu::{
    Animation, Button, Cell, ChallengeLog, Guide, ItemList, LayoutRoot, ListedItem, MessageLookup,
    Overlay, Pane, Picture, PouchMenu, Tab,
};
use crate::layout::pouch::Pouch;
use crate::layout::world::{ConditionSensors, EventManager, EventRequest, Systems, World};

/// A name as the game takes most of them: where the pointer to it is.
pub type Name = *const *const u8;

/// The game's fixed string: its text, its capacity, then the buffer, laid
/// out as the release at `0x2e007c0` lays it on its stack.
#[repr(C)]
pub struct Fixed {
    pub text: *mut u8,
    pub capacity: i32,
    pub buffer: [u8; Self::ROOM],
}

impl Fixed {
    /// How much its buffer holds.
    pub const ROOM: usize = 64;

    /// An empty one, for [`Self::fill`].
    pub const fn new() -> Self {
        Self {
            text: core::ptr::null_mut(),
            capacity: Self::ROOM as i32,
            buffer: [0; Self::ROOM],
        }
    }

    /// Has `write`, a function of the game's, fill it, and returns the
    /// text, ended by a 0.
    pub fn fill(&mut self, write: impl FnOnce(*mut Self)) -> *const u8 {
        self.text = self.buffer.as_mut_ptr();
        write(self);
        self.buffer[Self::ROOM - 1] = 0;
        self.text
    }
}

/// What [`Funcs::fill_bottle`] reads of the event node that asks it.
#[repr(C)]
pub struct FillBottle {
    _node: [u64; 3],
    state: u64,
    content: *const u32,
    /// Whether only the bottle in hand will do.
    selected: *const u8,
    /// The Big Poe it's for, under 0 for none.
    big_poe: *const i32,
}

impl FillBottle {
    /// `content` for any empty bottle.
    pub fn with(content: &'static u32) -> Self {
        Self {
            _node: [0; 3],
            state: 0,
            content,
            selected: &0,
            big_poe: &-1,
        }
    }
}

/// A message the lookup fills: its text, its length, and a word the
/// game starts at -1.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Message {
    pub text: usize,
    pub len: u32,
    pub end: i64,
}

/// Who `send`'s message goes to, and its kind.
#[repr(C)]
pub struct To {
    pub id: u32,
    pub kind: u32,
    pub zero: u8,
}

/// What it says.
#[repr(C)]
pub struct Payload {
    pub reason: u32,
    pub sub: u32,
    pub flag: u8,
}

typed! {
    /// The game's functions, called from the hook or read by the host.
    Funcs {
        /// The event argument setter `content_name` wraps.
        setter(request: *mut u8, key: Name, value: Name);
        /// The drop reader `drop_actor` hooks.
        reader: u32;
        /// How many the pouch holds.
        count(pouch: At<Pouch>, item: Name, _: u32, _: u32) -> i32;
        /// The name hash an `ActorHolder` keys its slots by.
        hash(name: *const u8, _: u32) -> u32;
        /// Requests a holder slot's actor be deleted.
        delete(_: usize, slot: At<HolderSlot>) -> bool;
        /// Creates an actor in a holder slot.
        create(slot: At<HolderSlot>, owner: At<Owner>, name: *const usize, _: usize) -> bool;
        /// The drawn bow's component, null for none, its projectile's name
        /// (`BowParam.ShootableActor`), and the copy of that name into a
        /// fixed string.
        drawn_bow(user: At<EquipmentUser>) -> At<Component>;
        shootable(bow: *const At<Component>) -> usize;
        name_copy(to: *mut Fixed, name: usize);
        /// Writes the item that taking the named actor gives, as the shop
        /// shelf asks it of its goods. An actor that names none gives itself.
        item_of(to: *mut Fixed, actor: Name, _: u32);
        /// Link's child test, which the bow draw's guide asks to pick the
        /// Slingshot's ("Shoot Seed") or the Bow's ("Shoot Arrow").
        childhood(link: At<Actor>) -> bool;
        /// The actor creator, which the equipment code hands an armor's name.
        make_actor: u32;
        /// The game's own `malloc`.
        malloc(size: usize) -> usize;
        /// Builds an event request in place.
        make_arg(request: At<EventRequest>);
        /// Asks the event manager to start a request.
        request(events: At<EventManager>, request: At<EventRequest>) -> u64;
        /// Sets and releases the actor links a request holds.
        set_link(link: At<ActorLink>, actor: At<Actor>, _: usize);
        release_link(link: At<ActorLink>);
        /// GameData's Bool getter and setter, and its UInt64 getter, by name
        /// hash. A getter's bit 0 says whether GameData holds it.
        get_bool(gd: At<GameData>, out: *mut u64, name: u32) -> u32;
        set_bool(gd: At<GameData>, value: u32, name: u32);
        get_u64(gd: At<GameData>, out: *mut u64, name: u32) -> u32;
        /// GameData's BoolExp getter, as `get_bool`: it runs the program.
        get_bool_exp(gd: At<GameData>, out: *mut u64, name: u32) -> u32;
        /// Sets the world clock, in seconds since midnight.
        set_time(world: At<World>, seconds: u32);
        /// Moves a character controller to a point.
        move_to(controller: At<Controller>, point: *const [f32; 4]);
        /// Turns a character controller to a rotation, the slot after
        /// `move_to`'s in its vtable (`+0x110`, `+0xe8`): the game's one-shot
        /// rotation change.
        turn_to(controller: At<Controller>, rotation: *const [f32; 9]);
        /// Sets the direction and speed, in metres a frame, Player asks the
        /// controller for. It reads no other register.
        run_setter(state: At<MoveState>, direction: *const f32, speed: f32);
        /// Sets an Items page cell's actor, and a cell button's unfocus and
        /// focus, which refresh the item detail panel.
        cell_set(cell: At<Cell>, actor: Name, kind: i32, _: i32, _: i32);
        unfocus(button: At<Button>, _: usize, _: usize, _: usize);
        focus(button: At<Button>, _: usize, _: usize, _: usize);
        /// Seeks a layout animation to a frame, which colors an Items page
        /// cell's icon: usable, or on a button.
        anim_frame(animation: At<Animation>, frame: f32);
        /// Moves a pane in its parent, y up. The z is only for a pane with
        /// depth, which none of ours has.
        pane_move(pane: At<Pane>, x: f32, y: f32, z: f32);
        /// The item kind on ZR for an age, -1 for none. The hook asks with 1
        /// last.
        equipped(pouch: At<Pouch>, child: u8, _: u32) -> i32;
        /// Whether Link wears the named equipment.
        worn(menu: At<PouchMenu>, item: Name) -> bool;
        /// Puts the named equipment on, or takes it off.
        equip(menu: At<PouchMenu>, item: Name, _: u32, _: u32);
        /// Applies a cell layout's animation frames.
        redraw(cell: At<Cell>, _: u32);
        /// Loads an Equipment cell's picture by name.
        icon(picture: At<Picture>, name: Name, _: u32, _: u32);
        /// The resident actors' wake.
        cancel_sleep(
            residents: At<Residents>,
            position: *const [f32; 3],
            rotation: *const [f32; 9]
        ) -> u32;
        /// The request and release pause nodes' bodies (`SeqOneShotRequestPause`,
        /// `SeqOneShotReleasePause`).
        request_pause(node: *mut [usize; 5]);
        release_pause(node: *mut [usize; 5]);
        /// Places a system effect: `shop_select` wraps it.
        place_effect(
            handle: usize,
            direction: *const [f32; 3],
            position: *const [f32; 3],
            scale: f32
        ) -> u64;
        /// The catch's size read, in cm, which `SetFishSize` writes to
        /// GameData.
        fish_size(fish: *const At<Component>) -> i32;
        /// Sets an age's ZR item. Kind -1 picks the first item that age can
        /// use, or none.
        zr_set(pouch: At<Pouch>, age: usize, kind: i32, reason: u32, flag: u32);
        /// A liftable's grade, which the can-lift checks compare with Link's.
        lift_target(liftable: *const At<Component>) -> i32;
        /// Reads a struct's Bool member.
        member_bool(gd: At<GameData>, out: *mut u8, of: usize, member: u32) -> u64;
        /// The guide strip's slot count and one slot's fill.
        guide_count(overlay: At<Overlay>, count: u32);
        guide_set(overlay: At<Overlay>, slot: u32, button: u32, guide: u32);
        /// Rodata: the guide names, which the guide name table (beside them)
        /// points into. Nothing in code loads the table or `CannotWarp`, so
        /// they're found from here (`patch::warp_guide`).
        guide_base: u32;
        /// Queues a message to an actor, as a void area sends one.
        send(from: At<Messenger>, _: usize, to: *const To, says: *const Payload) -> i32;
        /// A header tab's fill: its label (the category's, or "Unopened") and
        /// its − or + look, then its light. The − menu's tabs are built in
        /// `minus_tabs`, which adds the Randomizer tab.
        tab_set(tab: At<Tab>, category: u32, open: bool);
        tab_light(tab: At<Tab>, current: bool, animate: bool);
        /// Shows a header tab or an ocarina guide slot. The same function as
        /// `redraw`.
        tab_show(shown: usize, _: u32);
        /// An ocarina guide slot's fill: its key icon and its line.
        guide_icon(slot: At<Guide>, key: u32);
        guide_text(slot: At<Guide>, line: *const Message);
        /// The list of one kind's items, kind 4 the key items. Each item's
        /// name, its pouch entry, the entry's key and whether Link holds it
        /// chain from the item, as the header's Key Items test does.
        pouch_list(menu: At<PouchMenu>, kind: u32) -> At<ItemList>;
        item_name(item: At<ListedItem>) -> usize;
        item_entry(name: usize, _: u32) -> usize;
        entry_key(entry: usize) -> usize;
        key_held(key: usize) -> bool;
        /// Whether Threads of Time and the Map are open, as the header asks.
        log_open(log: At<ChallengeLog>) -> bool;
        map_open() -> bool;
        /// A message by file and label, 0 when found.
        message(messages: At<MessageLookup>, out: *mut Message, file: Name, label: Name) -> u32;
        /// The pane at a path under a layout, by the path's leaf, and the
        /// layout it's in.
        pane_find(path: *const u8, root: At<LayoutRoot>, layout: *mut usize) -> usize;
        /// Sets each text pane of `layout` that names `pane`.
        pane_text(layout: usize, pane: usize, text: *const Message, _: u32, _: usize) -> u32;
        /// Rodata: the header's message file and its tabs' text pane, the
        /// names the tab fill looks its label up by.
        tab_file: u32;
        tab_pane: u32;
        /// Rodata: the text pane our page's title goes in.
        page_pane: u32;
        /// Rodata: the names an adult's Silver and Golden Gauntlets are worn by,
        /// which are their pouch names too.
        gauntlets_silver: u32;
        gauntlets_golden: u32;
        /// Rodata: the pouch names of the first Bullet Bag and Quiver.
        bullet_bag_small: u32;
        quiver_small: u32;
        /// Whether the spinning pot still has a prize to drop (its AI node):
        /// not taken, and not lying dropped. And the drop itself, which lays
        /// the held prize at the pot's foot once its actor is ready, as a
        /// load with the prize dropped and not taken does.
        pot_may_drop(pot: At<Node>) -> u32;
        pot_lay(pot: At<Node>);
        /// The system that makes condition sensors, null for none, and its
        /// delete of the one it has out: what
        /// `OneShotRequestDeleteConditionSensor` runs.
        condition_sensors(systems: At<Systems>) -> At<ConditionSensors>;
        take_sensor(sensors: At<ConditionSensors>);
        /// Makes the named actor in an equipment slot, in place of what's
        /// there.
        put_on(user: At<EquipmentUser>, slot: u32, piece: Name, _: u32, _: u32) -> u64;
        /// Asks for an actor's delete, once however often it's asked.
        delete_actor(actor: At<Actor>, _: u32);
        /// Starts one of Link's clips by name, as his jump does with 15.
        play_clip(link: At<PlayerComponent>, _: u32, clip: Name, _: u32, _: u32);
        /// Heals Link by what the named item cures, `count` times over, as
        /// the pouch add does for a pickup.
        cure(pouch: At<Pouch>, item: Name, count: u32);
        /// Puts something in the first empty bottle, and nothing without
        /// one: what `OneShotPushToEmptyBottle` runs.
        fill_bottle(ask: *mut FillBottle);
        /// Sets a model's colors from its looks, as when it's made: each
        /// that plays and whose frame isn't under 0.
        set_colors(shape: At<Shape>, drawn: At<Drawn>);
    }
}

/// [`Entries::resident_create`](super::Entries), which an age swap calls too.
pub type ResidentCreate = Func<unsafe extern "C" fn(residents: At<Residents>, child: u32) -> u32>;
