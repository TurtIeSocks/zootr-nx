//! Maps and compasses as copies, one each per dungeon, so either can land
//! anywhere (EIE #3). The game's own map credits the dungeon Link stands in,
//! so found anywhere else it would mark the wrong one. A copy answers to its
//! own name, its pouch row a plain item, and sets its dungeon's flag as it's
//! found: a chest's own event sets it (`chest_levels`), the hook does from
//! any other holder.

use anyhow::Result;
use ounce_romfs::{ActorPack, ModBuilder, Romfs};

use crate::actors::Tables;
use crate::copies::{self, AnswersTo, Sets};
use crate::dungeon::Dungeon;
use crate::keys;
use crate::known::ItemName;
use crate::settings::MapsCompasses;
use crate::text::{CopyLine, Named, Says};

pub use crate::keys::maps::*;

/// The `DungeonInfo` field a copy of `kind` sets.
fn field(kind: Kind) -> &'static str {
    match kind {
        Kind::Map => keys::IS_GET_MAP,
        Kind::Compass => keys::IS_GET_COMPASS,
    }
}

/// A get's three lines, and whether each brackets the dungeon's name.
type CopyText = [(&'static str, bool); 3];

fn text(kind: Kind) -> CopyText {
    match kind {
        Kind::Map => [
            ("{} Map", true),
            ("You found {the} {} map!", true),
            ("It shows every room of {the} {}.", false),
        ],
        Kind::Compass => [
            ("{} Compass", true),
            ("You found {the} {} compass!", true),
            ("It finds the treasure chests of {the} {}.", false),
        ],
    }
}

/// What each copy sets as it's found: its dungeon's flag.
pub fn sets() -> Vec<(ItemName, Sets)> {
    (COPIES.iter())
        .map(|(c, k, d)| (*c, Sets::Bool(flag(*k, *d))))
        .collect()
}

/// The Bool `dungeon`'s copy of `kind` sets.
fn flag(kind: Kind, dungeon: Dungeon) -> String {
    keys::dungeon_flag(dungeon.name(), field(kind))
}

/// The Bool `item` sets as it's found, when it's a copy.
pub fn copy_flag(item: &ItemName) -> Option<String> {
    let (_, kind, dungeon) = COPIES.iter().find(|(c, ..)| c == item)?;
    Some(flag(*kind, *dungeon))
}

/// The new-game defaults that hold every dungeon's map and compass from the
/// start: each dungeon's two `DungeonInfo` flags, which its item menu reads.
/// Empty for any other pick.
pub fn defaults(maps: MapsCompasses) -> Vec<String> {
    match maps.held() {
        false => Vec::new(),
        true => dungeons()
            .flat_map(|d| {
                [keys::IS_GET_MAP, keys::IS_GET_COMPASS]
                    .map(|f| format!("{}=true", keys::dungeon_flag(d.name(), f)))
            })
            .collect(),
    }
}

/// The lines each copy's get shows, the game's map or compass lines
/// naming its dungeon.
pub fn captions() -> Vec<CopyLine> {
    (COPIES.iter())
        .flat_map(|(copy, k, d)| {
            let place = d.name().get();
            let says = text(*k).map(|(english, bracketed)| {
                Says::Named(Named {
                    place,
                    english,
                    bracketed,
                })
            });
            CopyLine::get_text(copy, k.template(), says)
        })
        .collect()
}

/// The pack a copy is built as, as [`write()`] writes it, for a holder that
/// stands in for it. `None` for any other item.
pub fn copy_pack(romfs: &Romfs, item: &ItemName) -> Result<Option<ActorPack>> {
    let Some(template) = template(item) else {
        return Ok(None);
    };
    let template = ActorPack::load(romfs, template)?;
    copies::own_pack(&template, item, &template.name).map(Some)
}

/// Writes every copy, each showing its template's model, its pouch row a
/// plain item: the template's keeps a pickup from handing it over.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder, tables: &mut Tables) -> Result<()> {
    let every: Vec<_> = copies().collect();
    write_copies(romfs, builder, tables, &every)?;
    tables.plain_deal(&every)
}

/// Writes the copies among `items`, for [`write()`] or for another player's
/// item to show.
pub fn write_copies(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    items: &[ItemName],
) -> Result<()> {
    for kind in Kind::ALL {
        let of_kind = |i: &&ItemName| template(i) == Some(kind.template());
        let mut wanted = items.iter().filter(of_kind).peekable();
        if wanted.peek().is_none() {
            continue;
        }
        let template = ActorPack::load(romfs, kind.template())?;
        for copy in wanted {
            let model = &template.name;
            copies::copy(builder, tables, &template, copy, model, AnswersTo::Itself)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_copy_sets_a_flag_the_game_keeps() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = crate::gamedata::GameData::load(&romfs).unwrap();
        for (copy, set) in sets() {
            let Sets::Bool(flag) = set else {
                panic!("{copy} sets no Bool");
            };
            gd.info(&flag).unwrap().check(&flag, "true").unwrap();
        }
    }
}
