//! The words that name a placement (tree, chest, door) and how `use` acts
//! on each. Data only, nothing here presses a button.

use std::collections::HashMap;
use std::sync::LazyLock;

use zootr_content::marks::marked;
use zootr_game::known::{ActorName, actor, field};
use zootr_logic::holders::{pickups, signs};

/// Name prefixes of what Link can see or touch. The rest (terrain, areas,
/// anchors, sound and effect locators) shows with `all`.
static SEEN: LazyLock<[&str; 17]> = LazyLock::new(|| {
    [
        "Animal",
        field::BELT_CONVEYOR,
        "Enemy",
        "FairySpirit",
        "FldObj",
        "Gimmick",
        "Item",
        "MiniGame",
        "MinusObj",
        "Npc",
        "Obj",
        "OcarinaPoint",
        "Scrub",
        "Shop",
        "Tree",
        actor::WALL_CRACK,
        "Weapon",
    ]
});

/// Whether Link can see or touch what `name` names.
pub fn seen(name: &str) -> bool {
    SEEN.iter().any(|p| {
        name.strip_prefix(p)
            .is_some_and(|rest| rest.starts_with('_'))
    })
}

/// How long a press holds its button, in milliseconds.
pub const PRESS: u64 = 150;

/// How `use` gets a thing to answer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    /// Stand `stand` m in front of it, face it and press A.
    Face { stand: f32 },
    /// Stand `stand` m in front of it, face it and hold each of `by` in
    /// turn (the sword, a roll), then step onto its spot: it breaks where
    /// it stands and drops what it held there.
    Break { stand: f32, by: Blow },
    /// Stand `stand` m off it, face it and hold each of `by` in turn: it
    /// stands on, and what it held falls beside Link.
    Shake { stand: f32, by: Blow },
    /// Stand `stand` m before it and walk through. A doesn't open it.
    Through { stand: f32 },
    /// Walk over it.
    Over,
}

/// The buttons that break a thing, each held for its milliseconds in
/// turn, the camera behind Link so `LUp` is straight ahead.
pub type Blow = &'static [(&'static str, u64)];

/// The sword: Y, as B in the remake does nothing with it.
pub const SWORD: Blow = &[("Y", PRESS)];

/// A running roll forward, the only thing that breaks a box ("breaks when
/// it takes the player's forward roll", its damage parameters say). A
/// standing roll only bonks off it, and A beside it climbs it. A step of
/// run-up is enough: from 3 m with a longer run, the roll ended short of
/// the box (Market guard house, Mac, 2026-11-15).
pub const ROLL: Blow = &[("LUp", 100), ("LUp+A", 400)];

/// A running roll into a trunk, both ages': the run-up is longer than a
/// box's, and Link bonks 1.5 m off its middle. Six of six from 2.6 to 2.9 m
/// off, and a miss as a child from 3 m (other machine, 2026-12-29).
pub const BONK: Blow = &[("LUp", 250), ("LUp+A", 150), ("LUp", 400)];

/// A to lift a rock over Link's head, held until the lift is over (an A
/// sooner is lost), then A to throw it: it breaks where it lands, a step
/// or two ahead.
pub const THROW: Blow = &[("A", 1500), ("A", PRESS)];

/// A pot or grass, struck with the sword where it stands.
const SLASH: Act = Act::Break {
    stand: 0.7,
    by: SWORD,
};

/// A kind of placement: the name segment that marks it, the word that
/// shows for it and how `use` acts, when it can be used.
#[derive(Debug, PartialEq)]
pub struct Kind {
    pub segment: &'static str,
    pub word: &'static str,
    pub act: Option<Act>,
}

const fn kind(segment: &'static str, word: &'static str, act: Option<Act>) -> Kind {
    Kind { segment, word, act }
}

/// The words logic tells kinds apart by, beside showing them.
const DOOR: &str = "door";
const CHEST: &str = "chest";
const LOCK: &str = "lock";
const POT: &str = "pot";
const ITEM: &str = "item";
const LADDER: &str = "ladder";
const CLIMB_WALL: &str = "climb wall";
const PEDESTAL: &str = "sword";

/// What Link reads: a sign by its name, and each of [`READ`].
const SIGN: Kind = kind("Sign", "sign", Some(Act::Face { stand: 1.2 }));

/// Medigoron, who fills his room: his arms stop Link 4 m off his middle,
/// where the game offers "Talk" (other machine, 2026-12-30).
const BIG_GORON: Kind = kind("Medigoron", "person", Some(Act::Face { stand: 4.0 }));

/// A silver rock, whose middle lies 1.4 m in from its side.
const HEAVY: Kind = kind(
    "LiftRock",
    "rock",
    Some(Act::Break {
        stand: 1.8,
        by: THROW,
    }),
);

/// A fern or a leafy plant, which no part of its name tells from the plants
/// a blade passes through.
const BUSH: Kind = kind("Plant", "bush", Some(SLASH));

/// The kinds told by a placement's whole name: the signs that are checks, as
/// most don't say "Sign" (a tablet, a guide post), and the bushes, each with
/// the marked copy it stands as, and the silver rocks and Medigoron, which
/// have none.
static WHOLE: LazyLock<HashMap<String, &'static Kind>> = LazyLock::new(|| {
    let bushes = pickups::BUSHES.actors.iter().map(|a| (*a, &BUSH));
    let marked = (signs::SIGNS.iter().map(|s| (*s, &SIGN)))
        .chain(bushes)
        .flat_map(|(name, kind)| {
            let names = std::iter::once(name.to_string()).chain(marked(name).ok());
            names.map(move |n| (n, kind))
        });
    let rocks = pickups::SILVER_ROCKS.actors.iter();
    let big = [
        actor::NPC_GORON_MEDIGORON_ADULT,
        actor::NPC_GORON_MEDIGORON_CHILD,
    ];
    marked
        .chain(rocks.map(|a| (a.to_string(), &HEAVY)))
        .chain(big.map(|a| (a.to_string(), &BIG_GORON)))
        .collect()
});

/// In the order they're tried: a scrub's actor is a scrub before it
/// is an enemy.
const KINDS: &[Kind] = &[
    kind("Door", DOOR, Some(Act::Through { stand: 1.0 })),
    // A chained door: A spends a key, from 0.6 m off the lock (Forest
    // Temple, Mac, 2026-11-16).
    kind("Lock", LOCK, Some(Act::Face { stand: 0.6 })),
    kind("TBox", CHEST, Some(Act::Face { stand: 0.8 })),
    kind("Pot", POT, Some(SLASH)),
    // Hyrule Field's shrubs are named for their drop table, not as grass.
    kind("Grass", "grass", Some(SLASH)),
    kind("DropFixed", "grass", Some(SLASH)),
    kind(
        "Box",
        "box",
        Some(Act::Break {
            stand: 1.4,
            by: ROLL,
        }),
    ),
    kind(
        "Rock",
        "rock",
        Some(Act::Break {
            stand: 0.8,
            by: THROW,
        }),
    ),
    // A heart piece or container lying out: A takes it.
    kind("Piece", ITEM, Some(Act::Face { stand: 0.5 })),
    kind("Scrub", "scrub", Some(Act::Face { stand: 1.2 })),
    SIGN,
    kind("Npc", "person", Some(Act::Face { stand: 1.2 })),
    kind("Enemy", "enemy", None),
    kind("Item", ITEM, Some(Act::Over)),
    // Ruto's bottle on the lake bed: a dive onto it takes it (Mac,
    // 2026-11-18).
    kind("Letter", ITEM, Some(Act::Over)),
    kind("Container", ITEM, Some(Act::Face { stand: 0.5 })),
    // What the seed builds to stand for an item it put somewhere: after
    // the doors and pots, whose tinted copies carry the prefix too.
    kind("Rando", ITEM, Some(Act::Over)),
    kind("RandoStep", ITEM, Some(Act::Over)),
    kind("RandoAp", ITEM, Some(Act::Over)),
    // A at its prompt draws the Master Sword, or puts it back.
    kind("MasterSword", PEDESTAL, Some(Act::Face { stand: 0.8 })),
    // A dungeon's sliding door. Before a tree, as the next: the Deku Tree
    // has both. No "door" to logic, which counts those.
    kind(
        "SwitchShutter",
        "shutter",
        Some(Act::Through { stand: 1.0 }),
    ),
    // Before a tree: the Deku Tree's ladder is a ladder.
    kind("Ladder", LADDER, None),
    // Link's treehouse ladder, his way down from his house.
    kind("LadderWood", LADDER, None),
    kind("Climbable", CLIMB_WALL, None),
    kind("ClimbWall", CLIMB_WALL, None),
    kind("ClimbPlayer", CLIMB_WALL, None),
    // Nothing shakes the Deku Tree.
    kind("DekuTree", "tree", None),
    kind(
        "Tree",
        "tree",
        Some(Act::Shake {
            stand: 2.6,
            by: BONK,
        }),
    ),
    kind("Cliff", "cliff", None),
    kind("Interior", "house", None),
    kind("House", "house", None),
];

/// What kind of thing a placement named `name` is: the first kind, in
/// [`KINDS`]' order, that any of its `_` separated parts ends the way of,
/// so `DekuTree` is a tree. One of [`WHOLE`] is its kind first.
pub fn kind_of(name: &str) -> Option<&'static Kind> {
    if let Some(kind) = WHOLE.get(name) {
        return Some(kind);
    }
    KINDS
        .iter()
        .find(|k| name.split('_').any(|part| part.ends_with(k.segment)))
}

/// Whether Link climbs a placement named `name`: a ladder, or a wall of
/// ivy or grating. Only one with a shape of its own climbs: hanging vines
/// and wind ivy have none, so they're scenery.
pub fn climbs(name: &str) -> bool {
    matches!(word(name), Some(LADDER | CLIMB_WALL))
}

/// What `use` adds when it refuses a ladder or a climbable wall.
pub const USE_SAYS: &str = "`climb` takes it";
/// What `go` adds when it finds no route to one.
const GO_SAYS: &str = "a climb: `climb` rides it";

/// `line`, the line of a `go` that found no route, ending with the pointer
/// to `climb` when `climb`: the target is a ladder or a climbable wall.
pub fn pointed(line: String, climb: bool) -> String {
    if climb {
        format!("{line}, {GO_SAYS}")
    } else {
        line
    }
}

/// Whether a placement named `name` is a door.
pub fn is_door(name: &str) -> bool {
    word(name) == Some(DOOR)
}

/// Whether a placement named `name` is a chest.
pub fn is_chest(name: &str) -> bool {
    word(name) == Some(CHEST)
}

/// Every red ice there is.
pub const RED_ICE: [&ActorName; 8] = [
    actor::OBJ_RED_ICE_A_01,
    actor::OBJ_RED_ICE_A_02,
    actor::OBJ_RED_ICE_A_03,
    actor::OBJ_RED_ICE_A_04,
    actor::OBJ_RED_ICE_A_06,
    actor::OBJ_RED_ICE_A_07,
    actor::OBJ_RED_ICE_A_08,
    actor::OBJ_RED_ICE_A_09,
];

/// Whether a placement named `name` is a chained door's lock.
pub fn is_lock(name: &str) -> bool {
    word(name) == Some(LOCK)
}

/// Whether a placement named `name` is the Master Sword in its pedestal.
pub fn is_pedestal(name: &str) -> bool {
    word(name) == Some(PEDESTAL)
}

/// Whether a placement named `name` is a chest or a pot.
pub fn is_chest_or_pot(name: &str) -> bool {
    matches!(word(name), Some(CHEST | POT))
}

/// Whether a placement named `name` is an item lying out.
pub fn is_item(name: &str) -> bool {
    word(name) == Some(ITEM)
}

/// What the game drops (a pot's rupee, a scrub's nuts), by the part after
/// `Obj_`. No [`KINDS`]: a placed one is told and walked to by its name.
const DROPS: &[&str] = &[
    "Rupee",
    "RupeeToken",
    "Heart",
    "MagicJar",
    "Arrow",
    "ArrowBundle",
    "DekuSeed",
    "DekuNut",
    "DekuStick",
    "Bomb",
    "Bombchu",
];

/// Whether Link picks up an actor named `name`: an item lying out, or what
/// the game drops.
pub fn is_pickup(name: &str) -> bool {
    let drop = (name.strip_prefix("Obj_")).and_then(|n| n.split('_').next());
    is_item(name) || drop.is_some_and(|d| DROPS.contains(&d))
}

/// Whether Link swims in a placement named `name`: a water plane. Effect
/// locators (`EftLoc_`) only play ripples, and cutscene copies (`Dm_`)
/// are never placed for play.
pub fn water(name: &str) -> bool {
    name.contains("WaterPlane") && !name.starts_with("EftLoc_") && !name.starts_with("Dm_")
}

/// Whether a placement named `name` marks a lava pool: Eldin's hard lava
/// plane. The floor under lava carries no lava material of its own.
pub fn lava(name: &str) -> bool {
    name.contains("HardLavaPlane")
}

/// The word for a placement's name.
pub fn word(name: &str) -> Option<&'static str> {
    kind_of(name).map(|k| k.word)
}

/// What to call a placement that Link can see or touch, or that is part of
/// the scenery (`Land_`): its word, else its own name when he can see it.
/// `None` for areas, anchors and locators, which have no business naming a
/// wall.
pub fn label(name: &str) -> Option<String> {
    let seen = seen(name);
    match word(name) {
        Some(w) if seen || name.starts_with("Land_") => Some(w.to_owned()),
        None if seen => Some(name.to_owned()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_content::marks::{MARKED, SHRUBS};
    use zootr_game::known::{actor, item};

    #[test]
    fn a_marked_copy_keeps_its_hosts_kind_for_the_player() {
        if zootr_game::game::dev_dump().is_none() {
            return;
        }
        let hosts = MARKED.iter().map(|(a, _)| *a).chain(SHRUBS);
        for host in hosts {
            let copy = marked(host).unwrap();
            assert_eq!(word(&copy), word(host), "{copy}");
            let act = |name: &str| kind_of(name).and_then(|k| k.act);
            assert_eq!(act(&copy), act(host), "{copy}");
        }
    }

    #[test]
    fn placements_are_named_by_their_kind() {
        needs_names!();
        let cases: [(&str, &str); 14] = [
            (actor::LAND_KOKIRI_CLIFF_E_05, "cliff"),
            ("Tree_FakeKokiri", "tree"),
            (actor::LAND_KOKIRI_DEKU_TREE_A_01, "tree"),
            (actor::OBJ_T_BOX_A_01, "chest"),
            (actor::OBJ_KOKIRI_DOOR_A_02, "door"),
            (field::NPC_MIDO, "person"),
            (actor::ENEMY_DEKUBABA_WITHERED, "enemy"),
            (actor::ENEMY_SCRUB_BUSINESS, "scrub"),
            (actor::LAND_KOKIRI_INTERIOR_A_01, "house"),
            (actor::LAND_KOKIRI_HOUSE_OUTSIDE_D_00, "house"),
            (
                actor::OBJ_INSIDE_THE_DEKU_TREE_FALLING_LADDER_A_01,
                "ladder",
            ),
            (actor::LAND_IVY_CLIMBABLE_A_01, "climb wall"),
            (actor::LAND_SPIRIT_TEMPLE_CLIMB_WALL_A_07, "climb wall"),
            (actor::FLD_OBJ_AIR_WALL_CLIMB_PLAYER, "climb wall"),
        ];
        for (name, word) in cases {
            assert_eq!(super::word(name), Some(word), "{name}");
        }
        assert_eq!(super::word("Obj_M"), None);
    }

    #[test]
    fn doors_chests_and_pots_are_told_by_their_word() {
        assert!(is_door("Obj_FakeDoor"));
        assert!(is_chest("Obj_FakeTBox") && !is_chest("Obj_FakePot"));
        assert!(is_chest_or_pot("Obj_FakeTBox") && is_chest_or_pot("Obj_FakePot"));
        assert!(!is_door("Obj_FakeTBox") && !is_chest_or_pot("Obj_FakeDoor"));
    }

    #[test]
    fn an_unknown_name_shows_raw_when_he_can_see_it() {
        needs_names!();
        assert_eq!(label("Obj_M").as_deref(), Some("Obj_M"));
        assert_eq!(label(actor::OBJ_T_BOX_A_01).as_deref(), Some("chest"));
        assert_eq!(
            label(actor::LAND_KOKIRI_CLIFF_E_05).as_deref(),
            Some("cliff")
        );
        assert_eq!(label(actor::LAND_KOKIRI_FIELD_PROP_A_01), None);
        // An area around a chest is no chest.
        assert_eq!(label(actor::DROP_KEEP_AWAY_AREA_T_BOX_A_01), None);
    }

    #[test]
    fn use_acts_by_kind() {
        needs_names!();
        let act = |name| kind_of(name).and_then(|k| k.act);
        assert_eq!(act(actor::OBJ_T_BOX_A_01), Some(Act::Face { stand: 0.8 }));
        assert_eq!(act(field::NPC_MIDO), Some(Act::Face { stand: 1.2 }));
        let big = act(actor::NPC_GORON_MEDIGORON_CHILD);
        assert_eq!(big, Some(Act::Face { stand: 4.0 }));
        let lock = Some(Act::Face { stand: 0.6 });
        assert_eq!(act(actor::OBJ_DOOR_CHAIN_LOCK_A_01), lock);
        let lift = |stand| Some(Act::Break { stand, by: THROW });
        assert_eq!(act(actor::OBJ_LIFT_ROCK_A_01), lift(0.8));
        assert_eq!(act(actor::OBJ_LIFT_ROCK_B_01), lift(1.8));
        assert_eq!(act(actor::OBJ_POT_A_01), Some(SLASH));
        assert_eq!(act(actor::OBJ_PLANT_GRASS_A_03), Some(SLASH));
        assert_eq!(
            act(actor::LAND_KOKIRI_PLANT_A_02_DROP_FIXED_03),
            Some(SLASH)
        );
        assert_eq!(act(actor::LAND_KOKIRI_ZENMAI_A_02), Some(SLASH));
        assert_eq!(act(actor::LAND_KOKIRI_PLANT_G_01), Some(SLASH));
        assert_eq!(act(actor::ENEMY_FLYING_POT_SPIRIT_TEMPLE), Some(SLASH));
        let roll = Act::Break {
            stand: 1.4,
            by: ROLL,
        };
        assert_eq!(act(actor::OBJ_BROKEN_BOX_A_01), Some(roll));
        let throw = Act::Break {
            stand: 0.8,
            by: THROW,
        };
        assert_eq!(act(actor::OBJ_LIFT_ROCK_A_01), Some(throw));
        assert_eq!(
            act(actor::ENEMY_SCRUB_DEKU_LEAF),
            Some(Act::Face { stand: 1.2 })
        );
        assert_eq!(
            act(actor::OBJ_KOKIRI_DOOR_A_02),
            Some(Act::Through { stand: 1.0 })
        );
        assert_eq!(
            act("Obj_FakeTemple_MasterSword_A"),
            Some(Act::Face { stand: 0.8 })
        );
        assert_eq!(act("Obj_FakeTemple_MasterSwordBase_A"), None);
        for shutter in [
            "Obj_FakeCave_SwitchShutter_A",
            "Obj_FakeTree_SwitchShutter_A",
        ] {
            assert_eq!(act(shutter), Some(Act::Through { stand: 1.0 }), "{shutter}");
            assert!(!is_door(shutter), "{shutter}: logic counts doors");
        }
        assert_eq!(act("Item_G"), Some(Act::Over));
        assert_eq!(act(item::OBJ_BOTTLE_LETTER), Some(Act::Over));
        let bonk = Act::Shake {
            stand: 2.6,
            by: BONK,
        };
        assert_eq!(act(actor::OBJ_TREE_A_01), Some(bonk));
        assert_eq!(act(actor::LAND_KOKIRI_DEKU_TREE_A_01), None);
    }

    #[test]
    fn a_drop_is_picked_up_and_what_shares_its_word_isnt() {
        for name in [
            "Obj_Rando_073",
            "Obj_RandoStep_163_0",
            "Obj_FakeHeartPiece",
            "Item_FakeRupee",
            "Obj_Rupee_Fake",
            "Obj_Heart_Fake",
            "Obj_Arrow_Fake",
            "Obj_Bomb_Fake",
        ] {
            assert!(is_pickup(name), "{name}");
        }
        for name in [
            "Obj_Rando_FakeDoor_Lock",
            "Obj_FakeTBox",
            "Npc_FakeKid",
            "Obj_BombFlower_Fake",
        ] {
            assert!(!is_pickup(name), "{name}");
        }
    }
}
