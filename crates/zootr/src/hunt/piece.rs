//! The Triforce piece: an own copy of the small key, as a silver rupee
//! is, that answers to its own name, so the hook's credit adds one to the
//! seed's count ([`zootr_hook::hunt::PIECES`]) wherever Link finds it.
//! Its pouch row is a plain item: the game counts nothing for it. It
//! wears its own model (`model`): a gold triangle in the Light
//! Medallion's place.

use anyhow::{Result, ensure};
use ounce_formats::top_level;
use ounce_romfs::{ActorPack, ModBuilder, Romfs};
use zootr_hook::hunt::PIECES;

use super::Hunt;
use super::look::RELIEF;
use super::model;
use crate::copies::{self, POUCH_TEXT, Sets, Shows, TEXT_PARTS};
use crate::key_tints::paint::{Host, Look};
use crate::keys::SMALL;
use crate::known::{Name, hash, item};
use crate::settings::NewGame;
use crate::standins::Tables;
use crate::text::{Copies, CopyLine, Says};

pub const NAME: &str = "Item_Rando_TriforcePiece";
pub const PIECE: &Name = &Name(hash(NAME));
/// The piece's goal word.
pub const WORD: &str = "item:triforce-piece";
/// The model the piece's is made from.
const SHOWS: &Name = item::MEDAL_LIGHT;
/// The actor the piece is posed as: the pause menu's medallion, which
/// plays the item spin the get's medallion doesn't.
const POSED: &Name = item::MEDAL_LIGHT_IMPORTANT_MENU;
/// The piece's metal and roughness: half metal, so the gold shows in a
/// dark room, and rough enough that a face catches more than one view.
const SHINE: [u8; 2] = [128, 110];
/// The piece's model: the medallion's, named as long, its maps made flat
/// (the triangle's UVs don't fit them).
static LOOK: Look = Look {
    host: SHOWS,
    material: None,
    kinds: &["Alb", "AO", "Emc", "Mtl", "Nrm", "Rgh"],
    others: &[],
    copy: "Item_Rando_Tri",
    matte: false,
    glows: false,
    flat: true,
    shine: Some(SHINE),
};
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
    let host = Host::read(romfs, &LOOK)?;
    let relief = top_level(&romfs.read(RELIEF)?)?;
    let albedo = |rgba: &mut [u8]| {
        let (w, h) = host.albedo_size();
        rgba.copy_from_slice(&model::albedo(&relief, w, h));
    };
    host.write_with(
        builder,
        &LOOK.name(1),
        &model::mesh(&host.model)?,
        &albedo,
        false,
    )?;
    let key = ActorPack::load(romfs, SMALL)?;
    let shows = ActorPack::load(romfs, POSED)?;
    copies::copy_showing(builder, tables, &key, NAME, &own(&shows)?, true)?;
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
    let shows = ActorPack::load(romfs, POSED)?;
    copies::own_pack_showing(&key, NAME, &own(&shows)?).map(Some)
}

/// The piece's own model, posed as [`POSED`].
fn own(medallion: &ActorPack) -> Result<Shows<'_>> {
    Ok(Shows {
        project: LOOK.name(1),
        fmdb: LOOK.name(1),
        ..Shows::actor(medallion)?
    })
}

/// Its model's name and mesh, as [`write`] writes it: the triangle, not
/// the medallion it's made from, so `probe heights` measures it.
pub fn own_model(romfs: &Romfs) -> Result<(String, Vec<u8>)> {
    let host = Host::read(romfs, &LOOK)?;
    Ok((LOOK.name(1), model::mesh(&host.model)?))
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

    /// The get's medallion plays no archives, so a piece posed as it held
    /// still over Link's head.
    #[test]
    fn the_piece_plays_the_item_spin() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let pack = copy_pack(&romfs, NAME).unwrap().unwrap();
        let path = crate::standins::path_of(&pack, crate::standins::ANIMATION).unwrap();
        let archives = crate::standins::resolved(&pack, &path).unwrap();
        let archives = format!("{archives:?}");
        assert!(archives.contains(&**item::COMMON_ANIMATION), "{archives}");
    }

    #[test]
    fn the_extracted_files_are_the_look() {
        needs_names!();
        let mut files: Vec<_> = LOOK.files().collect();
        files.push(RELIEF.into());
        assert_eq!(files, super::super::FILES);
        assert_eq!(LOOK.name(1).len(), SHOWS.get().len());
    }
}
