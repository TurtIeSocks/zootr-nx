//! Actors, what they're made of, and what only Link has.

use super::chest::{Holder, Params};
use super::{At, Field};

/// Starts a [`Hop`], with 1 as Link's jump does.
pub type Launch = unsafe extern "C" fn(hop: At<Hop>, _: u32);

super::layout! {
    /// Any actor: Link, an enemy, a pickup.
    Actor {
        VTABLE: usize = 0x0,
        /// 3 or 6 while it sleeps.
        STATE: u32 = 0x2c,
        MESSENGER: Messenger = 0x40,
        NAME: At<Text> = 0x260,
        COMPONENTS: At<Components> = 0x270,
        POSITION: [f32; 3] = 0x31c,
        /// Its position, then its rotation.
        POSE: [f32; 12] = 0x31c,
        /// A 3x3 matrix, row by row.
        ROTATION: [f32; 9] = 0x328,
        PLACEMENT: At<Placement> = 0x3d8,
        /// Who a message goes to.
        ID: u32 = 0x3e8,
    }

    /// A string, NUL ended.
    Text {}

    /// Where a text is and the room it has, its NUL included.
    Buffer {
        TEXT: At<Text> = 0x0,
        ROOM: i32 = 0x8,
        /// The text itself, in one that keeps its own.
        OWN: Text = 0x10,
    }

    /// What an actor sends messages with.
    Messenger {}

    /// The record an actor was placed by.
    Placement {
        /// All ones when no placement made it.
        HASH: u64 = 0x88,
    }

    /// What an actor is made of. A part it doesn't have is null.
    Components {
        PLACED: At<Placed> = 0x0,
        SHAPE: At<Shape> = 0x8,
        /// What it holds for Link: a chest's content.
        HOLDER: At<Holder> = 0x110,
        BAD_CONDITIONS: At<BadConditions> = 0x1b0,
        EQUIPMENT_USER: At<EquipmentUser> = 0x200,
        MODEL: At<Model> = 0x260,
        MOVEMENT: At<Movement> = 0x320,
        PLAYER: At<PlayerComponent> = 0x358,
        CAMERA: At<CameraComponent> = 0x360,
        CAMERA_TARGET: At<CameraTarget> = 0x368,
        CONTROLLER: Controller = [0x50, 0x20, 0x10, 0x8],
    }

    /// What its placement sets on an actor.
    Placed {
        PARAMS: At<Params> = 0x10,
    }

    /// What ails an actor: burning, frozen.
    BadConditions {
        /// The ones on it now, a bit per type.
        ON: u32 = 0x154,
    }

    /// What Link's items work through.
    EquipmentUser {
        /// The name hash of what he nocks, which the nock, the shot and the
        /// releases all read.
        PROJECTILE: u32 = 0x12b4,
        /// The equipment slots with a piece on, a bit each.
        ON: u32 = 0x12d0,
    }

    Model {
        /// Any bit set hides it.
        HIDDEN: u8 = 0xe4,
        /// Its low bit tells the game the hide mask crossed zero.
        DIRTY: u8 = 0x120,
    }

    /// What draws an actor.
    Shape {
        VTABLE: usize = 0x0,
        DRAWN: At<Drawn> = 0x18,
        LOOKS: At<Looks> = 0x78,
    }

    /// The model as it's drawn now.
    Drawn {}

    /// The color animations an actor's model is set to as it's made.
    Looks {
        VTABLE: usize = 0x0,
        COUNT: u32 = 0x10,
        FIRST: At<Look> = 0x18,
    }

    Look [0x60] {
        NAME: At<Text> = 0x0,
        /// The frame it's held on. Under 0 it's passed over.
        FRAME: f32 = 0x50,
    }

    /// How Link moves. It's part of his player object.
    Movement {
        ACTOR: At<Actor> = 0x18,
    }

    /// Any part of an actor.
    Component {
        ACTOR: At<Actor> = 0x18,
    }

    /// What Link's moves run on, from a run to a hop.
    MoveState {
        ACTOR: At<Actor> = 0x18,
    }

    /// Link's player object.
    Player {
        VTABLE: usize = 0x0,
        RESOURCE: At<Resource> = 0x10,
        /// His hearts, in quarters.
        LIFE: At<Gauge> = 0x1cd8,
        MOVEMENT: Movement = 0x1d50,
        /// What he's doing.
        VERB: u32 = 0x36e8,
        MAGIC_HASH: u32 = 0x3af0,
        MAGIC: i32 = 0x3afc,
    }

    /// A value Link keeps, and the hash of its name in GameData.
    Gauge {
        VALUE: i32 = 0x8,
        HASH: u32 = 0xc,
    }

    Resource {
        NAME: Text = 0x58,
    }

    /// Link's own component: what he shows, says and comes back to.
    PlayerComponent {
        /// The buttons he acts on, as the game maps them.
        ACTIONS: At<Actions> = 0x40,
        /// The mask he shows, which the game sets each frame from the head
        /// slot: 0 for none, or one put away with the D-pad.
        MASK: u32 = 0x7f4,
        /// Among them, the empty bow's messages.
        FLAGS: u32 = 0xe38,
        /// Where he comes back from a void: two slots, a position every 16
        /// bytes and a yaw every 4.
        RESTART_AT: [f32; 3] = 0x18a4,
        RESTART_YAW: f32 = 0x18c4,
        /// Its bit 4 picks the second slot.
        RESTART_SLOT: u8 = 0x1c34,
    }

    Actions {
        /// Its low bit is the jump's, for about a frame on each press.
        PRESSED: u8 = 0x0,
    }

    CameraComponent {
        /// The part it followed last. A new one makes it snap behind Link.
        FOLLOWED: At<CameraTarget> = 0xfe0,
    }

    /// What a camera follows on Link.
    CameraTarget {}

    /// What moves an actor through the world.
    Controller {
        VTABLE: usize = 0x0,
        HOP: At<Hop> = 0x30,
        WATER: At<Water> = 0x38,
        /// How long it has been falling.
        FALLING: f32 = 0x1dc,
    }

    /// What sends an actor up.
    Hop {
        VTABLE: At<HopMoves> = 0x0,
        /// How high the next one goes, in metres.
        HEIGHT: f32 = 0x3c,
    }

    HopMoves {
        LAUNCH: Launch = 0x60,
    }

    /// The water at a controller.
    Water {
        SURFACE: f32 = 0xec,
        /// How deep under it the actor is.
        DEPTH: f32 = 0x120,
        /// 1 while the actor is in it.
        IN: u8 = 0x190,
        VALID: u16 = 0x1d0,
    }

    /// A step of an actor's AI.
    Node {
        RUN: At<AiRun> = 0x8,
    }

    /// The AI a node runs in.
    AiRun {
        ACTOR: At<AiActor> = 0x8,
    }

    /// An actor as its AI sees it.
    AiActor {
        ACTOR: At<Actor> = 0x1f0,
    }

    /// What the drop reader is asked for.
    DropRead {
        ACTOR: At<Actor> = 0x40,
    }

    /// What a beaten enemy drops, asked of the drop selector.
    DropRequest {
        SOURCE: At<Actor> = 0x40,
    }

    /// What makes the actors that outlive an area: the cameras, Link at
    /// each age, Navi.
    Residents {
        COMMON: ResidentList = 0x28,
        CHILD: ResidentList = 0x38,
        ADULT: ResidentList = 0x48,
    }

    ResidentList {
        COUNT: u32 = 0x0,
        ENTRIES: At<Resident> = 0x8,
    }

    Resident [0x70] {
        LINK: At<ActorLink> = 0x8,
        ID: u32 = 0x10,
    }

    /// Holds an actor while its id is the one asked for.
    ActorLink {
        VTABLE: usize = 0x0,
        ACTOR: At<Actor> = 0x40,
        ID: u32 = 0x48,
    }

    /// The table of every live actor.
    ActorTable {
        SLOTS: ActorSlot = 0x40,
    }

    ActorSlot [0x60] {
        ACTOR: At<Actor> = 0x0,
    }

    /// The health an enemy has left.
    Life {
        VTABLE: usize = 0x0,
        OWNER: At<Actor> = 0x8,
        /// The health's own entry, then the most's.
        ENTRY: usize = 0x10,
        LEFT: i32 = 0x18,
        MOST_ENTRY: usize = 0x20,
        MOST: i32 = 0x28,
    }
}

impl PlayerComponent {
    /// Restart slot `slot`'s position.
    pub const fn restart_at(slot: usize) -> Field<Self, [f32; 3]> {
        Self::RESTART_AT.nth(slot, 16)
    }

    /// Restart slot `slot`'s yaw.
    pub const fn restart_yaw(slot: usize) -> Field<Self, f32> {
        Self::RESTART_YAW.nth(slot, 4)
    }
}

impl At<Actor> {
    /// One of the parts it's made of, or `None` if it has none like it.
    ///
    /// # Safety
    /// This is null or a live actor.
    #[inline(always)]
    pub unsafe fn part<P>(self, part: Field<Components, At<P>>) -> Option<At<P>> {
        unsafe { self.to(Actor::COMPONENTS)?.to(part) }
    }
}

impl At<Node> {
    /// The actor whose AI this is a step of.
    ///
    /// # Safety
    /// This is a node of a running AI.
    #[inline(always)]
    pub unsafe fn actor(self) -> Option<At<AiActor>> {
        unsafe { self.to(Node::RUN)?.to(AiRun::ACTOR) }
    }
}

impl At<Text> {
    pub const fn chars(self) -> *const u8 {
        self.0 as *const u8
    }
}
