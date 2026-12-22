//! What the presets set: the edits, steps and fields the longer ones build.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use anyhow::{Context, Result};
use oot_api::{DoorOfTime, GotoHyruleCastle, Placement};

use super::MIDO_LET_BY;
use crate::cutscenes::played_set;
use crate::gamedata::got_flag;
use crate::known::{Name, actor, field, flag, flow};
use crate::settings::{OpenForest, Setting};
use crate::steps;

/// Every flag in `names` set to `value`.
pub(crate) fn all(
    names: impl IntoIterator<Item = impl std::fmt::Display>,
    value: &str,
) -> Vec<String> {
    names.into_iter().map(|n| format!("{n}={value}")).collect()
}

/// Met Zelda's edits: Zelda met, with the Door of Time quest at its second
/// step. The lullaby comes from Impa's check, which the opening gives. Her quest at its end puts Talon and
/// Malon at the ranch, and the played flag of the scene where Link wakes
/// Talon sends away the Talon asleep at the castle.
pub(crate) fn met_zelda() -> Vec<String> {
    vec![
        steps::saving(GotoHyruleCastle::Complete),
        steps::saving(DoorOfTime::Step02),
        format!("{}=true", flag::HAVE_PLAYED_EVENT_DM_HRL_CASTLE_0020),
        // Impa's field escort is the field half of meeting Zelda, and the
        // game's clock won't let the day end until it has played.
        format!("{}=true", flag::HAVE_PLAYED_EVENT_DM_HRL_FIELD_0020),
        // A bed offers the Hall of Fallen Foes only once this has played.
        format!("{}=true", flag::HAVE_PLAYED_EVENT_HYRULE_CASTLE_MEET_ZELDA),
    ]
}

/// Navi's guide flag when `early`, Link maybe never seeing the Deku Tree
/// that shows it: the D-pad HUD and calling Navi wait on it.
pub(crate) fn navi(early: bool) -> Vec<String> {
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
pub(crate) fn clock() -> Vec<String> {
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
        field::UI_IS_NEED_OPEN_PLUS_MENU_EQUIP_ACTION_GUIDE,
        field::UI_IS_NEED_OPEN_PLUS_MENU_HEAD_ACTION_GUIDE,
        field::UI_IS_NEED_OPEN_PLUS_MENU_BOOT_ACTION_GUIDE,
        field::UI_IS_NEED_OPEN_PLUS_MENU_ITEM_ACTION_GUIDE,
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
        flag::AGONY_STONE,
        flag::ALARM_CUCCO,
        "Amiibo",
        "Backflip",
        "Bomb",
        "Bombchu",
        "Boomerang",
        field::BOOT_SHORTCUT,
        "Bottle",
        "Bow",
        flag::DEKU_NUT,
        flag::DEKU_STICK,
        flag::DIN_FIRE,
        field::EQUIPMENT_MENU,
        field::EQUIPMENT_MENU_FOR_BOOT,
        field::EQUIPMENT_MENU_FOR_HEAD_ARMOR,
        flag::FARORE_WIND,
        flag::FIRE_ARROW,
        flag::FISHING_ROD,
        field::GORON_GAUNTLET,
        "Hammer",
        field::HEAD_SHORTCUT,
        "Hookshot",
        field::HORIZONTAL_SLASH,
        flag::ICE_ARROW,
        field::ITEM_MENU,
        field::ITEM_SHORTCUT,
        field::JUMP_SLASH,
        field::LIGHT_ARROW,
        field::LOCK_ON,
        field::LOCK_ON_SHIELD,
        field::LOCK_ON_SIDE_MOVE,
        "Longshot",
        flag::MAGIC_BEAN,
        "Navi",
        flag::NAYRU_LOVE,
        "Ocarina",
        field::OCARINA_SONG_ESTIMATE,
        flag::ROLL_ATTACK,
        field::ROTARY_SLASH,
        "Save",
        flag::SCRUB_BUSINESS_SEED,
        field::SIDE_JUMP,
        flag::SINKING_LURE,
        flag::SLING_SHOT,
        field::SYSTEM_MINUS,
        "Thrust",
        field::TIME_TRAIL,
        field::VERTICAL_SLASH,
        actor::WEAPON_SHIELD_HYLIAN,
        actor::WEAPON_SHIELD_MIRROR,
        flag::ZELDA_LETTER,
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
    edits.push(format!(
        "{}=true",
        field::KAKARIKO_VILLAGE_GATHERING_TOKEN_GOLD_ACTION_GUIDE_AGONY_STONE_TRUE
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
pub(super) const PICKUPS: [&Name; 13] = [
    actor::OBJ_HEART,
    actor::OBJ_FAIRY,
    actor::OBJ_RUPEE_GREEN,
    actor::OBJ_RUPEE_BLUE,
    actor::OBJ_RUPEE_RED,
    actor::OBJ_RUPEE_PURPLE,
    actor::OBJ_RUPEE_GOLD,
    actor::OBJ_MAGIC_JAR_SMALL,
    actor::OBJ_MAGIC_JAR_LARGE,
    actor::OBJ_ARROW_BUNDLE_SMALL,
    actor::OBJ_ARROW_BUNDLE_MEDIUM,
    actor::OBJ_ARROW_BUNDLE_LARGE,
    actor::OBJ_DEKU_SEED,
];

/// Whether `item` is a drop whose `IsGet` only marks its text shown.
pub(crate) fn is_pickup(item: &str) -> bool {
    PICKUPS.iter().any(|p| p.get() == item)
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

/// [`fields`] in the door table, before the door rewrite reads it: with
/// the Jabu-Jabu open preset, [`jabu_arrival`] goes with the door that
/// leads into his belly, so a shuffled door there boots it the first time
/// and his mouth keeps it when it leads home. With [`Setting::RutoInJabu`] the
/// quest is past it.
pub fn doors(presets: &BTreeSet<String>, table: &mut crate::entrances::Table) -> Result<()> {
    let on = |id: Setting| presets.contains(id.word());
    if !on(Setting::JabuOpen) || on(Setting::RutoInJabu) {
        return Ok(());
    }
    let (from, name) = (
        flag::ZORA_FOUNTAIN.get(),
        field::ZORA_FOUNTAIN_FROM_INSIDE_JABU_JABU_BELLY.get(),
    );
    let i = (table.door_named(from, name))
        .with_context(|| format!("no door {from}/{name} in the table"))?;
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
pub(crate) fn forest(pick: OpenForest) -> Vec<String> {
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
pub(crate) fn forest_progress(pick: OpenForest) -> Vec<(String, String)> {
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
    use crate::presets::{PRESETS, apply, expand, fields, for_save, progress};
    use crate::settings::place;

    #[test]
    fn the_guide_list_is_every_member_of_the_shown_struct() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let members = gd
            .members(murmur3(flag::ACTION_GUIDE_IS_END.as_bytes()))
            .unwrap();
        let mut ours: Vec<_> = GUIDES
            .iter()
            .map(|g| murmur3(format!("{}.{g}", flag::ACTION_GUIDE_IS_END).as_bytes()))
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
                flag::AGONY_STONE
            )) && has(&format!("{}.Navi=true", flag::ACTION_GUIDE_IS_END))
        );
        assert!(has(&format!(
            "{}=true",
            field::KAKARIKO_VILLAGE_GATHERING_TOKEN_GOLD_ACTION_GUIDE_AGONY_STONE_TRUE
        )));
        assert!(has(&played_set(
            flag::KOKIRI_FOREST_KOKIRI_011_STOP_IN_FRONT_OF_SHOP_00
        )));
        assert!(has(&format!(
            "{}=false",
            field::UI_IS_NEED_OPEN_PLUS_MENU_EQUIP_ACTION_GUIDE
        )));
        assert!(has(&format!(
            "{}=false",
            flag::UI_IS_NEED_OPEN_SHORT_CUT_ACTION_GUIDE
        )));
        assert!(!has(&format!(
            "{}=true",
            field::UI_IS_FINISH_CHALLENGE_MENU_OPEN_EVENT
        )));
    }

    #[test]
    fn the_pickup_preset_marks_each_drop_got_and_no_item() {
        let edits = expand(&[Setting::NoPickupTexts], &[]);
        assert_eq!(edits.len(), PICKUPS.len());
        assert!(edits.contains(&format!("{}=true", got_flag(actor::OBJ_HEART))));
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
        let met = format!("{}=true", flag::HAVE_PLAYED_EVENT_HYRULE_CASTLE_MEET_ZELDA);
        assert!(met_zelda().contains(&met));
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let mut doc =
            ounce_formats::BymlDoc::parse(&romfs.read(crate::gamedata::PATH).unwrap()).unwrap();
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
        let place = |n: Setting| PRESETS.iter().find(|p| p.name == n).unwrap().place;
        assert_eq!(place(Setting::OpenForestAdult), place::AREA_ACCESS);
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
        assert!(
            PRESETS
                .iter()
                .any(|p| p.name == Setting::AdultDekuTree && p.place == place::AREA_ACCESS)
        );
    }
}
