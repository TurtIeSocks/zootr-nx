//! The arguments of `zootr logic`: rule files, room files and derive.

use std::path::PathBuf;

use clap::Subcommand;

use super::dev_args::point;
use zootr_devtools::probe::dungeon;
use zootr_game::world::Era;
use zootr_ids::dungeon::Dungeon;
use zootr_logic::rules::LOGIC_DIR;
use zootr_services::asked::parsers::worded;

/// `zootr logic`: what it does with the rule and room files.
#[derive(Subcommand)]
pub enum LogicCommand {
    /// Set one check's name, need or place in its hand rule, where the
    /// rules say it's written, keeping comments and order. A check with no
    /// hand rule gets one in its place's `checks.toml`; one a live room
    /// rules is refused (`room-set`). Refused, with nothing written,
    /// unless every file still loads.
    Set {
        hash: u64,
        /// Shown in place of the generated name.
        #[arg(long)]
        name: Option<String>,
        /// What it needs beyond reaching its place, like `child and hookshot`.
        #[arg(long)]
        needs: Option<String>,
        /// The logic place Link gets it from, with `--era`.
        #[arg(long, requires = "era")]
        place: Option<String>,
        /// `child` or `adult`.
        #[arg(long, requires = "place", value_parser = worded::<Era>())]
        era: Option<Era>,
        /// The rule files to edit: a worktree's `crates/zootr-logic/data`.
        #[arg(long, default_value = LOGIC_DIR)]
        dir: PathBuf,
    },
    /// Set a check's confirmed rule in a room file, made when the room has
    /// none. Refused, with nothing written, unless every file still loads.
    RoomSet {
        /// The dungeon, by its id (`deku-tree`).
        #[arg(value_parser = dungeon)]
        dungeon: Dungeon,
        room: u32,
        hash: u64,
        #[arg(long)]
        needs: String,
        #[arg(long)]
        why: String,
        /// Added to the entry's evidence. Without any, it's a guess.
        #[arg(long)]
        evidence: Option<String>,
        #[arg(long, default_value = LOGIC_DIR)]
        dir: PathBuf,
    },
    /// Add a confirmed entry that names a spot to a room file. Derive
    /// checks the spots: rerun it after.
    RoomAdd {
        #[arg(value_parser = dungeon)]
        dungeon: Dungeon,
        room: u32,
        #[command(subcommand)]
        entry: RoomEntry,
        #[arg(long, global = true)]
        evidence: Option<String>,
        #[arg(long, global = true, default_value = LOGIC_DIR)]
        dir: PathBuf,
    },
    /// A dungeon's rooms, by number, with their names.
    Rooms {
        #[arg(value_parser = dungeon)]
        dungeon: Dungeon,
        #[arg(long)]
        json: bool,
        #[arg(long, default_value = LOGIC_DIR)]
        dir: PathBuf,
    },
    /// What closing every real jump costs each room file: checks Link no
    /// longer reaches, and parts he can't leave. Takes room files or a
    /// saved `logic derive` report of an area not yet live.
    Gated { files: Vec<PathBuf> },
    /// Set what a hand exit needs (`[[exit]]`). Refused, with nothing
    /// written, unless every file still loads.
    SetExit {
        /// Its `from` place, like `sacred-forest-meadow-adult`.
        from: String,
        /// Its `to` place, like `forest-temple`.
        to: String,
        #[arg(long)]
        needs: String,
        #[arg(long, default_value = LOGIC_DIR)]
        dir: PathBuf,
    },
    /// Set what being inside a place needs (`[[inside]]`, like the Forest
    /// Temple's `adult`).
    SetInside {
        place: String,
        #[arg(long)]
        needs: String,
        #[arg(long, default_value = LOGIC_DIR)]
        dir: PathBuf,
    },
    /// The room files' playtest queue: hand rules that disagree with the
    /// room rule of a place not yet derived, guesses with their reasons,
    /// and routes that take knowledge.
    Audit {
        /// One dungeon, by its id (`deku-tree`).
        #[arg(value_parser = dungeon)]
        dungeon: Option<Dungeon>,
    },
    /// Which of a dungeon's checks each age reaches from its entrance with
    /// each item set, its rooms live and every key held, never leaving
    /// the dungeon: one JSON line per set. An overworld area's the same,
    /// from every way into its maps. What a comparison with another
    /// randomizer's logic reads. Each line's `"inside"` says which ages
    /// the dungeon's inside rule lets in with that set, or which ages
    /// have a way into the area.
    Sample {
        /// The dungeon, by its id (`deku-tree`), or an overworld area by
        /// its Banc folder in kebab case (`kokiri-forest`).
        id: String,
        /// A JSON file: a list of item sets, each a list of `item:` words
        /// (`bomb-bag`), a word repeated for each copy.
        sets: PathBuf,
        /// Also each era's places reached with each set's final items, as
        /// `"child_places"` and `"adult_places"`: what to read when a check
        /// is reached and shouldn't be.
        #[arg(long)]
        places: bool,
        #[command(flatten)]
        new_game: Box<super::args::NewGame>,
    },
    /// Each gate a live link cites (a shutter, a flagged door, a cracked
    /// wall, a rock) that logic reaches round without its need, holding
    /// every other item with every ability shuffled: the gate, its room,
    /// its need and the way round. Each is marked as its `bypass.tsv` row
    /// says, `ok` (real) or `open` (to triage), or `new` with no row.
    Bypass {
        /// One place, by its folder under `areas/` (`dodongos-cavern`,
        /// `graveyard`).
        area: Option<String>,
    },
    /// Each hand link, check and flag in a room folder against the derived
    /// entry it replaced, by the item sets that meet each: match, derive
    /// looser (a leak) or stricter (a missed route), with what derive
    /// lacks and how strong the hand entry's evidence is. A summary by
    /// place, cause and evidence, then the rows.
    Benchmark {
        /// One place, by its folder under `areas/` (`dodongos-cavern`).
        place: Option<String>,
        /// Another checkout (or its logic data folder): its room folders'
        /// hand entries that differ from this one's, judged against this
        /// build's derived entries and scored apart. Only read.
        #[arg(long, value_name = "DIR")]
        held_out: Option<std::path::PathBuf>,
        /// Only the hand entries the maintainer verified by playtest
        /// (evidence `playtest <date>, the maintainer`).
        #[arg(long)]
        maintainer_verified: bool,
        /// The hand key count of each check in a dungeon that keeps a
        /// table (the Water Temple) against the fewest keys its derived
        /// key rule asks, in place of the rules.
        #[arg(long, conflicts_with_all = ["held_out", "maintainer_verified"])]
        keys: bool,
    },
    /// A place in words, as Markdown: each room's zones, links out,
    /// switches, exits and checks, the kind's need marked, then counts.
    Show {
        /// The place's folder under `areas/` (`deku-tree`).
        place: String,
        /// Only the rooms with this number.
        #[arg(long)]
        room: Option<u32>,
        #[arg(long, default_value = LOGIC_DIR)]
        dir: PathBuf,
    },
    /// A check's trail: the steps the map's card shows, then its own
    /// need, its kind's and what code adds.
    Why {
        /// The check's hash, or its name (a part only one name holds).
        check: String,
    },
    /// Each check no room of a hand-owned place lists, as tab-separated
    /// rows: its placement, what holds it, its map, where it stands, its
    /// room and part, and how far it is off the floor. A new kind of check
    /// needs an entry for each before logic builds.
    Missing {
        /// Give each an unreviewed entry in its room's `checks.drawn.toml`.
        #[arg(long)]
        write: bool,
        #[arg(long, default_value = LOGIC_DIR)]
        dir: PathBuf,
    },
    /// Clear the unreviewed mark (`guess = true`) on a place's entries,
    /// or one room's, in the files they came from.
    Reviewed {
        /// The place's folder under `areas/` (`deku-tree`).
        place: String,
        /// Only the rooms with this number.
        #[arg(long)]
        room: Option<u32>,
        #[arg(long, default_value = LOGIC_DIR)]
        dir: PathBuf,
    },
    /// Clear maps of their zones, as the dev map's Clear does: what stood
    /// in a zone goes back to its room, and the links inside one room go.
    /// A grotto's inside, a house's and a zone a rule names stay. All the
    /// maps are cleared, or none.
    Clear {
        /// The maps, by their Banc param names.
        #[arg(required = true)]
        maps: Vec<String>,
        #[arg(long, default_value = LOGIC_DIR)]
        dir: PathBuf,
    },
    /// Draw a zone on a room, as the dev map does: a named zone with its
    /// outline. Nothing is sorted into it: set each entry's zone after.
    Zone {
        /// The room's folder in the logic folder
        /// (`areas/kokiri-forest/map-child`).
        leaf: String,
        /// The zone's name.
        name: String,
        /// A file with its outline, as `zootr probe parts MAP --rings`
        /// prints one.
        #[arg(long)]
        outline: PathBuf,
        /// Draw it on the other age's map too, as one zone of both ages.
        #[arg(long)]
        both: bool,
        #[arg(long, default_value = LOGIC_DIR)]
        dir: PathBuf,
    },
    /// Each check of a place with its smallest item sets at each age, as
    /// JSON: what `logic-looser` compares.
    Sets {
        /// The place's folder under `areas/` (`deku-tree`).
        place: String,
        #[arg(long, default_value = LOGIC_DIR)]
        dir: PathBuf,
    },
    /// Each dungeon part's key rule, by the worst order Link could spend
    /// its keys in, and that order where the part asks for keys.
    Keys {
        /// One dungeon, by its id (`fire-temple`).
        #[arg(value_parser = dungeon)]
        dungeon: Option<Dungeon>,
        /// Write every dungeon's `keys.derived.toml` instead.
        #[arg(long, conflicts_with = "dungeon")]
        write: bool,
        /// Run the spend sim on history seed N instead: whether the
        /// worst key spends keep Link from Ganondorf.
        #[arg(long, value_name = "N", conflicts_with_all = ["dungeon", "write"])]
        sim: Option<u32>,
        /// The dungeon's rules with its keys lying at these checks, by
        /// name, instead: the keys file a seed that lays them there
        /// plays by.
        #[arg(
            long,
            value_name = "CHECK",
            value_delimiter = ',',
            requires = "dungeon"
        )]
        lying: Vec<String>,
        /// With `--lying`, this check's trail by that layout's rules
        /// instead (`zootr logic why`).
        #[arg(long, value_name = "CHECK", requires = "lying")]
        why: Option<String>,
        /// Each dungeon's checks one of its own small keys may lie at
        /// instead, its keys dealt one at a time: how many ask no key,
        /// how many of its keys find one in turn, and how many fewer
        /// than all its keys reach.
        #[arg(long, conflicts_with_all = ["dungeon", "write", "sim", "lying"])]
        spots: bool,
        /// Each dungeon's small keys lying where the vanilla game has them
        /// instead, against the worst order Link could spend them in:
        /// the checks that order keeps him from, and the keys no rule
        /// credits.
        #[arg(long, conflicts_with_all = ["dungeon", "write", "sim", "lying", "spots"])]
        vanilla: bool,
        /// With `--vanilla`, a setting by id laid over the bare world's,
        /// as `shuffle` takes it. Repeatable.
        #[arg(
            long = "setting",
            value_name = "ID=VALUE",
            requires = "vanilla",
            value_parser = zootr_services::asked::setting
        )]
        settings: Vec<(String, serde_json::Value)>,
        /// With `--spots`, each dungeon's pool holding N keys more.
        #[arg(long, value_name = "N", requires = "spots", default_value_t = 0)]
        spare: usize,
        /// With `--spots`, name each check no key of its dungeon may lie at.
        #[arg(long, requires = "spots")]
        shut: bool,
    },
    /// Every check and hand exit whose giver waits on a quest step that its
    /// rule names no word for, and has no `quest-gate-ok` reason.
    QuestGates,
    /// Write the logic files' JSON Schemas, which an editor's TOML
    /// language server reads (`.taplo.toml`): keys from the loader, values
    /// from the logic and the game's names.
    Schema {
        /// The folder to write in: a worktree's `crates/zootr-logic/schema`.
        #[arg(long, default_value = zootr_logic::rules::schema::DIR)]
        dir: PathBuf,
    },
    /// Write the derived files from the game's data: never edited by hand,
    /// each overridden by the file of yours of its kind.
    Derive {
        /// The object kinds: what each needs and does, by group in `actors/`.
        #[arg(long)]
        kinds: bool,
        /// The map's pins for checks past their picture's edge, each walked
        /// onto it (`crates/zootr-seed/src/map/past.derived.toml`).
        #[arg(long)]
        map_pins: bool,
        /// Where a moved dog can stand
        /// (`crates/zootr-logic/src/dog_spots.derived.toml`). With a
        /// place (`market`), prints its spots and writes nothing.
        #[arg(long, num_args = 0..=1, default_missing_value = "", value_name = "PLACE")]
        dog_spots: Option<String>,
        /// The dungeons, by id (`deku-tree`), and overworld areas, by
        /// folder (`kokiri-forest`), whose room files to derive, all in one
        /// run. An area's are printed and not written until it's live.
        areas: Vec<String>,
        /// Every dungeon.
        #[arg(long)]
        dungeons: bool,
        /// Every dungeon and every overworld area.
        #[arg(long)]
        all: bool,
        /// How many overworld areas derive at once: a big one holds 5 GB.
        #[arg(long, default_value_t = 2)]
        at_once: usize,
        /// The logic folder to write in: a worktree's `crates/zootr-logic/data`.
        #[arg(long, default_value = LOGIC_DIR)]
        dir: PathBuf,
    },
    /// What derive sees in a dungeon: each navmesh face near a spot with
    /// its room, part and arcs out, the placements that number rooms there,
    /// and a top-down picture of the floor by room.
    Explain {
        /// The dungeon, by its id (`deku-tree`).
        dungeon: String,
        /// The spot to explain, as `X,Y,Z`.
        #[arg(long, value_parser = point, allow_hyphen_values = true)]
        at: Option<[f32; 3]>,
        /// A second spot, as `X,Y,Z`: the fewest joins, as derive joins a
        /// part's faces, from the spot's floor to this one's.
        #[arg(long, value_parser = point, allow_hyphen_values = true)]
        to: Option<[f32; 3]>,
        /// How far round the spot to look, in m.
        #[arg(long, default_value_t = 3.0)]
        within: f32,
        /// Write a top-down PNG: floors by room (swum water darker, room
        /// numbers drawn), walls cut at waist height (black solid, blue
        /// invisible), swims green, crawls orange, the spot a red cross.
        #[arg(long)]
        picture: Option<PathBuf>,
        /// The rooms the picture shows, like `5,6`. Without: round the spot.
        #[arg(long, value_delimiter = ',')]
        rooms: Vec<u32>,
        /// The height walls are cut at. Without: the spot's, or the floor's.
        #[arg(long, allow_negative_numbers = true)]
        y: Option<f32>,
    },
}

/// A spot entry `logic room-add` writes. Spots are `x,y,z`.
#[derive(Subcommand)]
pub enum RoomEntry {
    /// A directed link from a spot in the room to another spot.
    Link {
        #[arg(long, allow_hyphen_values = true)]
        from: String,
        #[arg(long, allow_hyphen_values = true)]
        to: String,
        /// walk, door, drop, step, climb, crawl, jump, hover, hookshot,
        /// longshot, swim, dive, sink, fall, event or ride.
        #[arg(long)]
        via: String,
        #[arg(long)]
        needs: String,
        #[arg(long)]
        why: String,
    },
    /// Where a flag is set, for one derive can't trace.
    Flag {
        #[arg(long, value_parser = flag_hash)]
        hash: u32,
        /// Defaults to the flag's name in the room's files.
        #[arg(long)]
        name: Option<String>,
        #[arg(long, allow_hyphen_values = true)]
        at: String,
        #[arg(long)]
        needs: String,
        #[arg(long)]
        why: String,
    },
    /// Floor no room had, claimed for this one.
    Floor {
        #[arg(long, allow_hyphen_values = true)]
        at: String,
        #[arg(long)]
        why: String,
    },
}

/// `0x1a2b3c4d`, `#1a2b3c4d` or decimal.
fn flag_hash(s: &str) -> Result<u32, std::num::ParseIntError> {
    zootr_game::gamedata::written_hash(s).unwrap_or_else(|| s.parse())
}

#[cfg(test)]
mod tests {
    use clap::Parser;
    use zootr_game::known::map;

    use super::LogicCommand;
    use crate::cli::args::Cli;
    use crate::cli::developer::{Command, parsed};

    /// What a `zootr logic derive` line asks for: the areas it names,
    /// `--dungeons` and `--all`.
    fn asked(line: &str) -> (Vec<String>, bool, bool) {
        let Command::Logic { edit, .. } = parsed(line.split(' ')) else {
            panic!("not a logic command");
        };
        let Some(LogicCommand::Derive {
            areas,
            dungeons,
            all,
            ..
        }) = edit
        else {
            panic!("not a derive");
        };
        (areas, dungeons, all)
    }

    #[test]
    fn set_takes_an_era_by_its_word() {
        let set = |era| format!("zootr logic set 1 --place fake-hall --era {era}");
        let parses = |line: String| Cli::try_parse_from(line.split(' ')).is_ok();
        assert!(parses(set("child")) && parses(set("adult")));
        assert!(!parses(set("Child")));
    }

    #[test]
    fn derive_takes_several_areas() {
        let (areas, dungeons, all) = asked("zootr logic derive fake-hall fake-vale");
        assert_eq!(areas, ["fake-hall", "fake-vale"]);
        assert!(!dungeons && !all);
    }

    #[test]
    fn derive_takes_every_dungeon_or_everything_by_a_flag() {
        assert_eq!(
            asked("zootr logic derive --dungeons fake-vale"),
            (vec!["fake-vale".to_owned()], true, false)
        );
        assert_eq!(asked("zootr logic derive --all"), (vec![], false, true));
        assert_eq!(asked("zootr logic derive --kinds"), (vec![], false, false));
    }

    /// `zootr logic clear` takes every map it's given, and one at least.
    #[test]
    fn clear_takes_the_maps_to_clear() {
        let both = [map::KOKIRI_FOREST_CHILD, map::KOKIRI_FOREST_ADULT].map(|m| m.to_string());
        let line = format!("zootr logic clear {}", both.join(" "));
        let Command::Logic { edit, .. } = parsed(line.split(' ')) else {
            panic!("not a logic command");
        };
        let Some(LogicCommand::Clear { maps, .. }) = edit else {
            panic!("not a clear");
        };
        assert_eq!(maps, both);
        assert!(Cli::try_parse_from(["zootr", "logic", "clear"]).is_err());
    }

    /// `zootr logic zone` draws on one map unless `--both` is given.
    #[test]
    fn zone_takes_a_room_a_name_and_an_outline() {
        let asked = |line: &str| {
            let Command::Logic { edit, .. } = parsed(line.split(' ')) else {
                panic!("not a logic command");
            };
            let Some(LogicCommand::Zone {
                leaf, name, both, ..
            }) = edit
            else {
                panic!("not a zone");
            };
            (leaf, name, both)
        };
        let line = "zootr logic zone areas/kokiri-forest/map-child Maze --outline o.json";
        let leaf = "areas/kokiri-forest/map-child".to_string();
        assert_eq!(asked(line), (leaf.clone(), "Maze".into(), false));
        assert_eq!(
            asked(&format!("{line} --both")),
            (leaf, "Maze".into(), true)
        );
        assert!(Cli::try_parse_from(line.rsplit_once(" --outline").unwrap().0.split(' ')).is_err());
    }
}
