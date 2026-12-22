//! Archipelago: the data the `znx` world loads, exported from our logic so
//! the Python side only evaluates it. Everything in it is named by us,
//! never by the game's text or ids.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use oot_api::{DefeatGanon, Step};
use ounce_formats::Romfs;

use crate::settings::Archipelago::{self, AlwaysOn, Later, Never, Offered, OnUntil};
use crate::settings::{
    Choice, Kind, Place, SKIP_ALL, SettingDef, Settings, place, schema, value_word,
};

pub mod bench;
pub mod client;
mod compat;
pub mod death;
pub mod export;
mod game;
mod golden;
mod ids;
pub mod names;
mod notice;
mod open;
mod presets;
mod priced;
#[cfg(test)]
mod released;
pub mod room;
mod room_state;
mod rule;
mod seed;
pub mod there;
pub mod timing;
mod trouble;
mod when;

pub use compat::write as write_compat;
pub use open::{ApSeed, Placed, Resolved, check_room};

/// The game's name in Archipelago.
pub const GAME: &str = "Ocarina of Time (znx)";

/// The AP contract's version: what a game in progress needs to carry on
/// across an update (`compat`). A seed or room carries it, and this app
/// continues any whose version matches. Bump it whenever the contract
/// changes, then `zootr ap compat --write`.
pub const AP_COMPAT: u32 = 12;

/// The Int an AP seed adds, counting the received items the client has
/// given Link. It's kept in the save, so the count and the items Link holds
/// always roll back together.
pub const RECEIVED: &str = "Rando_ApReceived";

/// Link's deaths in the save (GameData, unnamed). It counts the moment his
/// hearts run out, and a fairy's save doesn't count.
pub const DEATHS: u32 = 0xd30c_8e29;

/// The step Ganon's defeat reaches once his last fight is over.
pub const GOAL_DONE: Step = DefeatGanon::Complete;

/// The save's step for Ganon's defeat, the AP goal at [`GOAL_DONE`].
pub fn goal() -> String {
    crate::steps::saved(crate::steps::quest(GOAL_DONE))
}

/// The settings the AP world exposes, by id. An option changes the
/// export's rules, or the checks and pool it holds through `when` rows.
pub const OPTIONS: &[&str] = &[
    "open-forest",
    "kakariko-gate",
    "met-zelda",
    "door-of-time",
    "jabu-open",
    "open-waterfall",
    "adult-deku-tree",
    "shuffle-dungeon-entrances",
    "shuffle-overworld-entrances",
    crate::settings::BOSS_ENTRANCES,
    "mixed-entrance-pools",
    "decoupled-entrances",
    crate::settings::SPAWNS,
    "gerudo-fortress",
    "npc-gifts",
    "songs",
    "frogs",
    "hundred-token-reward",
    "boss-rush-chests",
    "trade-chain",
    "merchants",
    "early-granny",
    "beans",
    "plant-beans",
    "merchant-prices",
    "merchant-price-fixed",
    "merchant-price-low",
    "merchant-price-high",
    "merchant-price-weight-free",
    "merchant-price-weight-kokiri",
    "merchant-price-weight-adult",
    "merchant-price-weight-giant",
    "merchant-prices-affordable",
    "great-fairy-prices",
    "great-fairy-price-fixed",
    "great-fairy-price-low",
    "great-fairy-price-high",
    "great-fairy-price-weight-free",
    "great-fairy-price-weight-kokiri",
    "great-fairy-price-weight-adult",
    "great-fairy-price-weight-giant",
    "great-fairy-prices-affordable",
    "master-sword-shuffle",
    "shopsanity",
    "shop-slots",
    "gate-shop-shields",
    "shop-prices",
    "shop-price-fixed",
    "shop-price-low",
    "shop-price-high",
    "shop-price-weight-free",
    "shop-price-weight-kokiri",
    "shop-price-weight-adult",
    "shop-price-weight-giant",
    "shop-prices-affordable",
    "freestanding",
    "cows",
    "signs",
    "fishsanity",
    "gold-skulltulas",
    "boss-hearts",
    "dungeon-rewards",
    "maps-compasses",
    "keys",
    crate::settings::LOCK_DOORS,
    "boss-keys",
    "fortress-keys",
    "silver-rupees",
    "bombchus",
    "skip-cutscenes",
    "chest-size",
    "chest-looks",
    "quiet-navi",
    crate::settings::BUNNY_HOOD_SPEED,
    "one-tap-songs",
    "keep-progress",
    "key-colors",
    "menu-cycling",
    "randomizer-tab",
    "fast-fishing",
    "fishing-any-size",
    "dampe-first-dig",
    crate::settings::ANJU_CUCCOS,
    "bowling-all-prizes",
    "memory-game-one-round",
    crate::settings::BIG_POES,
    "chest-game-sure-win",
    "talon-one-cucco",
    "skip-epona-race",
    "biggoron-no-clock",
    crate::settings::OWL_ALWAYS_FLIES,
    "scrubs",
    "running-race",
    "pots",
    "crates",
    "rocks",
    "grass",
    "bushes",
    "trees",
    "hives",
    crate::settings::BUTTERFLY_FAIRIES,
    crate::settings::FAIRIES,
    "loose-items",
    "shuffle-masks",
    "ice-traps",
    "ice-trap-names",
    "progressive-items",
    "shuffle-nut-bag",
    "shuffle-stick-bag",
    "beggar",
    "fishermans-hat",
    "shuffle-kokiri-wallet",
    "full-wallets",
    "shuffle-lift",
    "shuffle-swim",
    "shuffle-jump",
    "shuffle-magic-meter",
    "logic",
    "starting-age",
    "rainbow-bridge",
    crate::settings::GANONS_BOSS_KEY,
    "ganons-trials",
    crate::settings::SHUFFLE_BOSS_SOULS,
    crate::settings::SHUFFLE_GANONS_SOUL,
    "king-zora-moved",
    crate::presets::MASK_QUEST_DONE,
    "adult-jabu-jabu",
    "day-skulltulas",
    "breakables-respawn",
    crate::settings::BLUE_FIRE_ARROWS,
    "scrub-prices",
    "scrub-price-fixed",
    "scrub-price-low",
    "scrub-price-high",
    "scrub-price-weight-free",
    "scrub-price-weight-kokiri",
    "scrub-price-weight-adult",
    "scrub-price-weight-giant",
    "scrub-prices-affordable",
    "enemies",
    "menus",
    "no-tutorials",
    "no-pickup-texts",
    "hints",
    crate::settings::DAMPES_DIARY,
    crate::settings::TOKEN_10,
    crate::settings::TOKEN_20,
    crate::settings::TOKEN_30,
    crate::settings::TOKEN_40,
    crate::settings::TOKEN_50,
    crate::settings::TOKEN_100,
    crate::settings::ALTAR,
    crate::settings::ZELDA_ARROWS,
    crate::settings::GANONDORF,
    crate::settings::OCARINA_TIME,
    crate::settings::MIDO,
    crate::settings::BIGGORON,
    crate::settings::MASK_SHOP,
    crate::settings::STONE_BIRD,
    "trick-no-lens",
    "trick-no-goron-tunic",
    "trick-no-zora-tunic",
    "trick-deku-3f-no-range",
    "trick-reverse-mirage-desert",
];

/// Settings the world offers together as one AP option, a list.
pub struct Set {
    pub id: &'static str,
    pub label: &'static str,
    pub of: Of,
    pub description: &'static str,
}

/// What a set lists.
pub enum Of {
    /// The children of one parent setting, which turns them all on.
    Parent(&'static str),
    /// Every setting in one section.
    Section(Place),
}

pub const SETS: &[Set] = &[
    Set {
        id: "skipped-cutscenes",
        label: "Skipped Cutscenes",
        of: Of::Parent(SKIP_ALL),
        description: "Each cutscene skipped, with Skip Cutscenes off. On, it skips them all",
    },
    Set {
        id: "both-ages",
        label: "Both Ages",
        of: Of::Section(place::BOTH_AGES),
        description: "Each item either Link can use: child Link the adult's, adult Link the child's",
    },
];

impl Set {
    /// Whether this set lists `def`.
    fn holds(&self, def: &SettingDef) -> bool {
        match self.of {
            Of::Parent(parent) => def.parent == Some(parent),
            Of::Section(place) => (def.group, def.section) == (place.group, place.section),
        }
    }

    /// The parent setting that turns every member on, if any.
    pub fn parent(&self) -> Option<&'static str> {
        match self.of {
            Of::Parent(parent) => Some(parent),
            Of::Section(_) => None,
        }
    }

    /// The settings this set lists.
    pub fn members(&self) -> Vec<SettingDef> {
        schema().into_iter().filter(|d| self.holds(d)).collect()
    }
}

/// The entrance settings that only pick what the world rolls: the pools
/// it rolls the doors in (the door table holds every door's ways either
/// way), and whether it rolls the starts (the spawn table holds them all).
const WORLD_ROLLS: [&str; 4] = [
    crate::settings::OVERWORLD_ENTRANCES,
    crate::settings::MIXED_ENTRANCES,
    crate::settings::DECOUPLED_ENTRANCES,
    crate::settings::SPAWNS,
];

/// Whether only the world reads setting `id`: a price block's, which each
/// player's world rolls its prices from, or one of [`WORLD_ROLLS`]. It
/// changes no row (a priced check's wallet is a word naming its price's
/// tier), so the export builds no seed for it.
pub(super) fn world_reads(id: &str) -> bool {
    WORLD_ROLLS.contains(&id) || priced::settings().any(|s| s == id)
}

/// Every setting the world sets: each option, then each set's children.
pub fn exposed() -> Vec<String> {
    let options = OPTIONS.iter().map(|id| (*id).to_owned());
    options
        .chain(
            SETS.iter()
                .flat_map(|s| s.members().into_iter().map(|d| d.id)),
        )
        .collect()
}

/// Every setting the world doesn't offer, and why: each one coming in a
/// stage of the "Missing from AP" queue, or never. With [`OPTIONS`], it
/// names every setting the app has, so one the app gains waits on a call
/// here (a test holds it), and the app marks these as not in AP.
pub const LEFT_OUT: &[(&str, Archipelago)] = &[
    (
        crate::presets::OPEN_FOREST_ADULT,
        Never("Archipelago's Open Forest opens the forest for both ages"),
    ),
    (
        "chests",
        Never(
            "Archipelago always shuffles chests: they hold the junk each item settings add takes the place of",
        ),
    ),
    ("enemy-odds", Later(ENEMY_SHUFFLE)),
    (crate::settings::LINKS_POCKET, Later(BOSS_REWARDS)),
    (crate::settings::WIN_CONDITION, Later(TRIFORCE_HUNT)),
    (crate::settings::TRIFORCE_PIECES, Later(TRIFORCE_HUNT)),
    (
        crate::settings::TRIFORCE_PIECES_NEEDED,
        Later(TRIFORCE_HUNT),
    ),
    (crate::settings::BRIDGE_GOAL, Later(CUSTOM_GOALS)),
    (crate::settings::GANONS_BOSS_KEY_GOAL, Later(CUSTOM_GOALS)),
    (crate::settings::ONE_HIT_KO, Later(DIFFICULTY)),
    (crate::settings::DAMAGE_MULTIPLIER, Later(DIFFICULTY)),
    (crate::settings::ENEMY_HEALTH, Later(DIFFICULTY)),
    (crate::settings::ENEMY_SPEED, Later(DIFFICULTY)),
    (
        crate::settings::RETURN_TO_START,
        Never("Every randomizer has it, as a way out wherever Link gets stuck"),
    ),
    (
        crate::settings::BOMBCHU_DROPS,
        Never("Every randomizer has it, so Link can find more Bombchus once he runs out"),
    ),
    (crate::settings::PACK_SIZES, Later(RESOURCE_POOL)),
    (crate::settings::PACKS[0], Later(RESOURCE_POOL)),
    (crate::settings::PACKS[1], Later(RESOURCE_POOL)),
    (crate::settings::PACKS[2], Later(RESOURCE_POOL)),
    (crate::settings::PACKS[3], Later(RESOURCE_POOL)),
    (crate::settings::PACKS[4], Later(RESOURCE_POOL)),
    (crate::settings::PACKS[5], Later(RESOURCE_POOL)),
    (crate::settings::UNUSABLE_AMMO, Later(RESOURCE_POOL)),
    (crate::settings::STAND_IN_RUPEE, Later(RESOURCE_POOL)),
    (crate::settings::RUPEES_FOR_AMMO, Later(RESOURCE_POOL)),
    (crate::settings::FILLERS[0], Later(RESOURCE_POOL)),
    (crate::settings::FILLERS[1], Later(RESOURCE_POOL)),
    (crate::settings::FILLERS[2], Later(RESOURCE_POOL)),
    (crate::settings::FILLERS[3], Later(RESOURCE_POOL)),
    (crate::settings::FILLERS[4], Later(RESOURCE_POOL)),
    (crate::settings::FILLERS[5], Later(RESOURCE_POOL)),
    (crate::settings::FILLERS[6], Later(RESOURCE_POOL)),
    (crate::settings::FILLERS[7], Later(RESOURCE_POOL)),
    (crate::settings::FILLERS[8], Later(RESOURCE_POOL)),
    (crate::settings::HINT_DISTRIBUTION, Later(STONE_PICK)),
    (crate::settings::HINT_CLARITY, Later(STONE_PICK)),
    (crate::settings::BARREN_HINTS, Later(BARREN_HINTS)),
    (crate::presets::RUTO_IN_JABU, Later(TURNS_ON)),
    (crate::settings::ENTRANCE_HINTS, Later(ENTRANCE_HINTS)),
    (crate::settings::SHUFFLE_WARP_SONGS, Later(WARPS)),
    (crate::settings::SHUFFLE_OWL_DROPS, Later(WARPS)),
    (crate::settings::INTERIOR_ENTRANCES, Later(INTERIORS)),
    (crate::settings::GROTTO_ENTRANCES, Later(GROTTOS)),
    (
        "start-inventory",
        Never("Archipelago sets what Link starts with from its own start inventory"),
    ),
    (
        crate::settings::HOOKSHOT_SELECT,
        Never("Hookshot Select is for playtesting logic, not for play"),
    ),
];

/// The queue's stages, as the app names them. Shuffled enemies: the world's rules would read each seed's draw.
const ENEMY_SHUFFLE: &str = "enemy shuffle";
/// A gate's Custom goal: AP's fill needs its rule in the world, and free
/// text isn't a choice.
const CUSTOM_GOALS: &str = "custom goals";
/// Triforce Hunt: the world's goal would be the pieces, and its pool
/// would hold them.
const TRIFORCE_HUNT: &str = "Triforce Hunt";
/// Warp songs and owl drops: the world would carry each rolled landing, as
/// it does the starts.
const WARPS: &str = "warp songs and owls";
/// Interior entrances: logic doesn't follow a room's door yet, so the
/// world has nothing to read.
const INTERIORS: &str = "interior entrances";
/// Grotto entrances: logic doesn't follow a grotto's hole yet either.
const GROTTOS: &str = "grotto entrances";
/// The Resource Pool: the world's item names carry their counts, and its
/// pool the game's own amounts.
const RESOURCE_POOL: &str = "the resource pool";
/// Difficulty: no rule reads it, so it waits only to be played.
const DIFFICULTY: &str = "difficulty";

/// Dungeon Rewards' Bosses: the Python world would place them itself, as it
/// does the maps and compasses a pick pins.
const BOSS_REWARDS: &str = "boss rewards";

/// Ruto in Jabu-Jabu turns two options on, which the Python world does for a
/// choice's pick alone.
const TURNS_ON: &str = "options that turn others on";

/// Which checks the stones name, and how closely: the Python world picks
/// them from the multiworld.
const STONE_PICK: &str = "the stone hint settings";
/// Barren hints: the Python world would add the areas to `seed["hints"]`.
const BARREN_HINTS: &str = "barren hints";
/// Entrance hints: the Python world rolls the doors, so it would pick them.
const ENTRANCE_HINTS: &str = "entrance hints";

/// Whether the world offers `def`, alone or in a set. A toggle left out
/// but on in every Archipelago seed (its default, or pinned like Chests)
/// says so. The schema calls it, so it reads `def` alone.
pub fn archipelago(def: &SettingDef) -> Option<Archipelago> {
    let in_set = SETS.iter().any(|s| s.holds(def));
    if in_set || OPTIONS.contains(&def.id.as_str()) {
        return Some(Offered);
    }
    let family = crate::enemies::shuffle::family(&def.id).map(|_| Later(ENEMY_SHUFFLE));
    let left = family.or_else(|| Some(LEFT_OUT.iter().find(|(id, _)| *id == def.id)?.1))?;
    Some(match (left, on_in_ap(def)) {
        (Later(why), true) => OnUntil(why),
        (Never(why), true) => AlwaysOn(why),
        (left, _) => left,
    })
}

/// `def`'s default in the world: the schema's, which is vanilla, but a
/// comfort toggle on, as both favorites have it.
fn default_of(def: &SettingDef) -> serde_json::Value {
    if crate::settings::favorites::COMFORTS.contains(&def.id.as_str()) {
        return true.into();
    }
    def.kind.default_value()
}

/// Whether every Archipelago seed holds toggle `def` on: the world's base
/// pins it on, leaves it at a default of on, or is a randomizer, which
/// always has it.
fn on_in_ap(def: &SettingDef) -> bool {
    match seed::pinned().get(&def.id) {
        _ if def.always => true,
        Some(value) => value == &serde_json::Value::Bool(true),
        None => matches!(def.kind, Kind::Toggle { default: true }),
    }
}

/// Whether the world offers `option` of choice `id`, as the app marks it:
/// a held one waits for its stage.
pub fn archipelago_option(id: &str, option: &str) -> Archipelago {
    let held = HELD.iter().find(|h| (h.0, h.1) == (id, option));
    held.map_or(Offered, |h| Later(h.3))
}

/// Exposed options that change the checks or the pool together, beyond
/// what each changes alone, so the export builds each group's
/// combinations whole: NPC Gifts with Met Zelda (Zelda's Letter ✅ stays
/// put, no Weird Egg), with Gerudo Fortress (Freed has no check
/// for the membership card, and leaves Fortress Keys nothing to deal), with Cows and
/// Merchants (the gifts' bottles and Granny's fill the pouch's five, so
/// the cows' milk deals as rupees) and with King Zora Moved (either
/// makes Ruto's Letter ✅ a check). And Progressive Items with the
/// settings that start a line a level lower (a starter bag shuffled, the
/// Magic Meter pooled): which levels a line's name stands for depends on
/// all four. And Dungeon Entrances with Boss Entrances: either lets both
/// ages beat a boss. And Shuffle Masks with Mask Quest Done, whose masks
/// then leave the pool. And Dungeon Keys with Ganon's Boss Key: either
/// frees the castle's boss key chest.
pub const JOINT: &[&[&str]] = &[
    &[
        crate::settings::DUNGEON_ENTRANCES,
        crate::settings::BOSS_ENTRANCES,
    ],
    &[
        "npc-gifts",
        "met-zelda",
        "gerudo-fortress",
        "fortress-keys",
        "cows",
        "merchants",
        "king-zora-moved",
    ],
    &[
        "progressive-items",
        "shuffle-nut-bag",
        "shuffle-stick-bag",
        "shuffle-kokiri-wallet",
        "shuffle-lift",
        "shuffle-swim",
        "shuffle-magic-meter",
    ],
    &["shuffle-masks", crate::presets::MASK_QUEST_DONE],
    &[crate::settings::KEYS, crate::settings::GANONS_BOSS_KEY],
];

/// Choice options the world leaves out, each as setting id, option, a
/// sentence of the setting's description that offers it, and the stage it
/// waits for. Dungeon keys leave out Mixed only: one setting value can't
/// carry a roll per dungeon.
const HELD: &[(&str, &str, &str, &str)] = &[
    // The world's rules can't read a seed's draw yet.
    (
        "enemies",
        "shuffled",
        " Shuffled gives each enemy's spot a kind drawn from the seed, of its habitat: one on the ground or in the air, on a wall, or in water. Bosses, Gold Skulltulas, scrubs and other enemies that hold a check stay put. Where beating enemies opens something, logic asks for what beats the ones drawn there",
        ENEMY_SHUFFLE,
    ),
    // The world would have to place the nine before AP's fill.
    (
        crate::settings::DUNGEON_REWARDS,
        "bosses",
        " With Bosses the nine are shuffled among the eight bosses and Rauru.",
        BOSS_REWARDS,
    ),
    (
        crate::settings::BRIDGE,
        "custom",
        ". With Custom, the bridge waits on a goal of your own",
        CUSTOM_GOALS,
    ),
    (
        crate::settings::GANONS_BOSS_KEY,
        "custom",
        ". With Custom, the key waits on a goal of your own",
        CUSTOM_GOALS,
    ),
];

/// Picks the app hides that the world offers: no enemies for the bench's
/// rooms, as Quiet Enemies was.
const SHOWN: &[(&str, &str)] = &[("enemies", "none")];

/// Choice options the world offers but rolls itself, each as setting id,
/// option and the options it rolls among. The Python world picks one with
/// AP's random before anything reads the settings, and the seed file
/// carries the pick, so AP's fill and `ap open` deal the same. The export
/// builds no seed for a rolled option: no rule or row ever reads it.
pub const ROLLED: &[(&str, &str, &[&str])] = &[
    ("fortress-keys", "mixed", &["rings", "singles"]),
    // An adult roll opens the door and the forest, a child roll nothing,
    // as `settings::roll_age` does.
    ("starting-age", "random", &["child", "adult"]),
    // A goal's Random rolls among the set goals, as `GoalPreset::text` does.
    ("rainbow-bridge", "random", GOALS),
    (crate::settings::GANONS_BOSS_KEY, "random", GOALS),
];

/// What a pick forces in the world beyond what it forces in ours, as
/// `(id, option, toggles)`. A token goal turns Gold Skulltulas on: an
/// unshuffled check is no AP location, so its vanilla token never counts
/// there. Our seeds count them, and the app's pick forces nothing. An
/// adult start opens the forest, which the world's one Open Forest does
/// for both ages ([`FOLLOWS`]): ours leaves adult Mido to his own preset.
const AP_FORCES: &[(&str, &str, &[&str])] = &[
    (
        crate::settings::STARTING_AGE,
        "adult",
        &[crate::presets::OPEN_FOREST_ADULT],
    ),
    (
        "rainbow-bridge",
        "skulltula-hunt",
        &[crate::settings::SKULLTULAS],
    ),
    (
        crate::settings::GANONS_BOSS_KEY,
        "skulltula-hunt",
        &[crate::settings::SKULLTULAS],
    ),
];

/// What option `option` of choice `id` forces in the world: ours, then
/// [`AP_FORCES`].
pub(crate) fn ap_forces(id: &str, option: &str, ours: &[&'static str]) -> Vec<&'static str> {
    let more = AP_FORCES.iter().filter(|f| (f.0, f.1) == (id, option));
    ours.iter()
        .copied()
        .chain(more.flat_map(|f| f.2.iter().copied()))
        .collect()
}

/// `settings` with what [`AP_FORCES`] turns on for their picks, as the
/// world's `forced()` writes them in.
pub(crate) fn ap_forced(settings: &Settings) -> Settings {
    let mut out = settings.clone();
    for (id, option, toggles) in AP_FORCES {
        if settings.get(*id).and_then(|v| v.as_str()) == Some(option) {
            out.extend(toggles.iter().map(|t| ((*t).to_owned(), true.into())));
        }
    }
    out
}

/// The set goals a gate's Random rolls among.
const GOALS: &[&str] = &[
    "six-medallions",
    "stones-and-medallions",
    "every-boss",
    "skulltula-hunt",
];

/// Choice options the world rolls part by part, each part a word of its
/// own ([`crate::settings::part`]) that the seed file carries: `(id, option,
/// parts, among)`. Under `option` the world rolls each of the `parts` among
/// `among`; under any other it writes the first, which the export's base
/// holds too, so a rule over a part reads the same either way.
pub const SPLIT: &[(&str, &str, usize, &[&str])] = &[
    // Each dungeon's small keys come as one ring or one at a time.
    (
        "keys",
        "mixed",
        crate::keys::DUNGEONS.len(),
        &["singles", "rings"],
    ),
    // Each shop sells 1 to 8 checks.
    (
        "shop-slots",
        "random",
        crate::shops::SHOPS.len(),
        &["4", "1", "2", "3", "5", "6", "7", "8"],
    ),
];

/// The split `word` is a part of ([`SPLIT`]), as its choice and the
/// option that rolls it.
pub(crate) fn split_of(word: &str) -> Option<(&'static str, &'static str)> {
    let (id, n) = word.split_once('@')?;
    let (id, option, parts, _) = SPLIT.iter().find(|s| s.0 == id)?;
    let n: usize = n.parse().ok()?;
    (1..=*parts).contains(&n).then_some((*id, *option))
}

/// Choice options whose name AP keeps for itself, with the name each
/// takes: `random` in a YAML is AP's own pick among the others, which
/// never forces what ours does (the door and the forest, either age).
const RESERVED: &[(&str, &str)] = &[("random", "roll")];

/// Choice option `option`'s name in AP: a YAML's spelling, a Python name.
pub fn option_name(option: &str) -> String {
    let named = RESERVED
        .iter()
        .find(|r| r.0 == option)
        .map_or(option, |r| r.1);
    named.replace('-', "_")
}

/// The options `option` of choice `id` rolls among, if the world rolls it.
pub fn rolls(id: &str, option: &str) -> Option<&'static [&'static str]> {
    let rolled = ROLLED.iter().find(|r| (r.0, r.1) == (id, option));
    rolled.map(|r| r.2)
}

/// The first setting of `settings` still at an option the world rolls,
/// as `id=option`: a seed file carries the roll, never the option.
pub fn unrolled(settings: &Settings) -> Option<String> {
    let at = |id: &str, option: &str| settings.get(id).and_then(|v| v.as_str()) == Some(option);
    let rolled = ROLLED.iter().find(|r| at(r.0, r.1)).map(|r| (r.0, r.1));
    // A split's option stays, its parts carry the roll: every one of them.
    let split = SPLIT.iter().find(|(id, option, parts, _)| {
        at(id, option)
            && (1..=*parts).any(|n| !settings.contains_key(&crate::settings::part(id, n)))
    });
    let (id, option) = rolled.or(split.map(|s| (s.0, s.1)))?;
    Some(format!("{id}={option}"))
}

/// Whether the world offers `option` of choice `id`.
fn offers(id: &str, option: &str) -> bool {
    !HELD.iter().any(|h| (h.0, h.1) == (id, option))
}

/// The picks of choice `id` the world offers: its options and the hidden
/// ones [`SHOWN`] names, less the [`HELD`].
fn offered<'a>(id: &'a str, kind: &'a Kind) -> impl Iterator<Item = &'a Choice> {
    let (options, hidden) = match kind {
        Kind::Choice {
            options, hidden, ..
        } => (&options[..], &hidden[..]),
        _ => (&[][..], &[][..]),
    };
    let shown = hidden
        .iter()
        .filter(move |o| SHOWN.contains(&(id, o.id.as_str())));
    (options.iter().chain(shown)).filter(move |o| offers(id, &o.id))
}

/// Presets the world leaves out that follow a choice it offers, as
/// `(preset, choice, option)`: on when the choice is at the option, in a
/// seed's settings and in the export's rules, which name the option's word
/// for theirs.
pub const FOLLOWS: &[(&str, &str, &str)] = &[(
    crate::presets::OPEN_FOREST_ADULT,
    crate::settings::OPEN_FOREST,
    "open",
)];

/// Setting word `word` as the world reads it: a [`FOLLOWS`] preset on as
/// its choice's option. Its off has no one word there: any other option.
pub(crate) fn followed(word: &str) -> String {
    let on = |preset: &str| word == preset || word == value_word(preset, "on");
    match FOLLOWS.iter().find(|f| on(f.0)) {
        Some((_, id, option)) => value_word(id, option),
        None => word.to_owned(),
    }
}

/// `settings` with each [`FOLLOWS`] preset on or off as its choice says.
pub(crate) fn follow(settings: &mut Settings) {
    for (preset, id, option) in FOLLOWS {
        if let Some(on) = settings.get(*id).map(|v| v == option) {
            settings.insert((*preset).into(), on.into());
        }
    }
}

/// Setting `id`'s description, less what offers options the world leaves
/// out, with what each preset that follows it does.
fn described(id: &str, description: &str) -> String {
    let held = HELD.iter().filter(|h| h.0 == id);
    let mut out = held.fold(description.to_owned(), |d, h| d.replace(h.2, ""));
    for (preset, ..) in FOLLOWS.iter().filter(|f| f.1 == id) {
        let what = crate::presets::PRESETS.iter().find(|p| p.name == *preset);
        out.extend(what.map(|p| format!(". {}", p.what)));
    }
    out
}

/// Where the world's data lives in the repo. Cargo's run-time
/// `CARGO_MANIFEST_DIR` comes first: CI's test binary can be another job's
/// build, whose baked-in checkout is gone.
pub fn data_dir() -> PathBuf {
    let crate_dir = std::env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from);
    let crate_dir = crate_dir.unwrap_or_else(|| env!("CARGO_MANIFEST_DIR").into());
    crate_dir.join("../../ap/znx/data")
}

/// Export into `dir`, keeping the ids its `ids.json` already gave out.
pub fn write(romfs: &Romfs, dir: &Path) -> Result<()> {
    let files = export::export(romfs, &kept_ids(dir)?)?;
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    for (name, text) in files {
        std::fs::write(dir.join(name), text)?;
    }
    Ok(())
}

/// The ids `dir` already gave out, or for a folder without them the ones
/// the world ships, so a new folder never hands an old id to a new check.
fn kept_ids(dir: &Path) -> Result<String> {
    let path = dir.join("ids.json");
    match std::fs::read_to_string(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(ids::IDS.to_owned()),
        read => read.with_context(|| format!("reading {}", path.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::{HELD, ROLLED, data_dir, described, kept_ids, offers, rolls, unrolled};

    #[test]
    fn a_folder_without_ids_carries_on_from_the_world_s() {
        let dir = data_dir();
        let held = std::fs::read_to_string(dir.join("ids.json")).unwrap();
        assert_eq!(kept_ids(&dir).unwrap(), held);
        let fresh = dir.join("fake-no-such-folder");
        assert_eq!(kept_ids(&fresh).unwrap(), super::ids::IDS);
    }

    /// The adult's forest preset reads as Archipelago's Open Forest: its
    /// words in a rule, its word left open in the export, and what it does
    /// in the option's text.
    #[test]
    fn the_adult_forest_follows_open_forest() {
        use crate::presets::{OPEN_FOREST_ADULT, PRESETS};
        use crate::settings::{FOREST_OPEN, OPEN_FOREST};
        let on = format!("{OPEN_FOREST_ADULT}=on");
        for word in [OPEN_FOREST_ADULT, &on] {
            assert_eq!(super::followed(word), FOREST_OPEN);
        }
        assert_eq!(
            super::followed("open-forest-adultfake"),
            "open-forest-adultfake"
        );
        assert_eq!(super::followed("kakariko-gate"), "kakariko-gate");
        let open = super::seed::open();
        assert!(open.contains(OPEN_FOREST_ADULT) && open.contains(&on));
        let defs = crate::settings::schema();
        let forest = defs.iter().find(|d| d.id == OPEN_FOREST).unwrap();
        let adult = PRESETS.iter().find(|p| p.name == OPEN_FOREST_ADULT);
        let text = described(OPEN_FOREST, forest.description);
        assert!(text.ends_with(adult.unwrap().what), "{text}");
    }

    /// Each held sentence is still in its setting's text, so the world's
    /// copy never offers an option it leaves out.
    #[test]
    fn a_held_option_leaves_the_worlds_description() {
        let defs = crate::settings::schema();
        for (id, option, sentence, _) in HELD {
            let def = defs.iter().find(|d| d.id == *id).unwrap();
            assert!(def.description.contains(sentence), "{id}");
            assert!(
                !described(id, def.description).contains(sentence),
                "{id}={option}"
            );
        }
    }

    /// A rolled option is one of its setting's, offered, and rolls among
    /// offered options that aren't rolled themselves.
    #[test]
    fn a_rolled_option_rolls_among_options_the_world_deals() {
        let defs = crate::settings::schema();
        for (id, option, among) in ROLLED {
            let def = defs.iter().find(|d| d.id == *id).unwrap();
            let crate::settings::Kind::Choice { options, .. } = &def.kind else {
                panic!("{id} isn't a choice");
            };
            for o in std::iter::once(option).chain(*among) {
                assert!(options.iter().any(|x| x.id == *o), "{id} has no {o}");
                assert!(offers(id, o), "{id}={o} is held");
            }
            assert!(among.iter().all(|o| rolls(id, o).is_none()), "{id}");
        }
    }

    #[test]
    fn a_choice_option_takes_ap_s_spelling_and_never_its_random() {
        assert_eq!(super::option_name("by-wallet"), "by_wallet");
        assert_eq!(super::option_name("random"), "roll");
    }

    #[test]
    fn a_seed_file_still_at_a_rolled_option_is_named() {
        let at = |v: &str| crate::settings::Settings::from([("fortress-keys".into(), v.into())]);
        assert_eq!(
            unrolled(&at("mixed")).as_deref(),
            Some("fortress-keys=mixed")
        );
        assert_eq!(unrolled(&at("rings")), None);
        let age = |v: &str| crate::settings::Settings::from([("starting-age".into(), v.into())]);
        assert_eq!(
            unrolled(&age("random")).as_deref(),
            Some("starting-age=random")
        );
        assert_eq!(unrolled(&age("adult")), None);
        // A split option stays, so a file names it only missing a part.
        let mut keys = crate::settings::Settings::from([("keys".into(), "mixed".into())]);
        assert_eq!(unrolled(&keys).as_deref(), Some("keys=mixed"));
        for n in 1..=crate::keys::DUNGEONS.len() {
            keys.insert(crate::settings::part("keys", n), "rings".into());
        }
        assert_eq!(unrolled(&keys), None);
    }

    /// Every setting is offered or left out, never both, never neither.
    #[test]
    fn every_setting_is_offered_or_left_out_with_a_reason() {
        let defs = crate::settings::schema();
        let unsorted: Vec<_> = (defs.iter())
            .filter(|d| super::archipelago(d).is_none())
            .map(|d| &d.id)
            .collect();
        assert!(
            unsorted.is_empty(),
            "the AP world neither offers nor leaves out (ap::LEFT_OUT): {unsorted:?}"
        );
        for (id, why) in super::LEFT_OUT {
            assert!(!super::OPTIONS.contains(id), "{id} is offered and left out");
            assert!(!why.why().is_empty(), "{id} is left out without a reason");
            assert!(defs.iter().any(|d| d.id == *id), "{id} isn't a setting");
            let twice = super::LEFT_OUT.iter().filter(|(other, _)| other == id);
            assert_eq!(twice.count(), 1, "{id} is left out twice");
        }
    }

    #[test]
    fn a_toggle_left_out_but_on_in_every_seed_is_forced() {
        let defs = crate::settings::schema();
        use super::{AlwaysOn, Later, Never};
        let ap = |id: &str| defs.iter().find(|d| d.id == id).unwrap().archipelago;
        assert!(matches!(ap(crate::settings::CHESTS), AlwaysOn(_)));
        assert!(matches!(ap("start-inventory"), Never(_)));
        assert!(matches!(ap("enemy-odds"), Later(_)));
    }

    #[test]
    fn the_exported_world_carries_the_contract() {
        let world = std::fs::read_to_string(data_dir().join("world.json")).unwrap();
        let world: serde_json::Value = serde_json::from_str(&world).unwrap();
        assert_eq!(world["compat"], super::AP_COMPAT);
    }

    #[test]
    fn the_world_version_is_the_app_version() {
        let manifest = data_dir().join("../archipelago.json");
        let manifest: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(manifest).unwrap()).unwrap();
        assert_eq!(manifest["world_version"], env!("CARGO_PKG_VERSION"));
    }
}
