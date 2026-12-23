//! The supplies that stand in for ammo Link can't fire yet
//! ([`zootr_hook::low`]): the pickup each is given as, its Bool, and the
//! rule the hook picks one by. Only a randomized seed has them, unless its
//! player asks for rupees ([`Lines::stand_ins`]).

use zootr_hook::low::{LOW, RULE_NAME, Rule, SUPPLIES};

use crate::ammo;
use crate::gamedata::got_flag;
use crate::known::{ItemName, item};
use crate::packs;
use crate::progressive::Lines;
use crate::settings::{Setting, Words};

/// Each supply's pickup and pouch name, in [`zootr_hook::low::SUPPLY`]'s
/// order. Its Bool is its pouch name's [`got_flag`], so whatever asks
/// for an item asks for it the same way. No pouch holds it. Each comes as
/// the pool's pack ([`packs::given`]), as Bombchus always do: a loose one is a
/// drop's.
const SUPPLY: [(&ItemName, &str, FiredBy); SUPPLIES] = [
    (item::BOMBCHU_BUNDLE_SMALL, "Lo0", FiredBy::Both),
    (item::OBJ_BOMB, "Lo1", FiredBy::Both),
    (
        item::OBJ_ARROW_BUNDLE_SMALL,
        "Lo2",
        FiredBy::Adult(Setting::BothAgesBow),
    ),
    (
        item::OBJ_DEKU_SEED,
        "Lo3",
        FiredBy::Child(Setting::BothAgesSlingshot),
    ),
    (item::OBJ_MAGIC_JAR_SMALL, "Lo4", FiredBy::Both),
    (item::OBJ_HEART, "Lo5", FiredBy::Both),
    (item::OBJ_DEKU_NUT, "Lo6", FiredBy::Both),
    (
        item::OBJ_DEKU_STICK,
        "Lo7",
        FiredBy::Child(Setting::BothAgesDekuSticks),
    ),
];

/// Which age fires a supply. One age's names the setting that lends it to
/// the other.
#[derive(Clone, Copy)]
enum FiredBy {
    Both,
    Child(Setting),
    Adult(Setting),
}

/// Each supply a seed with `lines` can give in place of ammo, and its
/// pouch name: none where rupees stand in.
pub fn supplies(lines: Lines) -> impl Iterator<Item = (&'static ItemName, &'static str)> {
    let packed = move |item: &'static ItemName| packs::given(lines.packs, item).unwrap_or(item);
    (SUPPLY.into_iter())
        .filter(move |_| lines.stand_ins)
        .map(move |(item, pouch, _)| (packed(item), pouch))
}

/// Whether `pouch` names a supply, which a flow asks its Bool.
pub fn is_supply(pouch: &str) -> bool {
    pouch.starts_with(LOW)
}

/// The Bools the hook sets, one for each supply.
pub fn flags(lines: Lines) -> impl Iterator<Item = String> {
    supplies(lines).map(|(_, pouch)| got_flag(pouch))
}

/// The rule the hook picks a supply by in a seed with the settings `on`.
pub fn rule(lines: Lines, on: &Words) -> Vec<(String, i64)> {
    let ages = |child: bool| {
        let closed = (SUPPLY.iter().enumerate()).filter(|(_, (.., by))| match *by {
            FiredBy::Both => false,
            FiredBy::Child(lent) => !child && !on.has(lent),
            FiredBy::Adult(lent) => child && !on.has(lent),
        });
        closed.fold(u8::MAX, |all, (i, _)| all & !(1 << i))
    };
    let rule = Rule {
        child: ages(true),
        adult: ages(false),
    };
    (lines.stand_ins)
        .then(|| (RULE_NAME.to_owned(), rule.pack().into()))
        .into_iter()
        .collect()
}

/// The hook's keyed line listing every supply, which each ammo line's
/// copy defers to ([`zootr_hook::low::LOW`]).
pub fn line(lines: Lines) -> Option<Vec<(String, String)>> {
    let supplies = supplies(lines).map(|(item, pouch)| (item.to_string(), pouch.to_owned()));
    // Found by its own name, then what it gives with him full on them all.
    let bottom = [LOW, ammo::without(lines).get()].map(|drop| (drop.to_owned(), LOW.to_owned()));
    (lines.stand_ins).then(|| bottom.into_iter().chain(supplies).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ounce_formats::murmur3;

    fn randomizer() -> Lines {
        Lines {
            stand_ins: true,
            ..Lines::default()
        }
    }

    #[test]
    fn the_hook_sets_the_bools_the_seed_writes() {
        let hashes = zootr_hook::low::SUPPLY.map(|s| s.low);
        let names: Vec<_> = flags(randomizer()).collect();
        let written: Vec<_> = names.iter().map(murmur3).collect();
        assert_eq!(written, hashes);
        assert_eq!(murmur3(RULE_NAME), zootr_hook::low::RULE);
        assert_eq!(murmur3(b"DungeonRoom"), zootr_hook::low::ROOM);
    }

    /// With Bombchus free he has room for them from the start, and a drop
    /// still waits for his first.
    #[test]
    fn bombchus_wait_for_the_first_he_finds() {
        if crate::game::dev_dump().is_none() {
            return;
        }
        let first = got_flag(item::BOMBCHU);
        assert_eq!(zootr_hook::low::SUPPLY[0].found_by, murmur3(first));
    }

    #[test]
    fn an_ages_own_ammo_is_low_for_that_age_alone() {
        let usable = |on: &[Setting]| {
            let on = on.iter().map(|s| s.to_string()).collect();
            let [(_, rule)] = &rule(randomizer(), &on)[..] else {
                panic!("one rule")
            };
            let rule = Rule::unpack(*rule as i32);
            [true, false].map(|child| {
                (0..SUPPLIES)
                    .filter(|&i| !rule.usable(i, child))
                    .collect::<Vec<_>>()
            })
        };
        // The child has no arrows, the adult no seeds or sticks.
        assert_eq!(usable(&[]), [vec![2], vec![3, 7]]);
        assert_eq!(usable(&[Setting::BothAgesBow]), [vec![], vec![3, 7]]);
        assert_eq!(usable(&[Setting::BothAgesSlingshot]), [vec![2], vec![7]]);
        for (.., by) in SUPPLY {
            let (FiredBy::Child(setting) | FiredBy::Adult(setting)) = by else {
                continue;
            };
            let section = crate::settings::def(setting).section;
            assert_eq!(section, crate::settings::place::BOTH_AGES.section);
        }
    }

    #[test]
    fn a_game_that_isnt_randomized_has_no_stand_ins() {
        let plain = Lines::default();
        assert_eq!(supplies(plain).count(), 0);
        assert_eq!(rule(plain, &Words::default()), []);
        assert_eq!(line(plain), None);
    }
}
