//! Art for what the pool holds under a name the Items grid has no cell
//! for: rupees, ammo, hearts and magic, and the gear a chest gives as its
//! own actor. A plando picks them like any item, so its drawer draws them.

use super::Glyph;
use crate::known::{Name, actor, item};
use crate::tracker::Got;

/// Gear the pool names apart from its grid cell, and that cell's actor.
/// The rest are named by the start inventory's table (`grid_actor`).
const GEAR: [(&Name, &Name); 5] = [
    (actor::OBJ_ARMOR_GORON, actor::ARMOR_ADULT_GORON),
    (actor::OBJ_ARMOR_ZORA, actor::ARMOR_ADULT_ZORA),
    (item::RANGE_BOW, actor::WEAPON_RANGE_BOW),
    (item::RANGE_SLING_SHOT, actor::WEAPON_RANGE_SLING_SHOT),
    (crate::starter_bags::WALLET, item::WALLET_SMALL),
];

/// Each pickup, the dump's icon it shows, and its glyph. One the dump has
/// no icon for (a heart, a magic jar) has none, and draws its glyph.
const JUNK: [(&Name, Option<&Name>, Glyph); 35] = [
    (
        actor::OBJ_RUPEE_GREEN,
        Some(actor::OBJ_RUPEE_GREEN),
        Glyph::Rupee,
    ),
    (
        actor::OBJ_RUPEE_BLUE,
        Some(actor::OBJ_RUPEE_BLUE),
        Glyph::Rupee,
    ),
    (
        actor::OBJ_RUPEE_RED,
        Some(actor::OBJ_RUPEE_RED),
        Glyph::Rupee,
    ),
    (
        actor::OBJ_RUPEE_PURPLE,
        Some(actor::OBJ_RUPEE_PURPLE),
        Glyph::Rupee,
    ),
    (
        actor::OBJ_RUPEE_GOLD,
        Some(actor::OBJ_RUPEE_GOLD),
        Glyph::Rupee,
    ),
    (actor::OBJ_RUPEE_SILVER, None, Glyph::Rupee),
    (
        actor::T_BOX_RUPEE_GREEN,
        Some(actor::OBJ_RUPEE_GREEN),
        Glyph::Rupee,
    ),
    (
        actor::T_BOX_RUPEE_BLUE,
        Some(actor::OBJ_RUPEE_BLUE),
        Glyph::Rupee,
    ),
    (
        actor::T_BOX_RUPEE_RED,
        Some(actor::OBJ_RUPEE_RED),
        Glyph::Rupee,
    ),
    (
        actor::T_BOX_RUPEE_PURPLE,
        Some(actor::OBJ_RUPEE_PURPLE),
        Glyph::Rupee,
    ),
    (
        actor::T_BOX_RUPEE_GOLD,
        Some(actor::OBJ_RUPEE_GOLD),
        Glyph::Rupee,
    ),
    (
        actor::OBJ_ARROW_BUNDLE_SMALL,
        Some(item::ARROW_NORMAL),
        Glyph::Quiver,
    ),
    (
        actor::OBJ_ARROW_BUNDLE_MEDIUM,
        Some(item::ARROW_NORMAL),
        Glyph::Quiver,
    ),
    (
        actor::OBJ_ARROW_BUNDLE_LARGE,
        Some(item::ARROW_NORMAL),
        Glyph::Quiver,
    ),
    (
        actor::T_BOX_ARROW_BUNDLE_SMALL,
        Some(item::ARROW_NORMAL),
        Glyph::Quiver,
    ),
    (
        actor::T_BOX_ARROW_BUNDLE_MEDIUM,
        Some(item::ARROW_NORMAL),
        Glyph::Quiver,
    ),
    (
        actor::T_BOX_ARROW_BUNDLE_LARGE,
        Some(item::ARROW_NORMAL),
        Glyph::Quiver,
    ),
    (actor::OBJ_BOMB, Some(item::BOMB), Glyph::Bombs),
    (item::BOMB_BUNDLE_SMALL, Some(item::BOMB), Glyph::Bombs),
    (actor::OBJ_BOMBCHU, Some(item::BOMBCHU), Glyph::Bombchus),
    (
        item::BOMBCHU_BUNDLE_SMALL,
        Some(item::BOMBCHU),
        Glyph::Bombchus,
    ),
    (
        item::BOMBCHU_BUNDLE_MEDIUM,
        Some(item::BOMBCHU),
        Glyph::Bombchus,
    ),
    (
        item::BOMBCHU_BUNDLE_LARGE,
        Some(item::BOMBCHU),
        Glyph::Bombchus,
    ),
    (actor::OBJ_DEKU_NUT, Some(item::DEKU_NUT), Glyph::Nuts),
    (
        actor::T_BOX_DEKU_NUT_BUNDLE,
        Some(item::DEKU_NUT),
        Glyph::Nuts,
    ),
    (
        actor::OBJ_DEKU_SEED,
        Some(item::DEKU_SEED),
        Glyph::Slingshot,
    ),
    (
        actor::T_BOX_DEKU_SEED_BUNDLE,
        Some(item::DEKU_SEED),
        Glyph::Slingshot,
    ),
    (actor::OBJ_DEKU_STICK, Some(item::DEKU_STICK), Glyph::Sticks),
    (
        item::DEKU_STICK_BUNDLE_SMALL,
        Some(item::DEKU_STICK),
        Glyph::Sticks,
    ),
    (actor::OBJ_HEART, None, Glyph::Heart),
    (actor::OBJ_HEART_IN_WATER, None, Glyph::Heart),
    (actor::OBJ_FAIRY, None, Glyph::Heart),
    (actor::OBJ_MAGIC_JAR_SMALL, None, Glyph::Magic),
    (actor::OBJ_MAGIC_JAR_LARGE, None, Glyph::Magic),
    (actor::TBOX_MAGIC_JAR_LARGE, None, Glyph::Magic),
];

/// The dump icons the pickups show, for the icon folder to build.
pub(crate) fn icons() -> impl Iterator<Item = &'static Name> {
    JUNK.iter().filter_map(|j| j.1)
}

/// The grid actor `item` gives when the pool names it otherwise.
pub(crate) fn grid_actor(item: &str) -> Option<&'static Name> {
    let gear = GEAR.iter().find(|g| g.0 == item).map(|g| g.1);
    gear.or_else(|| crate::starting::grid_actor(item))
}

/// `actor`'s art: the grid's for an item it has a cell for, under any of
/// its names, else the pickup's own. None for a pickup this doesn't know.
pub fn art(actor: &str) -> Option<Got> {
    let silver = crate::silver::is_copy(actor).then_some(actor::OBJ_RUPEE_SILVER.get());
    let actor = silver.unwrap_or(actor);
    Got::of(actor).or_else(|| {
        let (_, icon, glyph) = JUNK.iter().find(|j| j.0 == actor)?;
        // A missing icon never loads, so the app draws the glyph.
        Some(Got::Item {
            icon: icon.map_or(actor, |i| i.get()).into(),
            glyph: *glyph,
        })
    })
}
