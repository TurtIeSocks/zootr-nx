//! What a holder of a line's level or of ammo shows as Link's pouch grows:
//! the level after the highest he owns, the top once he owns the one below
//! it, and ammo's red rupee until he owns what fires it, as the chains and
//! the hook give. A holder that can't ask the pouch itself places each step
//! on its spot, standing while that step's program holds: a shop slot
//! (`shops::steps`) or a pickup (`pickups::steps`).

use std::collections::HashMap;

use anyhow::{Context, Result};
use ounce_formats::{Byml, murmur3};

use crate::checks::{self, hash_of};
use crate::gamedata::{GameData, IS_GET, Op};
use crate::known::field;
use crate::world::Presence;
use crate::{ammo, low, progressive};

/// A placement's instance name, which an event binds it by.
pub(crate) const NAME: &str = "Name";

/// What a holder of `item` gives as Link's pouch grows, lowest first, each
/// with the program that's true while it's the one. `None` when it always
/// gives `item`.
pub(crate) fn steps(
    item: &str,
    progressive: progressive::Lines,
) -> Option<Vec<(&'static str, Vec<Op>)>> {
    if let Some((bundle, fires)) = ammo::need(item, progressive) {
        let owns = ammo::owns(fires, progressive);
        // The bottom stands while no supply's Bool is set, not by a Bool of
        // its own: it's there even before the hook has set any.
        let without = not(owns.clone());
        let supplies: Vec<_> = low::supplies(progressive).collect();
        let none = supplies.iter().map(|(_, pouch)| not(owned(pouch)));
        let bottom = all([without.clone()].into_iter().chain(none));
        let low =
            (supplies.iter()).map(|(item, pouch)| (item.get(), and(without.clone(), owned(pouch))));
        return Some(
            [(ammo::without(progressive).get(), bottom)]
                .into_iter()
                .chain(low)
                .chain([(bundle.get(), owns)])
                .collect(),
        );
    }
    let line = progressive.climbs(item)?;
    let owns: Vec<_> = line.iter().map(|(_, pouch)| owned(pouch.get())).collect();
    let top = line.len() - 1;
    let program = |k: usize| match k {
        k if k == top => or(owns[top - 1].clone(), owns[top].clone()),
        0 => all(owns.iter().cloned().map(not)),
        k => and(owns[k - 1].clone(), all(owns[k..].iter().cloned().map(not))),
    };
    let steps = line.iter().enumerate();
    Some(
        steps
            .map(|(k, (level, _))| (level.get(), program(k)))
            .collect(),
    )
}

/// What a holder that names one actor shows of `item`: its first step when
/// it's shown a step at a time, since no single spot can name another.
pub(crate) fn shown(item: &str, progressive: progressive::Lines) -> &str {
    steps(item, progressive).map_or(item, |steps| steps[0].0)
}

pub(crate) fn owned(pouch: &str) -> Vec<Op> {
    by_name(&format!("{IS_GET}.{pouch}"), Op::Bool)
}

/// Push the entry `name`, a Bool or a BoolExp as `op` says.
pub(crate) fn by_name(name: &str, op: fn(u32) -> Op) -> Vec<Op> {
    vec![op(murmur3(name.as_bytes()))]
}

pub(crate) fn not(mut a: Vec<Op>) -> Vec<Op> {
    a.push(Op::Not);
    a
}

pub(crate) fn join(mut a: Vec<Op>, b: Vec<Op>, op: Op) -> Vec<Op> {
    a.extend(b);
    a.push(op);
    a
}

pub(crate) fn and(a: Vec<Op>, b: Vec<Op>) -> Vec<Op> {
    join(a, b, Op::And)
}

pub(crate) fn or(a: Vec<Op>, b: Vec<Op>) -> Vec<Op> {
    join(a, b, Op::Or)
}

pub(crate) fn all(terms: impl Iterator<Item = Vec<Op>>) -> Vec<Op> {
    terms.reduce(and).unwrap_or_default()
}

pub(crate) fn any(terms: impl Iterator<Item = Vec<Op>>) -> Vec<Op> {
    terms.reduce(or).unwrap_or_default()
}

/// The placement of step `k` copied from placement `of`. Step 0 is the
/// placement itself.
pub(crate) const fn copy_hash(of: u64, k: usize) -> u64 {
    match k {
        0 => of,
        // splitmix64, so a copy landing on another placement's hash is
        // vanishingly unlikely.
        k => {
            let mut z = of ^ (k as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^ (z >> 31)
        }
    }
}

/// Give a copied placement its own hash, in each field that holds it.
pub(crate) fn rehash(actor: &mut Byml, hash: u64) -> Result<()> {
    let map = actor.as_mut_map()?;
    map.insert("Hash".into(), Byml::U64(hash));
    let phive = map.get_mut("Phive").and_then(|p| p.as_mut_map().ok());
    let placement = phive.and_then(|p| p.get_mut("Placement")?.as_mut_map().ok());
    if let Some(p) = placement.filter(|p| p.contains_key("ID")) {
        p.insert("ID".into(), Byml::U64(hash));
    }
    Ok(())
}

/// The program `program`, also needing the holder's own gate `own`, if any.
pub(crate) fn within(own: Option<&Presence>, program: Vec<Op>, gd: &GameData) -> Result<Vec<Op>> {
    let Some(p) = own else {
        return Ok(program);
    };
    let read = vec![Op::read(gd, &p.flag)?];
    Ok(and(if p.negated { not(read) } else { read }, program))
}

/// Copy in each step's placement past its holder's own, `copies` by the
/// placement each copies. Whether `root`, a map's doc, gained any.
pub(crate) fn copy_in(root: &mut Byml, copies: &[(u64, u64)]) -> Result<bool> {
    let Some(list) = actors(root)? else {
        return Ok(false);
    };
    let mut new = Vec::new();
    for &(of, hash) in copies {
        if let Some(actor) = list.iter().find(|a| hash_of(a) == Some(of)) {
            let mut copy = actor.clone();
            rehash(&mut copy, hash)?;
            new.push(copy);
        }
    }
    let gained = !new.is_empty();
    list.extend(new);
    Ok(gained)
}

/// The instance name step `k`'s placement goes by, given its holder's:
/// the holder's own for step 0.
pub(crate) fn instance(name: &str, k: usize) -> String {
    match k {
        0 => name.to_owned(),
        k => format!("{name}_Step{k}"),
    }
}

/// Give each step's placement in `steps` (its step, by hash) its own
/// instance name. Whether `root`, a map's doc, changed.
pub(crate) fn name_apart(root: &mut Byml, steps: &HashMap<u64, usize>) -> Result<bool> {
    let Some(list) = actors(root)? else {
        return Ok(false);
    };
    let mut changed = false;
    for actor in list.iter_mut() {
        if let Some(&k) = hash_of(actor).and_then(|h| steps.get(&h)) {
            let map = actor.as_mut_map()?;
            let name = map.get(NAME).and_then(|n| n.as_string().ok());
            let name = instance(name.context("a named step has no Name")?, k);
            map.insert(NAME.into(), Byml::String(name.into()));
            changed = true;
        }
    }
    Ok(changed)
}

/// Gate each step's placement on its BoolExp, `gates` by its hash, in place
/// of any gate it had. Read eagerly: the get of a lying step turns its own
/// gate off (the rung's IsGet, the stand-in's take), and a lazy gate then
/// took the actor away mid-get and froze Link (#1769). Eager still swaps
/// live. A step whose actor `lazy` names is read lazily all the same.
/// Whether `root`, a map's doc, changed.
pub(crate) fn gate(
    root: &mut Byml,
    gates: &HashMap<u64, String>,
    lazy: impl Fn(&str) -> bool,
) -> Result<bool> {
    let Some(list) = actors(root)? else {
        return Ok(false);
    };
    let mut changed = false;
    for actor in list.iter_mut() {
        if let Some(gate) = hash_of(actor).and_then(|h| gates.get(&h)) {
            actor.as_mut_map()?.remove("Presence");
            let read = match checks::str_field(actor, checks::GYAML).is_some_and(&lazy) {
                true => checks::gate,
                false => checks::gate_eager,
            };
            read(actor, gate, false)?;
            changed = true;
        }
    }
    Ok(changed)
}

/// Point each of `flags`' placements' presence at its flag, watched as
/// before. Whether `root`, a map's doc, changed.
pub(crate) fn repoint(root: &mut Byml, flags: &HashMap<u64, String>) -> Result<bool> {
    let Some(list) = actors(root)? else {
        return Ok(false);
    };
    let mut changed = false;
    for actor in list.iter_mut() {
        let Some(hash) = hash_of(actor) else {
            continue;
        };
        if let Some(flag) = flags.get(&hash) {
            let presence = actor.as_mut_map()?.get_mut("Presence");
            let presence = presence.with_context(|| format!("{hash} isn't gated"))?;
            let name = field::FLAG_NAME.get().into();
            presence
                .as_mut_map()?
                .insert(name, Byml::String(flag.as_str().into()));
            changed = true;
        }
    }
    Ok(changed)
}

/// A map's placements, if it has any.
fn actors(root: &mut Byml) -> Result<Option<&mut Vec<Byml>>> {
    match root.as_mut_map()?.get_mut("Actors") {
        Some(list) => Ok(Some(list.as_mut_array()?)),
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamedata::GameData;
    use crate::known::{actor, item};

    fn read(program: &[Op]) -> String {
        let name = |h: u32| {
            let pouches = progressive::LINES.iter().flat_map(|l| l.iter());
            let magic = crate::magic::givers(false).iter().map(|g| g.get());
            (pouches.map(|(_, p)| p.get()).chain(magic))
                .find(|p| murmur3(format!("{IS_GET}.{p}").as_bytes()) == h)
                .unwrap_or("?")
                .to_owned()
        };
        let mut stack: Vec<String> = Vec::new();
        for &ins in program {
            let term = match ins {
                Op::Bool(h) | Op::Exp(h) => name(h),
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

    fn shown(item: &str, progressive: bool) -> Vec<(&'static str, String)> {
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
        let (hook, long) = (item::HOOKSHOT.get(), item::LONGSHOT.get());
        assert_eq!(
            shown(long, true),
            [
                (hook, format!("(!{hook} & !{long})")),
                (long, format!("({hook} | {long})")),
            ]
        );
        let [bracelet, silver, gold] = [
            actor::ARMOR_CHILD_GAUNTLET_GORON,
            actor::ARMOR_ADULT_GAUNTLET_SILVER,
            actor::ARMOR_ADULT_GAUNTLET_GOLD,
        ];
        let strength = shown(item::GAUNTLET_SILVER.get(), true);
        let shows: Vec<_> = strength.iter().map(|(s, _)| *s).collect();
        assert_eq!(
            shows,
            [
                item::GAUNTLET_GORON,
                item::GAUNTLET_SILVER,
                item::GAUNTLET_GOLD
            ]
            .map(|n| n.get())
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
        let bow = actor::WEAPON_RANGE_BOW.get();
        let (medium, large) = (item::QUIVER_MEDIUM.get(), item::QUIVER_LARGE.get());
        let owns = format!("(({bow} | {medium}) | {large})");
        for progressive in [false, true] {
            let arrows = actor::T_BOX_ARROW_BUNDLE_SMALL.get();
            assert_eq!(
                shown(arrows, progressive),
                [
                    (ammo::without(Default::default()).get(), format!("!{owns}")),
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
        let jar = actor::OBJ_MAGIC_JAR_SMALL.get();
        let shown = shown(jar, false);
        let steps: Vec<_> = shown.iter().map(|(s, _)| *s).collect();
        assert_eq!(steps, [ammo::without(Default::default()).get(), jar]);
        let made = |g: &&&crate::known::Name| !crate::known::is_ours(g.get());
        for giver in crate::magic::givers(false).iter().filter(made) {
            assert!(shown[1].1.contains(giver.get()), "{giver}: {}", shown[1].1);
        }
    }

    #[test]
    fn a_plain_item_or_a_level_without_progressive_items_has_no_steps() {
        let Some(_) = crate::game::dev_dump() else {
            return;
        };
        assert!(steps(item::LONGSHOT.get(), Default::default()).is_none());
        assert!(
            steps(
                item::HOVER_BOOT.get(),
                crate::progressive::Lines::climbing()
            )
            .is_none()
        );
    }

    #[test]
    fn every_pouch_a_step_reads_has_an_is_get_bool() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let lines = progressive::LINES.iter().flat_map(|l| l.iter());
        let widest = progressive::Lines::widest(false);
        let fired = (ammo::NEEDS.iter())
            .flat_map(|(_, f)| ammo::pouches(f, widest))
            .map(|p| p.get());
        let made = |p: &&str| !crate::known::is_ours(p);
        for pouch in lines.map(|(_, p)| p.get()).chain(fired).filter(made) {
            let name = format!("{IS_GET}.{pouch}");
            assert_eq!(Op::read(&gd, &name).ok(), owned(pouch).pop(), "{name}");
        }
    }
}
