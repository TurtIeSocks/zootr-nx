//! The supplies that stand in for ammo Link can't fire yet
//! ([`zootr_hook::low`]): the pickup each is given as, its Bool, and the
//! rule the hook picks one by. Only a randomized seed has them, unless its
//! player asks for rupees ([`Lines::stand_ins`]).

use zootr_hook::low::{LOW, RULE_NAME, Rule, SUPPLIES};

use crate::ammo;
use crate::gamedata::IS_GET;
use crate::known::{Name, actor, item};
use crate::packs;
use crate::progressive::Lines;
use crate::settings::{Setting, Words};

/// Each supply's pickup and pouch name, in [`zootr_hook::low::SUPPLY`]'s
/// order. Its Bool goes by [`IS_GET`] and the pouch name, so whatever asks
/// for an item asks for it the same way. No pouch holds it. Each comes as
/// the pool's pack ([`packs::given`]), as Bombchus always do: a loose one is a
/// drop's.
const SUPPLY: [(&Name, &str); SUPPLIES] = [
    (item::BOMBCHU_BUNDLE_SMALL, "Lo0"),
    (actor::OBJ_BOMB, "Lo1"),
    (actor::OBJ_ARROW_BUNDLE_SMALL, "Lo2"),
    (actor::OBJ_DEKU_SEED, "Lo3"),
    (actor::OBJ_MAGIC_JAR_SMALL, "Lo4"),
    (actor::OBJ_HEART, "Lo5"),
    (actor::OBJ_DEKU_NUT, "Lo6"),
    (actor::OBJ_DEKU_STICK, "Lo7"),
];

/// The supplies one age fires alone, by place in [`SUPPLY`], each with
/// whether that's the child and the setting that lends it to the other.
const ONE_AGE: [(usize, bool, Setting); 3] = [
    (2, false, Setting::BothAgesBow),
    (3, true, Setting::BothAgesSlingshot),
    (7, true, Setting::BothAgesDekuSticks),
];

/// Each supply a seed with `lines` can give in place of ammo, and its
/// pouch name: none where rupees stand in.
pub(crate) fn supplies(lines: Lines) -> impl Iterator<Item = (&'static Name, &'static str)> {
    let packed = move |item: &'static Name| packs::given(lines.packs, item).unwrap_or(item);
    (SUPPLY.into_iter())
        .filter(move |_| lines.stand_ins)
        .map(move |(item, pouch)| (packed(item), pouch))
}

/// Whether `pouch` names a supply, which a flow asks its Bool.
pub(crate) fn is_supply(pouch: &str) -> bool {
    pouch.starts_with(LOW)
}

/// The Bools the hook sets, one for each supply.
pub(crate) fn flags(lines: Lines) -> impl Iterator<Item = String> {
    supplies(lines).map(|(_, pouch)| format!("{IS_GET}.{pouch}"))
}

/// The rule the hook picks a supply by in a seed with the settings `on`.
pub(crate) fn rule(lines: Lines, on: &Words) -> Vec<(String, i64)> {
    let ages = |child: bool| {
        let closed = ONE_AGE
            .iter()
            .filter(|(_, childs, lent)| *childs != child && !on.contains(lent.word()));
        closed.fold(u8::MAX, |all, (i, ..)| all & !(1 << i))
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
pub(crate) fn line(lines: Lines) -> Option<Vec<(String, String)>> {
    let supplies = supplies(lines).map(|(item, pouch)| (item.to_string(), pouch.to_owned()));
    // Found by its own name, then what it gives with him full on them all.
    let bottom = [LOW, ammo::without(lines).get()].map(|drop| (drop.to_owned(), LOW.to_owned()));
    (lines.stand_ins).then(|| bottom.into_iter().chain(supplies).collect())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::gamedata::Op;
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
        let written: Vec<_> = names.iter().map(|n| murmur3(n.as_bytes())).collect();
        assert_eq!(written, hashes);
        assert_eq!(murmur3(RULE_NAME.as_bytes()), zootr_hook::low::RULE);
        assert_eq!(murmur3(b"DungeonRoom"), zootr_hook::low::ROOM);
    }

    /// With Bombchus free he has room for them from the start, and a drop
    /// still waits for his first.
    #[test]
    fn bombchus_wait_for_the_first_he_finds() {
        if crate::game::dev_dump().is_none() {
            return;
        }
        let first = format!("{IS_GET}.{}", item::BOMBCHU);
        assert_eq!(
            zootr_hook::low::SUPPLY[0].found_by,
            murmur3(first.as_bytes())
        );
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
        for (_, _, setting) in ONE_AGE {
            assert!(
                crate::ageless::toggles::TOGGLES
                    .iter()
                    .any(|t| t.id == setting)
            );
        }
    }

    /// Whether `program` is true for a Link who owns `owned`.
    fn holds(program: &[Op], owned: &BTreeSet<String>) -> bool {
        let is = |h| {
            let hash = |p: &String| murmur3(format!("{IS_GET}.{p}").as_bytes());
            owned.iter().any(|p| hash(p) == h)
        };
        let mut stack: Vec<bool> = Vec::new();
        for &op in program {
            let term = match op {
                Op::Bool(h) => is(h),
                Op::Not => !stack.pop().unwrap(),
                Op::And => stack.pop().unwrap() & stack.pop().unwrap(),
                Op::Or => stack.pop().unwrap() | stack.pop().unwrap(),
                op => panic!("{op:?} in a step"),
            };
            stack.push(term);
        }
        stack.pop().unwrap()
    }

    /// What a chest dropping `item`'s copy gives, by the hook.
    fn chest(item: &str, owned: &BTreeSet<String>, lines: Lines) -> String {
        let keyed = [ammo::line(item, lines).unwrap(), line(lines).unwrap()];
        let copy = ammo::copy(item, lines).unwrap();
        let keyed: Vec<Vec<(&str, &str)>> = (keyed.iter())
            .map(|l| l.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect())
            .collect();
        let keyed: Vec<&[(&str, &str)]> = keyed.iter().map(Vec::as_slice).collect();
        let bytes = zootr_hook::encode(0, &[], &keyed, &[], &[], &[], None, &[], &[], 0, 0);
        let header = zootr_hook::Header::read(&bytes);
        let table = zootr_hook::Table::parse(&header, &bytes[zootr_hook::HEADER..]).unwrap();
        let (_, levels, _) = table.find(copy.as_bytes()).unwrap();
        let owns = |p: &[u8]| owned.iter().any(|o| o.as_bytes() == p);
        let given = zootr_hook::give(&table, levels, &owns).unwrap();
        String::from_utf8(given.to_vec()).unwrap()
    }

    /// A pot, a gift and a chest dealt the same ammo give the same thing,
    /// whatever Link is low on: the supply while he can't fire it, a
    /// rupee with him full on them all, and the ammo once he can.
    #[test]
    fn every_holder_gives_the_same_stand_in() {
        needs_names!();
        let lines = Lines::widest(false);
        let supplies: Vec<_> = supplies(lines).collect();
        for (item, fires) in ammo::NEEDS {
            let pouch = ammo::pouches(fires, lines)[0].to_string();
            let fired = [pouch, ammo::any(fires)];
            for low in [None].into_iter().chain((0..SUPPLIES).map(Some)) {
                for fires in [false, true] {
                    let mut owned: BTreeSet<String> =
                        low.map(|i| supplies[i].1.to_owned()).into_iter().collect();
                    owned.extend(fired.iter().filter(|_| fires).cloned());
                    let want = match (fires, low) {
                        (true, _) => item.get(),
                        (false, Some(i)) => supplies[i].0.get(),
                        (false, None) => ammo::without(lines).get(),
                    };
                    let steps = crate::shows::steps(item, lines).unwrap();
                    let stands: Vec<_> = (steps.iter())
                        .filter(|(_, program)| holds(program, &owned))
                        .map(|(shows, _)| *shows)
                        .collect();
                    assert_eq!(stands, [want], "a pot of {item}");
                    let gift = crate::gifts::levels::owned_level(item, &owned, lines);
                    assert_eq!(gift, want, "a gift of {item}");
                    assert_eq!(chest(item, &owned, lines), want, "a chest of {item}");
                }
            }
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
