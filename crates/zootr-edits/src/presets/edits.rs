//! What the presets set: the edits, steps and fields the longer ones build.

use std::sync::LazyLock;

use anyhow::{Context, Result};
use oot_api::{DoorOfTime, GotoHyruleCastle, Placement};

use super::MIDO_LET_BY;
use crate::cutscenes::played_set;
use crate::entrances::{Entrances, Table};
use crate::gamedata::got_flag;
use crate::known::{ItemName, area, field, flag, flow, item};
use crate::settings::{OpenForest, Setting, Words};
use crate::steps;

/// Every flag in `names` set to `value`.
pub fn all(names: impl IntoIterator<Item = impl std::fmt::Display>, value: &str) -> Vec<String> {
    names.into_iter().map(|n| format!("{n}={value}")).collect()
}

/// Met Zelda's edits: Zelda met, with the Door of Time quest at its second
/// step. The lullaby comes from Impa's check, which the opening gives. Her quest at its end puts Talon and
/// Malon at the ranch, and the played flag of the scene where Link wakes
/// Talon sends away the Talon asleep at the castle.
pub fn met_zelda() -> Vec<String> {
    let mut edits = vec![
        steps::saving(GotoHyruleCastle::Complete),
        steps::saving(DoorOfTime::Step02),
    ];
    let played = [
        flag::HAVE_PLAYED_EVENT_DM_HRL_CASTLE_0020,
        // Impa's field escort is the field half of meeting Zelda, and the
        // game's clock won't let the day end until it has played.
        flag::HAVE_PLAYED_EVENT_DM_HRL_FIELD_0020,
        // A bed offers the Hall of Fallen Foes only once this has played.
        flag::HAVE_PLAYED_EVENT_HYRULE_CASTLE_GOTO_HYRULE_CASTLE_MEET_ZELDA,
    ];
    edits.extend(all(played, "true"));
    edits
}

/// Navi's guide flag when `early`, Link maybe never seeing the Deku Tree
/// that shows it: the D-pad HUD and calling Navi wait on it.
pub fn navi(early: bool) -> Vec<String> {
    early
        .then(crate::starting::navi_guide)
        .into_iter()
        .collect()
}

/// The world clock running from the start, as a randomizer's does
/// ([`crate::settings::randomized`]). Two gates, both read by hash rather
/// than named in the data. The field's first arrival starts the clock; the
/// game's own update (`main+0x3cdf70`) then holds the day at 15:00 until
/// Impa's field escort has played.
pub fn clock() -> Vec<String> {
    all(
        [
            flag::HYRULE_FIELD_ARRIVE_ENTRANCE,
            flag::HAVE_PLAYED_EVENT_DM_HRL_FIELD_0020,
        ],
        "true",
    )
}

/// The guide pop-ups a menu page opens the first time it fills, all off.
pub(super) fn page_guides() -> Vec<String> {
    let pages = [
        flag::UI_IS_NEED_OPEN_PLUS_MENU_EQUIP_ACTION_GUIDE,
        flag::UI_IS_NEED_OPEN_PLUS_MENU_HEAD_ACTION_GUIDE,
        flag::UI_IS_NEED_OPEN_PLUS_MENU_BOOT_ACTION_GUIDE,
        flag::UI_IS_NEED_OPEN_PLUS_MENU_ITEM_ACTION_GUIDE,
    ]
    .map(|p| p.to_string());
    all(
        pages
            .into_iter()
            .chain([flag::UI_IS_NEED_OPEN_SHORT_CUT_ACTION_GUIDE.to_string()]),
        "false",
    )
}

/// Every `flag::ACTION_GUIDE_IS_END` member: one bool per guide, which the game
/// sets once the guide has been shown.
static GUIDES: LazyLock<[&str; 53]> = LazyLock::new(|| {
    [
        field::ACTIVATION_AMIIBO,
        field::AGONY_STONE,
        field::ALARM_CUCCO,
        "Amiibo",
        "Backflip",
        "Bomb",
        "Bombchu",
        "Boomerang",
        field::BOOT_SHORTCUT,
        "Bottle",
        "Bow",
        field::DEKU_NUT,
        field::DEKU_STICK,
        field::DIN_FIRE,
        field::EQUIPMENT_MENU,
        field::EQUIPMENT_MENU_FOR_BOOT,
        field::EQUIPMENT_MENU_FOR_HEAD_ARMOR,
        field::FARORE_WIND,
        field::FIRE_ARROW,
        field::FISHING_ROD,
        field::GORON_GAUNTLET,
        "Hammer",
        field::HEAD_SHORTCUT,
        "Hookshot",
        field::HORIZONTAL_SLASH,
        field::ICE_ARROW,
        field::ITEM_MENU,
        field::ITEM_SHORTCUT,
        field::JUMP_SLASH,
        field::LIGHT_ARROW,
        field::LOCK_ON,
        field::LOCK_ON_SHIELD,
        field::LOCK_ON_SIDE_MOVE,
        "Longshot",
        field::MAGIC_BEAN,
        "Navi",
        field::NAYRU_LOVE,
        "Ocarina",
        field::OCARINA_SONG_ESTIMATE,
        field::ROLL_ATTACK,
        field::ROTARY_SLASH,
        "Save",
        field::SCRUB_BUSINESS_SEED,
        field::SIDE_JUMP,
        field::SINKING_LURE,
        field::SLING_SHOT,
        field::SYSTEM_MINUS,
        "Thrust",
        field::TIME_TRAIL,
        field::VERTICAL_SLASH,
        item::WEAPON_SHIELD_HYLIAN,
        item::WEAPON_SHIELD_MIRROR,
        field::ZELDA_LETTER,
    ]
});

/// Every guide shown, and the House of Skulltula's own mark that its Echo
/// Gem guide has been, which skips the camera move that leads into it. The
/// Kokiri on the shop roof stops Link for her targeting guide until her
/// event counts as played.
pub(super) fn no_tutorials() -> Vec<String> {
    let mut edits = page_guides();
    edits.extend(all(
        GUIDES.map(|g| format!("{}.{g}", flag::ACTION_GUIDE_IS_END)),
        "true",
    ));
    edits.extend(all(
        [flag::KAKARIKO_VILLAGE_GATHERING_TOKEN_GOLD_ACTION_GUIDE_AGONY_STONE_TRUE],
        "true",
    ));
    edits.push(played_set(
        flag::KOKIRI_FOREST_KOKIRI_011_STOP_IN_FRONT_OF_SHOP_00,
    ));
    edits
}

/// The drops whose first pickup stops Link with a get text ("You got a
/// recovery heart!"). Each one's `IsGet` only marks that text shown: the
/// `Item_` drops (a Deku nut, a bomb) are left out, as theirs is owning
/// the item.
pub(super) const PICKUPS: [&ItemName; 13] = [
    item::OBJ_HEART,
    item::OBJ_FAIRY,
    item::OBJ_RUPEE_GREEN,
    item::OBJ_RUPEE_BLUE,
    item::OBJ_RUPEE_RED,
    item::OBJ_RUPEE_PURPLE,
    item::OBJ_RUPEE_GOLD,
    item::OBJ_MAGIC_JAR_SMALL,
    item::OBJ_MAGIC_JAR_LARGE,
    item::OBJ_ARROW_BUNDLE_SMALL,
    item::OBJ_ARROW_BUNDLE_MEDIUM,
    item::OBJ_ARROW_BUNDLE_LARGE,
    item::OBJ_DEKU_SEED,
];

/// Whether `item` is a drop whose `IsGet` only marks its text shown.
pub fn is_pickup(item: &ItemName) -> bool {
    PICKUPS.contains(&item)
}

/// Every drop in [`PICKUPS`] counts as picked up before.
pub(super) fn no_pickup_texts() -> Vec<String> {
    all(PICKUPS.map(got_flag), "true")
}

/// Jabu-Jabu's mouth, the door into his belly in child Zora's Fountain.
pub(super) const JABU_MOUTH: Placement = Placement::ZFJabuDoor;

/// The mouth door's first arrival runs what the fish's map change boots:
/// the only event that moves the water stone quest to `Step09`, which
/// Ruto's schedules and the belly's rooms wait on.
pub(super) fn jabu_arrival() -> Vec<String> {
    crate::arrivals::first(
        JABU_MOUTH.hash(),
        flow::GET_STONE_OF_WATER_ARRIVE_JABU_JABU_BELLY,
    )
}

/// [`super::fields`] in the door table, before the door rewrite reads it: with
/// the Jabu-Jabu open preset, or his mouth led elsewhere by `entrances`,
/// [`jabu_arrival`] goes with the door that leads into his belly. A shuffled
/// door there boots it the first time, as the fish does in vanilla, and his
/// mouth keeps it when it leads home. With [`Setting::RutoInJabu`] the quest
/// is past it.
pub fn doors(presets: &Words, entrances: &Entrances, table: &mut Table) -> Result<()> {
    if presets.has(Setting::RutoInJabu) {
        return Ok(());
    }
    let (from, name) = (
        area::ZORA_FOUNTAIN,
        field::ZORA_FOUNTAIN_FROM_INSIDE_JABU_JABU_BELLY.get(),
    );
    let i = (table.door_named(from, name))
        .with_context(|| format!("no door {from}/{name} in the table"))?;
    let mouth = &table.exit(i).id;
    if !presets.has(Setting::JabuOpen) && entrances.target(mouth) == mouth {
        return Ok(());
    }
    table.first_arrival(i, flow::GET_STONE_OF_WATER_ARRIVE_JABU_JABU_BELLY.get());
    Ok(())
}

/// The debris the adult Kokiri Forest piles in front of the Deku Tree's
/// mouth, which the child map doesn't have. Their collision is baked into
/// the map's physics, so moving one leaves it behind. Kept from spawning,
/// the game drops it with them.
const DEKU_TREE_DEBRIS: [Placement; 8] = [
    // The invisible collision the adult tree stands on: the root top that
    // walls Link in when he leaves the tree.
    Placement::KFDekuTreeRootWall,
    Placement::KFDekuTreeMossyRock1,
    Placement::KFDekuTreeMossyRock2,
    Placement::KFDekuTreeFallenProp1,
    Placement::KFDekuTreeFallenProp2,
    Placement::KFDekuTreeFallenProp3,
    Placement::KFDekuTreeStump,
    // A ground piece that rested on the props, left floating without them.
    Placement::KFDekuTreeGroundPiece,
];

/// Each piece of [`DEKU_TREE_DEBRIS`] spawns only for child Link. Its map
/// is adult-only, so never.
pub(super) fn deku_tree_clear() -> Vec<String> {
    let child = flag::SEQUENCE_IS_CHILDHOOD;
    DEKU_TREE_DEBRIS
        .iter()
        .map(|p| format!("{}.Presence.{}={child}", p.hash(), field::FLAG_NAME))
        .collect()
}

/// Who `pick` stops blocking child Link.
pub fn forest(pick: OpenForest) -> Vec<String> {
    let exit = flag::KOKIRI_FOREST_NPC_KOKIRI_007_CHILD_BLOCKER_00;
    match pick {
        OpenForest::Closed => vec![],
        OpenForest::ExitOnly => all([exit], "false"),
        OpenForest::Open => all(
            [flag::KOKIRI_FOREST_NPC_KOKIRI_MIDO_CHILD_BLOCKER, exit],
            "false",
        ),
    }
}

/// Where Mido's own release leaves the meeting's quest: past it the forest
/// is laid out for Link let by, and the spot in front of the Great Deku
/// Tree starts the meeting. While Mido still blocks, the quest stays put.
pub fn forest_progress(pick: OpenForest) -> Vec<(String, String)> {
    match pick {
        OpenForest::Open => vec![steps::named(MIDO_LET_BY)],
        OpenForest::Closed | OpenForest::ExitOnly => vec![],
    }
}

#[cfg(test)]
mod tests {
    use ounce_formats::murmur3;

    use super::*;
    use crate::gamedata::GameData;
    use crate::known::Name;
    use crate::presets::{apply, expand, fields, for_save, progress};

    #[test]
    fn the_guide_list_is_every_member_of_the_shown_struct() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let members = gd.members(murmur3(flag::ACTION_GUIDE_IS_END)).unwrap();
        let mut ours: Vec<_> = GUIDES
            .iter()
            .map(|g| murmur3(format!("{}.{g}", flag::ACTION_GUIDE_IS_END)))
            .collect();
        let mut theirs: Vec<_> = members.iter().map(|&(_, bool)| bool).collect();
        assert!(theirs.iter().all(|&b| gd.kind(b) == Some("Bool")));
        ours.sort_unstable();
        theirs.sort_unstable();
        assert_eq!(ours, theirs);
    }

    #[test]
    fn the_no_tutorials_preset_marks_every_guide_shown_and_closes_the_page_guides() {
        needs_names!();
        let edits = expand(&[Setting::NoTutorials], &[]);
        let has = |e: &str| edits.contains(&e.to_owned());
        assert_eq!(
            edits
                .iter()
                .filter(|e| e.starts_with(&format!("{}.", flag::ACTION_GUIDE_IS_END)))
                .count(),
            GUIDES.len()
        );
        assert!(
            has(&format!(
                "{}.{}=true",
                flag::ACTION_GUIDE_IS_END,
                field::AGONY_STONE
            )) && has(&format!("{}.Navi=true", flag::ACTION_GUIDE_IS_END))
        );
        assert!(has(&format!(
            "{}=true",
            flag::KAKARIKO_VILLAGE_GATHERING_TOKEN_GOLD_ACTION_GUIDE_AGONY_STONE_TRUE
        )));
        assert!(has(&played_set(
            flag::KOKIRI_FOREST_KOKIRI_011_STOP_IN_FRONT_OF_SHOP_00
        )));
        assert!(has(&format!(
            "{}=false",
            flag::UI_IS_NEED_OPEN_PLUS_MENU_EQUIP_ACTION_GUIDE
        )));
        assert!(has(&format!(
            "{}=false",
            flag::UI_IS_NEED_OPEN_SHORT_CUT_ACTION_GUIDE
        )));
        assert!(!has(&format!(
            "{}=true",
            flag::UI_IS_FINISH_CHALLENGE_MENU_OPEN_EVENT
        )));
    }

    #[test]
    fn the_pickup_preset_marks_each_drop_got_and_no_item() {
        let edits = expand(&[Setting::NoPickupTexts], &[]);
        assert_eq!(edits.len(), PICKUPS.len());
        assert!(edits.contains(&format!("{}=true", got_flag(item::OBJ_HEART))));
        assert!(edits.iter().all(|e| !e.contains("Item_")));
    }

    #[test]
    fn met_zelda_sends_the_castle_talon_away() {
        needs_names!();
        let woken = format!("{}=true", flag::HAVE_PLAYED_EVENT_DM_HRL_CASTLE_0020);
        assert!(met_zelda().contains(&woken));
        // Impa's field escort: the game holds the day at 15:00 until it has
        // played, so a Met Zelda file that never crossed her would keep it.
        let escort = format!("{}=true", flag::HAVE_PLAYED_EVENT_DM_HRL_FIELD_0020);
        assert!(met_zelda().contains(&escort));
        let met = format!(
            "{}=true",
            flag::HAVE_PLAYED_EVENT_HYRULE_CASTLE_GOTO_HYRULE_CASTLE_MEET_ZELDA
        );
        assert!(met_zelda().contains(&met));
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let mut doc = crate::gamedata::document(&romfs).unwrap();
        apply(&gd, &mut doc.root, &met_zelda()).unwrap();
        let bad = format!("{}=maybe", flag::HAVE_PLAYED_EVENT_DM_HRL_CASTLE_0020);
        let err = format!("{:#}", apply(&gd, &mut doc.root, &[bad]).unwrap_err());
        assert!(
            err.starts_with("setting ") && err.contains(" to maybe"),
            "{err}"
        );
    }

    /// Closed edits nothing, and Exit Only leaves Mido and his quest alone.
    #[test]
    fn the_forest_opens_for_each_age_on_its_own() {
        needs_names!();
        let off = |f: &Name| format!("{f}=false");
        let exit = off(flag::KOKIRI_FOREST_NPC_KOKIRI_007_CHILD_BLOCKER_00);
        let mido = off(flag::KOKIRI_FOREST_NPC_KOKIRI_MIDO_CHILD_BLOCKER);
        assert!(forest(OpenForest::Closed).is_empty());
        assert_eq!(forest(OpenForest::ExitOnly), std::slice::from_ref(&exit));
        assert_eq!(forest(OpenForest::Open), [mido, exit]);
        for pick in [OpenForest::Closed, OpenForest::ExitOnly] {
            assert!(forest_progress(pick).is_empty(), "{pick:?}");
        }
        let meeting = forest_progress(OpenForest::Open);
        assert_eq!(meeting, [steps::named(MIDO_LET_BY)]);
        let adult = [Setting::OpenForestAdult];
        assert_eq!(
            expand(&adult, &[]),
            [off(flag::KOKIRI_FOREST_NPC_KOKIRI_MIDO_ADULT_BLOCKER)]
        );
        assert!(progress(&adult).is_empty());
        assert!(for_save(&adult.map(|p| p.word().into()), &[]).is_ok());
    }

    #[test]
    fn the_adult_deku_tree_gates_off_only_the_adult_forests_debris() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let fields = fields(&[Setting::AdultDekuTree]);
        let forest = crate::checks::banc_files(&romfs).unwrap();
        let forest = forest.into_iter().filter(|f| f.contains("/KokiriForest_"));
        let (mut adult, mut child) = (Vec::new(), Vec::new());
        for (rel, doc) in crate::checks::load_bancs(&romfs, forest.collect()) {
            let mut root = std::sync::Arc::unwrap_or_clone(doc.unwrap()).root;
            let changed = crate::checks::set_fields(&mut root, &fields).unwrap();
            match rel.contains("_Adult_") {
                true => adult.extend(changed),
                false => child.extend(changed),
            }
        }
        adult.sort();
        let mut debris = DEKU_TREE_DEBRIS.map(|p| p.hash());
        debris.sort();
        assert_eq!(adult, debris);
        assert!(child.is_empty(), "{child:?}");
    }
}
