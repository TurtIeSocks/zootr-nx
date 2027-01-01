//! What a holder of a line's level or of ammo shows as Link's pouch grows:
//! the level after the highest he owns, the top once he owns the one below
//! it, and ammo's red rupee until he owns what fires it, as the chains and
//! the hook give. Which holder can't ask the pouch itself, and so needs a
//! placement per step, is the feature that places it: the edits these steps
//! need are its own, in the crate that changes the game.

use anyhow::Result;
use ounce_formats::murmur3;

use crate::gamedata::{GameData, Op, got_flag};
use crate::known::ItemName;
use crate::world::Presence;
use crate::{ammo, low, progressive};

/// A placement's instance name, which an event binds it by.
pub const NAME: &str = "Name";

/// What a holder of `item` gives as Link's pouch grows, lowest first, each
/// with the program that's true while it's the one. `None` when it always
/// gives `item`.
pub fn steps(
    item: &ItemName,
    lines: progressive::Lines,
) -> Option<Vec<(&'static ItemName, Vec<Op>)>> {
    if let Some((bundle, fires)) = ammo::need(item, lines) {
        let owns = ammo::owns(fires, lines);
        // The bottom stands while no supply's Bool is set, not by a Bool of
        // its own: it's there even before the hook has set any.
        let without = not(owns.clone());
        let supplies: Vec<_> = low::supplies(lines).collect();
        let none = supplies.iter().map(|(_, pouch)| not(owned(pouch)));
        let bottom = all([without.clone()].into_iter().chain(none));
        let low =
            (supplies.iter()).map(|(item, pouch)| (*item, and(without.clone(), owned(pouch))));
        return Some(
            [(ammo::without(lines), bottom)]
                .into_iter()
                .chain(low)
                .chain([(bundle, owns)])
                .collect(),
        );
    }
    let line = lines.climbs(item)?;
    let owns: Vec<_> = line.iter().map(|(_, pouch)| owned(pouch.get())).collect();
    let top = line.len() - 1;
    let program = |k: usize| match k {
        k if k == top => or(owns[top - 1].clone(), owns[top].clone()),
        0 => all(owns.iter().cloned().map(not)),
        k => and(owns[k - 1].clone(), all(owns[k..].iter().cloned().map(not))),
    };
    let steps = line.iter().enumerate();
    Some(steps.map(|(k, (level, _))| (*level, program(k))).collect())
}

/// What a holder that names one actor shows of `item`: its first step when
/// it's shown a step at a time, since no single spot can name another.
pub fn shown(item: &ItemName, lines: progressive::Lines) -> &ItemName {
    steps(item, lines).map_or(item, |steps| steps[0].0)
}

pub fn owned(pouch: &str) -> Vec<Op> {
    by_name(&got_flag(pouch), Op::Bool)
}

/// Push the entry `name`, a Bool or a BoolExp as `op` says.
pub fn by_name(name: &str, op: fn(u32) -> Op) -> Vec<Op> {
    vec![op(murmur3(name))]
}

pub fn not(mut a: Vec<Op>) -> Vec<Op> {
    a.push(Op::Not);
    a
}

pub fn join(mut a: Vec<Op>, b: Vec<Op>, op: Op) -> Vec<Op> {
    a.extend(b);
    a.push(op);
    a
}

pub fn and(a: Vec<Op>, b: Vec<Op>) -> Vec<Op> {
    join(a, b, Op::And)
}

pub fn or(a: Vec<Op>, b: Vec<Op>) -> Vec<Op> {
    join(a, b, Op::Or)
}

pub fn all(terms: impl Iterator<Item = Vec<Op>>) -> Vec<Op> {
    terms.reduce(and).unwrap_or_default()
}

pub fn any(terms: impl Iterator<Item = Vec<Op>>) -> Vec<Op> {
    terms.reduce(or).unwrap_or_default()
}

/// Whether the gate `own` holds.
pub fn read(own: &Presence, gd: &GameData) -> Result<Vec<Op>> {
    let read = vec![Op::read(gd, &own.flag)?];
    Ok(if own.negated { not(read) } else { read })
}

/// The program `program`, also needing the holder's own gate `own`, if any.
pub fn within(own: Option<&Presence>, program: Vec<Op>, gd: &GameData) -> Result<Vec<Op>> {
    Ok(match own {
        Some(own) => and(read(own, gd)?, program),
        None => program,
    })
}

/// The instance name step `k`'s placement goes by, given its holder's:
/// the holder's own for step 0.
pub fn instance(name: &str, k: usize) -> String {
    match k {
        0 => name.to_owned(),
        k => format!("{name}_Step{k}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamedata::{GameData, got_key};
    use crate::known::item;

    fn read(program: &[Op]) -> String {
        let name = |h: u32| {
            let pouches = progressive::LINES.iter().flat_map(|l| l.iter());
            let magic = crate::ammo::givers(false).iter().map(|g| g.get());
            (pouches.map(|(_, p)| p.get()).chain(magic))
                .find(|p| got_key(p) == h)
                .unwrap_or("?")
                .to_owned()
        };
        let mut stack: Vec<String> = Vec::new();
        for &ins in program {
            let term = match ins {
                Op::Bool(h) | Op::Exp(h) => name(h),
                Op::IntIs(h, n) => format!("{} == {n}", name(h)),
                Op::IntAbove(h, n) => format!("{} > {n}", name(h)),
                Op::Not => format!("!{}", stack.pop().unwrap()),
                Op::And | Op::Or => {
                    let (b, a) = (stack.pop().unwrap(), stack.pop().unwrap());
                    let op = if ins == Op::And { "&" } else { "|" };
                    format!("({a} {op} {b})")
                }
            };
            stack.push(term);
        }
        stack.pop().unwrap()
    }

    fn shown(item: &ItemName, progressive: bool) -> Vec<(&'static ItemName, String)> {
        let lines = progressive::Lines {
            progressive,
            ..Default::default()
        };
        let steps = steps(item, lines).unwrap();
        steps.into_iter().map(|(s, p)| (s, read(&p))).collect()
    }

    #[test]
    fn a_line_shows_the_level_after_the_highest_owned() {
        // Names resolve from the dump.
        let Some(_) = crate::game::dev_dump() else {
            return;
        };
        let (hook, long) = (item::HOOKSHOT, item::LONGSHOT);
        assert_eq!(
            shown(long, true),
            [
                (hook, format!("(!{hook} & !{long})")),
                (long, format!("({hook} | {long})")),
            ]
        );
        let [bracelet, silver, gold] = [
            item::ARMOR_CHILD_GAUNTLET_GORON,
            item::ARMOR_ADULT_GAUNTLET_SILVER,
            item::ARMOR_ADULT_GAUNTLET_GOLD,
        ];
        let strength = shown(item::GAUNTLET_SILVER, true);
        let shows: Vec<_> = strength.iter().map(|(s, _)| *s).collect();
        assert_eq!(
            shows,
            [
                item::GAUNTLET_GORON,
                item::GAUNTLET_SILVER,
                item::GAUNTLET_GOLD
            ]
        );
        assert_eq!(
            strength[0].1,
            format!("((!{bracelet} & !{silver}) & !{gold})")
        );
        assert_eq!(
            strength[1].1,
            format!("({bracelet} & (!{silver} & !{gold}))")
        );
        assert_eq!(strength[2].1, format!("({silver} | {gold})"));
    }

    #[test]
    fn ammo_shows_a_red_rupee_until_link_owns_what_fires_it() {
        let Some(_) = crate::game::dev_dump() else {
            return;
        };
        let bow = item::WEAPON_RANGE_BOW.get();
        let (medium, large) = (item::QUIVER_MEDIUM.get(), item::QUIVER_LARGE.get());
        let owns = format!("(({bow} | {medium}) | {large})");
        for progressive in [false, true] {
            let arrows = item::T_BOX_ARROW_BUNDLE_SMALL;
            assert_eq!(
                shown(arrows, progressive),
                [
                    (ammo::without(Default::default()), format!("!{owns}")),
                    (arrows, owns.clone())
                ]
            );
        }
    }

    /// Any item that turns magic on shows the jar, the meter's own among
    /// them where magic comes with the first item.
    #[test]
    fn a_magic_jar_shows_a_red_rupee_until_link_owns_any_magic() {
        let Some(_) = crate::game::dev_dump() else {
            return;
        };
        let jar = item::OBJ_MAGIC_JAR_SMALL;
        let shown = shown(jar, false);
        let steps: Vec<_> = shown.iter().map(|(s, _)| *s).collect();
        assert_eq!(steps, [ammo::without(Default::default()), jar]);
        let made = |g: &&&crate::known::ItemName| !crate::known::is_ours(g);
        for giver in crate::ammo::givers(false).iter().filter(made) {
            assert!(shown[1].1.contains(giver.get()), "{giver}: {}", shown[1].1);
        }
    }

    #[test]
    fn a_plain_item_or_a_level_without_progressive_items_has_no_steps() {
        let Some(_) = crate::game::dev_dump() else {
            return;
        };
        assert!(steps(item::LONGSHOT, Default::default()).is_none());
        assert!(steps(item::HOVER_BOOT, crate::progressive::Lines::climbing()).is_none());
    }

    #[test]
    fn every_pouch_a_step_reads_has_an_is_get_bool() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let lines = progressive::LINES.iter().flat_map(|l| l.iter());
        let widest = progressive::Lines::widest(false);
        let fired = (ammo::NEEDS.iter()).flat_map(|(_, f)| ammo::pouches(f, widest));
        let made = |p: &&crate::known::ItemName| !crate::known::is_ours(p);
        for pouch in lines.map(|&(_, p)| p).chain(fired).filter(made) {
            let name = got_flag(pouch);
            assert_eq!(Op::read(&gd, &name).ok(), owned(pouch).pop(), "{name}");
        }
    }
}
