//! What each of Link's abilities reaches, as rows the measuring tool
//! compares a distance with (measuring tools spec): the measured values of
//! [`limits`], for either age.

use serde::Serialize;

use super::graph::HAND;
use super::limits::{Holder, Limit, Limits, limits};

/// What of a measured distance an ability's reach is compared with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "kebab-case")]
pub enum Against {
    /// The flat distance across level ground.
    Gap,
    /// The flat distance, with at least the ability's `drop` under it.
    Leap,
    /// The flat distance, whatever the height.
    Flat,
    /// The way up.
    Up,
    /// The way down.
    Down,
    /// The straight line, from `height` over where Link stands.
    Straight,
    /// The water's depth or its shore: nothing measured from Link's feet
    /// says, as he rides under the surface.
    Water,
}

/// One ability at one age.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Ability {
    /// Its name in the data files, the same for both ages.
    pub id: &'static str,
    pub name: &'static str,
    pub against: Against,
    /// How far it reaches, in m: `None` until measured.
    pub reach: Option<f32>,
    /// How far logic counts on it, in m, where that's less.
    pub counts: Option<f32>,
    /// The drop its reach was measured at, in m.
    pub drop: Option<f32>,
    /// How high over Link's feet its reach starts, in m.
    pub height: f32,
}

/// Every ability, in the order the tool lists them.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Abilities {
    pub child: Vec<Ability>,
    pub adult: Vec<Ability>,
}

/// Both ages' abilities, from the data files.
pub fn abilities() -> Abilities {
    Abilities {
        child: rows(limits(), true),
        adult: rows(limits(), false),
    }
}

/// `limits`' abilities at one age. An age with no measurement keeps the
/// row, so both ages list alike.
fn rows(limits: &Limits, child: bool) -> Vec<Ability> {
    use Against::*;
    let body = limits.reach(child);
    let gear = &limits.range;
    let row = |id, name, against, limit: Option<&Limit>| Ability {
        id,
        name,
        against,
        reach: limit.map(|l| l.value),
        counts: None,
        drop: limit.and_then(|l| l.drop),
        height: 0.0,
    };
    // Landing on top, of which logic counts a share, and hanging.
    let gap =
        |[id, hang]: [&'static str; 2], [name, hangs]: [&'static str; 2], l: &Option<Limit>| {
            let l = l.as_ref();
            let top = Ability {
                counts: l.map(|l| l.value * limits.margin),
                ..row(id, name, Gap, l)
            };
            let edge = Ability {
                reach: l.and_then(|l| l.hang),
                ..row(hang, hangs, Gap, l)
            };
            [top, edge]
        };
    let hook = |id, name, long| Ability {
        reach: Some(limits.hook(long)),
        height: HAND,
        ..row(id, name, Straight, None)
    };
    let hand = |id, name, holder| row(id, name, Flat, body.hand.get(holder));

    let mut rows = vec![];
    rows.extend(gap(
        ["level-jump", "level-jump-hang"],
        ["Jump", "Jump, grabbing the edge"],
        &body.level_jump,
    ));
    rows.extend(gap(
        ["double-jump", "double-jump-hang"],
        ["Double jump", "Double jump, grabbing the edge"],
        &body.double_jump,
    ));
    rows.extend(gap(
        ["hover", "hover-hang"],
        ["Hover Boots", "Hover Boots, grabbing the edge"],
        &body.hover,
    ));
    rows.extend([
        row(
            "edge-jump",
            "Jump off an edge",
            Leap,
            body.edge_jump.as_ref(),
        ),
        row("step-up", "Step up", Up, Some(&body.step_up)),
        row(
            "double-step-up",
            "Step up with a double jump",
            Up,
            body.double_step_up.as_ref(),
        ),
        row("drop", "Drop with no damage", Down, Some(&body.drop)),
        row("boomerang", "Boomerang", Straight, Some(&gear.boomerang)),
        hook("hookshot", "Hookshot", false),
        row("slingshot", "Slingshot", Straight, Some(&gear.slingshot)),
        row("bow", "Bow", Straight, Some(&gear.bow)),
        hook("longshot", "Longshot", true),
        row("dins-fire", "Din's Fire", Straight, Some(&gear.dins_fire)),
        hand("small-chest", "Small chest, by hand", Holder::SmallChest),
        hand("big-chest", "Big chest, by hand", Holder::BigChest),
        hand("pot", "Pot, by hand", Holder::Pot),
        row(
            "climb-out",
            "Climb out of water",
            Water,
            Some(&body.climb_out),
        ),
        row("float", "Wade before floating", Water, Some(&body.float)),
        row(
            "bronze-scale",
            "Dive, Bronze Scale",
            Water,
            Some(&limits.dive.bronze_scale),
        ),
        row(
            "silver-scale",
            "Dive, Silver Scale",
            Water,
            Some(&limits.dive.silver_scale),
        ),
        row(
            "gold-scale",
            "Dive, Gold Scale",
            Water,
            Some(&limits.dive.gold_scale),
        ),
    ]);
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find<'a>(rows: &'a [Ability], id: &str) -> &'a Ability {
        rows.iter().find(|a| a.id == id).expect(id)
    }

    #[test]
    fn the_rows_carry_the_measured_values_and_not_derive_s_constants() {
        let all = abilities();
        let l = limits();
        for (rows, child) in [(&all.child, true), (&all.adult, false)] {
            let jump = l.reach(child).level_jump.as_ref().unwrap();
            let top = find(rows, "level-jump");
            assert_eq!(top.reach, Some(jump.value));
            assert_eq!(top.counts, Some(jump.value * l.margin));
            let hang = find(rows, "level-jump-hang");
            assert_eq!((hang.reach, hang.counts), (jump.hang, None));
            assert_eq!(
                find(rows, "step-up").reach,
                Some(l.reach(child).step_up.value)
            );
            for (one, two) in [("level-jump", "double-jump"), ("step-up", "double-step-up")] {
                let [one, two] = [one, two].map(|id| find(rows, id).reach);
                assert!(two > one, "a double jump reaches further");
            }
        }
        assert_ne!(find(&all.child, "level-jump").counts, Some(l.level_jump()));
    }

    #[test]
    fn a_hook_reaches_past_its_range_from_the_hand() {
        let hook = abilities().child;
        let hook = find(&hook, "hookshot");
        assert_eq!(hook.reach, Some(limits().hook(false)));
        assert_eq!(hook.height, HAND);
    }

    #[test]
    fn both_ages_list_the_same_rows_and_one_unmeasured_has_no_reach() {
        let all = abilities();
        let ids = |rows: &[Ability]| rows.iter().map(|a| a.id).collect::<Vec<_>>();
        assert_eq!(ids(&all.child), ids(&all.adult));
        assert_eq!(find(&all.child, "edge-jump").drop, Some(4.65));
        for id in ["edge-jump", "big-chest"] {
            assert_eq!(find(&all.adult, id).reach, None, "{id}");
        }
    }
}
