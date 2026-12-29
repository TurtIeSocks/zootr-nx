//! What the ammo counter shows for hearts and Gold Skulltula Tokens: how many
//! Link has got, out of all there are. The game counts his tokens. It counts
//! Heart Pieces only up to the next heart, and Heart Containers not at all,
//! so each of those is one more on a count of ours. Nor has it an icon for
//! either, so each is drawn as the pause menu draws Link's hearts.

use anyhow::{Context, Result};
use ounce_formats::{Texture, textures_named, top_level};
use ounce_romfs::{ModBuilder, Romfs};

use crate::actors::Tables;
use crate::copies::Sets;
use crate::known::{ItemName, Name, field, item, texture};
use crate::made::write_icon;
use crate::paint::sample;
use crate::paths::{UI_TEXTURES, icon_path};
use crate::pouch::Pouch;
use crate::saved::{HEART_CONTAINERS, HEART_PIECES, Int, Saved};
use crate::settings::NewGame;
use crate::starting::{CONTAINERS, HEARTS, MAX_PIECES};
use crate::vocab::Item;

/// Every name a Heart Piece goes by.
const PIECES: [&ItemName; 4] = [
    item::OBJ_HEART_PIECE,
    item::OBJ_GERUDO_VALLEY_HEART_PIECE,
    item::OBJ_HEART_PIECE_DIGGING_HOLE,
    item::OBJ_HEART_PIECE_MINI_GAME,
];
/// A Gold Skulltula Token's.
const TOKENS: [&ItemName; 2] = [item::TOKEN_GOLD, item::OBJ_TOKEN_GOLD];
/// How many tokens there are.
const ALL_TOKENS: i32 = 100;

/// Each item that adds to Link's hearts, and the count it's one more on.
fn hearts() -> impl Iterator<Item = (&'static ItemName, Saved<Int>)> {
    (PIECES.into_iter().map(|piece| (piece, HEART_PIECES)))
        .chain([(item::OBJ_HEART_CONTAINER, HEART_CONTAINERS)])
}

/// Whether `item` adds to Link's hearts, which his heart gauge shows.
pub fn is_heart(item: &ItemName) -> bool {
    hearts().any(|(heart, _)| heart == item)
}

/// Whether the counter says all there is to say about `item`.
pub fn counts(item: &ItemName) -> bool {
    is_heart(item) || TOKENS.contains(&item)
}

/// Each counts to all there are. For before a stand-in copies a row.
pub fn count_to_all(tables: &mut Tables) -> Result<()> {
    let pieces = PIECES.map(|piece| (piece, MAX_PIECES));
    let tokens = TOKENS.map(|token| (token, ALL_TOKENS));
    (pieces.into_iter().chain(tokens))
        .chain([(item::OBJ_HEART_CONTAINER, CONTAINERS)])
        .try_for_each(|(item, all)| tables.count_to(item, all))
}

/// How much of an icon's width a heart fills, as most of the game's do.
const FILL: f32 = 0.8;

/// Writes each heart's icon, which the counter draws beside its count: a
/// quarter of a heart for a piece, a whole one for a container.
pub fn write_icons(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    let menus = romfs.read(UI_TEXTURES)?;
    let like = icon_path(item::TOKEN_GOLD);
    for (heart, count) in hearts() {
        let art = match count == HEART_PIECES {
            true => field::COLLECT_HEART_PIECE_00,
            false => texture::COLLECT_HEART_BASE_00,
        };
        write_icon(romfs, builder, heart, &like, |like| icon(&menus, art, like))
            .with_context(|| format!("{heart}'s icon"))?;
    }
    Ok(())
}

/// `menus`' texture `art`, in the middle of a picture the size of `like`'s.
fn icon(menus: &[u8], art: &Name, like: &[u8]) -> Result<Texture> {
    let drawn = textures_named(menus, |name| art == name)?;
    let drawn = drawn.first().with_context(|| format!("no texture {art}"))?;
    let mut icon = top_level(like)?;
    let (width, height) = (icon.width as f32, icon.height as f32);
    let across = width * FILL;
    let down = across * drawn.height as f32 / drawn.width as f32;
    for (i, texel) in icon.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = ((i % icon.width) as f32 + 0.5, (i / icon.width) as f32 + 0.5);
        let u = (x - (width - across) / 2.0) / across;
        let v = (y - (height - down) / 2.0) / down;
        let on = [u, v].iter().all(|at| (0.0..1.0).contains(at));
        *texel = match on {
            true => sample(drawn, u, v).map(|c| c as u8),
            false => [0; 4],
        };
    }
    Ok(icon)
}

/// What each heart sets as Link gets it: one more on its count.
pub fn sets(new_game: &NewGame) -> Vec<(ItemName, Sets)> {
    let add = |(item, count): (&ItemName, Saved<Int>)| (*item, Sets::Add(count.name().into(), 1));
    (hearts().filter(|_| new_game.randomized).map(add)).collect()
}

/// The counts a new file starts at: what Link starts with, less one for each
/// of the opening's grants, which adds its own. His pieces come in one grant,
/// and the hearts they make as containers.
pub fn ints(new_game: &NewGame, pouch: &Pouch) -> Vec<(String, i64)> {
    if !new_game.randomized {
        return Vec::new();
    }
    let start = &new_game.start;
    let mut counts = [
        (HEART_PIECES, start.count(Item::HeartPieces)),
        (HEART_CONTAINERS, start.at(HEARTS)),
    ];
    for grant in start.grants(pouch) {
        for (_, count) in hearts().filter(|(heart, _)| **heart == grant.item) {
            let granted = counts.iter_mut().filter(|(c, _)| *c == count);
            granted.for_each(|(_, n)| *n -= 1);
        }
    }
    counts
        .map(|(count, n)| (count.name().to_owned(), n.into()))
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::starting::Start;

    fn game(start: Start) -> NewGame {
        NewGame {
            randomized: true,
            start,
            ..NewGame::default()
        }
    }

    #[test]
    fn a_piece_shows_a_quarter_of_what_a_container_does() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let menus = romfs.read(UI_TEXTURES).unwrap();
        let like = romfs.read(&icon_path(item::TOKEN_GOLD)).unwrap();
        let icon = |art| icon(&menus, art, &like).unwrap();
        let (piece, whole) = (
            icon(field::COLLECT_HEART_PIECE_00),
            icon(texture::COLLECT_HEART_BASE_00),
        );
        let at = |icon: &Texture, x: usize, y: usize| {
            let i = (icon.height * y / 8 * icon.width + icon.width * x / 8) * 4;
            <[u8; 4]>::try_from(&icon.rgba[i..i + 4]).unwrap()
        };
        assert_eq!(at(&whole, 0, 0)[3], 0);
        assert!(at(&whole, 5, 3)[3] > 200);
        assert_eq!(at(&piece, 3, 3), at(&whole, 3, 3));
        assert!(at(&piece, 5, 3)[0] < at(&whole, 5, 3)[0]);
    }

    #[test]
    fn a_shop_shows_each_count() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let hides = |tables: &Tables, item: &ItemName| {
            let row = crate::rsdb::row(&tables.pouch, item).unwrap();
            row.contains_key(field::IS_NOT_OPEN_STOCK_NUM_DISPLAY.get())
        };
        let mut tables = Tables::load(&romfs).unwrap();
        assert!(hearts().all(|(heart, _)| hides(&tables, heart)));
        count_to_all(&mut tables).unwrap();
        let mut counted = hearts().map(|(heart, _)| heart).chain(TOKENS);
        assert!(!counted.any(|item| hides(&tables, item)));
    }

    #[test]
    fn a_randomizer_counts_hearts_from_what_a_file_starts_with() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let pouch = Pouch::load(&romfs).unwrap();
        let vanilla = NewGame::default();
        assert!(!vanilla.randomized);
        assert!(sets(&vanilla).is_empty() && ints(&vanilla, &pouch).is_empty());

        let named = |pieces, containers| {
            [(HEART_PIECES, pieces), (HEART_CONTAINERS, containers)]
                .map(|(count, n)| (count.name().to_owned(), n))
        };
        let new_game = game(Start::default());
        assert_eq!(sets(&new_game).len(), PIECES.len() + 1);
        assert_eq!(ints(&new_game, &pouch), named(0, 0));

        // One grant of nine pieces, and two containers for the hearts they
        // make beside his three.
        let mut start = Start::counted(&[(Item::HeartPieces, 9)]);
        start.put(HEARTS, 3);
        assert_eq!(ints(&game(start), &pouch), named(8, -2));
    }
}
