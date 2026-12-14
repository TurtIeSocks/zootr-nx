//! What hits a gold skulltula: the weapons whose range reaches it from
//! its room's floor.

use std::collections::BTreeSet;

use super::confirmed::split;
use crate::damage::breaks::{NEVER, Words};
use crate::damage::kills::FETCH;
use crate::known::actor;
use crate::nav::graph::{Graph, Snap, dist};
use crate::nav::limits::limits;

/// How far from a gold skulltula derive looks for floor: past the longest
/// range.
pub(super) const REACH_MAX: f32 = 30.0;

/// Up to this height over its room's floor a blade reaches a switch: the
/// gold skulltula's playtested 2.0 m.
const BLADE: f32 = 2.0;

/// What hits a gold skulltula from its room's floor.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Reach {
    pub needs: String,
    pub why: String,
    pub guess: bool,
}

/// Where a gold skulltula's token is left once it's hit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Shows {
    /// Where it hangs.
    Hangs,
    /// On the floor: it pops out (of a tree Link rolls into) and drops.
    PopsOut,
    /// On a ladder or a wall Link climbs to it.
    OnClimb,
}

/// The gold skulltula's kill words' kind.
fn gold() -> &'static str {
    actor::ENEMY_SKULLTULA_GOLD.get()
}

/// The [`FETCH`] attacks of `words`' gold skulltula reaching `d`.
fn fetchers(words: &Words, d: f32) -> BTreeSet<&str> {
    let Some((o, _)) = words.kinds.get(gold()) else {
        return BTreeSet::new();
    };
    (o.breakers.iter())
        .filter(|b| FETCH.contains(&b.word.as_str()) && b.reach >= d)
        .map(|b| b.word.as_str())
        .collect()
}

/// What takes the gold skulltula at `at` from the nearest floor `stands`
/// keeps: its room's, where Link can stand. Within a blade's reach,
/// anything that kills one (`kill-gold-skulltula`). Past it its token (or
/// a shuffled item's hovering stand-in) stays where it hung, so only a
/// [`FETCH`] attack whose reach gets there takes the check (its `-far`
/// word, or the longest alone), unless it `shows` on the floor or on a
/// climb.
pub(super) fn skulltula_reach(
    graph: &Graph,
    stands: impl Fn(usize) -> bool,
    at: [f32; 3],
    shows: Shows,
    words: &Words,
) -> Reach {
    let near = words.at(gold(), 0.0).unwrap_or_else(|| NEVER.into());
    let far = |why: String| Reach {
        needs: format!("{near}-far"),
        why,
        guess: true,
    };
    let Some(floor) = floor_of(graph, at, shows, &stands) else {
        return far(format!("no floor of its room within {REACH_MAX} m"));
    };
    let d = dist(floor.at, at);
    if shows == Shows::PopsOut && d > BLADE {
        let mut drop = skulltula_reach(graph, stands, floor.at, Shows::Hangs, words);
        drop.why =
            format!("it pops out and drops {d:.1} m to its room's floor, within a blade's reach");
        return drop;
    }
    skulltula_from(d, "its room's floor", shows, words)
}

/// The floor `keep` allows that a gold skulltula at `at` is taken from:
/// the one straight under it where it pops out (it drops to its tree's
/// foot, not to a ledge beside the tree), else the nearest.
fn floor_of(
    graph: &Graph,
    at: [f32; 3],
    shows: Shows,
    keep: impl Fn(usize) -> bool,
) -> Option<Snap> {
    let under = (shows == Shows::PopsOut)
        .then(|| graph.floor_under(at, REACH_MAX, &keep))
        .flatten();
    under.or_else(|| graph.nearest_floor(at, REACH_MAX, &keep))
}

/// What takes a gold skulltula `d` m from where Link stands (`from`, in
/// words), as [`skulltula_reach`] reads it from floor.
pub(super) fn skulltula_from(d: f32, from: &str, shows: Shows, words: &Words) -> Reach {
    let near = words.at(gold(), 0.0).unwrap_or_else(|| NEVER.into());
    let far = |why: String| Reach {
        needs: format!("{near}-far"),
        why,
        guess: true,
    };
    if d <= BLADE {
        return Reach {
            needs: near,
            why: format!("{d:.1} m from {from}, within a blade's reach ({BLADE} m)"),
            guess: false,
        };
    }
    if shows == Shows::OnClimb {
        let reaching = limits().reaching(d);
        if reaching.is_empty() {
            return far(format!("{d:.1} m from {from}, past every weapon"));
        }
        return Reach {
            needs: reaching.join(" or "),
            why: format!("{d:.1} m from {from}, on a climb Link takes its token from"),
            guess: false,
        };
    }
    match words.at(gold(), d) {
        Some(here) if here != NEVER => Reach {
            needs: here,
            why: format!("{d:.1} m from {from}: its token stays there, in each one's range"),
            guess: false,
        },
        _ => far(format!("{d:.1} m from {from}, past every fetching weapon")),
    }
}

/// The part of room `of` with the floor `stands` keeps that the gold
/// skulltula at `at` is taken from ([`floor_of`]), within [`REACH_MAX`]:
/// where it's hit from when it hangs over floor in no room.
pub(super) fn skulltula_part(
    graph: &Graph,
    room: &[Option<u32>],
    stands: impl Fn(usize) -> bool,
    of: u32,
    at: [f32; 3],
    shows: Shows,
) -> Option<u32> {
    let mine = |f: usize| room[f].is_some_and(|n| split(n).0 == of) && stands(f);
    room[floor_of(graph, at, shows, mine)?.face]
}

/// The other parts of `from`'s room from whose floor every weapon a
/// fetched gold skulltula's `needs` names reaches it: it's taken from any
/// of them. One a blade takes stays in its own part.
pub(super) fn skulltula_parts(
    graph: &Graph,
    room: &[Option<u32>],
    stands: impl Fn(usize) -> bool,
    from: u32,
    at: [f32; 3],
    needs: &str,
    words: &Words,
) -> Vec<(u32, f32)> {
    let named = (words.words.iter()).find(|(name, ..)| name == needs);
    let rule = named.map_or(needs, |(_, rule, _)| rule.as_str());
    // A shorthand word (`fetch`) stands for its own or-parts.
    let all = crate::damage::breaks::abilities();
    let fetch: Vec<&str> = (rule.split(" or "))
        .flat_map(|w| match (FETCH.contains(&w), all.get(w)) {
            (false, Some(own)) => own.split(" or ").collect(),
            _ => vec![w],
        })
        .collect();
    if !fetch.iter().all(|w| FETCH.contains(w)) {
        return vec![];
    }
    let parts: BTreeSet<u32> = (room.iter().flatten().copied())
        .filter(|&k| k != from && split(k).0 == split(from).0)
        .collect();
    (parts.into_iter())
        .filter_map(|k| {
            let floor = graph.nearest_floor(at, REACH_MAX, |f| room[f] == Some(k) && stands(f))?;
            let d = dist(floor.at, at);
            let reach = fetchers(words, d);
            fetch.iter().all(|w| reach.contains(w)).then_some((k, d))
        })
        .collect()
}

/// How far over a thing's root the navmesh under it may float: a pot,
/// grass or a switch stands a few cm under the face over the ground it
/// stands on.
const ROOT_UNDER: f32 = 0.25;

/// The floor nearest `at` that `stands` keeps within `max` m, or the
/// floor floating just over its root ([`ROOT_UNDER`]).
pub(super) fn floor_near(
    graph: &Graph,
    at: [f32; 3],
    max: f32,
    stands: impl Fn(usize) -> bool,
) -> Option<Snap> {
    let over = graph.floor_under([at[0], at[1] + ROOT_UNDER, at[2]], ROOT_UNDER, &stands);
    let near = graph.nearest_floor(at, max, &stands);
    (over.into_iter().chain(near)).min_by(|a, b| dist(a.at, at).total_cmp(&dist(b.at, at)))
}

/// What hits a switch any attack fires, at `at`, past a blade's reach
/// from the floor `stands` keeps ([`floor_near`]): the weapons whose range gets
/// there. `None` within a blade's reach, where any attack does.
pub(super) fn switch_reach(
    graph: &Graph,
    stands: impl Fn(usize) -> bool,
    at: [f32; 3],
) -> Option<Reach> {
    let floor = floor_near(graph, at, REACH_MAX, stands)?;
    let d = dist(floor.at, at);
    if d <= BLADE {
        return None;
    }
    let words = limits().reaching(d);
    Some(match words.is_empty() {
        true => Reach {
            needs: "never".into(),
            why: format!("{d:.1} m from its room's floor, past every weapon"),
            guess: true,
        },
        false => Reach {
            needs: words.join(" or "),
            why: format!("{d:.1} m from its room's floor, past a blade: in each one's range"),
            guess: false,
        },
    })
}

/// Whether `paid` holds an obstacle and every one of `found`: a floor
/// past those alone counts once they're paid.
pub(super) fn paid_only<K>(found: &[(u64, K)], paid: &[(u64, K)]) -> bool {
    !paid.is_empty() && (found.iter()).all(|(h, _)| paid.iter().any(|(p, _)| p == h))
}

/// What breaks the holder `gyaml` at `at` from the floor `stands` keeps
/// within `max` m ([`floor_near`]): the attacks of the damage model that
/// break it and reach that far (`player/attacks.toml`). Without such a
/// floor, whatever breaks it, as a guess. `None` for a holder it doesn't
/// derive.
pub(super) fn break_reach(
    graph: &Graph,
    stands: impl Fn(usize) -> bool,
    at: [f32; 3],
    max: f32,
    words: &Words,
    gyaml: &str,
) -> Option<Reach> {
    let Some(floor) = floor_near(graph, at, max, stands) else {
        return Some(Reach {
            needs: words.at(gyaml, 0.0)?,
            why: format!("no floor of its room within {max} m: whatever breaks it"),
            guess: true,
        });
    };
    let d = dist(floor.at, at);
    Some(Reach {
        needs: words.at(gyaml, d)?,
        why: format!("{d:.1} m from its room's floor: what breaks it from there"),
        guess: false,
    })
}

/// What kills the enemy `gyaml` at `at`, when it is out of melee reach
/// of the floor `stands` keeps ([`floor_near`]): its kill word's variant
/// for that far, the attacks that get there. `None` within reach, where
/// its word stands, off any floor, or for an enemy whose row isn't its
/// derived word.
pub(super) fn kill_reach(
    graph: &Graph,
    stands: impl Fn(usize) -> bool,
    at: [f32; 3],
    words: &Words,
    gyaml: &str,
    needs: &str,
) -> Option<Reach> {
    let (_, word) = words.kinds.get(gyaml)?;
    let floor = floor_near(graph, at, REACH_MAX, stands)?;
    let d = dist(floor.at, at);
    let here = words.at(gyaml, d)?;
    (word == needs && here != *word).then(|| Reach {
        why: format!("{d:.1} m from its room's floor: what kills it from there"),
        needs: here,
        guess: false,
    })
}

/// How far from its room's floor Link takes a loose pickup by walking
/// into it. Past this it may want a jump, the Boomerang or a hookshot,
/// which derive doesn't trace, so its rule is a guess.
pub(super) const LOOSE_GRAB: f32 = 1.5;

/// What takes a loose pickup lying in deep water: Link swims down to it,
/// or walks the bottom in the Iron Boots.
pub(super) const UNDER_WATER: &str = "swim or iron-boots";

/// Why the loose pickup at `at` is a guess, when it lies past
/// [`LOOSE_GRAB`] from the floor `stands` keeps ([`floor_near`]).
pub(super) fn loose_reach(
    graph: &Graph,
    stands: impl Fn(usize) -> bool,
    at: [f32; 3],
) -> Option<String> {
    let Some(floor) = floor_near(graph, at, REACH_MAX, stands) else {
        return Some(format!("no floor of its room within {REACH_MAX} m"));
    };
    let d = dist(floor.at, at);
    (d > LOOSE_GRAB).then(|| {
        format!(
            "lies {d:.1} m from its room's floor, past a walk's reach; what takes it isn't traced"
        )
    })
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::nav::fixture::{mesh, quad};
    use crate::nav::graph::step_up;

    #[test]
    fn an_attack_reaches_as_far_as_its_range_and_margin() {
        let ranged = (crate::damage::attacks::attacks().attack.iter())
            .filter(|a| a.reach > crate::damage::breaks::BLADE);
        for a in ranged {
            // `arsenal.toml`'s weapons.
            let weapons = [
                "slingshot",
                "bow",
                "boomerang",
                "hookshot",
                "longshot",
                "dins-fire",
            ];
            // A word like `fire-arrows` reads through its rule.
            let own = crate::damage::breaks::abilities().get(&a.word);
            let word = (a.word.split(" and "))
                .chain(own.into_iter().flat_map(|r| r.split(" and ")))
                .find(|w| weapons.contains(w))
                .unwrap_or_else(|| panic!("{} {}: no range word", a.item, a.kind));
            let within = limits().reaching(a.reach - 0.01);
            let past = limits().reaching(a.reach + 0.01);
            assert!(
                within.contains(&word),
                "{} {} reaches {}",
                a.item,
                a.kind,
                a.reach
            );
            assert!(
                !past.contains(&word),
                "{} {} reaches past {}",
                a.item,
                a.kind,
                a.reach
            );
        }
    }

    #[test]
    fn a_holder_is_broken_by_what_reaches_it() {
        let m = mesh(&[quad(0.0, 0.0, 4.0, 4.0, 0.0)]);
        let g = Graph::build(&m, &[], step_up());
        let at = |y: f32, max: f32, gyaml: &str| {
            break_reach(&g, |_| true, [2.0, y, 2.0], max, &grass(), gyaml)
        };
        let near = at(0.2, REACH_MAX, "Obj_FakeGrass").unwrap();
        assert_eq!((near.needs.as_str(), near.guess), ("break-grass", false));
        assert_eq!(
            at(5.0, REACH_MAX, "Obj_FakeGrass").unwrap().needs,
            "break-grass-far"
        );
        assert_eq!(
            at(1.5, REACH_MAX, "Obj_FakeGrass").unwrap().needs,
            "break-grass-high"
        );
        // Grass rooted just under the face it grows through, 2 m from its
        // edges: broken from that face.
        assert_eq!(
            at(-0.05, REACH_MAX, "Obj_FakeGrass").unwrap().needs,
            "break-grass"
        );
        assert!(at(0.2, REACH_MAX, "Obj_FakeRock").is_none());
        // Past `max` of any floor: whatever breaks it, as a guess.
        let none = at(5.0, 1.0, "Obj_FakeGrass").unwrap();
        assert_eq!((none.needs.as_str(), none.guess), ("break-grass", true));
    }

    #[test]
    fn an_enemy_out_of_melee_reach_needs_what_kills_it_from_there() {
        let m = mesh(&[quad(0.0, 0.0, 4.0, 4.0, 0.0)]);
        let g = Graph::build(&m, &[], step_up());
        let b = |word: &str, reach: f32| crate::damage::breaks::Breaker {
            word: word.into(),
            reach,
            what: word.into(),
            burns: false,
        };
        let o = crate::damage::breaks::Outcome {
            gyaml: "Enemy_Fake".into(),
            life: Some(2),
            breakers: vec![b("melee", 2.0), b("bow", 17.0)],
        };
        let kinds = vec![o.gyaml.clone()];
        let words = Words {
            words: vec![
                ("kill-fake".into(), o.rule(0.0), kinds.clone()),
                ("kill-fake-far".into(), o.far(), kinds),
            ],
            kinds: [(o.gyaml.clone(), (o, "kill-fake".into()))].into(),
        };
        let at = |y: f32, needs: &str| {
            kill_reach(&g, |_| true, [2.0, y, 2.0], &words, "Enemy_Fake", needs)
        };
        assert!(at(1.0, "kill-fake").is_none());
        assert_eq!(at(5.0, "kill-fake").unwrap().needs, "kill-fake-far");
        // A hand row says otherwise: it stands.
        assert!(at(5.0, "explosives").is_none());
    }

    #[test]
    fn a_floor_past_paid_obstacles_alone_counts() {
        let (rock, bars) = ((1, ()), (2, ()));
        assert!(paid_only(&[rock], &[rock, bars]));
        assert!(paid_only(&[], &[rock]));
        assert!(!paid_only(&[rock, bars], &[rock]));
        assert!(!paid_only(&[], &[] as &[(u64, ())]));
    }

    /// Grass a lift, a blade, the hammer and the bow break, its word made the
    /// way derive makes it.
    fn grass() -> Words {
        let b = |word: &str, reach: f32| crate::damage::breaks::Breaker {
            word: word.into(),
            reach,
            what: word.into(),
            burns: false,
        };
        let o = crate::damage::breaks::Outcome {
            gyaml: "Obj_FakeGrass".into(),
            life: Some(1),
            breakers: vec![
                b("lift", 1.0),
                b("kokiri-sword", 2.0),
                b("hammer", 2.0),
                b("bow", 17.0),
            ],
        };
        let (rule, high, far) = (o.rule(0.0), o.high(), o.far());
        let kinds = vec![o.gyaml.clone()];
        Words {
            kinds: [(o.gyaml.clone(), (o, "break-grass".into()))].into(),
            words: vec![
                ("break-grass".into(), rule, kinds.clone()),
                ("break-grass-high".into(), high, kinds.clone()),
                ("break-grass-far".into(), far, kinds),
            ],
        }
    }

    #[test]
    fn a_switch_past_a_blade_needs_a_weapon_that_reaches() {
        let m = mesh(&[quad(0.0, 0.0, 4.0, 4.0, 0.0)]);
        let g = Graph::build(&m, &[], step_up());
        assert_eq!(switch_reach(&g, |_| true, [2.0, 1.5, 2.0]), None);
        let high = switch_reach(&g, |_| true, [2.0, 6.7, 2.0]).unwrap();
        assert!(!high.guess && high.needs.contains("slingshot"));
        assert!(!high.needs.contains("melee"));
        assert_eq!(switch_reach(&g, |_| false, [2.0, 6.7, 2.0]), None);
        // Rooted just under the face over it, 2 m from its edges.
        assert_eq!(switch_reach(&g, |_| true, [2.0, -0.05, 2.0]), None);
    }

    #[test]
    fn a_loose_pickup_just_under_the_face_over_it_is_walked_into() {
        let m = mesh(&[quad(0.0, 0.0, 4.0, 4.0, 0.0)]);
        let g = Graph::build(&m, &[], step_up());
        assert_eq!(loose_reach(&g, |_| true, [2.0, -0.05, 2.0]), None);
        assert!(loose_reach(&g, |_| true, [2.0, 3.0, 2.0]).is_some());
    }

    /// The gold skulltula's kill words as derive writes them: a blade and
    /// a bow kill one near, the fetching weapons past a blade's reach.
    pub(in crate::derive::rooms) fn gold_words() -> Words {
        let b = |word: &str, reach: f32| crate::damage::breaks::Breaker {
            word: word.into(),
            reach,
            what: word.into(),
            burns: false,
        };
        let o = crate::damage::breaks::Outcome {
            gyaml: gold().into(),
            life: Some(1),
            breakers: vec![
                b("melee", 2.0),
                b("bow", 2.0),
                b("boomerang", 8.5),
                b("hookshot", 8.5),
                b("longshot", 17.0),
            ],
        };
        let kinds = vec![o.gyaml.clone()];
        Words {
            words: vec![
                ("kill-gold-skulltula".into(), o.rule(0.0), kinds.clone()),
                ("kill-gold-skulltula-far".into(), o.far(), kinds),
            ],
            kinds: [(o.gyaml.clone(), (o, "kill-gold-skulltula".into()))].into(),
        }
    }

    /// A gold skulltula within a blade's reach falls to anything that kills
    /// one (the Dodongo's Cavern's Keese corridor's).
    #[test]
    fn a_low_gold_skulltula_falls_to_a_blade_too() {
        let m = mesh(&[quad(0.0, 0.0, 4.0, 4.0, 0.0)]);
        let g = Graph::build(&m, &[], step_up());
        let low = skulltula_reach(&g, |_| true, [2.0, 1.1, 2.0], Shows::Hangs, &gold_words());
        assert!(!low.guess);
        assert_eq!(low.needs, "kill-gold-skulltula");
    }

    /// Past a blade's reach the token stays where the skulltula hung
    /// (Bottom of the Well and Spirit Temple playtests), so the Bow's kill
    /// alone isn't the check: only a weapon that fetches it is.
    #[test]
    fn a_high_gold_skulltula_needs_a_fetching_weapon() {
        let m = mesh(&[quad(0.0, 0.0, 4.0, 4.0, 0.0)]);
        let g = Graph::build(&m, &[], step_up());
        let high = skulltula_reach(&g, |_| true, [2.0, 6.0, 2.0], Shows::Hangs, &gold_words());
        assert_eq!(high.needs, "kill-gold-skulltula-far");
        assert!(!high.guess);
        let far = skulltula_reach(&g, |_| true, [2.0, 15.0, 2.0], Shows::Hangs, &gold_words());
        assert_eq!(far.needs, "longshot");
    }

    /// Kakariko's tree gold skulltula hides 7 m up the tree. Link rolls
    /// into it and it pops out onto the ground.
    #[test]
    fn a_gold_skulltula_that_pops_out_falls_to_a_blade() {
        let m = mesh(&[quad(0.0, 0.0, 4.0, 4.0, 0.0)]);
        let g = Graph::build(&m, &[], step_up());
        let tree = skulltula_reach(&g, |_| true, [2.0, 7.0, 2.0], Shows::PopsOut, &gold_words());
        assert_eq!(tree.needs, "kill-gold-skulltula");
        assert!(tree.why.contains("pops out"), "{}", tree.why);
        // One that shows where it hides is measured there.
        let soil = skulltula_reach(&g, |_| true, [2.0, 0.2, 2.0], Shows::PopsOut, &gold_words());
        assert!(!soil.why.contains("pops out"), "{}", soil.why);
    }

    /// Kakariko's watchtower gold skulltula hangs 7 m up its ladder: a
    /// slingshot kills it and Link climbs to its token.
    #[test]
    fn a_gold_skulltula_on_a_climb_falls_to_what_reaches_it() {
        let m = mesh(&[quad(0.0, 0.0, 4.0, 4.0, 0.0)]);
        let g = Graph::build(&m, &[], step_up());
        let ladder = skulltula_reach(&g, |_| true, [2.0, 7.0, 2.0], Shows::OnClimb, &gold_words());
        assert!(ladder.needs.contains("slingshot"), "{}", ladder.needs);
        assert!(!ladder.needs.contains("melee"), "{}", ladder.needs);
    }

    /// Kokiri Forest's Twins' house: the adult's gold skulltula hangs over
    /// a roof in no room, nearer the village below than the room's main
    /// part, which only out-of-bounds terrain reaches.
    #[test]
    fn a_gold_skulltula_over_roomless_floor_takes_the_nearest_part() {
        let m = mesh(&[
            quad(0.0, 0.0, 4.0, 4.0, 0.0),
            quad(10.0, 0.0, 14.0, 4.0, 5.0),
            quad(0.0, 0.0, 4.0, 4.0, 5.0),
        ]);
        let g = Graph::build(&m, &[], step_up());
        let part_c = 1 | 2 << 16;
        let room = [Some(part_c), Some(1), None];
        let at = [2.0, 6.0, 2.0];
        assert_eq!(
            skulltula_part(&g, &room, |_| true, 1, at, Shows::Hangs),
            Some(part_c)
        );
        let other = [Some(2), Some(1), None];
        assert_eq!(
            skulltula_part(&g, &other, |_| true, 1, at, Shows::Hangs),
            Some(1),
            "another room's floor"
        );
    }

    /// Hyrule Castle's tree gold skulltula hangs 7.7 m over the garden, and
    /// 4.4 m from a stone top beside the tree. It pops out and drops to the
    /// tree's foot, so it's the garden's, not the stone top's.
    #[test]
    fn a_gold_skulltula_that_pops_out_takes_the_floor_under_it() {
        let m = mesh(&[quad(0.0, 0.0, 4.0, 4.0, 0.0), quad(5.0, 0.0, 8.0, 4.0, 5.5)]);
        let g = Graph::build(&m, &[], step_up());
        let (garden, top) = (1 | 2 << 16, 1 | 3 << 16);
        let room = [Some(garden), Some(top)];
        let at = [3.0, 7.7, 2.0];
        let part = |shows| skulltula_part(&g, &room, |_| true, 1, at, shows);
        assert_eq!(part(Shows::Hangs), Some(top), "the nearest floor");
        assert_eq!(part(Shows::PopsOut), Some(garden));
        let tree = skulltula_reach(&g, |_| true, at, Shows::PopsOut, &gold_words());
        assert!(tree.why.contains("drops 7.7 m"), "{}", tree.why);
    }

    /// The Sacred Forest Meadow's adult gold skulltula hangs by the maze
    /// top, and the meadow below is in its weapons' range too: it's taken
    /// from every part both weapons reach, never from one only the
    /// longshot reaches.
    #[test]
    fn a_fetched_gold_skulltula_is_taken_from_every_part_in_range() {
        let m = mesh(&[
            quad(0.0, 0.0, 4.0, 4.0, 4.0),
            quad(6.0, 0.0, 8.0, 4.0, 2.0),
            quad(14.0, 0.0, 16.0, 4.0, 0.0),
            quad(4.5, 0.0, 5.5, 4.0, 4.0),
        ]);
        let g = Graph::build(&m, &[], step_up());
        let (a, b, c) = (1, 1 | 2 << 16, 1 | 3 << 16);
        let room = [Some(b), Some(a), Some(c), Some(2)];
        let at = [2.0, 6.2, 2.0];
        let needs =
            skulltula_reach(&g, |f| room[f] == Some(b), at, Shows::Hangs, &gold_words()).needs;
        assert_eq!(needs, "kill-gold-skulltula-far");
        let parts = skulltula_parts(&g, &room, |_| true, b, at, &needs, &gold_words());
        assert_eq!(parts.iter().map(|p| p.0).collect::<Vec<_>>(), [a]);
        let low = [2.0, 5.1, 2.0];
        let blade =
            skulltula_reach(&g, |f| room[f] == Some(b), low, Shows::Hangs, &gold_words()).needs;
        assert!(skulltula_parts(&g, &room, |_| true, b, low, &blade, &gold_words()).is_empty());
    }
}
