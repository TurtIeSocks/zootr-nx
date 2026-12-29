//! What the ammo counter shows for hearts and Gold Skulltula Tokens: how many
//! Link has got, out of all there are. The game counts his tokens. It counts
//! Heart Pieces only up to the next heart, and Heart Containers not at all,
//! so each of those is one more on a count of ours.

use anyhow::Result;

use crate::actors::Tables;
use crate::copies::Sets;
use crate::known::{ItemName, item};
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
