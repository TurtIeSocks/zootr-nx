//! The Triforce piece: an own copy of the small key, as a silver rupee
//! is, that answers to its own name, so the hook's credit adds one to the
//! seed's count ([`TRIFORCE_PIECES`]) wherever Link finds it.
//! Its pouch row is a plain item: the game counts nothing for it. It
//! wears its own model (`model`): a gold triangle in the Light
//! Medallion's place.

use anyhow::Result;
use ounce_formats::top_level;
use ounce_romfs::{ActorPack, ModBuilder, Romfs};

use super::look::RELIEF;
use super::model;
use crate::actors::Tables;
use crate::copies::{self, AnswersTo, Sets, Shows};
use crate::keys::SMALL;
use crate::known::{ActorName, ItemName, actor, item, ours};
use crate::made::Made;
use crate::paint::{Host, Look, Shine};
use crate::paths::model_file;
use crate::saved::TRIFORCE_PIECES;
use crate::settings::{Hunt, NewGame};
use crate::text::{Copies, CopyLine, Says};

pub const PIECE: &ItemName = ours::name::TRIFORCE_PIECE;
/// The model the piece's is made from.
pub(super) const SHOWS: &ItemName = item::MEDAL_LIGHT;
/// The actor the piece is posed as: the pause menu's medallion, which
/// plays the item spin the get's medallion doesn't.
const POSED: &ActorName = actor::ITEM_MEDAL_LIGHT_IMPORTANT_MENU;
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
    // Polished gold. The glow is a dim one of its own color.
    shine: Some(Shine {
        metal: 190,
        rough: 50,
        glow: [84, 56, 10],
    }),
};
const ENGLISH: &str = "Triforce Piece";

/// The height of its model's foot, and how tall it is, in metres.
pub const STANDS: (f32, f32) = (-0.14, 0.28);

/// Writes the piece's model, unless `builder` has it, and returns its name.
pub fn write_model(romfs: &Romfs, builder: &mut ModBuilder) -> Result<String> {
    let name = LOOK.name(1);
    if builder.has(&model_file(&name, &name)) {
        return Ok(name);
    }
    let host = Host::read(romfs, &LOOK)?;
    let relief = top_level(&romfs.read(RELIEF)?)?;
    let albedo = |rgba: &mut [u8]| {
        let (w, h) = host.albedo_size();
        rgba.copy_from_slice(&model::albedo(&relief, w, h));
    };
    host.write_with(builder, &name, &model::mesh(&host.model)?, &albedo, None)?;
    Ok(name)
}

/// Writes the piece's pack and row.
fn write(romfs: &Romfs, builder: &mut ModBuilder, tables: &mut Tables) -> Result<()> {
    write_model(romfs, builder)?;
    let key = ActorPack::load(romfs, SMALL)?;
    let shows = ActorPack::load(romfs, POSED)?;
    copies::copy_showing(
        builder,
        tables,
        &key,
        PIECE,
        &own(&shows)?,
        AnswersTo::Itself,
    )?;
    tables.plain_deal(&[*PIECE])
}

/// The piece's ammo counter counts to the pieces `hunt` needs, where the
/// seed hunts. For after [`write()`], and before a stand-in copies the row.
pub fn count_to_goal(tables: &mut Tables, hunt: Option<Hunt>) -> Result<()> {
    hunt.map_or(Ok(()), |h| tables.count_to(PIECE, h.needed as i32))
}

/// The piece's pack, the same as [`write()`] writes it, for a holder that
/// stands in for it. `None` for any other item.
fn copy_pack(romfs: &Romfs, item: &ItemName) -> Result<Option<ActorPack>> {
    if item != PIECE {
        return Ok(None);
    }
    let key = ActorPack::load(romfs, SMALL)?;
    let shows = ActorPack::load(romfs, POSED)?;
    copies::own_pack_showing(&key, PIECE, &own(&shows)?).map(Some)
}

/// The piece's own model, posed as [`POSED`].
fn own(medallion: &ActorPack) -> Result<Shows<'_>> {
    Ok(Shows {
        project: LOOK.name(1),
        fmdb: LOOK.name(1),
        ..Shows::actor(medallion)?
    })
}

/// Its model's name and mesh, as [`write()`] writes it: the triangle, not
/// the medallion it's made from, so `probe heights` measures it.
fn own_model(romfs: &Romfs) -> Result<(String, Vec<u8>)> {
    let host = Host::read(romfs, &LOOK)?;
    Ok((LOOK.name(1), model::mesh(&host.model)?))
}

/// The piece's lines, in the small key's lines' places.
fn captions(hunt: Option<Hunt>) -> Copies<'static> {
    let lines = |hunt: Hunt| {
        [
            ENGLISH.to_owned(),
            "You got a Triforce piece!".into(),
            format!("Hold {} to win.", hunt.needed),
        ]
    };
    let new = hunt
        .into_iter()
        .flat_map(|hunt| CopyLine::get_text(PIECE, SMALL, lines(hunt).map(Says::Text)));
    Copies::of_items(new)
}

/// What the piece sets as it's found: one more on the count.
pub fn sets(hunt: Option<Hunt>) -> Vec<(ItemName, Sets)> {
    let each = hunt.map(|_| (*PIECE, Sets::Add(TRIFORCE_PIECES.name().into(), 1)));
    each.into_iter().collect()
}

/// The count, at none, when the seed hunts.
pub fn ints(hunt: Option<Hunt>) -> Vec<(String, i64)> {
    let each = hunt.map(|_| (TRIFORCE_PIECES.name().to_owned(), 0));
    each.into_iter().collect()
}

/// The pieces `new_game` adds to the pool.
pub fn pooled(new_game: &NewGame) -> impl Iterator<Item = &'static ItemName> + use<> {
    let total = new_game.hunt.map_or(0, |h| h.total as usize);
    std::iter::repeat_n(PIECE, total)
}

/// The piece, where the seed hunts or another player's shows it.
fn in_seed(new_game: &NewGame, items: &[ItemName]) -> Vec<ItemName> {
    let here = new_game.hunt.is_some() || items.contains(PIECE);
    here.then_some(*PIECE).into_iter().collect()
}

/// The Triforce Piece, where the seed hunts.
pub static OURS: Made = Made {
    items: || vec![*PIECE],
    in_seed,
    pack: |romfs, item, _| copy_pack(romfs, item),
    write: |romfs, builder, tables, _| write(romfs, builder, tables),
    game_data: None,
    captions: Some(|new_game, _| captions(new_game.hunt)),
    icon: None,
    models: Some(|romfs| Ok(vec![own_model(romfs)?])),
    looks: &[],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::copies::TEXT_PARTS;
    use crate::known::field;
    use ounce_formats::Byml;

    fn hunt() -> Option<Hunt> {
        Some(Hunt::new(12, 9).unwrap())
    }

    #[test]
    fn a_hunt_pools_its_pieces_each_one_more_on_the_count() {
        let mut new_game = NewGame::from_settings(&Default::default()).unwrap();
        assert_eq!(pooled(&new_game).count(), 0);
        new_game.hunt = hunt();
        assert_eq!(pooled(&new_game).count(), 12);
        assert_eq!(
            sets(hunt()),
            [(*PIECE, Sets::Add(TRIFORCE_PIECES.name().into(), 1))]
        );
        assert!(sets(None).is_empty() && ints(None).is_empty());
    }

    #[test]
    fn a_seed_that_shows_another_players_piece_writes_it() {
        let new_game = NewGame::from_settings(&Default::default()).unwrap();
        assert!(in_seed(&new_game, &[]).is_empty());
        assert_eq!(in_seed(&new_game, &[*PIECE]), [*PIECE]);
    }

    #[test]
    fn the_get_names_the_piece_and_the_count_to_win() {
        let text = captions(hunt());
        assert_eq!(text.new.len(), TEXT_PARTS.len());
        assert!(matches!(&text.new[2].says, Says::Text(t) if t == "Hold 9 to win."));
        assert!(captions(None).new.is_empty());
    }

    #[test]
    fn the_counter_counts_to_the_pieces_needed() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut tables = Tables::load(&romfs).unwrap();
        tables.copy_pouch(PIECE, SMALL).unwrap();
        let row = |t: &Tables| crate::rsdb::row(&t.pouch, PIECE).unwrap();
        let bare = row(&tables);
        count_to_goal(&mut tables, None).unwrap();
        assert_eq!(row(&tables), bare);
        count_to_goal(&mut tables, hunt()).unwrap();
        let counted = row(&tables);
        assert_eq!(counted.get(field::FIXED_MAX_NUM.get()), Some(&Byml::I32(9)));
        assert!(counted.contains_key(field::SMALL_BAG_ACTOR.get()));
        assert!(!counted.contains_key(field::IS_ABLE_TO_GET_BAG_IF_GET.get()));
    }

    /// The get's medallion plays no archives, so a piece posed as it held
    /// still over Link's head.
    #[test]
    fn the_piece_plays_the_item_spin() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let pack = copy_pack(&romfs, PIECE).unwrap().unwrap();
        let path = crate::actors::path_of(&pack, crate::actors::ANIMATION).unwrap();
        let archives = crate::actors::resolved(&pack, &path).unwrap();
        let archives = format!("{archives:?}");
        assert!(
            archives.contains(field::ITEM_COMMON_ANIMATION.get()),
            "{archives}"
        );
    }

    #[test]
    fn it_stands_as_tall_as_it_says() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (_, model) = own_model(&romfs).unwrap();
        let lod = ounce_formats::skinned_lods(&model, crate::hunt::look::BASE);
        let ys = |f: fn(f32, f32) -> f32, from| {
            let lod = &lod.as_ref().unwrap()[0];
            (lod.vertices.iter().map(|v| v.position[1])).fold(from, f)
        };
        let (low, high) = (ys(f32::min, f32::MAX), ys(f32::max, f32::MIN));
        let (foot, tall) = STANDS;
        assert!(
            (low - foot).abs() < 0.001 && (high - low - tall).abs() < 0.001,
            "{low} {}",
            high - low
        );
    }

    #[test]
    fn its_model_is_named_as_long_as_the_medallions() {
        needs_names!();
        assert_eq!(LOOK.name(1).len(), SHOWS.get().len());
    }
}
