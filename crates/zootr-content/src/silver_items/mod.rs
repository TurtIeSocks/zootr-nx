//! The silver rupee and pouch copies (silver rupees spec, Items): each a
//! copy of the small key that answers to its own name, its pouch row a
//! plain item, its get naming its puzzle, and the credit that moves the
//! puzzle's count. A rupee shows the silver rupee's own model, a pouch
//! the Kokiri Wallet painted silver.

use anyhow::Result;
use ounce_romfs::{ActorPack, ModBuilder, Romfs};

use crate::actors::Tables;
use crate::copies::{self, AnswersTo, Sets, Shows};
use crate::holders::silver::{
    PER_PUZZLE, Puzzle, copy_of, count, full_name, numbered, pouch, rupee,
};
use crate::keys::SMALL;
use crate::known::{ItemName, actor, item};
use crate::paint::{Color, Host, Look};
use crate::settings::SilverRupees;
use crate::text::{Copies, CopyLine, Says};

/// The pouch's model: the Kokiri Wallet's, one silver for every puzzle.
/// The wallet has no metal map, so it reads as silver leather.
pub(crate) static LOOK: Look = Look {
    host: item::WALLET_SMALL,
    material: None,
    kinds: &["Alb", "AO", "Nrm", "Rgh"],
    others: &[],
    copy: "Item_Rando_Sil_",
    matte: false,
    glows: false,
    flat: false,
    shine: None,
};
pub const SILVER: Color = [228, 232, 242];

/// The copies `mode` makes, rupees or pouches, each with its puzzle and
/// the puzzle's number.
fn made(mode: SilverRupees) -> Vec<(ItemName, usize, &'static Puzzle)> {
    let copy: fn(usize) -> ItemName = match mode {
        SilverRupees::Vanilla => return Vec::new(),
        SilverRupees::Shuffled => rupee,
        SilverRupees::Pouches => pouch,
    };
    (numbered())
        .map(|(nn, puzzle)| (copy(nn), nn, puzzle))
        .collect()
}

/// What each copy shows: a rupee the silver rupee's model, a pouch
/// `pouch_model`.
fn shows(token: &ActorPack, is_pouch: bool) -> Result<Shows<'_>> {
    match is_pouch {
        true => Ok(Shows {
            like: item::WALLET_SMALL,
            project: LOOK.name(1),
            fmdb: LOOK.name(1),
            poses: None,
        }),
        false => Shows::actor(token),
    }
}

/// Writes the pouch's model and each copy `mode` deals.
pub fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    mode: SilverRupees,
) -> Result<()> {
    let names: Vec<_> = made(mode).into_iter().map(|(c, ..)| c).collect();
    write_copies(romfs, builder, tables, &names)?;
    tables.plain_deal(&names)
}

/// Writes the copies among `items`, and the pouch's model with a pouch, for
/// [`write()`] or for another player's item to show.
pub fn write_copies(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    items: &[ItemName],
) -> Result<()> {
    let copies: Vec<_> = (items.iter())
        .filter_map(|i| Some((i, copy_of(i)?.1)))
        .collect();
    if copies.is_empty() {
        return Ok(());
    }
    let chest = ActorPack::load(romfs, SMALL)?;
    let token = ActorPack::load(romfs, actor::OBJ_RUPEE_TOKEN_SILVER)?;
    if copies.iter().any(|(_, is_pouch)| *is_pouch) {
        Host::read(romfs, &LOOK)?.paint(builder, 1, SILVER)?;
    }
    for (name, is_pouch) in copies {
        let shows = shows(&token, is_pouch)?;
        copies::copy_showing(builder, tables, &chest, name, &shows, AnswersTo::Itself)?;
    }
    Ok(())
}

/// The pack a copy is built as, the same as [`write()`] writes it, for a
/// holder that stands in for it. `None` for any other item.
pub fn copy_pack(romfs: &Romfs, item: &ItemName) -> Result<Option<ActorPack>> {
    let Some((_, is_pouch)) = copy_of(item) else {
        return Ok(None);
    };
    let chest = ActorPack::load(romfs, SMALL)?;
    let token = ActorPack::load(romfs, actor::OBJ_RUPEE_TOKEN_SILVER)?;
    let shows = shows(&token, is_pouch)?;
    copies::own_pack_showing(&chest, item, &shows).map(Some)
}

/// A copy's English lines, by [`TEXT_PARTS`](crate::copies::TEXT_PARTS).
fn lines(puzzle: &Puzzle, is_pouch: bool) -> Result<[String; 3]> {
    let dungeon = crate::areas::area(&puzzle.area())?;
    let name = &puzzle.name;
    Ok(match is_pouch {
        true => [
            full_name(puzzle, is_pouch)?,
            "You got a silver rupee pouch!".into(),
            format!("{dungeon}: all {PER_PUZZLE} silver rupees for the {name}."),
        ],
        false => [
            full_name(puzzle, is_pouch)?,
            "You got a silver rupee!".into(),
            format!("{dungeon}: one of the {PER_PUZZLE} for the {name}."),
        ],
    })
}

/// The text each copy `mode` deals shows, in the small key's lines'
/// places: no game line names a silver rupee.
pub fn captions(mode: SilverRupees) -> Result<Copies<'static>> {
    let mut new = Vec::new();
    let is_pouch = mode == SilverRupees::Pouches;
    for (copy, _, puzzle) in made(mode) {
        let lines = lines(puzzle, is_pouch)?;
        new.extend(CopyLine::get_text(copy, SMALL, lines.map(Says::Text)));
    }
    Ok(Copies::of_items(new))
}

/// What each copy sets as it's found: a rupee one more on its puzzle's
/// count, a pouch the count full.
pub fn sets(mode: SilverRupees) -> Vec<(ItemName, Sets)> {
    let is_pouch = mode == SilverRupees::Pouches;
    (made(mode).into_iter())
        .map(|(copy, nn, _)| {
            let sets = match is_pouch {
                true => Sets::Int(count(nn), PER_PUZZLE as i32),
                false => Sets::Add(count(nn), 1),
            };
            (copy, sets)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::holders::silver::{PUZZLES, english_name};

    #[test]
    fn its_model_is_named_as_long_as_the_wallets() {
        needs_names!();
        assert_eq!(LOOK.name(1).len(), item::WALLET_SMALL.get().len());
    }

    /// The pouch's albedo comes out grey-scale in the silver color, where
    /// the wallet's has color.
    #[test]
    fn the_pouch_is_the_wallet_in_silver() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-silver");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        write(&romfs, &mut builder, &mut tables, SilverRupees::Pouches).unwrap();
        builder.finish().unwrap();
        let most = |data: &[u8]| {
            let t = ounce_formats::top_level(data).unwrap();
            let saturation = |px: &[u8]| crate::paint::hsv([px[0], px[1], px[2]]).1;
            t.rgba.chunks(4).map(saturation).fold(0.0, f32::max)
        };
        // The albedo, after the model.
        let host = &LOOK.files().nth(1).unwrap();
        let copy = host.replace(item::WALLET_SMALL.get(), &LOOK.name(1));
        let written = crate::game::read_built(&romfs, &dir, &copy);
        // The silver's own faint blue, and a dark texel's rounding.
        assert!(most(&written) < 0.1, "{}", most(&written));
        assert!(
            most(&romfs.read(host).unwrap()) > 0.2,
            "the wallet has color"
        );
    }

    #[test]
    fn each_mode_makes_its_copies_and_credits() {
        assert!(made(SilverRupees::Vanilla).is_empty());
        let rupees = sets(SilverRupees::Shuffled);
        assert_eq!(rupees.len(), PUZZLES.len());
        assert_eq!(rupees[0], (rupee(1), Sets::Add(count(1), 1)));
        let pouches = sets(SilverRupees::Pouches);
        assert_eq!(pouches[16], (pouch(17), Sets::Int(count(17), 5)));
    }

    #[test]
    fn a_get_names_its_dungeon_and_puzzle() {
        needs_names!();
        let name = english_name(&pouch(3)).unwrap();
        assert_eq!(name, "Ice Cavern Silver Rupee Pouch (Block Puzzle)");
        assert_eq!(english_name(&ItemName::of("Item_Rando_FakeThing")), None);
        let text = captions(SilverRupees::Shuffled).unwrap();
        assert_eq!(text.new.len(), 3 * PUZZLES.len());
        assert!(matches!(&text.new[0].says, Says::Text(t) if t.contains("Basement")));
    }

    /// A rupee copy plays the silver rupee's poses, upright, where the
    /// small key's it's copied from roll it 40° on the ground and in the
    /// get window.
    #[test]
    fn a_rupee_copy_poses_as_the_silver_rupee() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let token = ActorPack::load(&romfs, actor::OBJ_RUPEE_TOKEN_SILVER).unwrap();
        let copy = copy_pack(&romfs, &rupee(1)).unwrap().unwrap();
        let archives = |pack: &ActorPack| crate::heights::archives(pack).unwrap();
        assert_eq!(archives(&copy), archives(&token));
    }
}
