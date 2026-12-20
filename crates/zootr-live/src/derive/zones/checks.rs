//! A leaf's checks: each check today's derive lists on its map, in the
//! part Link takes it from, with its own need from its holder alone. The
//! way to the part is the links'.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use anyhow::{Context, Result};
use ounce_formats::{Romfs, murmur3};

use super::Lettered;
use super::rooms::Node;
use crate::derive::rooms::hand::{holder, is_chest};
use crate::derive::rooms::inputs::Whole;
use crate::derive::rooms::locks::locks_in;
use crate::derive::rooms::reach::{
    REACH_MAX, Shows, UNDER_WATER, break_reach, floor_near, loose_reach, skulltula_parts,
    skulltula_reach,
};
use crate::derive::rooms::render::all_of;
use crate::derive::rooms::tuning::HOLDER_NEAR;
use crate::map::zone_links::Parts;
use crate::nav::graph::dist;
use crate::nav::limits::limits;
use crate::pickups::{LOOSE, SKULLTULAS, broken};
use crate::rules::kinds::Kind;
use crate::rules::rooms::MAIN;

/// What stands on the way from one spot to another, each with whether
/// its body itself meets the way ([`crate::derive::rooms::floor::Floor::on_body`]).
pub(super) type OnWay<'a, 'k> = &'a dyn Fn([f32; 3], [f32; 3]) -> Vec<(u64, &'k Kind, bool)>;

/// What a check asks for what stands between its holder at `at` and the
/// floor `from` it's taken from, as today's derive prices it: each
/// one's need, the why, and whether one meets the way only by the
/// slack round its body.
pub(super) fn front(on: OnWay, at: [f32; 3], from: [f32; 3]) -> (Vec<String>, String, bool) {
    let blocking = on(at, from);
    let uses = blocking.iter().map(|(_, k, _)| k.needs.clone()).collect();
    let pairs: Vec<(u64, &Kind)> = blocking.iter().map(|(h, k, _)| (*h, *k)).collect();
    let why = crate::derive::rooms::hand::in_front(&pairs);
    let guess = (blocking.iter()).any(|(_, k, body)| k.guess || !body);
    (uses, why, guess)
}

/// A check as the leaf writes it, in its part.
pub(super) struct Taken {
    pub node: Node,
    pub hash: u64,
    pub needs: String,
    pub why: String,
    pub guess: bool,
}

/// Why a check no written part holds is `never`.
const NO_WAY: &str =
    "no way found: no part Link reaches from a way in holds the floor it's taken from";

/// Each check of `map` today's derive lists, in the part `lettered` writes
/// that Link takes it from, by part and then hash. One taken from no
/// written part is `never` in the main part of `home`, an area map's
/// room, else of the room nearest it, and named in `never`. What stands
/// between a holder and the floor it's taken from (`on`) adds its need.
#[allow(clippy::too_many_arguments)]
pub(super) fn checks(
    romfs: &Romfs,
    map: &str,
    parts: &Parts,
    lettered: &Lettered,
    home: Option<u32>,
    whole: &Whole,
    on: OnWay,
    never: &mut Vec<u64>,
) -> Result<Vec<Taken>> {
    let level = &parts.floor.level;
    let graph = level.graph();
    let pops_out = crate::warp::pops_out(romfs, map)?;
    let key_of = |f: usize| parts.floor.zone[f].and_then(|z| lettered.node[parts.part[z]]);
    let dry = |f: usize| !graph.deep(graph.centers[f]);
    let written = |f: usize| key_of(f).is_some() && dry(f);
    let in_part = |k: Node| move |f: usize| key_of(f) == Some(k) && dry(f);
    // Each written face's node, for today's helpers.
    let room: Vec<Option<u32>> = (0..graph.centers.len())
        .map(|f| key_of(f).map(Node::number))
        .collect();
    let mut out = vec![];
    let mut seen = BTreeSet::new();
    for check in &whole.checks {
        let placed =
            (whole.placements(check.hash).into_iter()).find_map(|h| level.placement(h).ok());
        let Some(holder_at) = placed.filter(|_| seen.insert(check.hash)) else {
            continue;
        };
        let at = holder_at.pose.at;
        let mut uses: Vec<String> = vec![];
        let mut guess = false;
        let skulltula = SKULLTULAS.holds(check);
        let by_hand = (!skulltula).then(|| holder(check)).flatten();
        let mut also = vec![];
        // What breaks a holder from the nearest written floor, within the
        // farthest reach of any tool.
        let far = |uses: &mut Vec<String>, guess: &mut bool| {
            floor_near(&graph, at, REACH_MAX, written).and_then(|n| {
                let k = key_of(n.face)?;
                let b = break_reach(
                    &graph,
                    in_part(k),
                    at,
                    REACH_MAX,
                    &whole.breaks,
                    &check.holder,
                )?;
                *guess |= b.guess;
                uses.push(b.needs);
                Some((k, b.why, Some(n.at)))
            })
        };
        let taken = if skulltula {
            graph.nearest_floor(at, REACH_MAX, written).map(|n| {
                let k = key_of(n.face).expect("a written face");
                let shows = match pops_out.contains(&check.hash) {
                    true => Shows::PopsOut,
                    false if level.climbs.iter().any(|c| c.holds(at)) => Shows::OnClimb,
                    false => Shows::Hangs,
                };
                let reach = skulltula_reach(&graph, in_part(k), at, shows, &whole.kills);
                also = skulltula_parts(
                    &graph,
                    &room,
                    dry,
                    k.number(),
                    at,
                    &reach.needs,
                    &whole.kills,
                );
                guess |= reach.guess;
                uses.push(reach.needs);
                // A token's reach is its own: nothing is priced in front.
                (k, reach.why, None)
            })
        } else if let Some(kind) = by_hand {
            // The adult's big chest reach isn't measured: the child's.
            let own = limits().hand(level.child, kind);
            guess |= own.is_none();
            let reach = own
                .or_else(|| limits().hand(true, kind))
                .unwrap_or_default();
            let flat = |p: [f32; 3]| (p[0] - at[0]).hypot(p[2] - at[2]);
            let floor = graph
                .nearest_floor(at, reach, written)
                .filter(|n| flat(n.at) <= reach);
            let floor = floor.map(|n| {
                let k = key_of(n.face).expect("a written face");
                let word = kind.word();
                let mut why = format!(
                    "{:.1} m from this part's floor, within a {word}'s reach ({reach} m)",
                    flat(n.at)
                );
                let breaks = broken(&check.holder)
                    .then(|| {
                        break_reach(&graph, in_part(k), at, reach, &whole.breaks, &check.holder)
                    })
                    .flatten();
                if let Some(b) = breaks {
                    write!(why, "; {}", b.why).expect("a string takes it");
                    guess |= b.guess;
                    uses.push(b.needs);
                }
                (k, why, Some(n.at))
            });
            // One that breaks, with no floor in a hand's reach, is broken
            // from afar.
            floor.or_else(|| broken(&check.holder).then(|| far(&mut uses, &mut guess))?)
        } else if broken(&check.holder) {
            far(&mut uses, &mut guess)
        } else if LOOSE.holds(check) {
            floor_near(&graph, at, REACH_MAX, written).and_then(|n| {
                let k = key_of(n.face)?;
                let mut why = format!("{:.1} m from this part's floor", dist(n.at, at));
                if let Some(far) = loose_reach(&graph, in_part(k), at) {
                    why = far;
                    guess = true;
                }
                if graph.deep(at) {
                    uses.push(UNDER_WATER.to_owned());
                    why.push_str("; under deep water");
                }
                Some((k, why, Some(n.at)))
            })
        } else {
            let under = lettered
                .node_at(parts, at)
                .map(|k| (k, "on this part's floor".to_owned(), None));
            under.or_else(|| {
                let n = graph.nearest_floor(at, HOLDER_NEAR, written)?;
                Some((
                    key_of(n.face)?,
                    format!("{:.1} m from this part's floor", dist(n.at, at)),
                    Some(n.at),
                ))
            })
        };
        let Some((key, mut why, from)) = taken else {
            never.push(check.hash);
            let room = (home.or_else(|| lettered.nearest_room(at)))
                .with_context(|| format!("{map}: no written part to hold check {}", check.hash))?;
            out.push(Taken {
                node: Node { room, key: MAIN },
                hash: check.hash,
                needs: "never".into(),
                why: NO_WAY.into(),
                guess: true,
            });
            continue;
        };
        if let Some(from) = from {
            let (more, blocked, unsure) = front(on, at, from);
            if !more.is_empty() {
                write!(why, "; {blocked}").expect("a string takes it");
                uses.extend(more);
                guess |= unsure;
            }
        }
        if is_chest(&check.holder) {
            gated(whole, check.hash, &mut uses, &mut why, &mut guess);
        }
        let uses: Vec<&str> = uses.iter().map(String::as_str).collect();
        let needs = all_of(&uses);
        for (n, d) in also {
            out.push(Taken {
                node: Node::of(n),
                hash: check.hash,
                needs: needs.clone(),
                why: format!(
                    "{d:.1} m from this part's floor: its token stays there, in each one's range"
                ),
                guess,
            });
        }
        out.push(Taken {
            node: key,
            hash: check.hash,
            needs,
            why,
            guess,
        });
    }
    out.sort_by_key(|t| (t.node, t.hash));
    out.dedup_by_key(|t| (t.node, t.hash));
    Ok(out)
}

/// What a chest its logic graph raises or unlocks waits on: each flag
/// the graph reads, as today's derive words it.
fn gated(whole: &Whole, hash: u64, uses: &mut Vec<String>, why: &mut String, guess: &mut bool) {
    let Some(gate) = whole.chest_gates.iter().find(|g| g.hash == hash) else {
        return;
    };
    let mut found = BTreeMap::new();
    locks_in(&gate.expr, &mut found);
    if found.is_empty() && !gate.expr.atoms().is_empty() {
        why.push_str("; a logic graph gates it that derive doesn't read");
        *guess = true;
    }
    for name in found.keys() {
        let flag = murmur3(name.as_bytes());
        write!(why, "; its graph waits on flag #{flag:08x}").expect("a string takes it");
        uses.push(format!("flag:#{flag:08x}"));
        // Where its setters stand isn't traced here.
        *guess = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::derive::rooms::floor::meets_by;
    use crate::nav::shape::Solid;
    use crate::rules::Book;

    /// A rock between the floor a holder is taken from and the holder
    /// adds what smashes it; the same rock beside the way adds nothing;
    /// one the way passes only within the slack over its top is a guess.
    #[test]
    fn a_rock_between_the_floor_and_a_holder_adds_its_need() {
        let book = Book::load().unwrap();
        let rock = (book.kinds.iter())
            .find(|k| k.needs == "smash" && !k.guess)
            .expect("a kind that asks to smash it");
        let body = Solid {
            name: "rock".into(),
            hash: Some(7),
            ring: vec![[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]],
            low: 0.0,
            high: 2.0,
        };
        let on = |a: [f32; 3], b: [f32; 3]| -> Vec<(u64, &Kind, bool)> {
            match meets_by(&body, a, b, 0.5) {
                true => vec![(7, rock, meets_by(&body, a, b, 0.0))],
                false => vec![],
            }
        };
        let (uses, why, guess) = front(&on, [3.0, 0.5, 0.0], [-3.0, 0.0, 0.0]);
        assert_eq!(uses, ["smash"]);
        assert!(why.contains("in front: smash") && !guess, "{why}");
        let (uses, why, _) = front(&on, [3.0, 0.5, 5.0], [-3.0, 0.0, 5.0]);
        assert!(uses.is_empty() && why.is_empty(), "{why}");
        let (uses, _, guess) = front(&on, [3.0, 2.3, 0.0], [-3.0, 2.3, 0.0]);
        assert_eq!(uses, ["smash"]);
        assert!(guess);
    }
}
