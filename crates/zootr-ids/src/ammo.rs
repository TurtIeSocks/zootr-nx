//! Resources a check gives only once Link has what uses them: ammo, and
//! magic jars once he has a magic meter.

use std::collections::BTreeMap;

use anyhow::Result;
use ounce_formats::BymlDoc;
use ounce_romfs::{ActorPack, ModBuilder, Romfs};
use zootr_hook::{AMMO_COPY, IF};

use crate::actors::{CopyFile, Tables, actor_path, raw, write_clone};
use crate::checks::Swap;
use crate::gamedata::Op;
use crate::known::ours::name::{BOMBCHU_BAG_SMALL, MAGIC_METER as METER};
use crate::known::{ItemName, item, ours};
use crate::progressive::{self, Lines};
use crate::settings::Bombchus;
use crate::shows;

/// Each resource and what fires it. A starter bag's rows count only in a
/// seed that shuffles the bag ([`need`]). The magic jars' name the Magic
/// Meter for any item that turns magic on ([`pouches`]), which every seed
/// holds back. The Bombchu rows name the Bombchu Bag for whatever
/// caps Bombchus in the seed ([`caps_bombchus`]). A chest's
/// bundle and the loose one a pot, crate or grass drops are apart: each
/// needs its row.
pub const NEEDS: [(&ItemName, &ItemName); 18] = [
    (item::BOMB_BUNDLE_SMALL, item::BOMB_BAG_SMALL),
    (item::T_BOX_ARROW_BUNDLE_SMALL, item::RANGE_BOW),
    (item::T_BOX_ARROW_BUNDLE_MEDIUM, item::RANGE_BOW),
    (item::T_BOX_ARROW_BUNDLE_LARGE, item::RANGE_BOW),
    (item::OBJ_ARROW_BUNDLE_SMALL, item::RANGE_BOW),
    (item::T_BOX_DEKU_SEED_BUNDLE, item::RANGE_SLING_SHOT),
    (item::OBJ_DEKU_SEED, item::RANGE_SLING_SHOT),
    (item::T_BOX_DEKU_NUT_BUNDLE, item::NUT_BAG_SMALL),
    (item::OBJ_DEKU_NUT, item::NUT_BAG_SMALL),
    (item::DEKU_STICK_BUNDLE_SMALL, item::STICK_BAG_SMALL),
    (item::OBJ_DEKU_STICK, item::STICK_BAG_SMALL),
    (item::BOMBCHU_BUNDLE_SMALL, BOMBCHU_BAG_SMALL),
    (item::BOMBCHU_BUNDLE_MEDIUM, BOMBCHU_BAG_SMALL),
    (item::BOMBCHU_BUNDLE_LARGE, BOMBCHU_BAG_SMALL),
    (item::OBJ_BOMB, item::BOMB_BAG_SMALL),
    (item::OBJ_MAGIC_JAR_SMALL, METER),
    (item::OBJ_MAGIC_JAR_LARGE, METER),
    (item::TBOX_MAGIC_JAR_LARGE, METER),
];

/// Given instead until then, when no supply stands in: the seed's rupee,
/// a Red one as the Gerudo Training Ground's chests give, unless the player
/// picks another.
pub fn without(lines: Lines) -> &'static ItemName {
    lines.rupee.actor()
}

/// `item`'s row, if it's a resource `lines`' seed holds back: one whose
/// firing item the seed has ([`Lines::has`]), or a magic jar.
pub fn need(item: &ItemName, lines: Lines) -> Option<(&'static ItemName, &'static ItemName)> {
    let &(ammo, fires) = NEEDS.iter().find(|(i, _)| *i == item)?;
    let fires = match fires == BOMBCHU_BAG_SMALL {
        true => caps_bombchus(lines.bombchus)?,
        false => fires,
    };
    (by_magic(fires) || lines.has(fires)).then_some((ammo, fires))
}

/// The items owning any of which means Link has a magic meter, as their
/// `IsGet` names: with magic apart the Magic Meter and Doubled Magic. The
/// Magic Meter is in every seed's GameData, so it stays in the list where
/// the pool lacks it.
const APART: [&ItemName; 2] = [METER, item::FAIRY_BLESS_MP_DOUBLE];
/// [`APART`] and every item whose pouch row raises the meter, where magic
/// comes with the first magic item. The rows without an `IsGet` Bool are
/// twins of one of these (a spell's `Pouch_` row, the Lens's age
/// variants), and a bow-and-arrow row comes only with its arrow.
const WITH_FIRST_ITEM: [&ItemName; 10] = [
    METER,
    item::FAIRY_BLESS_MP_DOUBLE,
    item::FAIRY_BLESS_MP,
    item::DIN_FIRE,
    item::FARORE_WIND,
    item::NAYRU_LOVE,
    item::ARMOR_GLASS_TRUTH,
    item::ARROW_FIRE,
    item::ARROW_ICE,
    item::ARROW_LIGHT,
];

/// The items that turn the meter on, by whether magic is `apart`.
pub fn givers(apart: bool) -> &'static [&'static ItemName] {
    match apart {
        true => &APART,
        false => &WITH_FIRST_ITEM,
    }
}

/// Whether a row naming `fires` waits for any item that turns magic on.
fn by_magic(fires: &ItemName) -> bool {
    *fires == *METER
}

/// Whether a chest gives a row naming `fires` through the hook: the game's
/// swap checks one item, and knows one stand-in.
fn by_hook(fires: &ItemName, lines: Lines) -> bool {
    by_magic(fires) || lines.stand_ins
}

/// A chest holding `item` drops it once Link has what it needs, by the
/// game's own swap where that will do ([`by_hook`]).
pub fn swap(item: &ItemName, lines: Lines) -> Option<Swap> {
    need(item, lines)
        .filter(|(_, fires)| !by_hook(fires, lines))
        .map(|(then, check)| Swap {
            check: *check,
            then: *then,
        })
}

/// The rupee copy a chest holding `item` drops where the hook gives
/// it ([`by_hook`]), as a prize chest does ([`line`]).
pub fn chest_copy(item: &ItemName, lines: Lines) -> Option<ItemName> {
    need(item, lines).filter(|(_, fires)| by_hook(fires, lines))?;
    copy(item, lines)
}

/// The pouch names owning any of which means owning `fires` in a seed with
/// `lines`: its line's, every item that turns magic on for the Magic
/// Meter's rows, or `fires` itself outside every line.
pub fn pouches(fires: &'static ItemName, lines: Lines) -> Vec<&'static ItemName> {
    if by_magic(fires) {
        return givers(lines.magic_apart).to_vec();
    }
    match progressive::line(fires) {
        Some(line) => line.iter().map(|&(_, pouch)| pouch).collect(),
        None => vec![fires],
    }
}

/// The rupee copy a minigame prize chest drops for `item`, a chest of
/// a minigame being no substitute chest, and any the hook gives
/// ([`chest_copy`]). The hook swaps it for `item` once Link owns what fires
/// it ([`line`]). As long as `item`'s name, since the hook writes the swap
/// over the drop's string.
pub fn copy(item: &ItemName, lines: Lines) -> Option<ItemName> {
    need(item, lines)?;
    let k = number(item)?;
    let width = item.len().saturating_sub(AMMO_COPY.len()).max(1);
    Some(ItemName::of(&format!("{AMMO_COPY}{k:0>width$}")))
}

/// The number `item`'s copy goes by, from 1.
fn number(item: &ItemName) -> Option<usize> {
    Some(NEEDS.iter().position(|(a, _)| *a == item)? + 1)
}

/// The ammo `item` is the rupee copy of, if it's one.
pub fn copied(item: &ItemName) -> Option<&'static ItemName> {
    let k: usize = item.strip_prefix(AMMO_COPY)?.parse().ok()?;
    let ammo = NEEDS.get(k.checked_sub(1)?)?.0;
    // As wide as that copy, and with no sign a number can carry.
    (copy(ammo, Lines::widest(false))? == *item).then_some(ammo)
}

/// The hook's keyed line for a chest dropping `item`'s copy in a seed with
/// `lines`: its copy by number, then `item` once Link owns any pouch name
/// that fires it ([`owns_exp`]).
pub fn line(item: &ItemName, lines: Lines) -> Option<Vec<(String, String)>> {
    let (bundle, fires) = need(item, lines)?;
    let copy = number(item)?.to_string();
    Some(vec![
        (copy.clone(), copy),
        (bundle.to_string(), owns_exp(fires)),
    ])
}

/// The BoolExp true once Link owns any of `fires`' [`pouches`], which the
/// hook asks: listing them on every line would overflow its table.
pub fn owns_exp(fires: &ItemName) -> String {
    let row = NEEDS.iter().position(|(_, f)| *f == fires);
    format!("{IF}{}", row.expect("a row names what fires it"))
}

/// The BoolExp of each row's [`owns_exp`] in a seed with `lines`.
pub fn exps(lines: Lines) -> BTreeMap<String, Vec<Op>> {
    let needs = NEEDS.iter().filter_map(|(item, _)| need(item, lines));
    needs
        .map(|(_, fires)| (owns_exp(fires), owns(fires, lines)))
        .collect()
}

/// True once Link owns any pouch name that means owning `fires`.
pub fn owns(fires: &'static ItemName, lines: Lines) -> Vec<Op> {
    let pouches = pouches(fires, lines);
    shows::any(pouches.iter().map(|p| shows::owned(p.get())))
}

/// The rupee copies `drops` name, each once, in order.
pub fn copies<'a>(drops: impl Iterator<Item = &'a ItemName>) -> Vec<ItemName> {
    let mut copies: Vec<_> = drops.filter(|d| copied(d).is_some()).copied().collect();
    copies.sort();
    copies.dedup();
    copies
}

/// Writes each rupee copy: the seed's rupee's pack ([`without`]) under its
/// name, with that rupee's rows, so the game gives and names that rupee, as
/// a small key copy counts as a small key.
pub fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    copies: &[ItemName],
    lines: Lines,
) -> Result<()> {
    if copies.is_empty() {
        return Ok(());
    }
    let template = ActorPack::load(romfs, without(lines).get())?;
    let like = actor_path(&template.name);
    for copy in copies {
        let param = BymlDoc::parse(&raw(&template, &like)?)?;
        let file = CopyFile {
            path: actor_path(copy),
            doc: param,
            like: like.clone(),
        };
        write_clone(builder, &template, copy, [file])?;
        tables.copy_item(copy, &ItemName::of(&template.name))?;
    }
    Ok(())
}

/// Each Bombchu Bag, smallest first. The hook's refill reads a bag's size from
/// the end of its name, as it does the game's bags.
pub const BOMBCHU_BAGS: [&ItemName; 3] = [
    ours::name::BOMBCHU_BAG_SMALL,
    ours::name::BOMBCHU_BAG_MEDIUM,
    ours::name::BOMBCHU_BAG_LARGE,
];

/// What Link owns before a holder gives Bombchus in a seed with
/// `bombchus`: whatever caps them. Until then it gives what stands in
/// ([`without`]). Free Bombchus need nothing.
fn caps_bombchus(bombchus: Bombchus) -> Option<&'static ItemName> {
    match bombchus {
        Bombchus::BombBag => Some(item::BOMB_BAG_SMALL),
        Bombchus::Free => None,
        Bombchus::Bag => Some(BOMBCHU_BAG_SMALL),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [`pouches`], as names.
    fn names(fires: &'static ItemName, lines: Lines) -> Vec<&'static str> {
        pouches(fires, lines).iter().map(|p| p.get()).collect()
    }

    #[test]
    fn a_copy_is_as_long_as_its_ammo_and_one_per_kind() {
        let Some(_) = crate::game::dev_dump() else {
            return;
        };
        let copies: Vec<_> = NEEDS
            .iter()
            .map(|(a, _)| copy(a, Lines::widest(false)).unwrap())
            .collect();
        for ((ammo, _), c) in NEEDS.iter().zip(&copies) {
            assert!(c.len() >= ammo.len(), "{c} for {ammo}");
            assert_eq!(copied(c), Some(*ammo));
        }
        let unique: std::collections::HashSet<_> = copies.iter().collect();
        assert_eq!(unique.len(), copies.len());
        assert_eq!(copied(without(Lines::default())), None);
        assert_eq!(copy(item::HOOKSHOT, Lines::widest(false)), None);
    }

    #[test]
    fn a_line_gives_the_copy_until_link_owns_any_bow() {
        let Some(_) = crate::game::dev_dump() else {
            return;
        };
        let arrows = item::T_BOX_ARROW_BUNDLE_SMALL;
        let line = line(arrows, Lines::default()).unwrap();
        let fires = owns_exp(item::RANGE_BOW);
        let want = [("2", "2"), (arrows.get(), fires.as_str())];
        assert_eq!(line, want.map(|(d, p)| (d.to_owned(), p.to_owned())));
        assert!(copy(arrows, Lines::default()).unwrap().ends_with("02"));
        let bows = names(item::RANGE_BOW, Lines::default());
        assert!(bows.len() > 1, "the bow's line");
        let owned = shows::any(bows.iter().map(|&b| shows::owned(b)));
        assert_eq!(exps(Lines::default())[&fires], owned);
        assert_eq!(super::line(item::HOOKSHOT, Lines::default()), None);
    }

    #[test]
    fn a_bags_ammo_waits_for_the_bag_only_where_the_bag_is_shuffled() {
        needs_names!();
        let rows = [
            (item::T_BOX_DEKU_NUT_BUNDLE, item::NUT_BAG_SMALL),
            (item::DEKU_STICK_BUNDLE_SMALL, item::STICK_BAG_SMALL),
            (item::OBJ_DEKU_NUT, item::NUT_BAG_SMALL),
        ];
        for (ammo, bag) in rows {
            assert_eq!(need(ammo, Lines::default()), None, "{ammo}");
            assert_eq!(need(ammo, Lines::widest(false)), Some((ammo, bag)));
        }
        let nuts = Lines {
            nut_bag: true,
            ..Lines::default()
        };
        assert!(need(rows[0].0, nuts).is_some() && need(rows[1].0, nuts).is_none());
        // Arrows wait for the bow in every seed.
        assert!(need(item::T_BOX_ARROW_BUNDLE_SMALL, Lines::default()).is_some());
    }

    #[test]
    fn magic_jars_wait_for_any_item_that_turns_magic_on() {
        needs_names!();
        let jars = [
            item::OBJ_MAGIC_JAR_SMALL,
            item::OBJ_MAGIC_JAR_LARGE,
            item::TBOX_MAGIC_JAR_LARGE,
        ];
        let lines = |magic_meter, magic_apart, progressive| Lines {
            magic_meter,
            magic_apart,
            progressive,
            ..Lines::default()
        };
        // Apart, with first item and progressive off, with first item and on.
        let seeds = [
            (lines(true, true, false), true),
            (lines(false, false, false), false),
            (lines(true, false, true), false),
        ];
        for (seed, apart) in seeds {
            assert_eq!(pouches(METER, seed), givers(apart));
            for jar in jars {
                assert_eq!(need(jar, seed), Some((jar, METER)), "{jar}");
                // The game's swap checks one item: a chest drops the copy.
                assert_eq!(swap(jar, seed), None, "{jar}");
                assert_eq!(chest_copy(jar, seed), copy(jar, seed), "{jar}");
                assert!(chest_copy(jar, seed).is_some(), "{jar}");
            }
        }
        // Other ammo keeps the swap.
        let arrows = item::T_BOX_ARROW_BUNDLE_SMALL;
        assert!(swap(arrows, Lines::default()).is_some());
        assert_eq!(chest_copy(arrows, Lines::default()), None);
    }

    #[test]
    fn bombchus_wait_for_whatever_caps_them() {
        needs_names!();
        use crate::settings::Bombchus;
        let lines = |bombchus| Lines {
            bombchus,
            ..Lines::default()
        };
        let bundles = [
            item::BOMBCHU_BUNDLE_SMALL,
            item::BOMBCHU_BUNDLE_MEDIUM,
            item::BOMBCHU_BUNDLE_LARGE,
        ];
        for chus in bundles {
            let bomb_bag = need(chus, lines(Bombchus::BombBag));
            assert_eq!(bomb_bag, Some((chus, item::BOMB_BAG_SMALL)), "{chus}");
            let bag = need(chus, lines(Bombchus::Bag));
            assert_eq!(bag, Some((chus, BOMBCHU_BAG_SMALL)), "{chus}");
            assert_eq!(need(chus, lines(Bombchus::Free)), None, "{chus}");
        }
        // The game's own: Bombchus wait for the bomb bag, as bombs do.
        assert!(need(bundles[0], Lines::default()).is_some());
    }

    #[test]
    fn a_bombchu_prize_line_keys_on_what_caps_them() {
        let Some(_) = crate::game::dev_dump() else {
            return;
        };
        use crate::settings::Bombchus;
        let chus = item::BOMBCHU_BUNDLE_MEDIUM;
        let keyed = |bombchus| {
            let lines = Lines {
                bombchus,
                ..Lines::default()
            };
            Some(line(chus, lines)?.pop()?.1)
        };
        assert_eq!(
            keyed(Bombchus::BombBag),
            Some(owns_exp(item::BOMB_BAG_SMALL))
        );
        assert_eq!(keyed(Bombchus::Bag), Some(owns_exp(BOMBCHU_BAG_SMALL)));
        assert_eq!(keyed(Bombchus::Free), None);
    }
}
