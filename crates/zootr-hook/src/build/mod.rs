//! Every offset into `main` our code depends on, for one build of the game.
//! A [`Build`] holds them grouped by kind: [`V131072`] is game 1.1.1's,
//! and [`V65536`] game 1.0.0's, generated from it.
//! Nothing else in the repo spells one out: the hook, the patch, the build
//! script and the live reads all read them from here. See
//! `docs/research/binary.md`.
//!
//! Offsets count from the start of `main`'s image, past its NSO header.
//! Struct field offsets (an actor's position, a manager's list) aren't
//! `main` offsets and stay beside the code that reads them.

/// Where one build of `main` keeps everything the hook and the patch need.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Build {
    /// The functions the patch hooks.
    pub entries: Entries,
    /// The game's functions the hook or the host calls.
    pub funcs: Funcs,
    /// The calls the patch rewrites to branch into the hook.
    pub calls: Calls,
    /// The branches the patch rewrites.
    pub branches: Branches,
    /// The sizes the patch raises.
    pub sizes: Sizes,
    /// The stubs of the game's imports the hook reaches.
    pub imports: Imports,
    /// The slots that hold a pointer to a manager.
    pub got: Got,
    /// What lives in bss.
    pub bss: Bss,
    /// The vtables the hook and the host recognise objects by.
    pub vtables: Vtables,
    /// Where our code, table and list go, and where the room for each ends.
    pub regions: Regions,
}

/// The hooked functions, each entered at its `pacibsp`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entries {
    /// A map's load finishing.
    pub map_loaded: u32,
    /// A chest's content made.
    pub chest_made: u32,
    /// The pouch add, which every grant goes through.
    pub granted: u32,
    /// Link's update.
    pub link_update: u32,
    /// `OneShotRequestOpenPickUpWindow`'s run.
    pub picked: u32,
    /// Puts a pickup's content in the pouch, on every take: from the
    /// pickup's own event (`OneShotPouchContentPushToPouchOwnInEvent`) or,
    /// with no window, straight from the touch.
    pub taken: u32,
    /// Link's nock (`EquipmentUser`).
    pub nock: u32,
    /// The Bow node's out of ammo handler (`ExecutePlayerBow`), which
    /// picks the empty message.
    pub emptied: u32,
    /// The Items page built (entered).
    pub items_built: u32,
    /// The Items page's vtable slot 7, run as it's left or the menu closes.
    pub items_left: u32,
    /// The UI update each frame.
    pub ui_update: u32,
    /// The Equipment page's vtable slots 5 and 7, as the Items page's:
    /// built and left.
    pub equipment_built: u32,
    pub equipment_left: u32,
    /// The resident actors' create (the manager, child), which makes the
    /// player of that age and has the other age's go, on every area load.
    /// See `docs/research/character-select.md`.
    pub resident_create: u32,
    /// The ocarina's input, each frame it's out: `(ocarina, input)`. See
    /// `docs/research/songbook.md`.
    pub ocarina_input: u32,
    /// Selects the drops for a request, filling the caller's empty list.
    pub select_drops: u32,
    /// Link's lift grade getter (`PlayerStatus.LiftGrade` as 0 to 3), a
    /// virtual slot only. See `docs/research/binary.md`.
    pub lift_grade: u32,
    /// The pause overlay's guide strip, set for its state (`overlay`):
    /// `guides_set` adds Return to Start's on the System page. See
    /// `docs/research/return-to-start.md`.
    pub guides_set: u32,
    /// The System page's update, each frame it's up (vtable slot 4).
    pub system_update: u32,
    /// Link's jump check, "may he jump now?" (1 yes), asked by each of his
    /// schedulers' verb pickers before verb 13. See
    /// `docs/research/rocs-feather.md`.
    pub jump_check: u32,
    /// The ocarina guide strip's fill for the songbook (`ui`): the
    /// one-tap songs add Y's. See `docs/research/songbook.md`.
    pub song_guides: u32,
    /// A pickup's update, which takes it on Link's touch. One the pouch
    /// has no room for (a rupee with the wallet full or none held) it
    /// drops without the take [`Entries::taken`] hooks.
    pub pickup_update: u32,
    /// The Goron City spinning pot's update, its AI node's: `pot_updated`
    /// holds its prize at Link's level. See
    /// `docs/research/goron-pot-heart-piece.md`.
    pub pot_update: u32,
}

/// The game's functions, called from the hook or read by the host.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Funcs {
    /// The event argument setter `content_name` wraps.
    pub setter: u32,
    /// The drop reader `drop_actor` hooks.
    pub reader: u32,
    /// The pouch count query.
    pub count: u32,
    /// The name hash an `ActorHolder` keys its slots by.
    pub hash: u32,
    /// Requests a holder slot's actor be deleted.
    pub delete: u32,
    /// Creates an actor in a holder slot.
    pub create: u32,
    /// The drawn bow's component, its projectile's name
    /// (`BowParam.ShootableActor`), and the copy of that name into a fixed
    /// string.
    pub drawn_bow: u32,
    pub shootable: u32,
    pub name_copy: u32,
    /// Link's child test, which the bow draw's guide asks to pick the
    /// Slingshot's ("Shoot Seed") or the Bow's ("Shoot Arrow").
    pub childhood: u32,
    /// The actor creator, which the equipment code hands an armor's name.
    pub make_actor: u32,
    /// The game's own `malloc`.
    pub malloc: u32,
    /// Builds an event request in place.
    pub make_arg: u32,
    /// Asks the event manager to start a request.
    pub request: u32,
    /// Sets and releases the actor links a request holds.
    pub set_link: u32,
    pub release_link: u32,
    /// GameData's Bool getter and setter, and its UInt64 getter, by name
    /// hash.
    pub get_bool: u32,
    pub set_bool: u32,
    pub get_u64: u32,
    /// GameData's BoolExp getter, as `get_bool`: it runs the program.
    pub get_bool_exp: u32,
    /// Sets the world clock, in seconds since midnight.
    pub set_time: u32,
    /// Moves a character controller to a point.
    pub move_to: u32,
    /// Turns a character controller to a rotation, the slot after
    /// `move_to`'s in its vtable (`+0x110`, `+0xe8`): the game's one-shot
    /// rotation change.
    pub turn_to: u32,
    /// Sets the speed and direction Player asks the controller for.
    pub run_setter: u32,
    /// Sets an Items page cell's actor, and a cell button's unfocus and
    /// focus, which refresh the item detail panel.
    pub cell_set: u32,
    pub unfocus: u32,
    pub focus: u32,
    /// Seeks a layout animation to a frame, which colors an Items page
    /// cell's icon: usable, or on a button.
    pub anim_frame: u32,
    /// The item kind on a button for an age (the manager, child, 1).
    pub equipped: u32,
    /// Whether Link wears the named equipment (the pouch menu, a pointer
    /// to the name).
    pub worn: u32,
    /// Applies a cell layout's animation frames (the cell, 0).
    pub redraw: u32,
    /// Loads an Equipment cell's picture by name (its picture, &name, 0, 0).
    pub icon: u32,
    /// The resident actors' wake (the manager, &position, &3x3 rotation).
    pub cancel_sleep: u32,
    /// The request and release pause nodes' bodies (`SeqOneShotRequestPause`,
    /// `SeqOneShotReleasePause`), each taking the node.
    pub request_pause: u32,
    pub release_pause: u32,
    /// Places a system effect (the handle, &direction, &position, the
    /// scale in `s0`): `shop_select` wraps it.
    pub place_effect: u32,
    /// The catch's size read (a pointer to the landed fish's component),
    /// which `SetFishSize` writes to GameData.
    pub fish_size: u32,
    /// Sets an age's ZR item (the manager, age, kind, reason, flag). Kind
    /// -1 picks the first item that age can use, or none.
    pub zr_set: u32,
    /// A liftable's grade (a pointer to its liftable component), which the
    /// can-lift checks compare with Link's.
    pub lift_target: u32,
    /// Reads a struct's Bool member (the GameData manager, where the answer
    /// goes, the struct, the member's hash).
    pub member_bool: u32,
    /// The guide strip's slot count and one slot's fill: `(overlay, count)`
    /// and `(overlay, slot, button, guide)`.
    pub guide_count: u32,
    pub guide_set: u32,
    /// Rodata: the guide names, which the guide name table (beside them)
    /// points into. Nothing in code loads the table or `CannotWarp`, so
    /// they're found from here (`patch::warp_guide`).
    pub guide_base: u32,
    /// Queues a message to an actor (the sender's messenger, unused, the
    /// target's id and the message's kind, the payload), as a void area
    /// sends one.
    pub send: u32,
    /// A header tab's fill: `(tab, category, open)` sets its label (the
    /// category's, or "Unopened") and its − or + look. `(tab, current,
    /// animate)` lights it, `(tab, 0)` shows it. The − menu's tabs are
    /// built in `minus_tabs`, which adds the Randomizer tab.
    pub tab_set: u32,
    pub tab_light: u32,
    pub tab_show: u32,
    /// An ocarina guide slot's fill: `(slot, key)` sets its key icon and
    /// `(slot, text)` its line.
    pub guide_icon: u32,
    pub guide_text: u32,
    /// The pouch manager's list of one kind's items: `(manager, kind)`,
    /// kind 4 the key items. Each item's name, its pouch entry, the entry's
    /// key and whether Link holds it chain from the item, as the header's
    /// Key Items test does.
    pub pouch_list: u32,
    pub item_name: u32,
    pub item_entry: u32,
    pub entry_key: u32,
    pub key_held: u32,
    /// Whether Threads of Time and the Map are open, as the header asks:
    /// `(challenge log)` and `()`.
    pub log_open: u32,
    pub map_open: u32,
    /// A message by file and label: `(messages, out, &file, &label)`, 0
    /// when found. The pane at a path under a layout: `(path, root,
    /// &layout)`, the path's leaf. Sets each text pane of `layout` that
    /// names `key`: `(layout, key, message, 0, 0)`.
    pub message: u32,
    pub pane_find: u32,
    pub pane_text: u32,
    /// Rodata: the header's message file and its tabs' text pane, the
    /// names the tab fill looks its label up by.
    pub tab_file: u32,
    pub tab_pane: u32,
    /// Rodata: the text pane our page's title goes in.
    pub page_pane: u32,
    /// Rodata: the names an adult's Silver and Golden Gauntlets are worn by,
    /// which are their pouch names too.
    pub gauntlets_silver: u32,
    pub gauntlets_golden: u32,
    /// Whether the spinning pot still has a prize to drop (its AI node):
    /// not taken, and not lying dropped. And the drop itself, which lays
    /// the held prize at the pot's foot once its actor is ready, as a
    /// load with the prize dropped and not taken does.
    pub pot_may_drop: u32,
    pub pot_lay: u32,
}

/// The `bl`s the patch rewrites, each into a hook entry.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Calls {
    /// The event request's string argument calls, where an opening chest
    /// sets its `ContentName`.
    pub content1: u32,
    pub content2: u32,
    /// The bow draw's child test, which picks its guide.
    pub seed_guide: u32,
    /// The run node's call to the speed setter.
    pub run: u32,
    /// A hop's takeoff calls to it: from over the hop's cap, which it sets
    /// to the cap, and from under it, which it raises toward the cap.
    pub hop: u32,
    pub hop_slow: u32,
    /// The standing state's call to it, with the speed its clip moves
    /// Link: a stop's slide, nothing while he stands.
    pub stop: u32,
    /// The controller device's three `GetNpadStates` calls: full key,
    /// handheld and joy dual.
    pub npad_full: u32,
    pub npad_handheld: u32,
    pub npad_dual: u32,
    /// The equipment slots' child tests, at both gates: the equip request
    /// and the actor it makes.
    pub gear_request: u32,
    pub gear_actor: u32,
    /// The D-pad boots icon's `ldrb` of whether Link is a child, from the
    /// HUD status: a load, not a call, made a `bl` all the same.
    pub gear_hud: u32,
    /// The gauntlets' equip's `ldrb` of the same byte, which stops it for a
    /// child once the pair is noted as worn.
    pub gear_hands: u32,
    /// The pause menu's `cbz` past the test that greys a child's tunics
    /// out, on the child byte its prologue reads into w25.
    pub gear_menu: u32,
    /// The equipment cells' child test for the armor's worn mark, a
    /// `ccmp`, and the cells' call to the worn test.
    pub gear_worn: u32,
    pub gear_mark: u32,
    /// The equipment code's calls to the actor creator: in the actor
    /// maker, the pouch's maker and the spawner's three.
    pub gear_create1: u32,
    pub gear_create2: u32,
    pub gear_create3: u32,
    pub gear_create4: u32,
    pub gear_create5: u32,
    /// The pickup window's pouch count of the item Link got, the number it
    /// shows.
    pub pickup_count: u32,
    /// The shop shelf's placing of its select effect, the cursor, on
    /// the goods just selected.
    pub shop_select: u32,
    /// The `SetFishSize` action's call to the size read, which hands it the
    /// landed fish.
    pub fish_size: u32,
    /// The pouch add's two calls to the ZR setter that put a new item on
    /// Link's empty ZR, one per kind of add.
    pub zr_first1: u32,
    pub zr_first2: u32,
    /// The two can-lift checks' calls to the target grade read.
    pub lift_target1: u32,
    pub lift_target2: u32,
    /// The equip request's read of `IsGet`'s child Goron Bracelet member,
    /// before it puts the bracelet on a child's wrist.
    pub bracelet_worn: u32,
}

/// The branches the patch rewrites into `b`s: each where it is, and where
/// it skips to.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Branches {
    /// The physics step's `cbz` over the call into Havok's trace recorder,
    /// and where it skips to. Made a `b`, the recorder never runs and holds
    /// the cave.
    pub gate: u32,
    pub gate_to: u32,
    /// FreeType's default module setup registering the t1cid driver, the
    /// first of six for font formats the game doesn't ship, and where it
    /// skips to: psaux's registration. Made a `b`, those six drivers never
    /// register and their code holds rooms.
    pub fonts: u32,
    pub fonts_to: u32,
    /// Link's "can he catch the Boomerang" check's `tbz` into its child
    /// test (the age override, then `PlayerGameParam.IsChild`), and where it
    /// skips to: whether the Boomerang is back. Made a `b`, the adult
    /// catches it as the child does, and every selector that asks gets the
    /// same answer.
    pub catch: u32,
    pub catch_to: u32,
    /// Where the `tbz` at `catch` goes in the game's own code, which the
    /// patch's checks read the original's word against.
    pub catch_orig: u32,
    /// The boot state's `tbz` that returns early for a child, and where it
    /// goes. Made a `b`, a child's boots work as the adult's do.
    pub boots: u32,
    pub boots_to: u32,
    /// The pause overlay's preset map (`setPreset`): its `cmp` of the
    /// preset with the last one, and where the `b.hi` after it goes, the
    /// header rebuild. Made a `b`, the Randomizer tab's preset maps to its
    /// category there.
    pub preset_map: u32,
    pub preset_map_to: u32,
    /// Its tab sound pick, the same `cmp`, and where its `b.hi` goes, the
    /// default sounds. Made a `b`, the tab's preset takes the − menu's.
    pub preset_sound: u32,
    pub preset_sound_to: u32,
    /// The header build's − branch, its `mov w1, #4` after the pouch
    /// manager's GOT page. Made a `b`, `minus_tabs` builds the four tabs.
    pub minus_header: u32,
}

/// The sizes the game keeps in its code, each by the word that loads it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sizes {
    /// The breakables' heap: the `movk` that puts its size over the count
    /// of breakables it's for.
    pub breakables: u32,
}

/// The game's stubs for `nn::hid::GetNpadStates` the `npad_*` calls go to,
/// and for the system tick the hook keeps time by. The hook reaches them
/// through its slots.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Imports {
    /// Full key, handheld and joy dual.
    pub npad_full: u32,
    pub npad_handheld: u32,
    pub npad_dual: u32,
    /// `nn::os::GetSystemTick` and `GetSystemTickFrequency`: the pair the
    /// game times itself by, which every runner keeps in step.
    pub tick: u32,
    pub tick_frequency: u32,
}

/// The slots in the GOT that hold the address of a manager.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Got {
    /// The pointers to the event manager, GameData and the world.
    pub events: u32,
    pub gamedata: u32,
    pub world: u32,
    /// The pointer to the pouch menu.
    pub pouch_menu: u32,
    /// The pointer to the actor system, which holds the heap every actor's
    /// own is cut from. Only the host reads it, as the heaps' vtables.
    pub actors: u32,
}

/// Globals in bss.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bss {
    /// The pointer to the pouch manager.
    pub manager: u32,
    /// The pointer to the effect system, which holds the effect file the
    /// ice's `Look` sizes.
    pub effects: u32,
    /// The live actor table's header pointer and its slot count, which the
    /// host reads.
    pub actors_table: u32,
    pub actors_capacity: u32,
    /// The pointer to the challenge log, which says whether Threads of
    /// Time is open, and to the message system's holder.
    pub challenges: u32,
    pub messages: u32,
    /// The pointer to the screen manager, which finds a screen by its
    /// name's hash.
    pub screens: u32,
}

/// The vtables objects are recognised by.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vtables {
    /// A holder slot's vtable.
    pub slot: u32,
    /// What an empty actor link points at.
    pub link_empty: u32,
    /// The player actor's vtable, and its movement component's.
    pub player: u32,
    pub movement: u32,
    /// The vtable of Link's character controller, which holds `move_to` and
    /// `turn_to`.
    pub controller: u32,
    /// A Life component's, which the host reads.
    pub life: u32,
    /// The kinds of memory heap: one that only grows, the two that keep
    /// their free blocks on a list, and the general one the big heaps are.
    pub heap_frame: u32,
    pub heap_list: u32,
    pub heap_unit: u32,
    pub heap_general: u32,
}

/// Where our pieces go in `main`, and where the room for each ends. The
/// hook's code goes in rooms of dead code, which [`Regions::rooms`] lists
/// and the build packs it into, the entry table first in the cave: Havok's
/// physics trace recorder, which a patch keeps from ever running, and
/// code only it reaches. Each room ends at the first word past it the
/// Mac's game rewrites, which a cheat can't write over. The table goes in
/// the zero padding after rodata, and the chest list in the zeroed page
/// tail after bss. The padding after text stays free: every other code mod
/// uses it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Regions {
    /// The recorder's start, where the entry table goes, and its room's
    /// end.
    pub cave: u32,
    pub cave_end: u32,
    /// A function only the recorder's dispatcher calls.
    pub far: u32,
    pub far_end: u32,
    /// More of the code only the dispatcher reaches, past `far`.
    pub far2: u32,
    pub far2_end: u32,
    /// A function only `far`'s function calls.
    pub far3: u32,
    pub far3_end: u32,
    /// Ten trace collector helpers only the recorder and `far`'s function
    /// call, up to `far3`'s.
    pub far4: u32,
    pub far4_end: u32,
    /// The recorder's shape payload writer and six of the helpers only it
    /// calls. Both ends sit a way into a function: the writer's and the
    /// helpers' first words are templated code the game has many copies
    /// of, which the port can't find once.
    pub far5: u32,
    pub far5_end: u32,
    /// The recorder's shape callback (`onShapeMutated`) from one word past
    /// its rewritten word. Only the recorder's dead set-up registers it.
    pub far6: u32,
    pub far6_end: u32,
    /// The recorder's constraint payload writer and the helpers only it
    /// calls.
    pub far7: u32,
    pub far7_end: u32,
    /// `hkArray` growth helpers only the recorder's dead code calls.
    pub far8: u32,
    pub far8_end: u32,
    /// Helpers only the recorder calls.
    pub far9: u32,
    pub far9_end: u32,
    /// The shape writer's tail, past `far5`.
    pub far10: u32,
    pub far10_end: u32,
    /// The recorder's set-up and callbacks, which only its dead set-up
    /// registers.
    pub far11: u32,
    pub far11_end: u32,
    /// The dead tails of two recorder functions.
    pub far12: u32,
    pub far12_end: u32,
    /// FreeType's bdf driver, which only `fonts` skips registering.
    pub far13: u32,
    pub far13_end: u32,
    /// FreeType's winfonts and pcf drivers.
    pub far14: u32,
    pub far14_end: u32,
    /// FreeType's pfr and type42 drivers.
    pub far15: u32,
    pub far15_end: u32,
    /// The tail of FreeType's t1cid driver.
    pub far16: u32,
    pub far16_end: u32,
    /// More of FreeType's skipped drivers' code.
    pub far17: u32,
    pub far17_end: u32,
    /// More of FreeType's skipped drivers' code.
    pub far18: u32,
    pub far18_end: u32,
    /// More of FreeType's skipped drivers' code.
    pub far19: u32,
    pub far19_end: u32,
    /// The seed's table, and where its room ends: the start of data.
    pub table: u32,
    pub table_end: u32,
    /// The first byte after bss. sloperinaGZ keeps its hook and lock slots
    /// in the 16 bytes from here, so the list keeps clear of them.
    pub bss_end: u32,
    /// Where the hook leaves an 8 byte mark (`PANICKED`, `BADTABLE`) and the
    /// return address of its stop, in the list page's last 16 bytes, for
    /// reading from outside when the game hangs.
    pub panic: u32,
    /// The end of the list's page.
    pub list_end: u32,
    /// The end of `main`'s text, every instruction the game has.
    pub text_end: u32,
}

/// A room of dead code the hook's code goes in: its name, where it starts
/// and where it ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub name: &'static str,
    pub at: u32,
    pub end: u32,
}

impl Room {
    pub const fn size(&self) -> u32 {
        self.end - self.at
    }
}

impl Regions {
    /// Every room the build packs the hook's code into, the cave first. A
    /// new room is a field pair above, its value in each build, a port
    /// row pair and a line here.
    pub const fn rooms(&self) -> [Room; 20] {
        const fn room(name: &'static str, at: u32, end: u32) -> Room {
            Room { name, at, end }
        }
        [
            room("cave", self.cave, self.cave_end),
            room("far", self.far, self.far_end),
            room("far2", self.far2, self.far2_end),
            room("far3", self.far3, self.far3_end),
            room("far4", self.far4, self.far4_end),
            room("far5", self.far5, self.far5_end),
            room("far6", self.far6, self.far6_end),
            room("far7", self.far7, self.far7_end),
            room("far8", self.far8, self.far8_end),
            room("far9", self.far9, self.far9_end),
            room("far10", self.far10, self.far10_end),
            room("far11", self.far11, self.far11_end),
            room("far12", self.far12, self.far12_end),
            room("far13", self.far13, self.far13_end),
            room("far14", self.far14, self.far14_end),
            room("far15", self.far15, self.far15_end),
            room("far16", self.far16, self.far16_end),
            room("far17", self.far17, self.far17_end),
            room("far18", self.far18, self.far18_end),
            room("far19", self.far19, self.far19_end),
        ]
    }
}

/// What the running hook calls through, flat, as the table the hook reads
/// at run time ([`Table::offsets`](crate::Table)): a copy of the build's own
/// offsets, made by [`Build::offsets`]. Its order is the order of the hook's
/// loads, so it keeps the order the hook was first laid out in, and this one
/// list names each field and where in the build it comes from.
macro_rules! offsets {
    ($($field:ident = $group:ident.$from:ident,)*) => {
        #[repr(C)]
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Offsets {
            $(pub $field: u32,)*
        }

        impl Build {
            /// The hook's view of this build.
            pub const fn offsets(&self) -> Offsets {
                Offsets {
                    $($field: self.$group.$from,)*
                }
            }
        }
    };
}

offsets! {
    setter = funcs.setter,
    reader = funcs.reader,
    count = funcs.count,
    manager = bss.manager,
    hash = funcs.hash,
    delete = funcs.delete,
    create = funcs.create,
    slot_vtable = vtables.slot,
    map_loaded = entries.map_loaded,
    chest_made = entries.chest_made,
    granted = entries.granted,
    link_update = entries.link_update,
    picked = entries.picked,
    taken = entries.taken,
    nock = entries.nock,
    drawn_bow = funcs.drawn_bow,
    shootable = funcs.shootable,
    name_copy = funcs.name_copy,
    emptied = entries.emptied,
    childhood = funcs.childhood,
    malloc = funcs.malloc,
    make_arg = funcs.make_arg,
    request = funcs.request,
    set_link = funcs.set_link,
    release_link = funcs.release_link,
    link_empty = vtables.link_empty,
    get_bool = funcs.get_bool,
    set_bool = funcs.set_bool,
    get_u64 = funcs.get_u64,
    get_bool_exp = funcs.get_bool_exp,
    events = got.events,
    gamedata = got.gamedata,
    world = got.world,
    set_time = funcs.set_time,
    player_vtable = vtables.player,
    move_vtable = vtables.movement,
    move_to = funcs.move_to,
    turn_to = funcs.turn_to,
    controller_vtable = vtables.controller,
    run_setter = funcs.run_setter,
    items_built = entries.items_built,
    items_left = entries.items_left,
    ui_update = entries.ui_update,
    equipment_built = entries.equipment_built,
    equipment_left = entries.equipment_left,
    cell_set = funcs.cell_set,
    unfocus = funcs.unfocus,
    focus = funcs.focus,
    anim_frame = funcs.anim_frame,
    equipped = funcs.equipped,
    worn = funcs.worn,
    pouch_menu = got.pouch_menu,
    redraw = funcs.redraw,
    icon = funcs.icon,
    effects = bss.effects,
    resident_create = entries.resident_create,
    cancel_sleep = funcs.cancel_sleep,
    request_pause = funcs.request_pause,
    release_pause = funcs.release_pause,
    guide_count = funcs.guide_count,
    guide_set = funcs.guide_set,
    tab_set = funcs.tab_set,
    tab_light = funcs.tab_light,
    tab_show = funcs.tab_show,
    guide_icon = funcs.guide_icon,
    guide_text = funcs.guide_text,
    pouch_list = funcs.pouch_list,
    item_name = funcs.item_name,
    item_entry = funcs.item_entry,
    entry_key = funcs.entry_key,
    key_held = funcs.key_held,
    log_open = funcs.log_open,
    map_open = funcs.map_open,
    message = funcs.message,
    pane_find = funcs.pane_find,
    pane_text = funcs.pane_text,
    tab_file = funcs.tab_file,
    tab_pane = funcs.tab_pane,
    page_pane = funcs.page_pane,
    screens = bss.screens,
    challenges = bss.challenges,
    messages = bss.messages,
    pot_may_drop = funcs.pot_may_drop,
    pot_lay = funcs.pot_lay,
}

mod v65536;
pub use v65536::V65536;

/// Game 1.1.1's (package v131072).
pub const V131072: Build = Build {
    entries: Entries {
        map_loaded: 0x108_3e20,
        chest_made: 0xd2_72f0,
        granted: 0x110_d570,
        link_update: 0x2c2_15e0,
        picked: 0x101_55d0,
        taken: 0xc6_f620,
        nock: 0x2df_eea0,
        emptied: 0x279_a7a0,
        items_built: 0xa7_13b0,
        items_left: 0xa7_6770,
        ui_update: 0x6e_6be0,
        equipment_built: 0xa6_c800,
        equipment_left: 0xa7_0ff0,
        resident_create: 0x94_5610,
        ocarina_input: 0x329_2070,
        select_drops: 0x2ef_45e0,
        lift_grade: 0x2e8_78d0,
        guides_set: 0xa6_97b0,
        system_update: 0x33c_e600,
        jump_check: 0x7f_b690,
        song_guides: 0x33f_33e0,
        pickup_update: 0x2e8_8f70,
        pot_update: 0x26e_ec90,
    },
    funcs: Funcs {
        setter: 0xfe_3fe0,
        reader: 0xbd_1c00,
        count: 0x59_63e0,
        hash: 0x17_39e0,
        delete: 0xe9_1290,
        create: 0xc1_7400,
        drawn_bow: 0x2e0_0870,
        shootable: 0x2d0_9f60,
        name_copy: 0x2b_5480,
        childhood: 0x4b_6db0,
        make_actor: 0x37_2a70,
        malloc: 0x14c_6c90,
        make_arg: 0xd7_9f10,
        request: 0xd7_a820,
        set_link: 0x2b_c440,
        release_link: 0x20_b6f0,
        get_bool: 0x20_d9c0,
        set_bool: 0x68_2b20,
        get_u64: 0x57_a380,
        get_bool_exp: 0x3e_29e0,
        set_time: 0x345_22d0,
        move_to: 0x6b_2530,
        turn_to: 0x6b_8910,
        run_setter: 0x93_52f0,
        cell_set: 0xa7_3060,
        unfocus: 0xab_5080,
        focus: 0xab_4ec0,
        anim_frame: 0x2d_2d90,
        equipped: 0x17_b6e0,
        worn: 0xa7_1080,
        redraw: 0x20_8350,
        icon: 0xa7_37e0,
        cancel_sleep: 0x94_3550,
        request_pause: 0xd9_aec0,
        release_pause: 0xda_d2c0,
        place_effect: 0x373_e690,
        fish_size: 0x2d0_af00,
        zr_set: 0x121_1c00,
        lift_target: 0x2d0_c640,
        member_bool: 0x17_9f70,
        guide_count: 0xa6_8f60,
        guide_set: 0xa6_acb0,
        guide_base: 0x3f1_65d0,
        send: 0x265_4b20,
        tab_set: 0xa6_ab50,
        tab_light: 0x2c_cf60,
        tab_show: 0x20_8350,
        guide_icon: 0xa6_7ca0,
        guide_text: 0xa6_7d10,
        pouch_list: 0xa6_f690,
        item_name: 0xa520,
        item_entry: 0xd4_66a0,
        entry_key: 0xa4c0,
        key_held: 0x18_1160,
        log_open: 0x338_5f50,
        map_open: 0x33e_6710,
        message: 0xa6_b060,
        pane_find: 0x43_c4a0,
        pane_text: 0x43_b970,
        tab_file: 0x3cd_bf28,
        tab_pane: 0x3dc_2306,
        page_pane: 0x3cf_41c6,
        gauntlets_silver: 0x3f1_3ea7,
        gauntlets_golden: 0x3f1_3ec4,
        pot_may_drop: 0x26e_e010,
        pot_lay: 0x26e_e0a0,
    },
    calls: Calls {
        content1: 0x2ae_0828,
        content2: 0x2ae_08cc,
        seed_guide: 0x4b_01a4,
        run: 0x93_4990,
        hop: 0x93_b748,
        hop_slow: 0x93_b608,
        stop: 0x93_2be8,
        npad_full: 0x346_966c,
        npad_handheld: 0x346_9698,
        npad_dual: 0x346_94f8,
        gear_request: 0x2df_6d84,
        gear_actor: 0x101_4010,
        gear_hud: 0x2d_4998,
        gear_hands: 0xa7_b334,
        gear_menu: 0x33b_a69c,
        gear_worn: 0xa7_0818,
        gear_mark: 0xa7_05a8,
        gear_create1: 0x101_47c0,
        gear_create2: 0x2df_8c20,
        gear_create3: 0x2e0_2208,
        gear_create4: 0x2e0_2934,
        gear_create5: 0x2e0_3014,
        pickup_count: 0xa6_8784,
        shop_select: 0x288_ab90,
        fish_size: 0x2fa_0984,
        zr_first1: 0x111_0198,
        zr_first2: 0x111_227c,
        lift_target1: 0x2e5_1988,
        lift_target2: 0x2e5_0694,
        bracelet_worn: 0x2df_6f3c,
    },
    branches: Branches {
        gate: 0x17d_59bc,
        gate_to: 0x17d_59c4,
        fonts: 0x15f_e2e0,
        fonts_to: 0x15f_e340,
        catch: 0x41_0250,
        catch_to: 0x41_0258,
        catch_orig: 0x41_02f0,
        boots: 0x4b_6ed8,
        boots_to: 0x4b_6ef4,
        preset_map: 0xa6_8f0c,
        preset_map_to: 0xa6_8ed4,
        preset_sound: 0xa6_8ee4,
        preset_sound_to: 0xa6_8c04,
        minus_header: 0xa6_949c,
    },
    sizes: Sizes {
        breakables: 0x31f_438c,
    },
    imports: Imports {
        npad_full: 0x3c4_2800,
        npad_handheld: 0x3c4_2830,
        npad_dual: 0x3c4_27f0,
        tick: 0x3c4_1fd0,
        tick_frequency: 0x3c4_2ec0,
    },
    got: Got {
        events: 0x4c7_e090,
        gamedata: 0x4c7_e180,
        // The slot the game's own set-time node reads. The one at 0x4c7_e878
        // also has a clock-like object at +0x510, and nothing reads that one.
        world: 0x4c7_e898,
        pouch_menu: 0x4c7_e0d0,
        actors: 0x4c7_f3e0,
    },
    bss: Bss {
        manager: 0x4e7_8e28,
        effects: 0x4e8_40e0,
        actors_table: 0x4e9_0da8,
        actors_capacity: 0x4e9_0da0,
        challenges: 0x4e7_cfa8,
        messages: 0x4e9_82e0,
        screens: 0x4e8_4518,
    },
    vtables: Vtables {
        slot: 0x4b4_69a0,
        link_empty: 0x497_4b20,
        player: 0x4b2_5e18,
        movement: 0x4b4_c460,
        controller: 0x4c3_4f10,
        life: 0x4b4_86a0,
        heap_frame: 0x4bf_78e0,
        heap_list: 0x4bf_72c8,
        heap_unit: 0x4bf_77a8,
        heap_general: 0x4bf_79e8,
    },
    regions: Regions {
        cave: 0x17f_1680,
        cave_end: 0x17f_58e0,
        far: 0x17f_60c0,
        far_end: 0x17f_8a1c,
        far2: 0x17f_8d68,
        far2_end: 0x17f_9e24,
        far3: 0x18c_e23c,
        far3_end: 0x18c_fa20,
        far4: 0x18c_d3ac,
        far4_end: 0x18c_e238,
        far5: 0x18a_fa8c,
        far5_end: 0x18b_18bc,
        far6: 0x17e_e158,
        far6_end: 0x17e_ed18,
        far7: 0x18b_2184,
        far7_end: 0x18b_3794,
        far8: 0x185_9864,
        far8_end: 0x185_a720,
        far9: 0x17f_cfe0,
        far9_end: 0x17f_dcc0,
        far10: 0x18b_18bc,
        far10_end: 0x18b_2180,
        far11: 0x17e_d778,
        far11_end: 0x17e_e024,
        far12: 0x18c_fce8,
        far12_end: 0x18d_01ac,
        far13: 0x163_7070,
        far13_end: 0x163_be80,
        far14: 0x162_f490,
        far14_end: 0x163_2cc4,
        far15: 0x162_c75c,
        far15_end: 0x162_e630,
        far16: 0x162_7400,
        far16_end: 0x162_9200,
        far17: 0x162_a760,
        far17_end: 0x162_c2a0,
        far18: 0x162_94e0,
        far18_end: 0x162_a730,
        far19: 0x163_2d34,
        far19_end: 0x163_3520,
        table: 0x484_c080,
        table_end: 0x484_d000,
        bss_end: 0x4e9_a4d0,
        panic: 0x4e9_aff0,
        list_end: 0x4e9_b000,
        text_end: 0x3c4_61d0,
    },
};
