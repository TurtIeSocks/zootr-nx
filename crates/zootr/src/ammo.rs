//! Resources a check gives only once Link has what uses them: ammo, and
//! magic jars once he has a magic meter.

use anyhow::Result;
use ounce_formats::{ActorPack, BymlDoc, ModBuilder, Romfs};
use zootr_hook::ANY_MAGIC;

use crate::bombchu_bags;
use crate::checks::Swap;
use crate::copies::MADE;
use crate::known::{Name, actor, item};
use crate::magic::meter::METER;
use crate::progressive::{self, Lines};
use crate::standins::{Tables, actor_path, raw, write_clone};

/// Each resource and what fires it. A starter bag's rows count only in a
/// seed that shuffles the bag ([`need`]). The magic jars' name the Magic
/// Meter for any item that turns magic on ([`pouches`]), which every seed
/// holds back. The Bombchu rows name the Bombchu Bag for whatever
/// caps Bombchus in the seed ([`crate::bombchus::fires`]). A chest's
/// bundle and the loose one a pot, crate or grass drops are apart: each
/// needs its row.
pub const NEEDS: [(&Name, &Name); 18] = [
    (item::BOMB_BUNDLE_SMALL, item::BOMB_BAG_SMALL),
    (actor::T_BOX_ARROW_BUNDLE_SMALL, item::RANGE_BOW),
    (actor::T_BOX_ARROW_BUNDLE_MEDIUM, item::RANGE_BOW),
    (actor::T_BOX_ARROW_BUNDLE_LARGE, item::RANGE_BOW),
    (actor::OBJ_ARROW_BUNDLE_SMALL, item::RANGE_BOW),
    (actor::T_BOX_DEKU_SEED_BUNDLE, item::RANGE_SLING_SHOT),
    (actor::OBJ_DEKU_SEED, item::RANGE_SLING_SHOT),
    (actor::T_BOX_DEKU_NUT_BUNDLE, item::NUT_BAG_SMALL),
    (actor::OBJ_DEKU_NUT, item::NUT_BAG_SMALL),
    (item::DEKU_STICK_BUNDLE_SMALL, item::STICK_BAG_SMALL),
    (actor::OBJ_DEKU_STICK, item::STICK_BAG_SMALL),
    (item::BOMBCHU_BUNDLE_SMALL, bombchu_bags::SMALL),
    (item::BOMBCHU_BUNDLE_MEDIUM, bombchu_bags::SMALL),
    (item::BOMBCHU_BUNDLE_LARGE, bombchu_bags::SMALL),
    (actor::OBJ_BOMB, item::BOMB_BAG_SMALL),
    (actor::OBJ_MAGIC_JAR_SMALL, METER),
    (actor::OBJ_MAGIC_JAR_LARGE, METER),
    (actor::TBOX_MAGIC_JAR_LARGE, METER),
];
/// Given instead until then, as the Gerudo Training Ground's chests do.
pub const WITHOUT: &Name = actor::T_BOX_RUPEE_RED;

/// `item`'s row, if it's a resource `lines`' seed holds back: one whose
/// firing item the seed has ([`Lines::has`]), or a magic jar.
pub fn need(item: &str, lines: Lines) -> Option<(&'static Name, &'static Name)> {
    let &(ammo, fires) = NEEDS.iter().find(|(i, _)| *i == item)?;
    let fires = match fires == bombchu_bags::SMALL {
        true => crate::bombchus::fires(lines.bombchus)?,
        false => fires,
    };
    (by_magic(fires) || lines.has(fires)).then_some((ammo, fires))
}

/// Whether a row naming `fires` waits for any item that turns magic on.
fn by_magic(fires: &Name) -> bool {
    *fires == *METER
}

/// A chest holding `item` drops it once Link has what it needs. The game's
/// swap checks one item, so a magic jar has none ([`chest_copy`]).
pub fn swap(item: &str, lines: Lines) -> Option<Swap> {
    need(item, lines)
        .filter(|(_, fires)| !by_magic(fires))
        .map(|(then, check)| Swap {
            check: check.get(),
            then: then.get(),
        })
}

/// The Red Rupee copy a chest holding a magic jar drops in place of a
/// swap, as a prize chest does: the hook gives the jar once Link has a
/// magic meter ([`line`]).
pub fn chest_copy(item: &str, lines: Lines) -> Option<String> {
    need(item, lines).filter(|(_, fires)| by_magic(fires))?;
    copy(item, lines)
}

/// The pouch names owning any of which means owning `fires` in a seed with
/// `lines`: its line's, every item that turns magic on for the Magic
/// Meter's rows, or `fires` itself outside every line.
pub fn pouches(fires: &'static Name, lines: Lines) -> Vec<&'static Name> {
    if by_magic(fires) {
        return crate::magic::givers(lines.magic_apart).to_vec();
    }
    match progressive::line(fires.get()) {
        Some(line) => line.iter().map(|&(_, pouch)| pouch).collect(),
        None => vec![fires],
    }
}

/// What follows [`MADE`] in a Red Rupee copy's name.
const COPY: &str = "Ammo";

/// The Red Rupee copy a minigame prize chest drops for `item`, a chest of
/// a minigame being no substitute chest, and a chest holding a magic jar
/// ([`chest_copy`]). The hook swaps it for `item` once
/// Link owns what fires it ([`line`]). As long as `item`'s name, since the
/// hook writes the swap over the drop's string.
pub fn copy(item: &str, lines: Lines) -> Option<String> {
    need(item, lines)?;
    let k = NEEDS.iter().position(|(a, _)| *a == item)?;
    let base = format!("{MADE}{COPY}");
    let width = item.len().saturating_sub(base.len()).max(1);
    Some(format!("{base}{k:0>width$}"))
}

/// The ammo `name` is the Red Rupee copy of, if it's one.
pub fn copied(name: &str) -> Option<&'static str> {
    let of = NEEDS
        .iter()
        .find(|(a, _)| copy(a, Lines::widest(false)).is_some_and(|c| c == name));
    of.map(|(a, _)| a.get())
}

/// The hook's keyed line for a chest dropping `item`'s copy in a seed with
/// `lines`: its copy, then `item` once Link owns any pouch name that fires
/// it. The copy's own pouch name is the first of those, so the level after
/// it is the ammo. A magic jar's waits on [`ANY_MAGIC`], which the hook
/// owns once Link has a magic meter: listing every item that turns magic
/// on would overflow the table.
pub fn line(item: &str, lines: Lines) -> Option<Vec<(String, String)>> {
    let (bundle, fires) = need(item, lines)?;
    let fired: Vec<String> = match by_magic(fires) {
        true => vec![ANY_MAGIC.to_owned()],
        false => pouches(fires, lines)
            .iter()
            .map(|p| p.to_string())
            .collect(),
    };
    let bottom = (copy(item, Lines::widest(false))?, fired.first()?.clone());
    let levels = fired.iter().map(|p| (bundle.to_string(), p.clone()));
    Some([bottom].into_iter().chain(levels).collect())
}

/// The Red Rupee copies `drops` name, each once, in order.
pub fn copies<'a>(drops: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut copies: Vec<String> = drops
        .filter(|d| copied(d).is_some())
        .map(str::to_owned)
        .collect();
    copies.sort();
    copies.dedup();
    copies
}

/// Writes each Red Rupee copy: the Red Rupee's pack under its name, with
/// the Red Rupee's rows, so the game gives and names a Red Rupee, as a
/// small key copy counts as a small key.
pub fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    copies: &[String],
) -> Result<()> {
    if copies.is_empty() {
        return Ok(());
    }
    let template = ActorPack::load(romfs, WITHOUT.get())?;
    let like = actor_path(&template.name);
    for copy in copies {
        let param = BymlDoc::parse(&raw(&template, &like)?)?;
        write_clone(
            builder,
            &template,
            copy,
            [(actor_path(copy), param, like.clone())],
        )?;
        tables.copy_item(copy, &template.name)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [`pouches`], as names.
    fn names(fires: &'static Name, lines: Lines) -> Vec<&'static str> {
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
            assert_eq!(copied(c), Some(ammo.get()));
        }
        let unique: std::collections::HashSet<_> = copies.iter().collect();
        assert_eq!(unique.len(), copies.len());
        assert_eq!(copied(WITHOUT.get()), None);
        assert_eq!(copy(item::HOOKSHOT.get(), Lines::widest(false)), None);
    }

    #[test]
    fn a_line_gives_the_copy_until_link_owns_any_bow() {
        let Some(_) = crate::game::dev_dump() else {
            return;
        };
        let arrows = actor::T_BOX_ARROW_BUNDLE_SMALL.get();
        let line = line(arrows, Lines::default()).unwrap();
        let bows = names(item::RANGE_BOW, Lines::default());
        assert!(bows.len() > 1, "the bow's line");
        assert_eq!(
            line[0],
            (copy(arrows, Lines::default()).unwrap(), bows[0].to_owned())
        );
        let rest: Vec<_> = line[1..]
            .iter()
            .map(|(d, p)| (d.as_str(), p.as_str()))
            .collect();
        let want: Vec<_> = bows.iter().map(|&p| (arrows, p)).collect();
        assert_eq!(rest, want);
        assert_eq!(super::line(item::HOOKSHOT.get(), Lines::default()), None);
    }

    #[test]
    fn a_bags_ammo_waits_for_the_bag_only_where_the_bag_is_shuffled() {
        needs_names!();
        let rows = [
            (actor::T_BOX_DEKU_NUT_BUNDLE, item::NUT_BAG_SMALL),
            (item::DEKU_STICK_BUNDLE_SMALL, item::STICK_BAG_SMALL),
            (actor::OBJ_DEKU_NUT, item::NUT_BAG_SMALL),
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
        assert!(need(actor::T_BOX_ARROW_BUNDLE_SMALL, Lines::default()).is_some());
    }

    #[test]
    fn magic_jars_wait_for_any_item_that_turns_magic_on() {
        needs_names!();
        let jars = [
            actor::OBJ_MAGIC_JAR_SMALL,
            actor::OBJ_MAGIC_JAR_LARGE,
            actor::TBOX_MAGIC_JAR_LARGE,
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
            assert_eq!(pouches(METER, seed), crate::magic::givers(apart));
            for jar in jars {
                assert_eq!(need(jar, seed), Some((jar, METER)), "{jar}");
                // The game's swap checks one item: a chest drops the copy.
                assert_eq!(swap(jar, seed), None, "{jar}");
                assert_eq!(chest_copy(jar, seed), copy(jar, seed), "{jar}");
                assert!(chest_copy(jar, seed).is_some(), "{jar}");
            }
        }
        // A chest's keyed line waits on the meter itself.
        let jar = actor::OBJ_MAGIC_JAR_SMALL;
        let keyed = line(jar, Lines::default()).unwrap();
        let want = [
            (copy(jar, Lines::default()).unwrap(), ANY_MAGIC.to_owned()),
            (jar.to_string(), ANY_MAGIC.to_owned()),
        ];
        assert_eq!(keyed, want);
        // Other ammo keeps the swap.
        let arrows = actor::T_BOX_ARROW_BUNDLE_SMALL;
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
            assert_eq!(bag, Some((chus, bombchu_bags::SMALL)), "{chus}");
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
        let chus = item::BOMBCHU_BUNDLE_MEDIUM.get();
        let keyed = |bombchus| {
            let lines = Lines {
                bombchus,
                ..Lines::default()
            };
            let line = line(chus, lines)?;
            Some(line.into_iter().map(|(_, p)| p).collect::<Vec<_>>())
        };
        let bomb_bags = names(item::BOMB_BAG_SMALL, Lines::default());
        let chu_bags = names(bombchu_bags::SMALL, Lines::default());
        fn want<'a>(bags: &[&'a str]) -> Vec<&'a str> {
            [&bags[..1], bags].concat()
        }
        assert_eq!(keyed(Bombchus::BombBag).unwrap(), want(&bomb_bags));
        assert_eq!(keyed(Bombchus::Bag).unwrap(), want(&chu_bags));
        assert_eq!(keyed(Bombchus::Free), None);
    }

    /// Arrows and seeds wait for their weapon whatever holds them: every
    /// ammo item a check holds in the game has its row.
    #[test]
    fn every_ammo_a_check_holds_has_a_row() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut checks = crate::checks::all(&romfs).unwrap();
        checks.extend(crate::pickups::every(&romfs).unwrap());
        let mut held: Vec<_> = checks.iter().map(|c| c.item.as_str()).collect();
        held.sort();
        held.dedup();
        let ammo: Vec<_> = (held.into_iter())
            .filter(|i| {
                let item = crate::items::get(&romfs, i).unwrap();
                item.is_some_and(|it| it.category() == "ammo")
            })
            .collect();
        assert!(ammo.contains(&actor::OBJ_ARROW_BUNDLE_SMALL.get()));
        for i in ammo {
            assert!(need(i, Lines::widest(false)).is_some(), "{i} has no row");
        }
    }
}
