//! The plain bow's pouch row and the R ring. The game's row for the bow
//! with plain arrows names Ice Arrow as its ring item, where the other
//! plain arrow rows name the Bow. The ring can take that row for its Ice
//! Arrow, and Link owns it once he has the bow, so the ring offered Ice
//! Arrows that Link never got. Every seed names the Bow there.

use anyhow::{Result, ensure};
use ounce_formats::{Byml, BymlMap};

use crate::known::actor;
use crate::rsdb;
use crate::standins::Tables;

/// A pouch row's ring item, and the Bow's.
const ITEM: &str = "AssignableItem";
const BOW: &str = "Bow";

fn is_plain_bow(row: &BymlMap) -> bool {
    (row.get(rsdb::ROW_ID).and_then(|v| v.as_string().ok()))
        .is_some_and(|id| id == &**actor::POUCH_RANGE_BOW_AND_ARROW_NORMAL)
}

/// Name the Bow as the plain bow row's ring item.
pub fn write(tables: &mut Tables) -> Result<()> {
    let fixed = tables.edit_pouch(|row| {
        let hit = is_plain_bow(row);
        if hit {
            row.insert(ITEM.into(), Byml::String(BOW.into()));
        }
        hit
    })?;
    ensure!(fixed == 1, "no plain bow row in the pouch table");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::flag;
    use crate::standins::row;

    fn ring_item(tables: &Tables, id: &str) -> String {
        let row = row(&tables.pouch, id).unwrap();
        row[ITEM].as_string().unwrap().to_string()
    }

    #[test]
    fn the_plain_bow_row_names_the_bow_and_the_magic_rows_keep_theirs() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut tables = Tables::load(&romfs).unwrap();
        let plain = &**actor::POUCH_RANGE_BOW_AND_ARROW_NORMAL;
        // The game's slip, which this fixes: gone, the fix can go too.
        assert_eq!(ring_item(&tables, plain), &**flag::ICE_ARROW);
        let magic = [
            actor::POUCH_RANGE_BOW_AND_ARROW_FIRE,
            actor::POUCH_RANGE_BOW_AND_ARROW_ICE,
            actor::POUCH_RANGE_BOW_AND_ARROW_LIGHT,
        ];
        let before = magic.map(|id| ring_item(&tables, id));
        write(&mut tables).unwrap();
        assert_eq!(ring_item(&tables, plain), BOW);
        assert_eq!(magic.map(|id| ring_item(&tables, id)), before);
    }
}
