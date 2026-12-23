//! Where the Items page draws what an actor gives: its icon and its
//! place, for the lists and timelines that draw items outside the grid.

use serde::Serialize;

use super::{GRID, Glyph, KEPT, Section, Slot, pickups};
use crate::keys;
use crate::known::{Name, actor, item};
use crate::starting::LIFE_PER_HEART;

/// Each stat's label, icon, glyph and `per`, in the order a row shows
/// them. Max life counts quarters of a heart.
pub(crate) const STATS: [(&str, &Name, Glyph, i32); 4] = [
    (
        "Hearts",
        actor::OBJ_HEART_CONTAINER,
        Glyph::Heart,
        LIFE_PER_HEART,
    ),
    ("Songs", item::OCARINA_TIME, Glyph::Song, 1),
    ("Gold Skulltulas", item::TOKEN_GOLD, Glyph::Skulltula, 1),
    ("Rupees", actor::OBJ_RUPEE_GREEN, Glyph::Rupee, 1),
];

/// Every icon name a cell can carry, for UIs that draw their own.
pub fn icons() -> impl Iterator<Item = &'static str> {
    (GRID.iter().flat_map(|s| s.icons()).copied())
        .chain(KEPT.map(|k| k.1))
        .chain(STATS.map(|s| s.1))
        .map(|icon| icon.get())
        .chain(pickups::icons())
        .chain([super::KEY_RING])
}

/// The grid's art for what `actor` gives: the icon and glyph of the cell
/// it fills, a dungeon's copy taking its kind's. None for what the grid
/// doesn't draw.
pub fn art(actor: &str) -> Option<(&'static str, Glyph)> {
    let actor = crate::starting::cell_actor(actor).map_or(actor, |n| n.get());
    let dungeon = match actor {
        a if keys::is_small(a) => Some(keys::SMALL),
        a if keys::is_boss(a) => Some(keys::BOSS),
        a => {
            (crate::map_copies::template(a)).or_else(|| KEPT.iter().map(|k| k.1).find(|&k| k == a))
        }
    };
    let cell = || {
        let (_, s) = own_cell(actor)?;
        let tier = s.tiers.iter().find(|&&t| t == actor)?;
        Some(s.icon.unwrap_or(tier))
    };
    let bottle = || crate::bottles::is_bottle(actor).then_some(item::BOTTLE);
    let icon = dungeon.or_else(cell).or_else(bottle)?;
    Some((icon.get(), Glyph::of(icon)))
}

/// The cell that draws `actor` as itself, else the first that holds it,
/// with its index: a bag's is its Upgrades cell, not its ammo's.
fn own_cell(actor: &str) -> Option<(usize, &'static Slot)> {
    let holding = || (GRID.iter().enumerate()).filter(|(_, s)| s.tiers.iter().any(|&t| t == actor));
    (holding().find(|(_, s)| s.icon.is_none())).or_else(|| holding().next())
}

/// Where the Items page shows what `actor` gives: its section and, within
/// it, its cell's index in the grid. A dungeon's copy (a key, map,
/// compass or silver rupee) is in Dungeons, a bottle in the first
/// bottle's cell. None for what the page doesn't show (rupees, ammo).
pub fn place(actor: &str) -> Option<(Section, usize)> {
    let actor = crate::starting::cell_actor(actor).map_or(actor, |n| n.get());
    let dungeon = keys::is_small(actor)
        || keys::is_boss(actor)
        || crate::map_copies::template(actor).is_some()
        || crate::silver::copy_of(actor).is_some();
    if dungeon {
        return Some((Section::Dungeons, 0));
    }
    let bottle = || {
        let first = GRID.iter().position(|s| s.icon == Some(item::BOTTLE))?;
        crate::bottles::is_bottle(actor).then_some((first, &GRID[first]))
    };
    own_cell(actor)
        .or_else(bottle)
        .map(|(at, s)| (s.section, at))
}

/// What Link got at a spot, as the map draws it once it's checked.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Got {
    /// An item the Items grid draws, with its cell's art.
    Item { icon: String, glyph: Glyph },
    /// An ice trap.
    Trap,
    /// Another player's item.
    Elsewhere,
}

impl Got {
    /// None for what the grid has no art for.
    pub fn of(item: &str) -> Option<Self> {
        if crate::ice_traps::is_trap(item) {
            return Some(Self::Trap);
        }
        if crate::foreign::is_foreign(item) {
            return Some(Self::Elsewhere);
        }
        let (icon, glyph) = art(item)?;
        Some(Self::Item {
            icon: icon.into(),
            glyph,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dungeon::Dungeon;
    use crate::known::{Name, actor};

    #[test]
    fn the_dungeon_icons_are_built() {
        let icons: Vec<_> = icons().collect();
        for (_, item, _) in KEPT.iter() {
            assert!(icons.contains(&item.get()), "{item}");
        }
    }

    #[test]
    fn art_is_the_cell_an_actor_fills() {
        // Matching an actor to its cell needs the game's names.
        if crate::game::dev_dump().is_none() {
            return;
        }
        let art_of = |icon: &Name| Some((icon.get(), Glyph::of(icon)));
        assert_eq!(art(item::HOOKSHOT), art_of(item::HOOKSHOT));
        assert_eq!(art(item::BOTTLE_MILK), art_of(item::BOTTLE));
        // Its Upgrades cell, which draws it, not the Bombs cell's bomb.
        assert_eq!(art(item::BOMB_BAG_SMALL), art_of(item::BOMB_BAG_SMALL));
        assert_eq!(
            art(&crate::keys::ring(Dungeon::BottomOfTheWell)),
            art_of(keys::SMALL)
        );
        assert_eq!(
            art(&crate::keys::boss(Dungeon::WaterTemple)),
            art_of(keys::BOSS)
        );
        let copy = crate::map_copies::copies().next().unwrap();
        assert_eq!(art(&copy), art_of(item::DUNGEON_MAP));
        assert_eq!(art(actor::OBJ_HEART_PIECE), art_of(actor::OBJ_HEART_PIECE));
        assert_eq!(art(actor::OBJ_RUPEE_GREEN), None);
        assert_eq!(art(item::DEKU_STICK), None);
    }
}
