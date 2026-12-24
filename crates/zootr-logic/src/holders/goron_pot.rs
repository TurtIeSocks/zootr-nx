//! The Goron City spinning pot, whose heart piece is a check. How it drops
//! another item is `goron_pot`'s.

use oot_api::Check;

use crate::checks::{self, ItemCheck};
use crate::known::{ActorName, FlagName, ItemName, actor, area, flag, item, map};

/// The pot's placement, in child Goron City's static file.
pub const HASH: Check = Check::GCPotFreestandingPoH;
/// The pot.
pub const POT: &ActorName = actor::OBJ_GORON_CITY_LARGE_POT_A_01;
/// What it drops: the stand-ins' template.
pub const PIECE: &ItemName = item::OBJ_HEART_PIECE;
/// Set by the pot's own code once its prize is taken.
pub const TAKEN: &FlagName = flag::GORON_LARGE_POT_IS_GET_HEART_PIECE;

/// The Banc file the pot is placed in.
pub fn file() -> String {
    crate::placed::static_file(area::GORON_CITY, map::GORON_CITY_CHILD)
}

/// The pot's check, dealt with the freestanding setting like every other
/// heart piece lying in the world.
pub fn check() -> ItemCheck {
    checks::event_check(
        file(),
        area::GORON_CITY,
        HASH.hash(),
        POT.to_string(),
        PIECE,
    )
}

/// Whether `check` is the pot's.
pub fn is_pot(check: &ItemCheck) -> bool {
    check.hash == HASH && is_holder(&check.holder)
}

/// Whether `holder` is the pot.
pub fn is_holder(holder: &str) -> bool {
    *holder == **POT
}

/// The Bool the tracker ticks the pot's check by.
pub fn flag_at(hash: u64) -> Option<String> {
    (hash == HASH).then(|| TAKEN.to_string())
}

#[cfg(test)]
mod tests {
    use ounce_formats::BymlDoc;

    use super::*;
    use crate::checks::{GYAML, actors, hash_of, str_field};
    use crate::game::dev_dump;

    #[test]
    fn the_pot_stands_where_its_check_says() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let doc = BymlDoc::parse(&romfs.read(&file()).unwrap()).unwrap();
        let actors = actors(&doc.root).unwrap();
        let placed = actors.iter().find(|a| hash_of(a) == Some(HASH.hash()));
        assert_eq!(str_field(placed.unwrap(), GYAML), Some(POT.get()));
    }
}
