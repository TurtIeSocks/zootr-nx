//! The red ice a thing is frozen in. The ice doesn't cut the navmesh, so
//! the floor by King Zora reads clear while he's frozen, and a warp to him
//! put Link inside his ice.

use anyhow::Result;
use ounce_romfs::Romfs;

use zootr_derive::nav::kinds::RED_ICE;
use zootr_derive::nav::shape::parts_of;
use zootr_game::placed::Placement;

/// The red ice of `placed` that `at` is inside of, but a `thing` that is
/// ice itself: it may have melted since.
pub fn round<'p>(
    romfs: &Romfs,
    placed: &'p [Placement],
    thing: &Placement,
    at: [f32; 3],
) -> Result<Option<&'p Placement>> {
    let is_ice = |p: &Placement| RED_ICE.iter().any(|ice| p.name == **ice);
    if is_ice(thing) {
        return Ok(None);
    }
    for ice in placed.iter().filter(|p| is_ice(p)) {
        let holds = (parts_of(romfs, ice)?.iter())
            .any(|s| (s.low..s.high).contains(&at[1]) && s.holds([at[0], at[2]]));
        if holds {
            return Ok(Some(ice));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_game::known::{actor, map};
    use zootr_game::placed::Map;

    /// The adult's King Zora stands in his ice, his shopkeeper beside
    /// hers, and the ice in none.
    #[test]
    fn king_zora_is_frozen_and_his_shopkeeper_isnt() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let placed = Map::open(&romfs, map::ZORA_DOMAIN_ADULT)
            .unwrap()
            .placements();
        let round = |name: &str| {
            let thing = placed.iter().find(|p| p.name == name).unwrap();
            let ice = round(&romfs, &placed, thing, thing.pose.at).unwrap();
            ice.map(|p| p.name.as_str())
        };
        let king = round(actor::NPC_ZORA_KING_ZORA_ADULT.get());
        assert_eq!(king, Some(actor::OBJ_RED_ICE_A_02.get()));
        assert_eq!(round(actor::NPC_ZORA_011_SHOP_ADULT.get()), None);
        assert_eq!(round(actor::OBJ_RED_ICE_A_02.get()), None);
    }
}
