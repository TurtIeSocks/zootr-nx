//! The Triforce piece: an own copy of the small key, as a silver rupee
//! is, that answers to its own name, so the hook's credit adds one to the
//! seed's count ([`zootr_hook::hunt::PIECES`]) wherever Link finds it.
//! Its pouch row is a plain item: the game counts nothing for it.

use anyhow::{Result, ensure};
use ounce_formats::{ActorPack, ModBuilder, Romfs};
use zootr_hook::hunt::PIECES;

use super::Hunt;
use crate::copies::{self, POUCH_TEXT, Sets, Shows, TEXT_PARTS};
use crate::keys::SMALL;
use crate::known::{Name, hash, item};
use crate::settings::NewGame;
use crate::standins::Tables;
use crate::text::{Copies, CopyLine, Says};

pub const NAME: &str = "Item_Rando_TriforcePiece";
pub const PIECE: &Name = &Name(hash(NAME));
/// The piece's goal word.
pub const WORD: &str = "item:triforce-piece";
/// The model the piece shows, until it has one of its own.
const SHOWS: &Name = item::MEDAL_LIGHT;
const ENGLISH: &str = "Triforce Piece";

/// Writes the piece's pack and row, when the seed hunts.
pub fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    hunt: Option<Hunt>,
) -> Result<()> {
    if hunt.is_none() {
        return Ok(());
    }
    let key = ActorPack::load(romfs, SMALL)?;
    let shows = ActorPack::load(romfs, SHOWS)?;
    copies::copy_showing(builder, tables, &key, NAME, &Shows::actor(&shows)?, true)?;
    let changed = tables.plain_deal(&[NAME.to_owned()])?;
    ensure!(changed == 1, "{changed} Triforce piece rows");
    Ok(())
}

/// The piece's pack, the same as [`write`] writes it, for a holder that
/// stands in for it. `None` for any other item.
pub fn copy_pack(romfs: &Romfs, item: &str) -> Result<Option<ActorPack>> {
    if item != NAME {
        return Ok(None);
    }
    let key = ActorPack::load(romfs, SMALL)?;
    let shows = ActorPack::load(romfs, SHOWS)?;
    copies::own_pack_showing(&key, NAME, &Shows::actor(&shows)?).map(Some)
}

/// The label naming `item`, if it's the piece, whose lines [`captions`]
/// writes.
pub fn name_label(item: &str) -> Option<String> {
    (item == NAME).then(|| copies::label(item))
}

/// The piece's lines, in the small key's lines' places.
pub fn captions(hunt: Option<Hunt>) -> Copies<'static> {
    let lines = |hunt: Hunt| {
        [
            ENGLISH.to_owned(),
            "You got a Triforce piece!".into(),
            format!("Hold {} to win.", hunt.needed),
        ]
    };
    let new = hunt.into_iter().flat_map(|hunt| {
        TEXT_PARTS
            .iter()
            .zip(lines(hunt))
            .map(|(part, line)| CopyLine {
                label: format!("{NAME}{part}"),
                sources: vec![format!("{SMALL}{part}")],
                says: Says::Text(line),
            })
    });
    Copies {
        file: POUCH_TEXT,
        new: new.collect(),
    }
}

/// What the piece sets as it's found: one more on the count.
pub fn sets(hunt: Option<Hunt>) -> Vec<(String, Sets)> {
    let each = hunt.map(|_| (NAME.to_owned(), Sets::Add(PIECES.0.into(), 1)));
    each.into_iter().collect()
}

/// The count, at none, when the seed hunts.
pub fn ints(hunt: Option<Hunt>) -> Vec<(String, i64)> {
    let each = hunt.map(|_| (PIECES.0.to_owned(), 0));
    each.into_iter().collect()
}

/// The pieces `new_game` adds to the pool.
pub fn pooled(new_game: &NewGame) -> impl Iterator<Item = &'static str> + use<> {
    let total = new_game.hunt.map_or(0, |h| h.total as usize);
    std::iter::repeat_n(NAME, total)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hunt() -> Option<Hunt> {
        Some(Hunt::new(12, 9).unwrap())
    }

    #[test]
    fn a_hunt_pools_its_pieces_each_one_more_on_the_count() {
        let mut new_game = NewGame::from_settings(&Default::default(), &[]).unwrap();
        assert_eq!(pooled(&new_game).count(), 0);
        new_game.hunt = hunt();
        assert_eq!(pooled(&new_game).count(), 12);
        assert_eq!(sets(hunt()), [(NAME.into(), Sets::Add(PIECES.0.into(), 1))]);
        assert!(sets(None).is_empty() && ints(None).is_empty());
    }

    #[test]
    fn the_get_names_the_piece_and_the_count_to_win() {
        let text = captions(hunt());
        assert_eq!(text.new.len(), TEXT_PARTS.len());
        assert!(matches!(&text.new[2].says, Says::Text(t) if t == "Hold 9 to win."));
        assert!(captions(None).new.is_empty());
        assert_eq!(name_label(NAME), Some(copies::label(NAME)));
        assert_eq!(name_label("Item_Rando_FakeThing"), None);
    }
}
