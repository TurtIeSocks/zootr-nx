//! `zootr probe`'s arguments: each question and what it takes.

use std::path::PathBuf;

use clap::Subcommand;
use zootr_game::game::Release;
use zootr_game::known::MapName;
use zootr_ids::dungeon::Dungeon;
use zootr_services::asked::parsers::worded;

use super::values::{Dealt, dungeon, map_name, numbers, point};
use super::{Filter, guard, map, stands, warp_spots};

#[derive(Subcommand)]
pub enum Probe {
    /// Placed actors: file, actor, placement hash and position.
    Actors(Filter),
    /// Placed obstacles: count, actor and the tool it needs, marked `guess`
    /// where the tool comes from the actor's name.
    Tools(Filter),
    /// A GameData entry by name or hex hash. A Struct lists its members.
    Data {
        key: String,
        /// Instead, every Struct member that points at this entry.
        #[arg(long)]
        holders: bool,
        /// Instead, every BoolExp whose name or expression contains `key`.
        #[arg(long, conflicts_with_all = ["holders", "member"])]
        exps: bool,
        /// Instead, every Struct with a member named `key`, and the entry
        /// that member points at.
        #[arg(long, conflicts_with = "holders")]
        member: bool,
    },
    /// What each `ResetGameData` type clears: every GameData entry whose
    /// `ResetTypeValue` holds its bit, counted by table, with the named
    /// ones. `--bit` lists all the named entries of one type, and its
    /// placement keys by placement hash.
    Resets {
        #[arg(long)]
        bit: Option<u32>,
    },
    /// A placement's own key (GameData's Bool64bitKey entry), by its
    /// placement hash in decimal.
    Key { hash: u64 },
    /// Each GameData table and how many entries it holds, as the file
    /// lists them, or with `table` that table's first entries (`MetaData`
    /// for the save layout).
    Tables { table: Option<String> },
    /// How Link moves and how far his gear reaches: his numbers, adult
    /// beside child, then each piece of gear's, keys containing `grep`.
    Arsenal { grep: Option<String> },
    /// An actor pack's files, or the files whose names contain `file`.
    Pack {
        actor: String,
        file: Option<String>,
        /// Read the pack a seed wrote into this mod folder instead.
        #[arg(long)]
        mod_dir: Option<PathBuf>,
        /// Save each matching file's raw bytes into this folder instead.
        #[arg(long, requires = "file")]
        out: Option<PathBuf>,
    },
    /// What each kind of hit does to an enemy: its Life, each damage type's
    /// multiplier (0 is immune), and its exceptions, named.
    Hurts {
        actors: Vec<String>,
        /// Every enemy placed in banc files containing this too, like a
        /// dungeon's name.
        #[arg(long)]
        map: Option<String>,
        /// Each of Link's attacks against each actor too: its damage and
        /// whether it breaks it.
        #[arg(long)]
        by_link: bool,
    },
    /// Each text's murmur3, the way GameData keys its names, then the
    /// `n!(0x…)` that names it in our source (`known::hash`).
    Hash { text: Vec<String> },
    /// Each music stream whose name starts with PREFIX: its RMS and peak
    /// in dB from full scale, and the catalog's pool when it's a track's
    /// song. Then each pool's median RMS and loudest peak, which custom
    /// songs are levelled to.
    Loudness { prefix: String },
    /// The stretches of the story that change an area's music: what starts
    /// each, what ends it, and the tracks it stops, starts or changes.
    Music,
    /// The audio in an N64 ROM of the game: its build, each font's
    /// instruments, drums and effects, and each sequence's size and fonts.
    N64 {
        /// The ROM: .z64, .n64 or .v64.
        rom: PathBuf,
        /// Write instrument FONT:INSTRUMENT's normal sample as a WAV
        /// instead, at the rate its tuning gives.
        #[arg(long, value_name = "FONT:INSTRUMENT", conflicts_with = "render")]
        sample: Option<String>,
        /// Render sequence SEQ as the console plays it, to its end or its
        /// loop, as a 32 kHz stereo WAV instead.
        #[arg(long, value_name = "SEQ")]
        render: Option<usize>,
        #[arg(long, default_value = "sample.wav")]
        out: PathBuf,
    },
    /// Every setting the app shows, by group: id, default, label,
    /// description, and a choice's options.
    Settings,
    /// Every rule the logic files load, compiled and settled at each era,
    /// its parts sorted: diff two checkouts' output to see what a rewrite
    /// changed in logic, not text.
    Needs {
        /// A logic data folder to read instead of the one built in (a
        /// `crates/zootr-logic/data` from another checkout).
        #[arg(long)]
        dir: Option<PathBuf>,
    },
    /// Game text whose id or English contains this, any case.
    Text {
        pattern: String,
        /// Read this mod folder's text, as a seed wrote it, instead.
        #[arg(long)]
        mod_dir: Option<PathBuf>,
        /// Show each control tag's bytes in place, as `<0e 00 03 ..>`.
        #[arg(long)]
        tags: bool,
    },
    /// Each item's name, then the look-alikes a trap passing for it can
    /// take (Ice Trap Names: Similar), one per roll.
    TrapNames {
        /// The language, as its archive names it (`USen`, `EUde`).
        #[arg(long, default_value = "USen")]
        language: String,
        #[arg(long, default_value_t = 3)]
        rolls: u64,
    },
    /// Files anywhere in the dump whose path contains this, with sizes.
    /// Reads the `.nup`, so it reaches files zootr doesn't extract.
    Files {
        pattern: String,
        /// Also write each hit here, decompressed, under its romfs path.
        #[arg(long)]
        out: Option<PathBuf>,
        /// Print each BWAV stream's length in seconds, and `loop` if it loops.
        #[arg(long)]
        length: bool,
    },
    /// A shape's Havok mesh by its name, like
    /// `<piece>__Airwall`: vertex and triangle counts and its
    /// bounds in the actor's space.
    Mesh {
        #[arg(required_unless_present = "boxes")]
        name: Option<String>,
        /// Every `__Physical` mesh that is a plain box at least 1.5 m every
        /// way instead: its size and its top's material, widest first.
        #[arg(long)]
        boxes: bool,
    },
    /// Writes the files whose path contains this to `--out`, decompressed
    /// and with SARC archives opened into folders, for `rg` and `ls`.
    Unpack {
        pattern: String,
        #[arg(long)]
        out: PathBuf,
    },
    /// Files whose path contains `--path` and whose bytes contain this,
    /// decompressed and looking inside SARC archives, with a hit count.
    Grep {
        #[arg(value_parser = clap::builder::NonEmptyStringValueParser::new())]
        needle: String,
        #[arg(long, default_value = "")]
        path: String,
    },
    /// The names in each file whose path contains this, decompressed and
    /// looking inside SARC archives: for formats nothing decodes yet, like
    /// an ASB's commands and clips.
    Strings { path: String },
    /// Each skeletal animation in the animation archives whose path
    /// contains this, and the scale, rotation (radians) and translation it
    /// gives each bone at its first frame.
    Poses {
        path: String,
        /// Every frame's rotation and translation instead, for the bones
        /// whose name contains this, in the animations named by `--anim`.
        #[arg(long)]
        frames: Option<String>,
        /// Only the animations whose name contains this.
        #[arg(long)]
        anim: Option<String>,
    },
    /// Each bone of the models whose path contains this: its parent, its
    /// rest under the parent (scale, Euler X, Y, Z in radians, translation),
    /// its skinning matrix (smooth or rigid) and the unskinned shapes it
    /// carries.
    Bones { path: String },
    /// The hull of every model a holder can show and the root's frames in
    /// every pose it can play: the source of `heights/table.rs`. Rows it
    /// fills from a box or the origin, and models posed by the root alone,
    /// go to stderr.
    Heights,
    /// Each shop slot as a seed stocks it, from the heights table: where
    /// its goods reach down to and the gap up to the shelf above. `--try`
    /// adds what an item would do there: the pose it plays, its rise and
    /// the turn it leans by.
    Shelves {
        /// Item names to try at each slot, as the pool holds them.
        #[arg(long = "try")]
        try_items: Vec<String>,
        /// A shop's name, as the spoiler holds it, to read only its slots.
        #[arg(long)]
        shop: Option<String>,
    },
    /// How every item stands on a shelf, on the ground and in a chest's
    /// get: the pose it plays, its scale, its height by its width across
    /// the spin in metres, its reach along X, Y and Z, and `FLAT` where it
    /// lies flat. Places where it
    /// stands alike share a line.
    Looks,
    /// Each shape in the models whose path contains this: the lowest and
    /// highest corner of its vertices as stored, before any pose, and each
    /// level of detail's vertex and triangle counts, and its attributes
    /// (`same` when every vertex holds the same bytes). A texture's size and
    /// format, and whether `redraw` can write it.
    Bounds {
        path: String,
        /// Euler X, Y, Z in radians, a scale and a lift, as `probe poses`
        /// prints them: also print each shape's lowest point so posed.
        #[arg(long, num_args = 5, allow_hyphen_values = true)]
        pose: Option<Vec<f32>>,
    },
    /// Decodes every BNTX texture whose path contains this to `out`, as PNG,
    /// including those inside SARC archives.
    Icons { pattern: String, out: PathBuf },
    /// Paints each shape of the models whose path contains this to `out`,
    /// as PNG: its triangles in UV space, colored by the axis they face
    /// (X red, Y green, Z blue, dark for the negative way), with each
    /// shape's UV bounds. Shows where a face lands on its textures.
    Uvs { pattern: String, out: PathBuf },
    /// Draws each person's and enemy's soul from the front to `out`, as PNG
    /// named for its item: its owner's face in its own colors, and as its
    /// ghost. The shape is the seed's, the glow near the game's.
    Ghosts {
        out: PathBuf,
        /// Only the items whose word contains this
        #[arg(long)]
        only: Option<String>,
    },
    /// Draws Dog Hunt's counter icon to `out`, as PNG.
    DogIcon { out: PathBuf },
    /// Each material of a model, by a piece of its path (`Model/` and its
    /// actor name and a dot, the dot keeping its variants out):
    /// its textures and its four-float parameters by name hash, the
    /// colors Colors can write. Linear light, as the shader reads them.
    /// A path to a file on disk (a built mod's) reads that file instead.
    Materials { model: String },
    /// Each texture in a texture file, by a piece of its path as for
    /// `materials` (or a built file's path): its name, size, format word
    /// and whether a redraw can write it. With `--out`, each as a PNG
    /// there, named for its texture.
    Textures {
        file: String,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Each shape of a model, by a piece of its path as for `materials`:
    /// its material and that material's textures, the bone it hangs from,
    /// its skin count (0 or 1: its vertices sit in that bone's space) and
    /// its vertex count. What the colors model viewer draws.
    Model {
        model: String,
        /// Also write the decompressed model here.
        #[arg(long)]
        raw: Option<PathBuf>,
    },
    /// A texture's average color, and the average of its texels in each
    /// hue band given (`LO-HI`, 0 to 1, wrapping past 1): the vanilla
    /// colors a Colors palette records. `--png` also writes it out.
    Band {
        texture: String,
        bands: Vec<String>,
        #[arg(long)]
        png: Option<PathBuf>,
    },
    /// An effect bundle's color constants (`Effect/` and its owner's
    /// name, or a built file's path), under the eset each one falls in:
    /// where its value is in the decompressed file, its descriptor's name
    /// hash, and its floats, linear and often above 1. With `--sum`, the
    /// sum a Colors effect write records for the esets starting with each
    /// prefix given.
    Vfx {
        bundle: String,
        #[arg(long)]
        sum: Vec<String>,
        /// Also write the bundle, decompressed, to this file.
        #[arg(long)]
        raw: Option<PathBuf>,
    },
    /// A UI layout's color palette (every layout whose name contains
    /// `name`, in every layout archive): each entry's index, color, floats
    /// and where they are in the layout, and how many copies the archive
    /// stores. Then each material's white index.
    Layout {
        name: String,
        /// Also every material, picture and text record holding this
        /// palette index at any word: where else an entry may be named.
        #[arg(long)]
        uses: Option<u32>,
        /// Also every record named this, in hex, by kind.
        #[arg(long)]
        record: Option<String>,
    },
    /// A UI layout's panes (`name` as in the Common archive, no `.buil`):
    /// where each sits in its parent and its size, which are text boxes,
    /// pictures or parts, each text box's strings (its `@key` reference
    /// among them) and each part's layout.
    Panes { name: String },
    /// A SARC archive's table (`path` a romfs path): each node's name
    /// hash, name, data offset and size, in table order. `--out` also
    /// writes the archive there, decompressed.
    Sarc {
        path: String,
        #[arg(long)]
        out: Option<std::path::PathBuf>,
    },
    /// The UI atlas's textures whose names contain `name`: each one's
    /// size and average color, over every texel and over the ones that
    /// show. With `--out`, each as a PNG there too.
    Atlas {
        name: String,
        #[arg(long)]
        out: Option<PathBuf>,
        /// Also count each texture's shown, colored texels by hue, in
        /// steps of 10 degrees: what a color band has to cover.
        #[arg(long)]
        hues: bool,
    },
    /// Paints each albedo a marked breakable shows while it holds a check
    /// and writes it to `out` as PNG, as a seed paints it.
    Marks { out: PathBuf },
    /// Paints each Bombchu Bag's icon and writes it to `out` as PNG, beside
    /// the bomb bag's it's painted from, as a seed and the tracker paint it.
    ChuBagIcons { out: PathBuf },
    /// Paints each albedo a chest look shows (Chest Looks Match Contents)
    /// and writes it to `out` as PNG, as a seed paints it
    Chests { out: PathBuf },
    /// A save's pouch: each actor's `StockNum` and `IsGet`, where either
    /// is set. A slot number or a path to a `progress.sav`.
    Pouch {
        slot: String,
        /// Every pouch actor, held or not.
        #[arg(long)]
        all: bool,
    },
    /// Arrival points a teleport can go to, as `MAP/SPOT`, whose text
    /// contains this, any case.
    Places { filter: Option<String> },
    /// Doors between maps and each event their params boot beyond the
    /// generic leave (`leave`, then the first-visit `init` and `add`): its
    /// guard flag, how the arrival skip handles it, then what it does by
    /// itself (quest steps it moves, events it hands off to, states it
    /// writes), most wiring first. Keeps lines holding this, any case.
    DoorEvents {
        filter: Option<String>,
        /// Also the doors' generic leaves.
        #[arg(long)]
        all: bool,
    },
    /// A map's rails (or one, by hash): the points a moving floor or a
    /// walker follows, in order.
    Rails {
        #[arg(value_parser = map_name)]
        map: MapName,
        hash: Option<u64>,
    },
    /// Each soft soil, one row: area, soil hash, its plant's gate, the
    /// ride's length and stops, the checks near its path, and each stop's
    /// floor and the checks near it.
    Beans,
    /// Each block, statue and grave Link pushes in a derived dungeon (or one,
    /// by id), with its answer anchors, beside its room's links and checks.
    Pushables {
        #[arg(value_parser = dungeon)]
        dungeon: Option<Dungeon>,
    },
    /// Map exits into or out of a node whose name contains this, any case:
    /// era, from, to, the flag that gates it (`-` for none, `!flag` while
    /// unset) and the rule file's need. Warp songs' pads are `StartPos`
    /// actors named after the song (`probe actors --gyaml StartPos`).
    Exits { node: String },
    /// The calls in a sound user (named for its actor), in order, or those
    /// whose name contains `grep`, any case. User `*` with `--params`:
    /// every user with a sound bank, matching streams too.
    Calls {
        user: String,
        grep: Option<String>,
        /// Instead, this call and every call under it.
        #[arg(long)]
        tree: Option<String>,
        /// Instead, the calls right under this container.
        #[arg(long, conflicts_with = "tree")]
        children: Option<String>,
        /// Instead, the call each action and property trigger plays.
        #[arg(long, conflicts_with_all = ["tree", "children"])]
        triggers: bool,
        /// Each call's kind (asset or container), its param offset (calls
        /// that share one play the same thing) and an asset's names, by
        /// field bit: `1:` is the stream it plays, `2:` its category.
        #[arg(long, conflicts_with_all = ["tree", "children", "triggers"])]
        params: bool,
    },
    /// Each chest a logic graph gates: placement hash, area and rule.
    Gates {
        /// Every chest a graph drives, gated or not, with the wiring
        /// behind its rule.
        #[arg(long, conflicts_with = "node")]
        trace: bool,
        /// Instead, every placement a logic node of this class drives,
        /// with the wiring behind each input, like
        /// `ActorLogicEventRequestActor`.
        #[arg(long)]
        node: Option<String>,
        /// With `--node`, only these inputs (comma-separated), like a
        /// shutter's `Open`.
        #[arg(long, requires = "node", value_delimiter = ',')]
        inputs: Vec<String>,
        /// Instead, every placement a logic node makes appear: hash, area,
        /// actor, the graph and node, how many times the graph is placed,
        /// and whether its group is quiet (reads state and asks for actors,
        /// nothing else).
        #[arg(long, conflicts_with_all = ["trace", "node"])]
        creators: bool,
        /// With `--creators`, only the pickup checks.
        #[arg(long, requires = "creators")]
        checks: bool,
    },
    /// Every BYML document whose path contains this, as an indented tree,
    /// one value per line, including those inside SARC archives.
    Byml {
        pattern: String,
        /// The pattern is a file on disk instead, like a seed's
        /// `romfs/Banc/...`: what a seed wrote, where the dump has the
        /// vanilla one.
        #[arg(long)]
        file: bool,
    },
    /// A logic or AI graph, one node per line: index, class, values, where
    /// each linked input comes from, then its children (`plug:#N`) and its
    /// other links by plug kind (`~k3:#N`, a "then" after a sequence step).
    Ainb {
        /// Romfs path, like `Logic/NAME.logic.module.ainb`,
        /// or a graph inside an actor pack as `probe grep` names it, like
        /// `Pack/Actor/NAME.pack.zs/AI/NAME.brain.root.ainb`.
        path: String,
        /// Save the graph's raw bytes here instead of printing it.
        #[arg(long)]
        out: Option<std::path::PathBuf>,
    },
    /// Every logic and AI graph the AINB reader can't parse, with why,
    /// grouped by the failing node's class.
    Ainbs,
    /// Each check the shuffle deals: hash, era, area, name, vanilla item,
    /// and what logic says it needs there, with default settings unless
    /// `--setting` says otherwise.
    Checks {
        /// Banc folders containing this, like `KokiriForest`.
        #[arg(long)]
        area: Option<String>,
        /// A setting by id, as `shuffle` takes it, e.g. `freestanding=true`.
        /// Repeatable.
        #[arg(long = "setting", value_name = "ID=VALUE", value_parser = zootr_services::asked::setting)]
        settings: Vec<(String, serde_json::Value)>,
        /// Only the checks logic has but no item or flag reaches at either
        /// age: its odd cases, from a wrong-age rule to a plain `never`.
        #[arg(long)]
        never: bool,
    },
    /// How many rolled entrance layouts logic can beat, how often a seed's
    /// tries would all fail, and the median time a roll takes. Dungeon
    /// doors shuffle `on` unless a `--setting` shuffles entrances.
    /// `--ids` lists every exit id a pin takes instead.
    #[command(alias = "doors")]
    Entrances {
        #[arg(long, default_value_t = 200, value_parser = clap::value_parser!(u32).range(1..))]
        rolls: u32,
        /// A setting by id, as `shuffle` takes it. Repeatable.
        #[arg(long = "setting", value_name = "ID=VALUE", value_parser = zootr_services::asked::setting)]
        settings: Vec<(String, serde_json::Value)>,
        /// For the first layout logic can't beat: each item logic asks
        /// for that sits at a check it never reaches, holding every item.
        #[arg(long)]
        why: bool,
        /// List each exit's id, kind, which ages arrive where it leads
        /// (both, child, adult or none), where it leads and its arrival
        /// events (next, then first time), then stop.
        #[arg(long)]
        ids: bool,
        /// Place each layout's exits one at a time, as a seed does once
        /// its blind rolls run out, instead of rolling it blind.
        #[arg(long)]
        placed: bool,
    },
    /// Each check's sphere at each era: the round a playthrough from a new
    /// game reaches it in, or `-`. Seed 0 leaves every item at its vanilla
    /// check. Each later seed holds a growing random share of the pool from
    /// the start and shuffles the rest with no logic, so a logic change's
    /// before and after compare line by line.
    Spheres {
        #[arg(long, default_value_t = 8)]
        seeds: u64,
        #[command(flatten)]
        dealt: Dealt,
    },
    /// How many of `seeds` seeds logic fills within its tries, and the
    /// last failure's reason: a dungeon PR's before and after. First, the
    /// pool: its items logic mentions, its filler, and the provable checks
    /// left over once those items have one each, which is how many checks
    /// an exclusion list can hold. `--favorite randomizer` gives a dungeon
    /// PR's table.
    Seeds {
        #[arg(long, default_value_t = 50, value_parser = clap::value_parser!(u64).range(1..))]
        seeds: u64,
        #[command(flatten)]
        dealt: Dealt,
    },
    /// The shape of `seeds` filled seeds: how many checks open from the
    /// start, how the items logic names spread over the rounds, and how the
    /// Way of the Hero spreads over rounds and areas. Doors stay vanilla.
    Pacing {
        #[arg(long, default_value_t = 100, value_parser = clap::value_parser!(u64).range(1..))]
        seeds: u64,
        #[command(flatten)]
        dealt: Dealt,
    },
    /// What the app's Plando page offers with a favorite's settings and
    /// each `--setting`: its items (`item`, section, actor, name, art), the items
    /// outside its pool (`outside`, section, actor, name, why, art), then its checks
    /// (`check`, hash, area, place, vanilla item, the setting that deals
    /// it when these don't).
    Plando {
        #[command(flatten)]
        dealt: Dealt,
    },
    /// The check ledger as JSON: every check with every shuffle on, dealt
    /// or left out, with what the code knows of it. `--unknown` lists only
    /// the left-out placements nothing explains yet.
    Ledger {
        #[arg(long)]
        unknown: bool,
    },
    /// Every spot of a seed with the sweep's widest mix, and how the sweep
    /// triggers it (open, talk, play) or why it skips it. The pool to
    /// confirm, for joining with the sweep's results by hash.
    Pool {
        #[arg(long, default_value_t = 1)]
        seed: u64,
        /// Only the spots the tracker has no flag for, which never tick
        /// as checked, with their holder.
        #[arg(long)]
        untracked: bool,
    },
    /// Rows of an RSDB table, like `EventSetting` or `Challenge`, whose
    /// row id contains `pattern`.
    Rsdb { table: String, pattern: String },
    /// Each actor's tags in the `Tag` table, a bit per actor and tag. An
    /// actor the table doesn't list has none.
    Tags { actors: Vec<String> },
    /// The RESTBL entry for each romfs path, or `-` where it has none. A
    /// pack's inner files are keyed by their path inside it.
    Restbl { paths: Vec<String> },
    /// Each shop slot: shop and number, its actor, check hash, vanilla
    /// goods, the price `--seed` rolls and every placement.
    Shops {
        #[arg(long, default_value_t = 0)]
        seed: u64,
    },
    /// The map tab's probes: floor plans, picture fits, areas, Follow.
    #[command(flatten)]
    Map(map::Probe),
    #[command(flatten)]
    Guard(guard::Probe),
    #[command(flatten)]
    WarpSpots(warp_spots::Probe),
    #[command(flatten)]
    Where(stands::Probe),
    /// Draft names for one area's checks, as `[[check]]` entries for its
    /// place's `checks.toml`: each check the world has a location for, by
    /// room and position, its current name, and its rule's name and
    /// comment, room and vanilla item as comments above.
    Names {
        /// The area, by its Archipelago name, like "Water Temple".
        area: String,
    },
    /// Which areas a barren hint could name: every check's pause-map area
    /// (where the game's volumes put it, and the checks no area takes),
    /// then for each of `seeds` seeds each area's checks, how many were
    /// shuffled and how many are on the Way of the Hero
    Barren {
        #[arg(long, default_value_t = 3, value_parser = clap::value_parser!(u64).range(1..))]
        seeds: u64,
        #[command(flatten)]
        dealt: Dealt,
    },
    /// What an entrance hint could say of each shuffled way: the two areas
    /// it names the way by, the ways those areas can't tell apart, the ones
    /// that differ by Link's age, and the longest line in each language
    DoorHints,
    /// The silver rupee puzzles' spots as `[[check]]` entries that name
    /// them: each spot's check hash and name, numbered west to east, then
    /// south to north.
    Silver,
    /// The shuffled spawns' pool: each age's starts, counted by area, with
    /// each area's chance of being rolled. Then each start's reach on the
    /// settings given, with vanilla doors: the areas and checks Link gets
    /// to with what he starts with, and whether a roll keeps it.
    SpawnPool {
        #[command(flatten)]
        new_game: Box<zootr_services::asked::Asked>,
    },
    /// A dungeon's rooms as the game's map draws them (each floor's room
    /// mask), with the room test, then a map's rooms as its navmesh splits
    /// them: its faces joined without a locked door, with the chests and
    /// locks in each.
    Rooms {
        /// A map, by its Banc param name.
        #[arg(value_parser = map_name)]
        map: MapName,
    },
    /// A map's floor zones (derive from rooms, step 3): each stretch of
    /// floor of one surface in one room, on the navmesh, the collision
    /// floors derive adds and the water Link swims, counted by room and
    /// surface, then each one under 1 m2.
    Zones {
        /// A map, by its Banc param name.
        #[arg(value_parser = map_name)]
        map: MapName,
        /// Print only the outline round the zones under these points
        /// (`x,y,z`), as JSON for `zootr logic zone`.
        #[arg(long, value_parser = point, allow_hyphen_values = true)]
        rings: Vec<[f32; 3]>,
    },
    /// A map's objects (derive from rooms, step 4): what Link interacts
    /// with and every enemy spawn, counted by kind and room, then each
    /// actor no rule sorts, by name.
    Objects {
        /// A map, by its Banc param name.
        #[arg(value_parser = map_name)]
        map: MapName,
    },
    /// A map's hookshot targets (derive from rooms, step 6): each one's
    /// landing zone, then the zones each weapon reaches it from.
    Hooks {
        /// A map, by its Banc param name.
        #[arg(value_parser = map_name)]
        map: MapName,
        /// The checks he brings to him, by zone, instead.
        #[arg(long)]
        checks: bool,
        /// With `--checks`, the logic data to read, not what's built in.
        #[arg(long, requires = "checks")]
        data: Option<PathBuf>,
    },
    /// A map's logic parts as the map's Rooms layer draws them, its links
    /// by need, and the parts left once those joined both ways with no
    /// need merge.
    Parts {
        /// A map, by its Banc param name.
        #[arg(value_parser = map_name)]
        map: MapName,
        /// Print only the outline round these parts, as JSON for
        /// `zootr logic zone` (`2b,2d`).
        #[arg(long, value_delimiter = ',')]
        rings: Vec<String>,
    },
    /// What on a map asks a skill of Link: obstacles and switches from the
    /// kind tables, small-key doors, climbs, crawlspaces, water, Hookshot
    /// targets. With no map, one line for every map in the logic.
    Landmarks {
        /// A map, by its Banc param name.
        #[arg(value_parser = map_name)]
        map: Option<MapName>,
    },
    /// A map's placed actors by their solid shapes: each actor's count,
    /// whether it cuts the navmesh at run time, and its main body's parts.
    Shapes {
        /// A map, by its Banc param name.
        #[arg(value_parser = map_name)]
        map: MapName,
        /// Only actors whose name contains this, with each placement's
        /// footprint.
        #[arg(long)]
        gyaml: Option<String>,
        /// Instead, walk across each solid the route keeps clear of, with
        /// and without the solids, and tell which walks now go round.
        #[arg(long, conflicts_with = "gyaml")]
        cross: bool,
    },
    /// A map's ladders and climb walls: each one's foot and top, and the
    /// floor a route climbs between, or why it has no link.
    Climbs {
        /// A map, by its Banc param name.
        #[arg(value_parser = map_name)]
        map: MapName,
    },
    /// What lies under a map's water and lava: each surface's height, how
    /// deep its floor is (least, middle, most), how much has none within
    /// 30 m, and the floor's material; then its hot floors.
    Depths {
        /// A map, by its Banc param name.
        #[arg(value_parser = map_name)]
        map: MapName,
    },
    /// The floors at a spot of a map, the highest first: each one's height,
    /// slope and collision mesh, the water over it, and the flag that shows
    /// either. With no spot, what the map's ground is made of, what each
    /// flag shows of it, and how much of a dungeon's is in its rooms.
    Ground {
        /// A map, by its Banc param name.
        #[arg(value_parser = map_name)]
        map: MapName,
        /// A spot X,Z. Give it again for more.
        #[arg(long, value_parser = numbers::<2>, allow_hyphen_values = true)]
        at: Vec<[f32; 2]>,
        /// The patches a bucket would fill, stopping at steps higher than
        /// this, in m, beside the zones drawn by hand.
        #[arg(long)]
        patches: Option<f32>,
        /// How much of his longest jump Link is counted on to make for them,
        /// in %.
        #[arg(long, default_value_t = 100.0)]
        jumps: f32,
        /// The smallest patch to list, in m2.
        #[arg(long, requires = "patches", default_value_t = 10.0)]
        least: f32,
        /// The ways between the zones drawn by hand, beside the links drawn
        /// by hand.
        #[arg(long, conflicts_with = "patches")]
        links: bool,
        /// A folder of logic data to read the zones from, in place of the
        /// data built in.
        #[arg(long, requires = "links")]
        data: Option<std::path::PathBuf>,
    },
    /// A map's waters: each body's planes, its stretches of shore and the
    /// swims a route takes between them.
    Water {
        /// A map, by its Banc param name.
        #[arg(value_parser = map_name)]
        map: MapName,
        /// Also draw it from above to this SVG file: the mesh shaded by
        /// height, each water's box, its shore points and its swims.
        #[arg(long, conflicts_with_all = ["from", "to"])]
        svg: Option<std::path::PathBuf>,
        /// Draw only around this point X,Y,Z: faces within 8 m of its
        /// height, waters within 4 m.
        #[arg(long, value_parser = point, allow_hyphen_values = true, requires = "svg")]
        at: Option<[f32; 3]>,
        /// How far round `--at` to draw, in m.
        #[arg(long, default_value_t = 30.0, requires = "svg")]
        within: f32,
        /// Instead, the route from this point X,Y,Z to `--to`, swims and
        /// all.
        #[arg(long, value_parser = point, allow_hyphen_values = true, requires = "to")]
        from: Option<[f32; 3]>,
        #[arg(long, value_parser = point, allow_hyphen_values = true, requires = "from")]
        to: Option<[f32; 3]>,
    },
    /// Maps every offset of 1.1.1's table into another build's `main` and,
    /// once each is matched (or confirmed by hand in `port::CONFIRMED`),
    /// writes that build's table as Rust to `--out`. The report (each
    /// offset's method, window, candidates and confidence, the rooms and
    /// the field offsets left unconfirmed) goes to stdout or `--report`.
    Port {
        #[arg(long, value_parser = worded::<Release>())]
        to: Release,
        #[arg(long)]
        report: Option<PathBuf>,
        #[arg(long, default_value = zootr_patch::port::TABLE_FILE)]
        out: PathBuf,
    },
    /// Where code addresses in one build's `main` lie in the other's: each
    /// one's function, that function matched as `port` matches the
    /// table's (method and confidence), and the address at the same
    /// distance into it. For reading a crash's backtrace from 1.0.0 in
    /// 1.1.1's analysis.
    Addr {
        #[arg(long, value_parser = worded::<Release>())]
        from: Release,
        /// Hex offsets into `main`, `0x` optional.
        #[arg(required = true)]
        addrs: Vec<String>,
    },
    /// The version of the game the dump holds, as its romfs's size table
    /// names it (`Product.111` is 1.1.1), then the dump's cache key and
    /// each of its packages of the game with its NCM version.
    Version,
    /// One build's code, `main`, decoded from the dump and written flat to
    /// `--out` as it lies in memory (text, rodata and data at their
    /// offsets, bss zeroed), with its build ID, segments and MOD0.
    Main {
        #[arg(long, value_parser = worded::<Release>())]
        build: Release,
        #[arg(long)]
        out: PathBuf,
    },
    /// One build's `main` from the dump, unmodified, written to
    /// `--out`/exefs/main as an NSO stored plain (not ZBIC), for a loader
    /// that takes a whole replacement `main`: whether a Switch 2 boots it.
    PlainMain {
        #[arg(long, value_parser = worded::<Release>())]
        release: Release,
        #[arg(long)]
        out: PathBuf,
    },
    /// The sweep's plan for one round: each holder kind by how it'd be
    /// swept (open, talk, play, skip), and every skipped spot with why.
    Plan {
        /// A settings mix, by the start of its name. Defaults to the first.
        #[arg(long)]
        mix: Option<String>,
        /// The seed to shuffle.
        #[arg(long, default_value_t = 1)]
        seed: u64,
        /// Print the whole plan of each spot whose name holds this.
        #[arg(long)]
        only: Option<String>,
    },
    /// A map's collision meshes as the game's collision filter sorts
    /// them: each piece's meshes, invisible or seen, what each does to Link
    /// on foot, and its materials. With `--under`, the floor under each
    /// other placement instead (chests, pots, start spots).
    Collision {
        /// A map, by its Banc param name.
        #[arg(required_unless_present_any = ["types", "tagged"], value_parser = map_name)]
        map: Option<MapName>,
        #[arg(long, conflicts_with = "at")]
        under: bool,
        /// Every collision triangle over or under a point X,Y,Z instead.
        #[arg(long, value_parser = point, allow_hyphen_values = true)]
        at: Option<[f32; 3]>,
        /// With `--at`, every triangle within this many m of the point
        /// instead, walls included, each with its distance.
        #[arg(long, requires = "at")]
        near: Option<f32>,
        /// Every type one mesh's tagfile declares, by its name like
        /// `<piece>__Physical`, instead.
        #[arg(long, conflicts_with_all = ["tagged", "under", "at"])]
        types: Option<String>,
        /// Every mesh in the dump with a material carrying this shape tag
        /// (like `StickHookshot`), and how many of its triangles do,
        /// instead.
        #[arg(long, conflicts_with_all = ["under", "at"])]
        tagged: Option<String>,
    },
    /// A map's navmesh (`Phive/NavMesh/MAP`): counts and bounds, or with
    /// `--at`, the face under a point and the mesh's edges near it. With
    /// `--to` as well, the route `dev go` plans between them, or where it
    /// breaks off, on the navmesh and then with the collision floors.
    Nav {
        /// A map, by its Banc param name.
        #[arg(value_parser = map_name)]
        map: MapName,
        /// Every type the file declares, with its fields.
        #[arg(long)]
        types: bool,
        /// A point X,Y,Z, like Link's from `dev state`.
        #[arg(long, value_parser = point, allow_hyphen_values = true)]
        at: Option<[f32; 3]>,
        /// How far from `--at` to list border edges, measured flat.
        #[arg(long, default_value_t = 4.0)]
        within: f32,
        /// Where the route goes: a point X,Y,Z or a placement's hash.
        #[arg(long, requires = "at", allow_hyphen_values = true)]
        to: Option<String>,
    },
    /// Each `AiGroups` entry in the Banc files containing `file` whose graph
    /// contains `logic`: the graph and what its actor nodes refer to.
    Groups {
        file: String,
        #[arg(long, default_value = "")]
        logic: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Arguments `run` can't use are refused when parsed: an empty grep
    /// needle (no window of 0 bytes), `--to` without `--from`, and 0 rolls
    /// (odds of 0 out of 0).
    #[test]
    fn unusable_arguments_are_refused() {
        #[derive(clap::Parser)]
        struct Args {
            #[command(subcommand)]
            probe: Probe,
        }
        let parse = |line: &[&str]| {
            <Args as clap::Parser>::try_parse_from(
                std::iter::once("zootr").chain(line.iter().copied()),
            )
            .map(|a| a.probe)
        };
        assert!(parse(&["grep", ""]).is_err());
        assert!(parse(&["grep", "Fake"]).is_ok());
        assert!(parse(&["water", "FakeMap", "--to", "1,2,3"]).is_err());
        assert!(parse(&["water", "FakeMap", "--from", "1,2,3", "--to", "4,5,6"]).is_ok());
        assert!(parse(&["doors", "--rolls", "0"]).is_err());
        assert!(matches!(
            parse(&["doors", "--rolls", "1"]),
            Ok(Probe::Entrances { rolls: 1, .. })
        ));
    }

    #[test]
    fn a_flag_a_probe_would_ignore_is_refused() {
        #[derive(clap::Parser)]
        struct Args {
            #[command(subcommand)]
            probe: Probe,
        }
        let refused = |line: &str| {
            let words = std::iter::once("zootr").chain(line.split(' '));
            <Args as clap::Parser>::try_parse_from(words).is_err()
        };
        for line in [
            "data Fake --exps --holders",
            "data Fake --exps --member",
            "data Fake --holders --member",
            "collision --types Fake --tagged Fake",
            "collision --types Fake --under",
            "collision --types Fake --at 1,2,3",
            "collision --tagged Fake --under",
            "collision --tagged Fake --at 1,2,3",
            "collision FakeMap --under --at 1,2,3",
            "water FakeMap --svg a.svg --from 1,2,3 --to 4,5,6",
            "water FakeMap --at 1,2,3",
            "water FakeMap --within 5",
            "shapes FakeMap --cross --gyaml Fake",
            "gates --creators --trace",
            "gates --creators --node Fake",
            "gates --node Fake --trace",
            "pushables fake-temple",
        ] {
            assert!(refused(line), "{line}");
        }
        for line in [
            "data Fake",
            "data Fake --exps",
            "data Fake --holders",
            "data Fake --member",
            "collision FakeMap",
            "collision FakeMap --under",
            "collision FakeMap --at 1,2,3 --near 2",
            "collision --types Fake",
            "collision --tagged Fake",
            "collision FakeMap --tagged Fake",
            "water FakeMap",
            "water FakeMap --svg a.svg --at 1,2,3 --within 5",
            "water FakeMap --from 1,2,3 --to 4,5,6",
            "shapes FakeMap --cross",
            "shapes FakeMap --gyaml Fake",
            "gates --trace",
            "gates --node Fake --inputs Open",
            "gates --creators --checks",
            "pushables",
            "pushables deku-tree",
        ] {
            assert!(!refused(line), "{line}");
        }
    }

    #[test]
    fn a_probe_that_deals_seeds_keeps_its_own_help() {
        #[derive(clap::Parser)]
        struct Args {
            #[command(subcommand)]
            probe: Probe,
        }
        let command = <Args as clap::CommandFactory>::command();
        for (name, starts) in [
            ("spheres", "Each check's sphere"),
            ("seeds", "How many"),
            ("pacing", "The shape"),
            ("plando", "What the app's"),
            ("barren", "Which areas"),
        ] {
            let probe = command.find_subcommand(name).unwrap();
            let about = probe.get_about().unwrap().to_string();
            assert!(about.starts_with(starts), "{name}: {about}");
        }
    }
}
