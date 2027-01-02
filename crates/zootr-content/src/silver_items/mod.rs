//! The silver rupee and pouch copies (silver rupees spec, Items): each a
//! copy of the small key that answers to its own name, its pouch row a
//! plain item, its get naming its puzzle, and the credit that moves the
//! puzzle's count. A rupee shows the silver rupee's own model, a pouch
//! the Kokiri Wallet painted silver, and each counts beside an icon of its
//! own, painted silver from the dump's icon of its kind.

use anyhow::{Context, Result};
use ounce_formats::{Texture, top_level};
use ounce_romfs::{ActorPack, ModBuilder, Romfs};

use crate::actors::Tables;
use crate::copies::{self, AnswersTo, Sets, Shows, TEXT_PARTS};
use crate::holders::silver::{
    PER_PUZZLE, Puzzle, copies, copy_of, count, full_name, is_copy, moved, short_name,
};
use crate::keys::SMALL;
use crate::known::{ItemName, actor, item};
use crate::made::write_icon;
use crate::paint::{Color, Host, Look, tint};
use crate::paths::{icon_path, model_path};
use crate::settings::{SilverMode, SilverModes};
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

/// A copy a seed makes, and the puzzle it's for.
struct Made {
    copy: ItemName,
    /// The puzzle's number.
    nn: usize,
    puzzle: &'static Puzzle,
    is_pouch: bool,
}

/// The copies `modes` make, one a puzzle: its rupee or its pouch.
fn made(modes: &SilverModes) -> Vec<Made> {
    moved(modes)
        .map(|(nn, puzzle, mode)| Made {
            copy: copies(nn, mode).0,
            nn,
            puzzle,
            is_pouch: mode == SilverMode::Pouches,
        })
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

/// Writes each copy `modes` deal, and the pouch's model when one's a pouch.
/// Its ammo counter counts to all the rupees its puzzle has, beside the
/// copy's icon.
pub fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    modes: &SilverModes,
) -> Result<()> {
    let names: Vec<_> = made(modes).into_iter().map(|m| m.copy).collect();
    write_copies(romfs, builder, tables, &names)?;
    tables.plain_deal(&names)?;
    (names.iter()).try_for_each(|name| tables.count_to(name, PER_PUZZLE as i32))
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
    // A mixed seed may have made it already, for a pouch of its own.
    let is_painted = builder.has(&model_path(&LOOK.name(1)));
    if !is_painted && copies.iter().any(|(_, is_pouch)| *is_pouch) {
        Host::read(romfs, &LOOK)?.paint(builder, 1, SILVER)?;
    }
    for (name, is_pouch) in copies {
        let shows = shows(&token, is_pouch)?;
        copies::copy_showing(builder, tables, &chest, name, &shows, AnswersTo::Itself)?;
        let like = icon_path(icon_like(is_pouch));
        write_icon(romfs, builder, name, &like, silver)
            .with_context(|| format!("{name}'s icon"))?;
    }
    Ok(())
}

/// The dump icon a copy's counter icon is painted from. A pouch shows the
/// Kokiri Wallet, so it takes that one. The silver rupee has no icon in the
/// dump, so a rupee takes the Green Rupee's.
fn icon_like(is_pouch: bool) -> &'static ItemName {
    match is_pouch {
        true => item::WALLET_SMALL,
        false => item::OBJ_RUPEE_GREEN,
    }
}

/// The icon file `like`, its texels in [`SILVER`].
fn silver(like: &[u8]) -> Result<Texture> {
    let mut icon = top_level(like)?;
    tint(&mut icon.rgba, SILVER);
    Ok(icon)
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

/// A copy's English lines, by [`TEXT_PARTS`]. Its full name is too long for
/// a shelf's name line, so it's the caption under a short one.
fn lines(puzzle: &Puzzle, is_pouch: bool) -> Result<[String; 3]> {
    let name = short_name(is_pouch);
    Ok([
        name.into(),
        format!("You got a {}!", name.to_lowercase()),
        full_name(puzzle, is_pouch)?,
    ])
}

/// The label of the line a sentence names `item` by, if it's a silver copy:
/// its caption, which says whose puzzle it's for.
pub fn spoken_label(item: &ItemName) -> Option<String> {
    is_copy(item).then(|| format!("{item}{}", TEXT_PARTS[2]))
}

/// The text each copy `modes` deal shows, in the small key's lines'
/// places: no game line names a silver rupee.
pub fn captions(modes: &SilverModes) -> Result<Copies<'static>> {
    let mut new = Vec::new();
    for m in made(modes) {
        let lines = lines(m.puzzle, m.is_pouch)?;
        new.extend(CopyLine::get_text(m.copy, SMALL, lines.map(Says::Text)));
    }
    Ok(Copies::of_items(new))
}

/// What each copy sets as it's found: a rupee one more on its puzzle's
/// count, a pouch the count full.
pub fn sets(modes: &SilverModes) -> Vec<(ItemName, Sets)> {
    (made(modes).into_iter())
        .map(|m| {
            let sets = match m.is_pouch {
                true => Sets::Int(count(m.nn), PER_PUZZLE as i32),
                false => Sets::Add(count(m.nn), 1),
            };
            (m.copy, sets)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::holders::silver::{PUZZLES, english_name, pouch, rupee};
    use crate::known::field;
    use crate::settings::{NewGame, SilverRupees};

    fn all(rupees: SilverRupees) -> SilverModes {
        SilverModes::unrolled(rupees)
    }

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
        let pouches = all(SilverRupees::Pouches);
        write(&romfs, &mut builder, &mut tables, &pouches).unwrap();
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
        assert!(made(&all(SilverRupees::Vanilla)).is_empty());
        let rupees = sets(&all(SilverRupees::Shuffled));
        assert_eq!(rupees.len(), PUZZLES.len());
        assert_eq!(rupees[0], (rupee(1), Sets::Add(count(1), 1)));
        let pouches = sets(&all(SilverRupees::Pouches));
        assert_eq!(pouches[16], (pouch(17), Sets::Int(count(17), 5)));
    }

    /// A mixed seed's modes, puzzle 3 its one pouch.
    fn one_pouch() -> SilverModes {
        let mut parts = [Some(SilverMode::Shuffled); 17];
        parts[2] = Some(SilverMode::Pouches);
        SilverModes::of(&NewGame {
            silver_rupees: SilverRupees::Mixed,
            silver_parts: parts,
            ..NewGame::default()
        })
    }

    /// The model's size entry is added once: a second add puts it in twice,
    /// and a third is refused.
    #[test]
    fn another_player_s_pouch_shows_the_model_the_seed_made() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-silver-theirs");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        write(&romfs, &mut builder, &mut tables, &one_pouch()).unwrap();
        for theirs in [pouch(1), pouch(2)] {
            write_copies(&romfs, &mut builder, &mut tables, &[theirs]).unwrap();
        }
    }

    /// A mixed seed's puzzles carry a rupee or a pouch each, its credit and
    /// its name going with it.
    #[test]
    fn a_mixed_seed_makes_each_puzzle_s_own_copy() {
        needs_names!();
        let modes = one_pouch();
        let sets = sets(&modes);
        assert_eq!(sets.len(), PUZZLES.len());
        assert_eq!(sets[1], (rupee(2), Sets::Add(count(2), 1)));
        assert_eq!(sets[2], (pouch(3), Sets::Int(count(3), 5)));
        let text = captions(&modes).unwrap();
        let says = |line: &str| {
            let says = |l: &&CopyLine| matches!(&l.says, Says::Text(t) if t == line);
            text.new.iter().filter(says).count()
        };
        assert_eq!(says("You got a silver rupee pouch!"), 1);
        assert_eq!(says("You got a silver rupee!"), 16);
    }

    #[test]
    fn a_rupee_and_a_pouch_count_to_all_five() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-silver-counts");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        write(&romfs, &mut builder, &mut tables, &one_pouch()).unwrap();
        for copy in [rupee(2), pouch(3)] {
            let row = crate::rsdb::row(&tables.pouch, &copy).unwrap();
            let cap = row.get(field::FIXED_MAX_NUM.get()).unwrap();
            assert_eq!(cap.as_i32().unwrap(), 5, "{copy}");
            assert!(row.contains_key(field::SMALL_BAG_ACTOR.get()), "{copy}");
        }
    }

    /// The counter draws an icon beside its count, by the item's own name,
    /// which the dump has none of: each copy gets one, painted silver from the
    /// dump's icon of its kind.
    #[test]
    fn each_copy_counts_beside_an_icon_of_its_own() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-silver-icons");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        write(&romfs, &mut builder, &mut tables, &one_pouch()).unwrap();
        builder.finish().unwrap();
        let dump = |name: &ItemName| top_level(&romfs.read(&icon_path(name)).unwrap()).unwrap();
        let built = |name: &ItemName| {
            top_level(&crate::game::read_built(&romfs, &dir, &icon_path(name))).unwrap()
        };
        let mean = |t: &Texture| -> [u64; 4] {
            let n = (t.rgba.len() / 4) as u64;
            let sum = |i| t.rgba.chunks(4).map(|px| px[i] as u64).sum::<u64>() / n;
            [sum(0), sum(1), sum(2), sum(3)]
        };
        for (copy, like) in [
            (rupee(2), item::OBJ_RUPEE_GREEN),
            (pouch(3), item::WALLET_SMALL),
        ] {
            let (source, ours) = (dump(like), built(&copy));
            assert_eq!(
                (ours.width, ours.height),
                (source.width, source.height),
                "{copy}"
            );
            let mut want = source.clone();
            tint(&mut want.rgba, SILVER);
            let (ours, want, was) = (mean(&ours), mean(&want), mean(&source));
            // The icon file is re-encoded as it's written, so each channel is
            // checked by its average over the picture. Its alpha is the
            // source's: the copy keeps the shape it's painted from.
            let near = |a: u64, b: u64| a.abs_diff(b) <= 12;
            assert!(
                (0..4).all(|i| near(ours[i], want[i])),
                "{copy} isn't {like} in silver"
            );
            assert!(
                (0..3).any(|i| !near(was[i], want[i])),
                "{like} in silver is its own color"
            );
        }
    }

    #[test]
    fn a_get_names_its_dungeon_and_puzzle() {
        needs_names!();
        let name = english_name(&pouch(3)).unwrap();
        assert_eq!(name, "Ice Cavern Silver Rupee Pouch (Block Puzzle)");
        assert_eq!(english_name(&ItemName::of("Item_Rando_FakeThing")), None);
        let text = captions(&all(SilverRupees::Shuffled)).unwrap();
        assert_eq!(text.new.len(), 3 * PUZZLES.len());
    }

    /// The full name runs into the price on a shelf's name line.
    #[test]
    fn a_get_has_a_short_name_over_its_full_one() {
        needs_names!();
        let text = captions(&one_pouch()).unwrap();
        let says = |copy: ItemName, part: usize| {
            let label = format!("{copy}{}", TEXT_PARTS[part]);
            match &text.new.iter().find(|l| l.label == label).unwrap().says {
                Says::Text(t) => t.clone(),
                _ => panic!("{label} isn't our words"),
            }
        };
        assert_eq!(says(rupee(2), 0), "Silver Rupee");
        assert_eq!(says(pouch(3), 0), "Silver Rupee Pouch");
        for copy in [rupee(2), pouch(3)] {
            assert_eq!(says(copy, 2), english_name(&copy).unwrap());
        }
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
