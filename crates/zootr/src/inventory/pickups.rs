//! Art for what the pool holds under a name the Items grid has no cell
//! for: rupees, ammo, hearts and magic, and the gear a chest gives as its
//! own actor. A plando picks them like any item, so its drawer draws them.

use ounce_formats::Texture;

use super::Glyph;
use crate::known::{Name, actor, item};
use crate::tracker::Got;

/// What a pickup shows.
#[derive(Clone, Copy)]
enum Icon {
    /// A dump icon, by its name.
    Dump(&'static Name),
    /// One painted here (`painted`), by our own name.
    Painted(&'static str),
    /// None: the dump has none (a magic jar), so the glyph draws.
    None,
}

/// The silver rupee: the Green Rupee's icon in silver.
const SILVER_RUPEE: &str = "silver-rupee";
/// The silver rupee pouch: the Kokiri Wallet's icon in silver, as the
/// seed's own pouch model is.
const SILVER_POUCH: &str = "silver-pouch";

/// Gear the pool names apart from its grid cell, and that cell's actor.
/// The rest are named by the start inventory's table (`grid_actor`).
const GEAR: [(&Name, &Name); 6] = [
    (actor::OBJ_ARMOR_GORON, actor::ARMOR_ADULT_GORON),
    (actor::OBJ_ARMOR_ZORA, actor::ARMOR_ADULT_ZORA),
    (actor::OBJ_SHIELD_DEKU, actor::WEAPON_SHIELD_DEKU),
    (item::RANGE_BOW, actor::WEAPON_RANGE_BOW),
    (item::RANGE_SLING_SHOT, actor::WEAPON_RANGE_SLING_SHOT),
    (crate::starter_bags::WALLET, item::WALLET_SMALL),
];

/// The bottles the grid draws empty (its cells hold any), which show
/// their own icon here.
const BOTTLED: [&Name; 11] = [
    item::BOTTLE_MILK,
    item::BOTTLE_RED_POTION,
    item::BOTTLE_GREEN_POTION,
    item::BOTTLE_BLUE_POTION,
    item::BOTTLE_FAIRY,
    item::BOTTLE_FISH,
    item::BOTTLE_BUG,
    item::BOTTLE_POE,
    item::BOTTLE_BIG_POE,
    actor::ITEM_BOTTLE_BLUE_FIRE,
    item::BOTTLE_LETTER,
];

/// Each pickup, the icon it shows, and its glyph.
const JUNK: [(&Name, Icon, Glyph); 34] = [
    (
        actor::OBJ_RUPEE_GREEN,
        Icon::Dump(actor::OBJ_RUPEE_GREEN),
        Glyph::Rupee,
    ),
    (
        actor::OBJ_RUPEE_BLUE,
        Icon::Dump(actor::OBJ_RUPEE_BLUE),
        Glyph::Rupee,
    ),
    (
        actor::OBJ_RUPEE_RED,
        Icon::Dump(actor::OBJ_RUPEE_RED),
        Glyph::Rupee,
    ),
    (
        actor::OBJ_RUPEE_PURPLE,
        Icon::Dump(actor::OBJ_RUPEE_PURPLE),
        Glyph::Rupee,
    ),
    (
        actor::OBJ_RUPEE_GOLD,
        Icon::Dump(actor::OBJ_RUPEE_GOLD),
        Glyph::Rupee,
    ),
    (
        actor::T_BOX_RUPEE_GREEN,
        Icon::Dump(actor::OBJ_RUPEE_GREEN),
        Glyph::Rupee,
    ),
    (
        actor::T_BOX_RUPEE_BLUE,
        Icon::Dump(actor::OBJ_RUPEE_BLUE),
        Glyph::Rupee,
    ),
    (
        actor::T_BOX_RUPEE_RED,
        Icon::Dump(actor::OBJ_RUPEE_RED),
        Glyph::Rupee,
    ),
    (
        actor::T_BOX_RUPEE_PURPLE,
        Icon::Dump(actor::OBJ_RUPEE_PURPLE),
        Glyph::Rupee,
    ),
    (
        actor::T_BOX_RUPEE_GOLD,
        Icon::Dump(actor::OBJ_RUPEE_GOLD),
        Glyph::Rupee,
    ),
    (
        actor::OBJ_ARROW_BUNDLE_SMALL,
        Icon::Dump(item::ARROW_NORMAL),
        Glyph::Quiver,
    ),
    (
        actor::OBJ_ARROW_BUNDLE_MEDIUM,
        Icon::Dump(item::ARROW_NORMAL),
        Glyph::Quiver,
    ),
    (
        actor::OBJ_ARROW_BUNDLE_LARGE,
        Icon::Dump(item::ARROW_NORMAL),
        Glyph::Quiver,
    ),
    (
        actor::T_BOX_ARROW_BUNDLE_SMALL,
        Icon::Dump(item::ARROW_NORMAL),
        Glyph::Quiver,
    ),
    (
        actor::T_BOX_ARROW_BUNDLE_MEDIUM,
        Icon::Dump(item::ARROW_NORMAL),
        Glyph::Quiver,
    ),
    (
        actor::T_BOX_ARROW_BUNDLE_LARGE,
        Icon::Dump(item::ARROW_NORMAL),
        Glyph::Quiver,
    ),
    (actor::OBJ_BOMB, Icon::Dump(item::BOMB), Glyph::Bombs),
    (
        item::BOMB_BUNDLE_SMALL,
        Icon::Dump(item::BOMB),
        Glyph::Bombs,
    ),
    (
        actor::OBJ_BOMBCHU,
        Icon::Dump(item::BOMBCHU),
        Glyph::Bombchus,
    ),
    (
        item::BOMBCHU_BUNDLE_SMALL,
        Icon::Dump(item::BOMBCHU),
        Glyph::Bombchus,
    ),
    (
        item::BOMBCHU_BUNDLE_MEDIUM,
        Icon::Dump(item::BOMBCHU),
        Glyph::Bombchus,
    ),
    (
        item::BOMBCHU_BUNDLE_LARGE,
        Icon::Dump(item::BOMBCHU),
        Glyph::Bombchus,
    ),
    (actor::OBJ_DEKU_NUT, Icon::Dump(item::DEKU_NUT), Glyph::Nuts),
    (
        actor::T_BOX_DEKU_NUT_BUNDLE,
        Icon::Dump(item::DEKU_NUT),
        Glyph::Nuts,
    ),
    (
        actor::OBJ_DEKU_SEED,
        Icon::Dump(item::DEKU_SEED),
        Glyph::Slingshot,
    ),
    (
        actor::T_BOX_DEKU_SEED_BUNDLE,
        Icon::Dump(item::DEKU_SEED),
        Glyph::Slingshot,
    ),
    (
        actor::OBJ_DEKU_STICK,
        Icon::Dump(item::DEKU_STICK),
        Glyph::Sticks,
    ),
    (
        item::DEKU_STICK_BUNDLE_SMALL,
        Icon::Dump(item::DEKU_STICK),
        Glyph::Sticks,
    ),
    (
        actor::OBJ_HEART,
        Icon::Dump(actor::OBJ_HEART_CONTAINER),
        Glyph::Heart,
    ),
    (
        actor::OBJ_HEART_IN_WATER,
        Icon::Dump(actor::OBJ_HEART_CONTAINER),
        Glyph::Heart,
    ),
    (actor::OBJ_FAIRY, Icon::Dump(actor::OBJ_FAIRY), Glyph::Heart),
    (actor::OBJ_MAGIC_JAR_SMALL, Icon::None, Glyph::Magic),
    (actor::OBJ_MAGIC_JAR_LARGE, Icon::None, Glyph::Magic),
    (actor::TBOX_MAGIC_JAR_LARGE, Icon::None, Glyph::Magic),
];

/// The icons the pickups show, for the icon folder to build.
pub(crate) fn icons() -> impl Iterator<Item = &'static str> {
    let dump = JUNK.iter().filter_map(|j| match j.1 {
        Icon::Dump(name) => Some(name.get()),
        _ => None,
    });
    let bottled = BOTTLED.iter().map(|b| b.get());
    dump.chain(bottled).chain([SILVER_RUPEE, SILVER_POUCH])
}

/// Where a pickup comes in the pickups' own order (rupees, then ammo,
/// then refills), for what the Items page doesn't show.
pub fn order(actor: &str) -> Option<usize> {
    JUNK.iter().position(|j| j.0 == actor)
}

/// The icons painted from dump icon `name`, `t`, by their own names: the
/// silver rupee and its pouch, in the seed's silver.
pub(crate) fn painted(name: &str, t: &Texture) -> Option<(&'static str, Texture)> {
    let to = match name {
        n if actor::OBJ_RUPEE_GREEN == n => SILVER_RUPEE,
        n if item::WALLET_SMALL == n => SILVER_POUCH,
        _ => return None,
    };
    let mut t = t.clone();
    crate::colors::paint::tint(&mut t.rgba, crate::silver::items::SILVER);
    Some((to, t))
}

/// The grid actor `item` gives when the pool names it otherwise.
pub(crate) fn grid_actor(item: &str) -> Option<&'static Name> {
    let gear = GEAR.iter().find(|g| g.0 == item).map(|g| g.1);
    gear.or_else(|| crate::starting::grid_actor(item))
}

/// `actor`'s art: the grid's for an item it has a cell for, under any of
/// its names, else the pickup's own. None for a pickup this doesn't know.
pub fn art(actor: &str) -> Option<Got> {
    let silver = crate::silver::copy_of(actor).map(|(_, pouch)| match pouch {
        true => (Icon::Painted(SILVER_POUCH), Glyph::Wallet),
        false => (Icon::Painted(SILVER_RUPEE), Glyph::Rupee),
    });
    let bottled = || {
        let b = BOTTLED.iter().find(|&&b| b == actor)?;
        Some((Icon::Dump(b), Glyph::Bottle))
    };
    let junk = || JUNK.iter().find(|j| j.0 == actor).map(|j| (j.1, j.2));
    let pickup = |(icon, glyph)| {
        let icon = match icon {
            Icon::Dump(name) => name.get(),
            Icon::Painted(name) => name,
            // Never built, so it never loads, and the app draws the glyph.
            Icon::None => actor,
        };
        Got::Item {
            icon: icon.into(),
            glyph,
        }
    };
    let own = silver.or_else(bottled).map(pickup);
    own.or_else(|| Got::of(actor))
        .or_else(|| junk().map(pickup))
}
