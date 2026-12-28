//! The arguments of the commands that drive the running game: `dev` and
//! `mem`.

use clap::Subcommand;

use anyhow::Result;
use zootr_game::world::Era;
use zootr_live::dev::aim::Weapon;
use zootr_live::dev::moves::Move;
use zootr_live::dev::ocarina::Song;
use zootr_services::asked::parsers::worded;

/// A `dev` command: `find`, which answers from the dump, or one that acts
/// on the running game.
#[derive(Subcommand)]
pub enum Dev {
    /// The exact names the other commands take, from part of one: the
    /// exact name first, then names holding the text (case ignored), then
    /// near misses. `thing`s are the placements of Link's map with their
    /// hashes, nearest first, or every map's names with no game up.
    Find {
        #[arg(value_enum)]
        kind: zootr_live::find::Kind,
        text: String,
        /// One JSON object instead of lines.
        #[arg(long)]
        json: bool,
    },
    #[command(flatten)]
    Running(DevCommand),
}

/// The `dev` commands that act on the running game.
#[derive(Subcommand)]
pub enum DevCommand {
    /// The map, the age, whether Link is dead, and whether a teleport
    /// would be refused.
    State,
    /// Save a frame of the game, its picture alone (no desktop around
    /// it), and say where. A read: it needs no turn.
    Shot {
        /// The `.png` to write. Without it, a folder of its own under the
        /// play folder.
        out: Option<std::path::PathBuf>,
    },
    /// Where Link stands, as a room file names a spot, and the dungeon
    /// room he is in.
    Here {
        #[arg(long)]
        json: bool,
    },
    /// Which way the camera looks at Link, as the 3D map reads it to turn
    /// with it. With `--secs`, each change over that long, then how long a
    /// read took.
    Camera {
        #[arg(long)]
        secs: Option<f32>,
    },
    /// Whether Link is in bounds: what's under him (navmesh, collision
    /// floor, water or nothing), the room file part he's on, whether
    /// logic reaches it with what he holds, whether he's in the abyss, and
    /// a verdict: `in bounds`, `out of bounds (why)` or `unknown (why)`.
    /// `move`, `go` and `warp` add the verdict when it isn't in bounds.
    Where {
        #[arg(long)]
        json: bool,
    },
    /// Send Link to `MAP/SPOT`, switching age first when it's the other
    /// age's map. With no place, lists every one, as `zootr spawns` does.
    Teleport {
        #[arg(allow_hyphen_values = true)]
        place: Option<String>,
        /// Then warp beside this placed actor of the map, e.g.
        /// the one `probe actors` lists.
        #[arg(long, value_name = "ACTOR", requires = "place")]
        near: Option<String>,
        /// Where by the actor to land, as `dev warp --side` lands.
        #[arg(long, value_enum, default_value_t)]
        side: zootr_live::dev::stand::Spot,
        /// Arrive as this age, whatever the map's age: child into an adult
        /// map tests a target that age has no map for.
        #[arg(long = "as", value_parser = worded::<Era>(), requires = "place")]
        age: Option<Era>,
        /// Write this GameData value before the teleport and all through
        /// its load, which a load clears (a Business Scrub's seller flag):
        /// `NAME=VALUE`, or a bare `NAME` for true. Repeat for more. Then
        /// waits for the landing and says where Link is and whether he's in
        /// bounds. `PLACE` may then be a target of Link's map too.
        #[arg(long, value_name = "NAME=VALUE", requires = "place")]
        hold: Vec<String>,
    },
    /// Warp Link beside a placed actor of the current map, by its actor
    /// name or its placement hash from `probe actors`, or onto a spot
    /// given as `x,y,z`. By hash it goes by where the actor stands now (a
    /// pushed block), and lands clear of its collision. A name the map
    /// places more than once is refused with each one's hash.
    Warp {
        #[arg(allow_hyphen_values = true)]
        actor: zootr_live::target::Target,
        /// Where by the actor to land. `auto` tries the spot `use` stands
        /// at, its top, its sides clear of it, then the floor under it, and
        /// lands on the first `dev where` judges in bounds, clear of other
        /// solids, or refuses with each one's reason. An asked spot lands
        /// unchecked: `top` is on its top face, `below` the floor under it
        /// (refused when it rests there).
        #[arg(long, value_enum, default_value_t)]
        side: zootr_live::dev::stand::Spot,
    },
    /// What's placed around Link in the current map, nearest first, each
    /// with a clock bearing from his facing (12 ahead, 3 to his right).
    /// Placements don't move: a rolling Goron isn't where this says.
    Around {
        /// How far to look, measured flat.
        #[arg(long, default_value_t = 15.0)]
        radius: f32,
        /// Also terrain, areas, anchors and locators.
        #[arg(long)]
        all: bool,
        /// One answer from the placements, the navmesh and the live
        /// actors: the ground (walls, drops, steps) by clock hour, then
        /// each thing once, `placed`, or `live` where a loaded actor
        /// stands now.
        #[arg(long, conflicts_with = "all")]
        live: bool,
        /// One JSON object instead of lines.
        #[arg(long)]
        json: bool,
    },
    /// What lies around Link by clock hour from his facing: walls, drops,
    /// steps and the things `around` lists, nearest first, each named.
    Scene {
        /// How far to look, measured flat.
        #[arg(long, default_value_t = 8.0)]
        radius: f32,
        /// One JSON object instead of lines.
        #[arg(long)]
        json: bool,
    },
    /// Walk Link to a placed actor of the current map, by its placement
    /// hash from `probe actors` or a name the map places once. Gives up
    /// with a reason (`no route`, `blocked`, `left map`, `event` or
    /// `budget`), never silently.
    Go {
        #[arg(allow_hyphen_values = true)]
        target: zootr_live::target::Target,
        /// Print the route (waypoints and the links, door, drop or step,
        /// between them) without moving Link.
        #[arg(long, conflicts_with_all = ["use_it", "warp", "budget"])]
        plan: bool,
        /// Then `use` it, once there.
        #[arg(long = "use")]
        use_it: bool,
        /// With no route, break the wall in the way with one of Link's
        /// bombs and walk on, else warp beside it and say `warped`.
        #[arg(long)]
        warp: bool,
        /// Seconds the walk may take.
        #[arg(long, default_value_t = zootr_live::nav::drive::BUDGET.as_secs())]
        budget: u64,
        /// One JSON object instead of lines.
        #[arg(long)]
        json: bool,
    },
    /// Push the stick toward a clock hour from Link's facing for SECS
    /// seconds, ZL first, then say what came of it: free, slowed, blocked
    /// (and what is there), dropped, climbed or cornered.
    Move {
        /// From his facing, as `scene` reads them: 12 ahead, 3 to his
        /// right. The stick has eight directions, so some hours share one.
        #[arg(value_parser = hour)]
        hour: u8,
        /// How long to push, at most 20 s. Link covers about 5 m a second.
        #[arg(value_parser = held)]
        secs: f32,
        /// One JSON object instead of lines.
        #[arg(long)]
        json: bool,
    },
    /// Play control lines back to back (`LUp~1.2`, `LUp+A~0.2`, `wait~0.5`,
    /// `shot`) while reading where Link stands every frame, then say how
    /// far he went, how high and low, and how far he got before he fell
    /// below his start height. With `--out`, saves the frames and
    /// `trace.json` there. A button that steps in a row name stays held
    /// across them (`ZR~1 ZR+X~0.2` holds ZR 1.2 s): a double tap needs a
    /// `wait` between.
    Trace {
        #[arg(required = true, value_parser = zootr_live::nav::trace::Step::parse)]
        steps: Vec<zootr_live::nav::trace::Step>,
        /// Seconds to keep reading after the last step.
        #[arg(long, default_value_t = zootr_live::nav::trace::SETTLE)]
        settle: f32,
        /// The folder for the frames and `trace.json`.
        #[arg(long)]
        out: Option<std::path::PathBuf>,
        /// One JSON object instead of lines.
        #[arg(long)]
        json: bool,
    },
    /// A running jump across a gap, from its near edge `from` to its far
    /// edge `to` (each `x,y,z`, as `logic derive` prints them): warp `run`
    /// m behind `from`, run at `to`, steering by where Link goes (no ZL,
    /// so nothing near gets locked onto), and X as he's due `past` m
    /// beyond `from`. Says whether he made it, where X went in, and the
    /// trace.
    Leap {
        #[arg(allow_hyphen_values = true, value_parser = point)]
        from: [f32; 3],
        #[arg(allow_hyphen_values = true, value_parser = point)]
        to: [f32; 3],
        /// How far behind the near edge the run starts, in m: Link reaches
        /// his full 4.5 m/s after about 3.
        #[arg(long, default_value_t = 3.0)]
        run: f32,
        /// How far past the near edge X goes in, in m: where the real lip
        /// sits past the navmesh's edge. Negative jumps early.
        #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
        past: f32,
        /// Seconds to keep reading after the jump.
        #[arg(long, default_value_t = zootr_live::nav::trace::SETTLE)]
        settle: f32,
        /// The folder for `trace.json`.
        #[arg(long)]
        out: Option<std::path::PathBuf>,
        /// One JSON object instead of lines.
        #[arg(long)]
        json: bool,
    },
    /// How far from a placed holder of the current map its button prompt
    /// shows: warp Link to spots along lines out from its front, farthest
    /// first, face it, and ask the vision model whether `word` is up. Says
    /// each line's edge and every spot tried, by where Link stood. The
    /// holder is its placement hash or a name the map places once.
    Reach {
        #[arg(allow_hyphen_values = true)]
        target: zootr_live::target::Target,
        /// The prompt's word, like `Open` or `Lift`.
        #[arg(long, default_value = "Open")]
        word: String,
        /// Degrees off the holder's front, clockwise from above.
        #[arg(
            long,
            value_delimiter = ',',
            allow_hyphen_values = true,
            default_value = "0"
        )]
        angles: Vec<f32>,
        /// The farthest spot tried, in m.
        #[arg(long, default_value_t = 2.4)]
        far: f32,
        /// The nearest spot tried, in m.
        #[arg(long, default_value_t = 0.6)]
        near: f32,
        /// The step between spots, in m.
        #[arg(long, default_value_t = 0.1, value_parser = positive)]
        step: f32,
        /// Keep each frame here.
        #[arg(long)]
        out: Option<std::path::PathBuf>,
        #[command(flatten)]
        vision: super::args::VisionArgs,
        /// One JSON object instead of lines.
        #[arg(long)]
        json: bool,
    },
    /// Put an item on ZR, or gear (boots, a tunic) on or off, through the
    /// menu: the item is given once more, so its page's cursor is on it,
    /// then A. Names as `give` or `--start` takes them. Says what ZR holds
    /// after.
    Equip { item: String },
    /// Turn Link to face a placed actor of the current map, by its
    /// placement hash or a name the map places once, or a spot given as
    /// `x,y,z`, then ZL, for aiming: a slingshot shot, a bomb throw or a
    /// run then goes its way. Says whether he faces it and how far off it
    /// is.
    Face {
        #[arg(allow_hyphen_values = true)]
        target: zootr_live::target::Target,
    },
    /// Shoot an item on ZR at a placement hash, a name the map places once
    /// or a spot `x,y,z`, above or below Link too: face it, turn the camera
    /// until it looks through it, then fire. Says `hit` from evidence (a
    /// flag changed, a hook pulled Link, the target gone) and how far off
    /// the look was.
    Aim {
        #[arg(allow_hyphen_values = true)]
        target: zootr_live::target::Target,
        /// The item to fire, put on ZR through the menu unless it's there.
        /// Without it, whatever ZR holds fires.
        #[arg(long, value_parser = worded::<Weapon>())]
        item: Option<Weapon>,
        /// One JSON object instead of lines.
        #[arg(long)]
        json: bool,
    },
    /// Put an item Link holds on through the menu, as a player can: one he
    /// lacks is refused with what he holds, and nothing is given. With
    /// `--at`, aim it there and fire as `aim` does, putting it on only when
    /// ZR holds another. Says what ZR holds, and `hit` with `--at`.
    Item {
        /// The item, as `give` or `--start` names it.
        name: String,
        /// A placement hash, a name the map places once or a spot `x,y,z`.
        #[arg(long, allow_hyphen_values = true)]
        at: Option<zootr_live::target::Target>,
        /// One JSON object instead of lines.
        #[arg(long)]
        json: bool,
    },
    /// A movement trick (a ZL lock, the stick and X: backflip, sidehops,
    /// a jump attack; or a running roll), played while Link's position is
    /// read: says how far it took him and which way by clock hour. `slash`
    /// with a target (its placement hash, or a name the map places once)
    /// turns Link to it, closes to sword range, locks on and swings, then
    /// says whether its Life dropped.
    Act {
        #[arg(value_parser = worded::<Move>())]
        r#move: Move,
        /// For `slash`: the target's placement hash, or a name the map
        /// places once.
        #[arg(allow_hyphen_values = true)]
        target: Option<zootr_live::target::Target>,
        /// One JSON object instead of lines.
        #[arg(long)]
        json: bool,
    },
    /// Take the ocarina out (d-pad Left), play a song's notes, and say from
    /// evidence whether the game heard it: `registered` once the prompt
    /// closes by itself, else `not registered` (and `not in songbook` when
    /// Link lacks it), the ocarina put away. With the flags and values
    /// that changed, and the map when the song took Link elsewhere.
    Ocarina {
        #[arg(value_parser = worded::<Song>())]
        song: Song,
        /// One JSON object instead of lines.
        #[arg(long)]
        json: bool,
    },
    /// Take a pickup by its placement hash, a name the map places once, or
    /// the name of a drop lying loose (the nearest),
    /// as a player does: run through it, then jump through it, then A on
    /// it. Says whether its live actor went and the flags and counts that
    /// changed.
    Collect {
        #[arg(allow_hyphen_values = true)]
        target: zootr_live::target::Target,
        /// One JSON object instead of lines.
        #[arg(long)]
        json: bool,
    },
    /// Push (or pull) a block by its placement hash or a name the map
    /// places once, from where its live actor stands now: Link beside the
    /// face away from the way, facing it, then A held with the stick, a
    /// step at a time. Says each step's block and Link, and how it ended:
    /// `reached`, `stuck`, `climbed` (Link mounted it), `no grab`, `left
    /// map`, `gone` or `max steps`.
    Push {
        #[arg(allow_hyphen_values = true)]
        target: zootr_live::target::Target,
        /// Toward this anchor (its placement hash, from `probe
        /// pushables`, or its name) or spot `x,y,z`, until the block
        /// reaches it.
        #[arg(long, allow_hyphen_values = true, conflicts_with = "dir")]
        to: Option<zootr_live::target::Target>,
        /// Toward this clock hour from Link's facing (12 ahead).
        #[arg(long, required_unless_present = "to", value_parser = hour)]
        dir: Option<u8>,
        /// Pull instead: Link stands on the way's side and backs off.
        #[arg(long)]
        pull: bool,
        /// The most steps to take.
        #[arg(long, default_value = "12")]
        max: std::num::NonZeroUsize,
        /// One JSON object instead of lines.
        #[arg(long)]
        json: bool,
    },
    /// Ride a ladder or a climbable wall of the current map, by its
    /// placement hash or a name the map places once: walk to the floor at
    /// the end Link starts from (unless he stands on a block under it), then
    /// mount and ride it. Says `climbed` (up or down, how far), or gives
    /// up: `no hold` (and how far its bottom rung hangs over the floor, if
    /// it does), `fell`, `no route`, `out of time`, `stuck`, `left map` or
    /// `event`. A target with no climb link is refused with the nearest
    /// climbs.
    Climb {
        #[arg(allow_hyphen_values = true)]
        target: zootr_live::target::Target,
        /// Which way to ride: away from the end Link is nearer to when left
        /// out.
        #[arg(long, value_enum)]
        way: Option<zootr_live::dev::climb::Way>,
        /// One JSON object instead of lines.
        #[arg(long)]
        json: bool,
    },
    /// Land a pond fish by its placement hash or a name the map places
    /// once (fishsanity): cast from the shore nearest it, let it bite,
    /// strike and reel, renting the rod first if Link has none. Says
    /// `landed` and which fish (whichever bit), or gives up: `no fish`, `no
    /// bite`, `escaped`, `event`.
    Fish {
        #[arg(allow_hyphen_values = true)]
        target: zootr_live::target::Target,
        /// How long to keep casting, in seconds.
        #[arg(long, default_value_t = zootr_live::nav::fish::BUDGET.as_secs())]
        budget: u64,
        /// One JSON object instead of lines.
        #[arg(long)]
        json: bool,
    },
    /// Walk to where a placed actor of the current map is used from, by its
    /// placement hash or a name the map places once, face it, then press
    /// A, or for a door walk through. Says `event`, `entered` or
    /// `nothing`, and where a frame of the game was saved.
    Use {
        #[arg(allow_hyphen_values = true)]
        target: zootr_live::target::Target,
        /// Pick the way by what the target is, a pickup collected, close
        /// what the use opened, and say what it did (opened, talked,
        /// entered, took, broke) and the flags that moved.
        #[arg(long)]
        close: bool,
        /// One JSON object instead of lines.
        #[arg(long)]
        json: bool,
    },
    /// Hold the named dev switches on and the rest off: health, magic, or
    /// resources (every ammo kind and rupees), each kept at its cap on
    /// Link's update. `--off` turns all off. With neither, says which are on.
    Switches {
        #[arg(value_enum)]
        on: Vec<Switch>,
        #[arg(long, conflicts_with = "on")]
        off: bool,
    },
    /// Drop Link's hearts to zero, as a last hit would: a bottled fairy
    /// still saves him.
    Kill,
    /// Beat an enemy for real: its Life goes to 0, so its own death, drop
    /// and defeat event run. A dormant one gets its Life back after 10 s.
    /// A boss gets the death event its pack names played instead, since
    /// a 0 alone never ends one. With no target, every enemy in reach (in
    /// a dungeon, in Link's room). What a death spawns (a Floormaster's
    /// hands) is slain too.
    Slay {
        /// A placement hash (its live actor nearest its spot) or an actor
        /// name (every one in reach). Left out: every enemy in reach.
        target: Option<String>,
        /// How far from Link to look, in metres.
        #[arg(long, default_value_t = 30.0)]
        within: f32,
        /// List the enemies in reach with their Life instead.
        #[arg(long, conflicts_with = "target")]
        list: bool,
        /// Keep at it as Link walks, until Ctrl-C: every enemy that comes
        /// in reach dies. Dungeon bosses and Business Scrubs are left alone.
        #[arg(long, conflicts_with_all = ["target", "list", "budget", "json"])]
        follow: bool,
        /// Seconds the whole call may take. What's still alive then is
        /// reported and given its Life back.
        #[arg(long, default_value_t = zootr_live::dev::BUDGET.as_secs())]
        budget: u64,
        /// One JSON array instead of lines.
        #[arg(long)]
        json: bool,
    },
    /// The live actors placements made, nearest Link first, with their
    /// placement hashes and whether each is hidden.
    Nearby {
        /// Only names holding this text.
        #[arg(long)]
        grep: Option<String>,
        /// How many to list.
        #[arg(long, default_value_t = 30)]
        limit: usize,
        /// Also the actors no placement made (a lure, an effect), with no
        /// hash.
        #[arg(long)]
        unplaced: bool,
        /// One JSON array instead of lines.
        #[arg(long)]
        json: bool,
    },
    /// Hide the model of each placement's live actor, with no reload.
    /// Collision stays, and a map load shows it again.
    Hide {
        /// Placement hashes (`dev nearby` lists them).
        #[arg(required = true)]
        hashes: Vec<u64>,
        /// Show them again instead.
        #[arg(long)]
        show: bool,
    },
    /// Spring an ice trap: Link freezes once he's free to, as from a
    /// trap's get.
    Freeze,
    /// Show a received item's notice, as the Archipelago client does:
    /// "ITEM from SENDER" on the banner, with the popup for a pouch item.
    /// With `--count`, the summary "+COUNT more from SENDER" instead. The
    /// sender is a slot's stand-in, which an AP seed names.
    Notice {
        /// The item actor, for an item's notice.
        #[arg(required_unless_present = "count")]
        item: Option<String>,
        /// The sending slot, 0 for the server.
        #[arg(long, default_value_t = 0)]
        from: u32,
        /// A summary of this many.
        #[arg(long, conflicts_with = "item")]
        count: Option<usize>,
        /// With `--count`, from several senders: "+COUNT more".
        #[arg(long, requires = "count")]
        mixed: bool,
    },
    /// Switch age: the same map for the other age, else the Temple of Time.
    Age,
    /// What the game's clock reads, or set it to `HOUR`, 0 to 23.
    Time { hour: Option<u32> },
    /// Wait for the next map change to reserve, then rewrite where it
    /// sends Link: `MAP SPOT EVENT`, an empty text leaving that one alone.
    Redirect {
        map: String,
        spot: String,
        #[arg(default_value = "")]
        event: String,
        /// How long to wait for a door.
        #[arg(long, default_value_t = zootr_live::dev::REDIRECT_WAIT.as_secs())]
        secs: u64,
        /// Wait this long after the reserve before writing (ms).
        #[arg(long, default_value_t = 0)]
        after: u64,
        /// The arrival event's starter, the spot's name unless given: the
        /// actor of that name the arrival starts from. `-` empties a name.
        #[arg(long, default_value = "")]
        starter: String,
    },
    /// Move a quest to one of its steps, as the game's own flows do, e.g.
    /// `SageOfSpirit Step02`.
    Step { challenge: String, step: String },
    /// Play an event with Link as its starter, by
    /// its full name.
    Play { event: String },
    /// Apply a saved test setup: its values, items, quest steps and hour,
    /// then the teleport.
    Apply { name: String },
    /// Read a saved test setup's goals: ✓ or ✗ and the value each holds.
    Goals { name: String },
    /// Whether a check is done in the running game, read from the flag the
    /// Checks tab reads: `true`, `false`, `no flag`, or `no flag in this seed`
    /// for a Bool only a seed that shuffles it adds.
    Checked { hash: u64 },
}

impl DevCommand {
    /// It only reads the game, so it needs no turn.
    pub(super) fn reads(&self) -> bool {
        matches!(
            self,
            Self::State
                | Self::Shot { .. }
                | Self::Here { .. }
                | Self::Camera { .. }
                | Self::Where { .. }
                | Self::Around { .. }
                | Self::Scene { .. }
                | Self::Go { plan: true, .. }
                | Self::Checked { .. }
                | Self::Nearby { .. }
                | Self::Time { hour: None }
                | Self::Goals { .. }
                | Self::Slay { list: true, .. }
        ) || matches!(self, Self::Switches { on, off: false } if on.is_empty())
    }

    /// It plays Link, so his death ends it. The rest read the game, or
    /// change it around him.
    pub(super) fn plays(&self) -> bool {
        match self {
            Self::Go { plan, .. } => !plan,
            // His death ends no follow: it goes on once he's back.
            Self::Slay { list, follow, .. } => !list && !follow,
            Self::Warp { .. }
            | Self::Move { .. }
            | Self::Trace { .. }
            | Self::Leap { .. }
            | Self::Reach { .. }
            | Self::Equip { .. }
            | Self::Face { .. }
            | Self::Aim { .. }
            | Self::Item { .. }
            | Self::Act { .. }
            | Self::Ocarina { .. }
            | Self::Collect { .. }
            | Self::Push { .. }
            | Self::Climb { .. }
            | Self::Fish { .. }
            | Self::Use { .. } => true,
            _ => false,
        }
    }
}

pub use zootr_live::dev::Switch;

#[derive(Subcommand)]
pub enum MemCommand {
    /// Where the game's window sits on screen (x, y, width, height, in
    /// points), as the app's docked windows see it. Reads no memory.
    Window,
    /// The mapped regions: start, end, size and protection, the larger
    /// than `--min` MB only.
    Regions {
        #[arg(long, default_value_t = 0)]
        min: usize,
    },
    /// Where these bytes are, in readable memory.
    Find {
        /// Hex bytes (`0f 1e`, `0f1e`), or text in quotes after `s:`
        /// (`s:Rupee`).
        needle: String,
        /// Only writable memory, where the game's loaded data lives.
        #[arg(long)]
        writable: bool,
        /// Stop after this many hits.
        #[arg(long, default_value_t = 64)]
        limit: usize,
        /// Only from this 0x address.
        #[arg(long)]
        from: Option<String>,
        /// Only below this 0x address.
        #[arg(long)]
        to: Option<String>,
    },
    /// Live actors whose name starts with any `prefix` (all with none):
    /// address, name, position, and for an enemy the address of the Life
    /// it has left, which a write of 00000000 beats it by.
    Actors { prefix: Vec<String> },
    /// The game's memory heaps, each under its parent: size, used and free
    /// in KB, and its name. A heap that runs out answers null, which most of
    /// the game never checks. Heaps of one name under one parent are summed
    /// into a line with their count and the least room any of them has.
    Heaps {
        /// Only heaps whose name starts with this.
        prefix: Option<String>,
    },
    /// Link's swim state: his verb, the restart point a void brings him
    /// back to (both slots), and the water at his controller.
    Swim,
    /// The per-placement flags (Bool64bitKey) that are set, one placement
    /// hash a line.
    Keys,
    /// One placement's own flag (Bool64bitKey): where it sits and its value,
    /// or with `--set` a write of it, like a pot broken or whole.
    Key {
        hash: u64,
        #[arg(long)]
        set: Option<bool>,
    },
    /// A BoolExp's program as the running game holds it (a hash, `#`
    /// optional): where its record sits, then each op's kind, operand
    /// hash and value.
    Exp { hash: String },
    /// Bytes at an address, as hex, sixteen to a line.
    Read {
        /// A 0x address, or `main+0x…` for an offset into `main`.
        at: String,
        #[arg(default_value_t = 64)]
        len: usize,
    },
    /// Ranges read together over and over, each pass that differs from the
    /// last printed with its time: catches states one frame long, which a
    /// single `read` misses.
    Watch {
        /// `ADDR:LEN` ranges, each a 0x address or `main+0x…`.
        #[arg(required = true)]
        ranges: Vec<String>,
        /// How long to watch.
        #[arg(long, default_value_t = 3.0)]
        secs: f64,
    },
    /// A cheat table search for the 4-byte values that follow a state of
    /// the game (a prompt shown or not): snap writable memory in one
    /// state, then the other, then again in either until few are left.
    Snap {
        /// The search's name, so several can run side by side.
        name: String,
        /// The state the game is in now, like `on` or `off`.
        state: String,
        /// Start the search over.
        #[arg(long)]
        new: bool,
        /// List the values once this many or fewer are left.
        #[arg(long, default_value_t = 40)]
        show: usize,
    },
    /// Write hex bytes at an address.
    Write {
        /// A 0x address, or `main+0x…` for an offset into `main`.
        at: String,
        /// Hex bytes.
        bytes: String,
    },
}

/// A number above zero.
fn positive(arg: &str) -> Result<f32> {
    zootr_live::nav::shove::positive(arg.parse()?)
}

/// How long a `move` holds the stick: above zero, at most the longest.
fn held(arg: &str) -> Result<f32> {
    zootr_live::nav::shove::push_secs(arg.parse()?)
}

/// A clock hour from Link's facing, 1 to 12.
fn hour(arg: &str) -> Result<u8> {
    zootr_live::nav::shove::hour(arg.parse()?)
}

/// `x,y,z` as a spot.
pub(super) fn point(text: &str) -> Result<[f32; 3], &'static str> {
    zootr_game::warp::point(text).ok_or("not x,y,z")
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::{Dev, DevCommand};
    use crate::cli::args::Cli;
    use crate::cli::developer::{Command, parsed};

    fn parses(line: &str) -> bool {
        Cli::try_parse_from(line.split(' ')).is_ok()
    }

    #[test]
    fn a_reach_steps_forward() {
        assert!(parses("zootr dev reach 1 --step 0.2"));
        assert!(!parses("zootr dev reach 1 --step 0"));
    }

    #[test]
    fn a_move_and_a_push_take_a_clock_hour_and_a_time_above_zero() {
        assert!(parses("zootr dev move 12 0.5"));
        assert!(!parses("zootr dev move 13 1"));
        assert!(!parses("zootr dev move 0 1"));
        assert!(!parses("zootr dev move 3 0"));
        assert!(parses("zootr dev push 1 --dir 12"));
        assert!(!parses("zootr dev push 1 --dir 13"));
    }

    #[test]
    fn a_climb_takes_a_target_and_a_way_up_or_down() {
        assert!(parses("zootr dev climb 42"));
        assert!(parses("zootr dev climb Obj_FakeLadder --way down --json"));
        assert!(parses("zootr dev climb -40,118,20 --way up"));
        assert!(!parses("zootr dev climb 42 --way sideways"));
        assert!(!parses("zootr dev climb"));
        let DevCommand::Climb { way, .. } = dev("zootr dev climb 42 --way down") else {
            panic!()
        };
        assert_eq!(way, Some(zootr_live::dev::climb::Way::Down));
        let DevCommand::Climb { way, .. } = dev("zootr dev climb 42") else {
            panic!()
        };
        assert_eq!(way, None);
    }

    #[test]
    fn time_reads_without_an_hour() {
        assert!(parses("zootr dev time"));
        assert!(parses("zootr dev time 18"));
    }

    #[test]
    fn ocarina_takes_a_song_by_its_start_word() {
        assert!(parses("zootr dev ocarina song-of-time --json"));
        assert!(!parses("zootr dev ocarina scarecrow"));
    }

    #[test]
    fn a_target_is_a_hash_a_name_or_a_point() {
        assert!(parses("zootr dev go 42 --use"));
        assert!(parses("zootr dev go Obj_FakePot"));
        assert!(parses("zootr dev face -1.5,2,3"));
        assert!(parses("zootr dev act slash Obj_FakeFoe"));
        assert!(parses("zootr dev push Obj_FakeBlock --to 1,2,3"));
        assert!(!parses("zootr dev use"));
    }

    #[test]
    fn every_target_takes_a_point_with_a_leading_minus() {
        for line in [
            "warp -40,118,20",
            "go -40,118,20 --plan",
            "reach -40,118,20",
            "face -40,118,20",
            "aim -40,118,20",
            "item slingshot --at -40,118,20",
            "act slash -40,118,20",
            "collect -40,118,20",
            "push -40,118,20 --dir 3",
            "push 1 --to -40,118,20",
            "fish -40,118,20",
            "climb -40,118,20",
            "use -40,118,20",
            "use -40,118,20 --close",
        ] {
            assert!(parses(&format!("zootr dev {line}")), "{line}");
        }
    }

    #[test]
    fn a_move_longer_than_a_push_holds_is_refused_before_it_connects() {
        assert!(parses("zootr dev move 12 1.5"));
        assert!(parses("zootr dev move 12 20"));
        assert!(!parses("zootr dev move 12 20.5"));
        assert!(!parses("zootr dev move 12 0"));
    }

    #[test]
    fn a_command_that_plays_link_ends_on_his_death() {
        for line in [
            "go 1",
            "use Obj_FakePot",
            "move 12 1",
            "warp 1",
            "act slash",
            "slay",
        ] {
            assert!(dev(&format!("zootr dev {line}")).plays(), "{line}");
        }
        for line in [
            "state",
            "go 1 --plan",
            "slay --list",
            "slay --follow",
            "kill",
            "switches",
        ] {
            assert!(!dev(&format!("zootr dev {line}")).plays(), "{line}");
        }
    }

    #[test]
    fn find_takes_a_kind_then_text() {
        assert!(parses("zootr dev find item hook"));
        assert!(parses("zootr dev find thing Obj_FakePot --json"));
        assert!(!parses("zootr dev find hook"));
        assert!(!parses("zootr dev find items hook"));
    }

    #[test]
    fn a_shot_takes_an_optional_path() {
        assert!(matches!(
            dev("zootr dev shot"),
            DevCommand::Shot { out: None }
        ));
        let DevCommand::Shot { out } = dev("zootr dev shot /fake/frame.png") else {
            panic!()
        };
        assert_eq!(out.unwrap(), std::path::Path::new("/fake/frame.png"));
    }

    fn dev(line: &str) -> DevCommand {
        match parsed(line.split(' ')) {
            Command::Dev(Dev::Running(cmd)) => cmd,
            _ => panic!("{line} isn't a dev command"),
        }
    }

    #[test]
    fn a_verbs_budget_defaults_to_its_librarys() {
        let DevCommand::Go { budget, .. } = dev("zootr dev go 1") else {
            panic!()
        };
        assert_eq!(budget, 60);
        assert_eq!(budget, zootr_live::nav::drive::BUDGET.as_secs());
        let DevCommand::Fish { budget, .. } = dev("zootr dev fish 1") else {
            panic!()
        };
        assert_eq!(budget, 600);
        assert_eq!(budget, zootr_live::nav::fish::BUDGET.as_secs());
        let DevCommand::Redirect { secs, .. } = dev("zootr dev redirect FakeHill_Child A") else {
            panic!()
        };
        assert_eq!(secs, 60);
        assert_eq!(secs, zootr_live::dev::REDIRECT_WAIT.as_secs());
    }

    #[test]
    fn a_teleport_holds_each_value_it_is_given() {
        let DevCommand::Teleport { hold, .. } =
            dev("zootr dev teleport FakeTemple/FakeGate --hold FakeFlag --hold FakeDepth=9")
        else {
            panic!()
        };
        assert_eq!(hold, ["FakeFlag", "FakeDepth=9"]);
        let DevCommand::Teleport { place, hold, .. } =
            dev("zootr dev teleport -40,118,20 --hold FakeFlag")
        else {
            panic!()
        };
        assert_eq!((place.as_deref(), hold.len()), (Some("-40,118,20"), 1));
        let DevCommand::Teleport { hold, .. } = dev("zootr dev teleport FakeTemple/FakeGate")
        else {
            panic!()
        };
        assert!(hold.is_empty());
    }

    #[test]
    fn a_teleport_with_no_place_takes_nothing_else() {
        let bare = dev("zootr dev teleport");
        assert!(matches!(bare, DevCommand::Teleport { place: None, .. }));
        for more in ["--near FakeRock", "--as child", "--hold FakeFlag"] {
            assert!(!parses(&format!("zootr dev teleport {more}")), "{more}");
        }
    }

    #[test]
    fn around_answers_live_or_with_all_never_both() {
        assert!(parses("zootr dev around --live --radius 8 --json"));
        assert!(parses("zootr dev around --all"));
        assert!(!parses("zootr dev around --live --all"));
    }

    #[test]
    fn slay_lists_or_slays_never_both() {
        assert!(parses("zootr dev slay --list"));
        assert!(parses("zootr dev slay FakeFoe"));
        assert!(!parses("zootr dev slay FakeFoe --list"));
    }

    #[test]
    fn a_follow_takes_only_how_far() {
        assert!(parses("zootr dev slay --follow --within 12"));
        for more in ["FakeFoe", "--list", "--budget 9", "--json"] {
            assert!(
                !parses(&format!("zootr dev slay --follow {more}")),
                "{more}"
            );
        }
    }

    #[test]
    fn a_spot_is_three_finite_numbers() {
        let parses = |line: &str| Cli::try_parse_from(line.split(' ')).is_ok();
        assert!(parses("zootr dev leap -1,2,3 4,-5,6"));
        assert!(parses(
            "zootr logic explain fake-hall --at -1,2,3 --to 4,-5,6"
        ));
        assert!(!parses("zootr dev leap 1,2 4,5,6"));
        assert!(!parses("zootr logic explain fake-hall --at NaN,2,3"));
    }

    /// A look at the game takes no turn, though the same command with more
    /// said changes it.
    #[test]
    fn a_command_that_only_reads_says_so() {
        let reads = |line: &str| {
            let args = ["zootr", "dev"].into_iter().chain(line.split(' '));
            match parsed(args) {
                Command::Dev(Dev::Running(cmd)) => cmd.reads(),
                _ => panic!("{line}"),
            }
        };
        for line in ["state", "time", "goals fake", "switches", "slay --list"] {
            assert!(reads(line), "{line}");
        }
        for line in [
            "time 12",
            "switches --off",
            "switches health",
            "slay",
            "slay --follow",
            "age",
        ] {
            assert!(!reads(line), "{line}");
        }
    }
}
