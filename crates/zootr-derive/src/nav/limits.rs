//! How far Link reaches, from `player/limits.toml` (his body) and
//! `player/arsenal.toml` (his gear's ranges): each value measured or read
//! from his own parameters, with the evidence for it.

use std::sync::LazyLock;

use anyhow::{Result, ensure};
use oot_api::Ability;
use schemars::JsonSchema;
use serde::Deserialize;

/// The files in the data tree, and their text.
pub const FILE: &str = "player/limits.toml";
pub const ARSENAL: &str = "player/arsenal.toml";
fn text() -> &'static str {
    zootr_logic::rules::data::built_in(FILE)
}
fn arsenal() -> &'static str {
    zootr_logic::rules::data::built_in(ARSENAL)
}

#[derive(Debug)]
pub struct Limits {
    /// The share of a limit glitchless logic counts.
    pub margin: f32,
    pub child: Reach,
    pub adult: Reach,
    pub range: Range,
    /// How far past its range the hook's tip still sticks, in m.
    pub hook_past: Limit,
    pub dive: Dive,
}

/// What [`FILE`] holds: Link's body.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Body {
    margin: f32,
    child: Reach,
    adult: Reach,
}

/// What [`ARSENAL`] holds: his gear.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "kebab-case")]
struct Arsenal {
    range: Range,
    /// How far past its `Range` the Hookshot's or the Longshot's tip still
    /// sticks, from Link's hand to the nearest face of what it hits.
    hook_past: Limit,
    dive: Dive,
}

/// How deep Link dives with each scale, in m, keyed by its item word.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Dive {
    pub bronze_scale: Limit,
    pub silver_scale: Limit,
    pub gold_scale: Limit,
}

impl Dive {
    fn all(&self) -> [(&'static str, &Limit); 3] {
        [
            ("bronze-scale", &self.bronze_scale),
            ("silver-scale", &self.silver_scale),
            ("gold-scale", &self.gold_scale),
        ]
    }
}

/// How far each weapon reaches from Link, keyed by its ability word.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Range {
    pub slingshot: Limit,
    pub bow: Limit,
    pub boomerang: Limit,
    pub hookshot: Limit,
    pub longshot: Limit,
    pub dins_fire: Limit,
}

impl Range {
    /// Each weapon, the hookshot before the longshot.
    fn all(&self) -> [(Ability, &Limit); 6] {
        [
            (Ability::Slingshot, &self.slingshot),
            (Ability::Bow, &self.bow),
            (Ability::Boomerang, &self.boomerang),
            (Ability::Hookshot, &self.hookshot),
            (Ability::Longshot, &self.longshot),
            (Ability::DinsFire, &self.dins_fire),
        ]
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Reach {
    pub step_up: Limit,
    /// The highest ledge he gets onto with a double jump, in m.
    pub double_step_up: Option<Limit>,
    /// The highest ledge he gets onto from a water's bed in the Iron
    /// Boots, in m.
    pub sunk_step_up: Limit,
    /// The steepest bed he walks up in them, in degrees from level.
    pub sunk_slope: Limit,
    pub drop: Limit,
    pub level_jump: Option<Limit>,
    /// The widest level gap a double jump crosses, in m.
    pub double_jump: Option<Limit>,
    pub edge_jump: Option<Limit>,
    /// The widest level gap the Hover Boots carry him across, in m.
    pub hover: Option<Limit>,
    /// How much further he gets onto a floor `drop` m lower, in m.
    pub hover_fall: Option<Limit>,
    /// How far out a Cucco carries him onto a floor `drop` m lower, in m.
    pub glide: Option<Limit>,
    /// How deep water is before he floats in it, in m: shallower, he
    /// wades on the floor.
    pub float: Limit,
    /// How far over the surface a shore may stand for him to climb out
    /// of the water onto it, in m.
    pub climb_out: Limit,
    /// How far from each kind of holder he takes it by hand.
    #[serde(default)]
    pub hand: Hand,
}

/// How far from a holder Link takes it by hand, per holder kind: `None`
/// until measured.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Hand {
    pub small_chest: Option<Limit>,
    pub big_chest: Option<Limit>,
    pub pot: Option<Limit>,
}

/// A kind of holder Link takes by hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Holder {
    SmallChest,
    BigChest,
    Pot,
}

impl Holder {
    pub fn word(self) -> &'static str {
        match self {
            Holder::SmallChest => "small chest",
            Holder::BigChest => "big chest",
            Holder::Pot => "pot",
        }
    }
}

impl Hand {
    pub fn get(&self, holder: Holder) -> Option<&Limit> {
        match holder {
            Holder::SmallChest => self.small_chest.as_ref(),
            Holder::BigChest => self.big_chest.as_ref(),
            Holder::Pot => self.pot.as_ref(),
        }
    }

    fn all(&self) -> [Option<&Limit>; 3] {
        [Holder::SmallChest, Holder::BigChest, Holder::Pot].map(|h| self.get(h))
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Limit {
    pub value: f32,
    /// The drop a jump's reach was measured at.
    pub drop: Option<f32>,
    /// The widest gap he still crosses by grabbing the far edge and
    /// hanging, past `value`, which lands him on top. Only the measuring
    /// tool reads it.
    pub hang: Option<f32>,
    pub evidence: Vec<String>,
}

/// The schemas of [`FILE`] and [`ARSENAL`], by name, for an editor
/// (`zootr_logic::rules::schema`).
pub fn schemas() -> [(&'static str, serde_json::Value); 2] {
    use zootr_logic::rules::schema::{root, titled};
    [
        (
            "limits",
            titled(root::<Body>(), "Link's body", "`player/limits.toml`"),
        ),
        (
            "arsenal",
            titled(root::<Arsenal>(), "Link's gear", "`player/arsenal.toml`"),
        ),
    ]
}

impl Limits {
    fn parse(text: &str, arsenal: &str) -> Result<Self> {
        let Body {
            margin,
            child,
            adult,
        } = toml::from_str(text)?;
        let Arsenal {
            range,
            hook_past,
            dive,
        } = toml::from_str(arsenal)?;
        let limits = Limits {
            margin,
            child,
            adult,
            range,
            hook_past,
            dive,
        };
        ensure!(
            (0.0..=1.0).contains(&limits.margin),
            "margin {} isn't a share",
            limits.margin
        );
        for (age, reach) in [("child", &limits.child), ("adult", &limits.adult)] {
            let all = [
                Some(&reach.step_up),
                Some(&reach.sunk_step_up),
                Some(&reach.sunk_slope),
                Some(&reach.drop),
                Some(&reach.float),
                Some(&reach.climb_out),
                reach.double_step_up.as_ref(),
                reach.level_jump.as_ref(),
                reach.double_jump.as_ref(),
                reach.edge_jump.as_ref(),
                reach.hover.as_ref(),
                reach.hover_fall.as_ref(),
                reach.glide.as_ref(),
            ];
            ensure!(
                (all.into_iter().chain(reach.hand.all()))
                    .flatten()
                    .all(|l| !l.evidence.is_empty()),
                "a {age} limit has no evidence"
            );
            let gaps = [&reach.level_jump, &reach.double_jump, &reach.hover];
            for jump in gaps.into_iter().flatten() {
                ensure!(
                    jump.hang.is_none_or(|h| h > jump.value),
                    "a {age} jump hangs no further than it lands"
                );
            }
            ensure!(
                (reach.hover_fall.iter().chain(&reach.glide))
                    .all(|f| f.drop.is_some_and(|d| d > 0.0)),
                "a {age} fall in the boots or with a Cucco has no drop"
            );
            // A leap's arc runs through both jumps: it needs a level jump
            // with some length, and an edge jump further at a real drop.
            if let Some(level) = &reach.level_jump {
                ensure!(level.value > 0.0, "the {age} level jump is no length");
            }
            if let Some(edge) = &reach.edge_jump {
                ensure!(
                    edge.drop.is_some_and(|d| d > 0.0),
                    "the {age} edge jump has no drop"
                );
                let level = reach.level_jump.as_ref().map_or(0.0, |l| l.value);
                ensure!(
                    edge.value > level,
                    "the {age} edge jump is no further than the level jump"
                );
            }
        }
        for (word, l) in limits.range.all() {
            ensure!(!l.evidence.is_empty(), "the {word} range has no evidence");
        }
        for (word, l) in limits.dive.all() {
            ensure!(!l.evidence.is_empty(), "the {word} dive has no evidence");
        }
        Ok(limits)
    }

    /// How far from `holder` Link at his age takes it by hand, `None`
    /// until measured.
    pub fn hand(&self, child: bool, holder: Holder) -> Option<f32> {
        self.reach(child).hand.get(holder).map(|l| l.value)
    }

    /// Link's reach at his age.
    pub fn reach(&self, child: bool) -> &Reach {
        if child { &self.child } else { &self.adult }
    }

    /// How deep water is before Link at his age floats in it.
    pub fn float(&self, child: bool) -> f32 {
        self.reach(child).float.value
    }

    /// The highest shore either age climbs out onto: the graph doesn't
    /// know who swims, so it takes the lower.
    pub fn climb_out(&self) -> f32 {
        self.child.climb_out.value.min(self.adult.climb_out.value)
    }

    /// The highest ledge the graph steps onto, either age: [`today`]'s.
    pub fn step_up(&self) -> f32 {
        today::STEP_UP
    }

    /// The jumps glitchless logic links: `margin` of [`today`]'s.
    pub fn jumps(&self) -> Jumps {
        self.jumps_of(today::LEVEL_JUMP, today::HOVER, self.margin)
    }

    /// `share` of the jumps a child was measured to land. An adult's go
    /// further.
    pub fn measured(&self, share: f32) -> Jumps {
        let row = |l: &Option<Limit>| l.as_ref().map_or(0.0, |l| l.value);
        let jumps = self.jumps_of(row(&self.child.level_jump), row(&self.child.hover), share);
        let fall = |l: &Option<Limit>| l.as_ref().and_then(|l| Some((l.value, l.drop?)));
        Jumps {
            sink: fall(&self.child.hover_fall),
            glide: fall(&self.child.glide),
            ..jumps
        }
    }

    fn jumps_of(&self, level: f32, hover: f32, share: f32) -> Jumps {
        let edge = self.child.edge_jump.as_ref();
        Jumps {
            level,
            hover,
            edge: edge.and_then(|e| Some((e.value, e.drop.filter(|d| *d > 0.0)?))),
            sink: None,
            glide: None,
            share,
            pad: 0.0,
        }
    }

    /// The widest level gap glitchless logic links.
    pub fn level_jump(&self) -> f32 {
        self.jumps().level()
    }

    /// The widest level gap glitchless logic links for the Hover Boots.
    pub fn hover(&self) -> f32 {
        self.jumps().hover()
    }

    /// How far from Link's hand the Hookshot (or with `long`, the
    /// Longshot) sticks in a target's nearest face: its range, and the
    /// tip's reach past it.
    pub fn hook(&self, long: bool) -> f32 {
        let range = match long {
            true => &self.range.longshot,
            false => &self.range.hookshot,
        };
        range.value + self.hook_past.value
    }

    /// The weapons that hit a target `d` m from Link, within `margin` of
    /// their range. The longshot only where the hookshot falls short, as
    /// every longshot is a hookshot too.
    pub fn reaching(&self, d: f32) -> Vec<Ability> {
        let within = |l: &Limit| d <= l.value * self.margin;
        let hookshot = within(&self.range.hookshot);
        (self.range.all().into_iter())
            .filter(|(w, l)| within(l) && !(*w == Ability::Longshot && hookshot))
            .map(|(w, _)| w)
            .collect()
    }

    /// The deepest drop the graph links, either age: [`today`]'s.
    pub fn drop(&self) -> f32 {
        today::DROP
    }

    /// How far past an edge a running jump lands for a fall of `h` m, as
    /// glitchless logic links it ([`Jumps::leap`]).
    pub fn leap(&self, h: f32) -> f32 {
        self.jumps().leap(h)
    }
}

/// How far Link jumps and floats, each counted up to a share of its limit.
#[derive(Clone, Copy, Debug)]
pub struct Jumps {
    level: f32,
    hover: f32,
    /// How far the edge jump goes, and how far down it lands.
    edge: Option<(f32, f32)>,
    /// How much further a float goes that lands lower, and how far down that
    /// is.
    sink: Option<(f32, f32)>,
    /// How far out a Cucco carries him, and how far down that is.
    glide: Option<(f32, f32)>,
    share: f32,
    /// How much further than he goes to look, in m.
    pad: f32,
}

impl Jumps {
    /// These, looked for `by` m past where he lands.
    pub fn padded(self, by: f32) -> Self {
        Self { pad: by, ..self }
    }

    /// The widest level gap he jumps, in m.
    pub fn level(&self) -> f32 {
        self.level * self.share + self.pad
    }

    /// The widest level gap the Hover Boots carry him over, in m.
    pub fn hover(&self) -> f32 {
        self.hover * self.share + self.pad
    }

    /// How far the Hover Boots carry him onto floor `h` m lower, in m: he
    /// goes on as he falls, for as long as a fall of `h` takes.
    pub fn floats(&self, h: f32) -> f32 {
        let sinks = |(far, drop): (f32, f32)| far * (h.max(0.0) / drop).sqrt();
        self.hover() + self.sink.map_or(0.0, sinks) * self.share
    }

    /// How far out a Cucco carries him, run off an edge, onto floor `h` m
    /// lower, in m.
    pub fn glide(&self, h: f32) -> f32 {
        let out = |(far, drop): (f32, f32)| far / drop * h.max(0.0);
        self.glide.map_or(0.0, out) * self.share
    }

    /// How far past an edge a running jump lands for a fall of `h` m: the
    /// arc d(h) = L/2 (1 + sqrt(1 + h/u)) through the level jump (L at
    /// h = 0) and the edge jump (at its drop). 0 without the edge jump.
    pub fn leap(&self, h: f32) -> f32 {
        let Some((far, drop)) = self.edge else {
            return 0.0;
        };
        let ratio = 2.0 * far / self.level - 1.0;
        let apex = drop / (ratio * ratio - 1.0);
        self.level / 2.0 * (1.0 + (1.0 + h.max(0.0) / apex).sqrt()) * self.share + self.pad
    }
}

/// What derive and nav read today in place of the rows that moved when
/// they were played by age (2026-12-18): the numbers derive was built on,
/// so no derived file moves until derive itself moves onto the rows.
mod today {
    /// The highest ledge, in m: the child's clamber, StartJumpClamberHeight.
    pub const STEP_UP: f32 = 0.99;
    /// The deepest drop either age lands, in m.
    pub const DROP: f32 = 5.0;
    /// The child's level jump, in m, before `margin`.
    pub const LEVEL_JUMP: f32 = 3.15;
    /// The adult's Hover Boots float across a level gap, in m, before
    /// `margin`.
    pub const HOVER: f32 = 5.8;
}

/// The limits, read once.
pub fn limits() -> &'static Limits {
    static LIMITS: LazyLock<Limits> =
        LazyLock::new(|| Limits::parse(text(), arsenal()).expect(FILE));
    &LIMITS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limits_schemas_are_fresh() {
        zootr_logic::rules::schema::assert_fresh(&schemas());
    }

    #[test]
    fn the_graph_keeps_today_s_numbers_whatever_the_rows_say() {
        let mut l = Limits::parse(text(), arsenal()).unwrap();
        let graph = |l: &Limits| {
            (
                l.step_up(),
                l.drop(),
                l.level_jump(),
                l.hover(),
                l.leap(2.1),
            )
        };
        let before = graph(&l);
        for r in [&mut l.child, &mut l.adult] {
            (r.step_up.value, r.drop.value) = (9.0, 9.0);
            for jump in [&mut r.level_jump, &mut r.hover].into_iter().flatten() {
                jump.value = 9.0;
            }
        }
        assert_eq!(graph(&l), before);
        assert!(l.drop() >= 4.65, "a child lands a measured 4.65 m drop");
    }

    #[test]
    fn a_share_of_the_measured_jumps_counts_from_the_rows() {
        let l = limits();
        let row = |r: &Option<Limit>| r.as_ref().unwrap().value;
        let (level, hover) = (row(&l.child.level_jump), row(&l.child.hover));
        let edge = l.child.edge_jump.as_ref().unwrap();
        let all = l.measured(1.0);
        assert_eq!((all.level(), all.hover()), (level, hover));
        let sink = l.child.hover_fall.as_ref().unwrap();
        assert_eq!(all.floats(-1.0), hover);
        assert_eq!(all.floats(sink.drop.unwrap()), hover + sink.value);
        assert_eq!(l.jumps().floats(3.0), l.hover(), "derive's stays level");
        assert_eq!(all.leap(0.0), level);
        assert!((all.leap(edge.drop.unwrap()) - edge.value).abs() < 0.01);
        assert_eq!(l.measured(0.5).leap(3.0), all.leap(3.0) * 0.5);
        // An adult is counted on for no more than he does.
        assert!(row(&l.adult.level_jump) >= level && row(&l.adult.hover) >= hover);
    }

    #[test]
    fn an_edge_jump_no_further_than_the_level_jump_is_refused() {
        // A Windows checkout ends lines with CRLF.
        let text = text().replace("\r\n", "\n");
        let short = text.replacen("value = 5.2\ndrop = 4.65", "value = 3.0\ndrop = 4.65", 1);
        assert_ne!(short, text);
        assert!(
            Limits::parse(&short, arsenal())
                .unwrap_err()
                .to_string()
                .contains("no further")
        );
        let flat = text.replacen("value = 5.2\ndrop = 4.65", "value = 5.2\ndrop = 0.0", 1);
        assert!(
            Limits::parse(&flat, arsenal())
                .unwrap_err()
                .to_string()
                .contains("no drop")
        );
    }

    #[test]
    fn a_hang_no_further_than_the_landing_is_refused() {
        // A Windows checkout ends lines with CRLF.
        let text = text().replace("\r\n", "\n");
        let short = text.replacen("hang = 3.9", "hang = 3.0", 1);
        assert_ne!(short, text);
        assert!(
            Limits::parse(&short, arsenal())
                .unwrap_err()
                .to_string()
                .contains("hangs no further")
        );
    }

    #[test]
    fn a_target_takes_the_weapons_whose_range_reaches_it() {
        use Ability::*;
        let l = limits();
        let at = |d| l.reaching(d);
        assert_eq!(at(5.0), [Slingshot, Bow, Boomerang, Hookshot, DinsFire]);
        // The Deku basement vine gold skulltula, past Din's Fire.
        assert_eq!(at(7.7), [Slingshot, Bow, Boomerang, Hookshot]);
        assert_eq!(at(12.0), [Slingshot, Bow, Longshot]);
        assert!(at(30.0).is_empty());
    }

    #[test]
    fn a_leap_runs_through_both_measured_jumps() {
        let l = limits();
        let level = today::LEVEL_JUMP;
        let edge = l.child.edge_jump.as_ref().unwrap();
        assert!((l.leap(0.0) - level * l.margin).abs() < 1e-4);
        assert!((l.leap(edge.drop.unwrap()) - edge.value * l.margin).abs() < 1e-4);
        // A 2.1 m fall: about 3.6 m.
        assert!((3.5..3.75).contains(&l.leap(2.1)), "{}", l.leap(2.1));
    }

    #[test]
    fn hand_reach_is_per_holder_and_age_and_none_until_measured() {
        let l = limits();
        assert_eq!(l.hand(true, Holder::SmallChest), Some(1.25));
        assert_eq!(l.hand(true, Holder::BigChest), Some(1.35));
        assert_eq!(l.hand(false, Holder::BigChest), None);
        // A hand reach needs its evidence like any limit. A Windows
        // checkout ends lines with CRLF.
        let text = text().replace("\r\n", "\n");
        let bare = text.replacen(
            "evidence = [\n    \"measured: Kakariko pot, +90, 180 and -90 degrees: shown 1.04, 1.05, 1.10 (run-pot-child2)\",\n]",
            "evidence = []",
            1,
        );
        assert_ne!(bare, text);
        assert!(Limits::parse(&bare, arsenal()).is_err());
    }

    #[test]
    fn a_limit_without_evidence_is_refused() {
        let bare = text().replacen(
            "evidence = [\"measured: tops 6.4, hangs at 7.45 and 7.5, falls at 8.0\"]",
            "evidence = []",
            1,
        );
        assert_ne!(bare, text());
        assert!(
            Limits::parse(&bare, arsenal())
                .unwrap_err()
                .to_string()
                .contains("no evidence")
        );
    }
}
