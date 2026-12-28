//! What a check lying in water shimmers with, so it's seen from above: the
//! Piece of Heart's sparkle, small and faint enough that the item shows
//! through it. An item that shows nothing of its own takes it in the Piece
//! of Heart's color, and a rupee in its own. A rupee's effects tell the two
//! apart by the placement property the game lights Zora's River's with,
//! whose own glint hardly shows from the surface.

use std::collections::{BTreeSet, HashSet};

use anyhow::{Context, Error, Result, ensure};
use oot_api::Check;
use ounce_formats::xlink::{self, Tint};
use ounce_formats::{BymlDoc, Fields};
use ounce_romfs::{ActorPack, ModBuilder};

use super::moves::Moved;
use super::{kind_of, placed};
use crate::actors::{Tables, row};
use crate::checks::{GYAML, ItemCheck};
use crate::known::{EFFECTS, ItemName, field, item};
use crate::paths::{EFFECT_FILES, EFFECT_INDEX};
use crate::standins::Glint;

/// Every pickup lying in the open that some water covers, at any level the
/// water is set to and in either age. The derive checks it against the
/// surfaces the game draws.
pub const IN_WATER: [Check; 80] = [
    Check::DekuTreeB2BasementRecoveryHeart1,
    Check::DekuTreeB2BasementRecoveryHeart2,
    Check::DekuTreeB2BasementRecoveryHeart3,
    Check::HFNearZoraRiverBlueRupee,
    Check::HFNearZoraRiverGreenRupee1,
    Check::HFNearZoraRiverGreenRupee2,
    Check::HFNearZoraRiverGreenRupee3,
    Check::HFNearZoraRiverGreenRupee4,
    Check::HFNearZoraRiverGreenRupee5,
    Check::HFNearZoraRiverGreenRupee6,
    Check::HFNearZoraRiverGreenRupee7,
    Check::HFNearZoraRiverGreenRupee8,
    Check::HFNearZoraRiverGrottoBlueRupee1,
    Check::HFNearZoraRiverGrottoBlueRupee2,
    Check::HFNearZoraRiverGrottoBlueRupee3,
    Check::HFNearZoraRiverGrottoBlueRupee4,
    Check::HFNearZoraRiverGrottoGreenRupee1,
    Check::HFNearZoraRiverGrottoGreenRupee2,
    Check::HFNearZoraRiverGrottoGreenRupee3,
    Check::KFBeanPlatformGreenRupee1,
    Check::KFBeanPlatformGreenRupee2,
    Check::KFBeanPlatformGreenRupee3,
    Check::KFBeanPlatformGreenRupee4,
    Check::KFBeanPlatformGreenRupee5,
    Check::KFBeanPlatformGreenRupee6,
    Check::KFBeanPlatformGreenRupee7,
    Check::KFBeanPlatformGreenRupee8,
    Check::KFBeanPlatformPurpleRupee,
    Check::KFStreamBlueRupee1,
    Check::KFStreamBlueRupee3,
    Check::LHLabDiveBlueRupee,
    Check::LHLabDiveRedRupee,
    Check::LHUnderwaterDekuNut,
    Check::LHUnderwaterDekuSeeds,
    Check::LHUnderwaterDekuStick,
    Check::LHUnderwaterGreenRupee1,
    Check::LHUnderwaterGreenRupee2,
    Check::LHUnderwaterItem,
    Check::LHWaterTempleEntranceBlueRupee,
    Check::LHWaterTempleEntranceGreenRupee1,
    Check::LHWaterTempleEntranceGreenRupee2,
    Check::LHWaterTempleEntranceGreenRupee3,
    Check::LHWaterTempleEntranceGreenRupee4,
    Check::ZFBottomFreestandingPoH,
    Check::ZFBottomGreenRupee1,
    Check::ZFBottomGreenRupee2,
    Check::ZFBottomGreenRupee3,
    Check::ZFBottomGreenRupee4,
    Check::ZFBottomGreenRupee5,
    Check::ZFBottomGreenRupee6,
    Check::ZFBottomGreenRupee7,
    Check::ZFBottomGreenRupee8,
    Check::ZFBottomGreenRupee9,
    Check::ZFBottomGreenRupee10,
    Check::ZFBottomGreenRupee11,
    Check::ZFBottomGreenRupee12,
    Check::ZFBottomGreenRupee13,
    Check::ZFBottomGreenRupee14,
    Check::ZFBottomGreenRupee15,
    Check::ZFBottomGreenRupee16,
    Check::ZRBelowRaisedGrottosBlueRupee1,
    Check::ZRBelowRaisedGrottosBlueRupee2,
    Check::ZRBelowRaisedGrottosBlueRupee3,
    Check::ZRBelowRaisedGrottosGreenRupee1,
    Check::ZRBelowRaisedGrottosGreenRupee2,
    Check::ZRBelowRaisedGrottosGreenRupee3,
    Check::ZRBelowRaisedGrottosGreenRupee4,
    Check::ZRBelowRaisedGrottosGreenRupee5,
    Check::ZRMiddleWaterfallGreenRupee1,
    Check::ZRMiddleWaterfallGreenRupee2,
    Check::ZRPillarGreenRupee1,
    Check::ZRPillarGreenRupee2,
    Check::ZRPillarGreenRupee3,
    Check::ZRUnderLowerBridgeGreenRupee1,
    Check::ZRUnderLowerBridgeGreenRupee2,
    Check::ZRUnderUpperBridgeGreenRupee1,
    Check::ZRUnderUpperBridgeGreenRupee2,
    Check::ZRUnderUpperBridgeGreenRupee3,
    Check::ZRUnderUpperBridgeGreenRupee4,
    Check::ZRUnderUpperBridgeGreenRupee5,
];

/// The pickups whose own effects show nothing as they lie. In water a
/// stand-in lies there instead, since a pickup of the game's keeps its own.
const DULL: [&ItemName; 19] = [
    item::OBJ_ARMOR_GORON,
    item::OBJ_ARMOR_ZORA,
    item::OBJ_ARROW_BUNDLE_LARGE,
    item::OBJ_ARROW_BUNDLE_MEDIUM,
    item::OBJ_ARROW_BUNDLE_SMALL,
    item::OBJ_BOMB,
    item::OBJ_BOMBCHU,
    item::OBJ_DEKU_NUT,
    item::OBJ_DEKU_SEED,
    item::OBJ_DEKU_STICK,
    item::OBJ_DUNGEON_SMALL_KEY,
    item::OBJ_DUNGEON_SMALL_KEY_GERUDO_FORTRESS_01,
    item::OBJ_DUNGEON_SMALL_KEY_GERUDO_FORTRESS_02,
    item::OBJ_DUNGEON_SMALL_KEY_GERUDO_FORTRESS_03,
    item::OBJ_DUNGEON_SMALL_KEY_GERUDO_FORTRESS_04,
    item::OBJ_MINI_GAME_SMALL_KEY,
    item::OBJ_SCRUB_BUSINESS_SEED,
    item::OBJ_SHIELD_DEKU,
    item::OBJ_SHIELD_HYLIAN,
];

/// Whose sparkle an item with none of its own takes.
const SPARKLE: &ItemName = item::OBJ_HEART_PIECE;
/// The effect user that has it in water, so a Piece of Heart keeps its own.
const SOFT: &str = "Rando_Water_Sparkle";
/// How opaque and how big the sparkle is in water, against a Piece of
/// Heart's. As bright and big as that, it hid the item.
const ALPHA: f32 = 0.4;
const SCALE: f32 = 0.5;

/// The rupees whose effects read the river's property.
const RIVER: [&ItemName; 2] = [item::OBJ_RUPEE_GREEN, item::OBJ_RUPEE_BLUE];
/// Each rupee and its sparkle's color, over the Piece of Heart's teal.
const COLORS: [(&ItemName, [f32; 3]); 5] = [
    (item::OBJ_RUPEE_GREEN, [0.5, 1.5, 0.2]),
    (item::OBJ_RUPEE_BLUE, [0.4, 0.5, 3.0]),
    (item::OBJ_RUPEE_RED, [6.0, 0.1, 0.1]),
    (item::OBJ_RUPEE_PURPLE, [4.0, 0.1, 3.0]),
    (item::OBJ_RUPEE_GOLD, [5.0, 1.0, 0.05]),
];

/// What the game names an effect that shows nothing.
// Not a word of the dump's name tables.
const BLANK: &str = "@Blank";

/// Whether the check placed as `of` lies in water.
pub(super) fn covers(of: u64) -> bool {
    IN_WATER.iter().any(|c| c.hash() == of)
}

/// Whether the pickup `name` shows nothing as it lies.
pub(super) fn dull(name: &str) -> bool {
    DULL.iter().any(|d| **d == *name)
}

/// The effect user in `actor`'s row, if it has one.
fn user(tables: &Tables, actor: &str) -> Result<Option<String>> {
    let row = row(&tables.actor, actor)?;
    Ok(row.text(field::E_LINK_USER_NAME).map(Into::into))
}

/// Whether `actor`'s effects show something as it lies, in the effect file
/// `effects`.
pub(super) fn shines(effects: &[u8], tables: &Tables, actor: &str) -> Result<bool> {
    let Some(user) = user(tables, actor)? else {
        return Ok(false);
    };
    xlink::plays(effects, &user, field::WAIT, BLANK).with_context(|| format!("{actor}'s effects"))
}

/// The sparkle for a stand-in whose item shows nothing as it lies.
pub(super) fn glint(load: impl FnOnce(&str) -> Result<ActorPack>) -> Result<Glint> {
    Ok(Glint {
        user: SOFT,
        like: load(SPARKLE)?,
    })
}

/// The placement fields that light up the rupees lying in water, moved
/// there or in `checks` and left as they were. With any there, or a
/// stand-in that takes the [`glint`], writes the sparkle, and has whatever
/// plays it load the particles it's made of.
pub(super) fn light(
    builder: &mut ModBuilder,
    tables: &Tables,
    checks: &[ItemCheck],
    moved: &[Moved],
) -> Result<Vec<String>> {
    let dealt: HashSet<u64> = moved.iter().map(|m| m.of).collect();
    let kept = (checks.iter())
        .filter(|c| covers(c.hash) && !dealt.contains(&c.hash))
        .filter(|c| kind_of(c).is_some_and(|k| k.field == GYAML))
        .map(|c| (c.hash, c.hash, placed(c)));
    let lying = (moved.iter())
        .filter(|m| m.in_water())
        .map(|m| (m.of, m.hash, m.shown()));
    let mut lit = BTreeSet::new();
    for (of, hash, actor) in kept.chain(lying) {
        let user = user(tables, actor).with_context(|| format!("in water at {of}"))?;
        if (COLORS.iter()).any(|(rupee, _)| user.as_deref() == Some(rupee.get())) {
            lit.insert(hash);
        }
    }
    let soft = |m: &Moved| -> Result<bool> {
        Ok(m.built() && user(tables, &m.actor)?.as_deref() == Some(SOFT))
    };
    let soft = (moved.iter()).try_fold(false, |any, m| Ok::<_, Error>(any || soft(m)?))?;
    if soft || !lit.is_empty() {
        let file = sparkle(&builder.read(EFFECTS)?).context("the water's sparkle")?;
        builder.write(EFFECTS, &file)?;
        let index = builder.read(EFFECT_INDEX)?;
        let (index, had, has) = load(&index).context("the sparkle's particles")?;
        // By rows: each costs the game more than its bytes.
        builder.scale(EFFECT_INDEX, had, has)?;
        builder.write(EFFECT_INDEX, &index)?;
    }
    let on = |hash| format!("{hash}.{}.{}=true", field::DYNAMIC, field::IS_IN_ZORA_RIVER);
    Ok(lit.into_iter().map(on).collect())
}

/// The effect file `file` with a sparkle for water, the Piece of Heart's
/// made small and faint: [`SOFT`]'s, and each rupee's in the river, in its
/// own color.
fn sparkle(file: &[u8]) -> Result<Vec<u8>> {
    let green = item::OBJ_RUPEE_GREEN;
    let (river, case) = (field::IS_IN_ZORA_RIVER, field::WAIT_01);
    let mut file = file.to_vec();
    for (rupee, _) in COLORS.iter().filter(|(rupee, _)| !RIVER.contains(rupee)) {
        file = xlink::add_local(&file, green, river, rupee)?;
        file = xlink::add_case(&file, green, case, case, rupee)?;
    }
    let tints = COLORS.map(|(rupee, rgb)| Tint {
        user: rupee,
        call: field::WAIT_01_00,
        rgb,
        alpha: Some(ALPHA),
        scale: Some(SCALE),
    });
    let file = xlink::recast_calls(&file, SPARKLE, field::WAIT, &tints)?;
    let file = xlink::copy_user(&file, SPARKLE, SOFT)?;
    let own = Tint {
        user: SOFT,
        call: field::WAIT,
        rgb: [1.0; 3],
        alpha: Some(ALPHA),
        scale: Some(SCALE),
    };
    xlink::tint_calls(&file, &[own])
}

/// The particle index `index` with [`SOFT`] and each rupee loading the Piece
/// of Heart's file, and how many rows it had and has. The game lists none
/// for a rupee.
fn load(index: &[u8]) -> Result<(Vec<u8>, usize, usize)> {
    let mut doc = BymlDoc::parse(index)?;
    let files = (doc.root.as_mut_map()?)
        .get_mut(EFFECT_FILES)
        .context("no files by user")?
        .as_mut_map()?;
    let had = files.len();
    let file = files.get(SPARKLE.get()).context("no sparkle")?.clone();
    for user in COLORS.iter().map(|(rupee, _)| rupee.get()).chain([SOFT]) {
        let old = files.insert(user.into(), file.clone());
        ensure!(old.is_none(), "{user} has a file of its own");
    }
    let has = files.len();
    Ok((doc.to_binary(), had, has))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::actors::{path_of, resolved};
    use crate::checks::Dropped;
    use crate::english::ITEMS;
    use crate::game::{dev_dump, read_built};
    use crate::holders::links::Links;
    use crate::made::Items;
    use crate::pickups::{LOOSE, NEW, pickup_for, write};
    use crate::settings::NewGame;

    /// [`DULL`] shows nothing, and every other item a seed names or finds
    /// shows something where it lies as its own pickup.
    #[test]
    fn the_dull_pickups_are_the_ones_that_show_nothing() {
        let Some(romfs) = dev_dump() else { return };
        let effects = romfs.read(EFFECTS).unwrap();
        let tables = Tables::load(&romfs).unwrap();
        let checks = crate::pickups::every(&romfs).unwrap();
        let chests = crate::holders::roster::all(&romfs).unwrap();
        let held = checks.iter().chain(&chests).map(|c| &c.item);
        let dark: BTreeSet<_> = (ITEMS.iter().map(|(n, _)| *n).chain(held))
            .filter_map(|n| pickup_for(n, false))
            .filter(|n| !shines(&effects, &tables, n).unwrap())
            .collect();
        assert!(dark.iter().all(|n| dull(n)), "{dark:?}");
        assert!(DULL.iter().all(|d| !shines(&effects, &tables, d).unwrap()));
        assert!(shines(&effects, &tables, SPARKLE).unwrap());
    }

    /// Lake Hylia's floor and Zora's Fountain's: a rupee left there or dealt
    /// there sparkles in its color, and an item with nothing to show takes
    /// the soft sparkle, its own pickup or not.
    #[test]
    fn what_lies_in_water_shimmers() {
        let Some(romfs) = dev_dump() else { return };
        let checks = LOOSE.checks(&romfs).unwrap();
        let [kept, red, boots, shield, tunic, heart] = [
            Check::ZFBottomGreenRupee1,
            Check::ZFBottomGreenRupee2,
            Check::ZFBottomGreenRupee3,
            Check::ZFBottomGreenRupee4,
            Check::LHLabDiveBlueRupee,
            Check::LHLabDiveRedRupee,
        ]
        .map(|c| c.hash());
        let dry = Check::KFStreamGreenRupee.hash();
        let drops = HashMap::from([
            (red, Dropped::from(item::T_BOX_RUPEE_RED)),
            (boots, Dropped::from(item::HEAVY_BOOT)),
            (shield, Dropped::from(item::OBJ_SHIELD_HYLIAN)),
            (tunic, Dropped::from(item::OBJ_ARMOR_ZORA)),
            (heart, Dropped::from(item::OBJ_HEART)),
            (dry, Dropped::from(item::OBJ_RUPEE_RED)),
        ]);
        let dir = scratch::dir("zootr-water");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        let new_game = NewGame::rings();
        let items = Items::new(&new_game, &[]);
        let links = Links::apart();
        let fields = write(
            &romfs,
            &mut builder,
            &mut tables,
            &checks,
            &drops,
            &items,
            links,
        )
        .unwrap();
        let glints = |hash: u64| {
            let on = format!("{hash}.{}.{}=true", field::DYNAMIC, field::IS_IN_ZORA_RIVER);
            fields.contains(&on)
        };
        assert!(glints(kept) && glints(red));
        assert!(![boots, shield, tunic, heart, dry].into_iter().any(glints));
        let effects = builder.read(EFFECTS).unwrap();
        assert!(effects == sparkle(&romfs.read(EFFECTS).unwrap()).unwrap());
        builder.finish().unwrap();

        let placed = |hash: u64| {
            let prefix = format!("{hash}.{GYAML}=");
            fields.iter().find_map(|f| f.strip_prefix(&prefix)).unwrap()
        };
        assert_eq!(placed(heart), item::OBJ_HEART.get());
        for name in [boots, shield, tunic].map(placed) {
            assert!(name.starts_with(NEW), "{name}");
            let data = read_built(&romfs, &dir, &ounce_romfs::pack_file(name));
            let pack = ActorPack::from_bytes(name, data).unwrap();
            let effects = path_of(&pack, field::E_LINK_REF).unwrap();
            let effects = resolved(&pack, &effects).unwrap();
            assert_eq!(effects.text(field::USER_NAME), Some(SOFT));
            assert_eq!(user(&tables, name).unwrap().as_deref(), Some(SOFT));
        }
    }

    #[test]
    fn every_rupee_sparkles_in_the_river_in_its_own_color() {
        let Some(romfs) = dev_dump() else { return };
        let before = romfs.read(EFFECTS).unwrap();
        let file = sparkle(&before).unwrap();
        let tree = |file, rupee: &ItemName| xlink::tree_names(file, rupee, field::WAIT).unwrap();
        // The effect a user's call plays: its names but the call's own.
        let effect = |user: &ItemName, call: &str| -> Vec<String> {
            let names = xlink::call_names(&file, user).unwrap();
            let at = names.iter().position(|n| *n == call).unwrap();
            let param = xlink::calls(&file, user).unwrap()[at].param;
            let names = xlink::asset_names(&file, param).unwrap();
            let others = names.into_iter().filter(|(_, n)| *n != call);
            others.map(|(_, n)| n.to_string()).collect()
        };
        let heart = effect(SPARKLE, field::WAIT);
        for (rupee, rgb) in COLORS {
            assert_eq!(effect(rupee, field::WAIT_01_00), heart);
            let color = xlink::tint_of(&file, rupee, field::WAIT_01_00).unwrap();
            assert_eq!(color, Some(rgb));
            let now = tree(&file, rupee);
            assert!(
                tree(&before, rupee).iter().all(|c| now.contains(c)),
                "{now:?}"
            );
            assert_eq!(
                xlink::trigger_names(&file, rupee).unwrap(),
                xlink::trigger_names(&before, rupee).unwrap()
            );
        }
    }

    #[test]
    fn the_sparkle_is_soft_in_water_alone() {
        let Some(romfs) = dev_dump() else { return };
        let before = romfs.read(EFFECTS).unwrap();
        let file = sparkle(&before).unwrap();
        let soft = |user: &str, call: &str| xlink::softness_of(&file, user, call).unwrap();
        for (rupee, _) in COLORS {
            assert_eq!(soft(rupee, field::WAIT_01_00), (Some(ALPHA), Some(SCALE)));
        }
        assert_eq!(soft(SOFT, field::WAIT), (Some(ALPHA), Some(SCALE)));
        // A Piece of Heart's own, on land or in water, is the game's.
        assert_eq!(soft(SPARKLE, field::WAIT), (None, None));
        let played = |file: &[u8]| -> Vec<u32> {
            let calls = xlink::calls(file, SPARKLE).unwrap();
            calls.iter().map(|call| call.param).collect()
        };
        assert_eq!(played(&file), played(&before));
    }

    #[test]
    fn what_plays_the_sparkle_loads_it() {
        let Some(romfs) = dev_dump() else { return };
        let (index, had, has) = load(&romfs.read(EFFECT_INDEX).unwrap()).unwrap();
        assert_eq!(has, had + COLORS.len() + 1);
        let doc = BymlDoc::parse(&index).unwrap();
        let root = doc.root.as_map().unwrap();
        let files = root[EFFECT_FILES].as_map().unwrap();
        for user in COLORS.iter().map(|(rupee, _)| rupee.get()).chain([SOFT]) {
            assert_eq!(files[user], files[SPARKLE.get()]);
        }
    }
}
