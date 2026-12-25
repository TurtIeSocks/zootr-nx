//! What `zootr photo` photographs and what it writes: each check's
//! subject (its age, map, spot and prep) and its line in `photos.jsonl`,
//! as the ledger's `photos/index.json` keeps it.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use anyhow::Result;
use ounce_romfs::Romfs;
use serde::{Deserialize, Serialize};

use super::nightly;
use crate::sweep::ledger;
use crate::sweep::plan::{Planned, Steps, Trigger};
use crate::sweep::spot::presets;
use zootr_derive::nav::kinds;
use zootr_edits::cows;
use zootr_game::known::{AreaName, MapName};
use zootr_game::placed;
use zootr_game::warp::Side;
use zootr_logic::shape::cached;
use zootr_seed::ledger::{Row, Why};

/// The run's photo lines, one per check.
pub const LINES: &str = "photos.jsonl";

/// Where a check is photographed from.
#[derive(Clone, Debug, PartialEq)]
pub enum Spot {
    /// Its own placement, by hash.
    Placed(u64),
    /// The giver standing here: a gift's or shop's, as the sweep's planner
    /// found them.
    At([f32; 3]),
}

/// What a check's holder needs to be there, untouched: a `NoBake` chest
/// raised, a keeper out. The sweep's plan of it, without the use.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Prep {
    /// GameData values held through the load, as `NAME=VALUE`.
    pub ready: Vec<String>,
    /// Quest steps run through the quest system before the teleport.
    pub steps: Steps,
}

impl Prep {
    /// The prep of `p`: its presets, and the values held back for its foes
    /// (no foe is beaten here).
    fn of(p: &Planned) -> Self {
        let mut ready = presets(p);
        let mut steps = vec![];
        if let Trigger::Open {
            latch, steps: s, ..
        } = &p.trigger
        {
            ready.extend(latch.iter().cloned());
            steps.clone_from(s);
        }
        Self { ready, steps }
    }
}

/// One check to photograph.
#[derive(Clone, Debug, PartialEq)]
pub struct Subject {
    pub hash: u64,
    pub child: Option<bool>,
    /// Its map and spot, or none to stand beside.
    pub at: Option<(MapName, Spot)>,
    /// What Hob looks for: `chest`, `person`, `heart container`.
    pub what: String,
    pub prep: Prep,
}

/// How a check's photo came out, as `photos.jsonl` spells it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shot {
    /// A side passed: Hob saw the holder from it.
    #[serde(rename = "framed")]
    Framed,
    /// No side passed, the first frame kept.
    #[serde(rename = "best effort")]
    BestEffort,
    /// No spot to stand beside, or no landing Link could stand on.
    #[default]
    #[serde(rename = "no spot")]
    NoSpot,
    /// The maintainer took it by hand.
    #[serde(rename = "by hand")]
    ByHand,
}

/// One check's photo, as the ledger's `photos/index.json` keeps it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub hash: String,
    pub map: Option<String>,
    pub age: Option<String>,
    pub time: Option<String>,
    /// The side Link stood on when Hob saw the holder.
    pub side: Option<Side>,
    /// How many steps back from that side.
    pub step: u32,
    pub verdict: Shot,
    /// The placement photographed in the check's place: a gift's giver.
    pub giver: Option<String>,
    pub at: String,
    pub build: Option<String>,
    pub seed: Option<String>,
}

impl Line {
    /// The placement this line photographed: its giver, or the check.
    pub(super) fn subject(&self) -> Option<u64> {
        self.giver.as_ref().unwrap_or(&self.hash).parse().ok()
    }
}

impl std::fmt::Display for Subject {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let age = match self.child {
            Some(true) => "child",
            Some(false) => "adult",
            None => "either",
        };
        let (map, spot) = match &self.at {
            Some((map, Spot::Placed(h))) if *h == self.hash => (map.get(), "itself".into()),
            Some((map, Spot::Placed(h))) => (map.get(), format!("placed {h}")),
            Some((map, Spot::At(at))) => (map.get(), format!("giver at {at:?}")),
            None => ("-", "no spot".into()),
        };
        write!(f, "{}\t{map}\t{age}\t{spot}", self.hash)
    }
}

/// A giver's map and where they stand in it.
type Giver = (MapName, [f32; 3]);

/// The checks to photograph, `area`'s alone or `hashes` alone when given,
/// grouped by map so each map loads once.
pub fn subjects(romfs: &Romfs, area: Option<&str>, hashes: &[u64]) -> Result<Vec<Subject>> {
    let (ledger, planned) = ledger::planned(romfs)?;
    let plans: HashMap<u64, &Planned> = planned.iter().map(|p| (p.spot.hash, p)).collect();
    let givers = crate::sweep::plan::givers(romfs)?;
    let rows = (ledger.rows.iter())
        .filter(|r| matches!(r.left_out, None | Some(Why::Eie { .. })))
        .filter(|r| area.is_none_or(|a| r.area == a))
        .filter(|r| hashes.is_empty() || hashes.contains(&r.hash));
    let mut areas = HashMap::new();
    let mut out = Vec::new();
    for r in rows {
        let area = AreaName::of(&r.area);
        let poses = cached(&mut areas, area, || placed::poses_in(romfs, &area))?;
        let maps = (poses.iter())
            .filter(|(_, placed)| placed.contains_key(&r.hash))
            .map(|(map, _)| *map);
        let plan = plans.get(&r.hash).copied();
        out.push(subject(r, maps, givers.get(&r.hash), plan));
    }
    out.sort_by(|a, b| {
        (&a.at.as_ref().map(|(m, _)| m), a.child).cmp(&(&b.at.as_ref().map(|(m, _)| m), b.child))
    });
    Ok(out)
}

/// The check `r` as a subject: placed itself in `maps`, given by `giver`
/// and swept by `plan`. A gift is shot at who gives it and a shop's slot at
/// its keeper, any other check where it stands.
fn subject(
    r: &Row,
    maps: impl Iterator<Item = MapName>,
    giver: Option<&Giver>,
    plan: Option<&Planned>,
) -> Subject {
    let child = first_age(r.logic.iter().map(|n| n.era.as_str()));
    let placed = map_for(maps, child).map(|m| (m, Spot::Placed(r.hash)));
    let giver = giver.map(|(map, at)| (*map, Spot::At(*at)));
    let talk = match plan.map(|p| &p.trigger) {
        Some(Trigger::Talk { map, face, .. }) => Some((*map, Spot::At(*face))),
        _ => None,
    };
    let at = match r.kind {
        "gift" => giver.or(talk).or(placed),
        "shop" => talk.or(placed),
        _ => placed.or(talk),
    };
    let what = match &at {
        Some((_, Spot::At(_))) if !cows::is_holder(&r.holder) => "person".into(),
        _ => what(&r.holder, &r.name),
    };
    Subject {
        hash: r.hash,
        child: (at.as_ref().and_then(|(map, _)| placed::era(map))).or(child),
        at,
        what,
        prep: plan.map(Prep::of).unwrap_or_default(),
    }
}

/// The first age logic lets reach a check: child when both can.
fn first_age<'a>(eras: impl Iterator<Item = &'a str>) -> Option<bool> {
    let eras: HashSet<&str> = eras.collect();
    match (eras.contains("child"), eras.contains("adult")) {
        (true, _) => Some(true),
        (false, true) => Some(false),
        _ => None,
    }
}

/// The map of `maps` to shoot in as `child`: one of that age (child when
/// either), else one with no age, else any.
fn map_for(maps: impl Iterator<Item = MapName>, child: Option<bool>) -> Option<MapName> {
    let maps: Vec<MapName> = maps.collect();
    let want = Some(child.unwrap_or(true));
    (maps.iter().find(|m| placed::era(m) == want))
        .or_else(|| maps.iter().find(|m| placed::era(m).is_none()))
        .or_else(|| maps.first())
        .copied()
}

/// What Hob looks for in the frame of `holder`, the check named `name`:
/// its kind, or the item itself when it stands alone (a heart container).
fn what(holder: &str, name: &str) -> String {
    if nightly(holder) {
        "Gold Skulltula".into()
    } else if cows::is_holder(holder) {
        "cow".into()
    } else {
        match kinds::word(holder) {
            Some("item") | None => name.to_lowercase(),
            Some(word) => word.into(),
        }
    }
}

/// The lines `dir` already holds, by check: a later line wins.
pub fn done(dir: &Path) -> HashMap<u64, Line> {
    read(&dir.join(LINES))
}

/// The lines of `file`, by check: a later line wins.
fn read(file: &Path) -> HashMap<u64, Line> {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    (text.lines())
        .filter_map(|l| serde_json::from_str::<Line>(l).ok())
        .filter_map(|l| Some((l.hash.parse().ok()?, l)))
        .collect()
}

/// The side each holder in `file` was framed from, by check: a sweep
/// tries it first.
pub fn sides(file: &Path) -> HashMap<u64, Side> {
    (read(file).into_iter())
        .filter(|(_, l)| l.verdict == Shot::Framed)
        .filter_map(|(hash, l)| Some((hash, l.side?)))
        .collect()
}

/// `line` as a photo shot by hand: [`Shot::ByHand`], with no side.
pub(super) fn by_hand(line: Line) -> Line {
    Line {
        verdict: Shot::ByHand,
        side: None,
        step: 0,
        ..line
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_game::known::{actor, item};

    #[test]
    fn a_hand_shot_says_so_and_has_no_side() {
        let line = Line {
            hash: "1".into(),
            map: Some("FakeHill_Child".into()),
            time: Some("night".into()),
            side: Some(Side::Left),
            step: 1,
            verdict: Shot::BestEffort,
            ..Line::default()
        };
        let hand = by_hand(line.clone());
        assert_eq!(
            (hand.verdict, hand.side, hand.step),
            (Shot::ByHand, None, 0)
        );
        assert_eq!((hand.map, hand.time), (line.map, line.time));
    }

    #[test]
    fn the_first_age_is_child_when_both_reach_it() {
        assert_eq!(first_age(["adult", "child"].into_iter()), Some(true));
        assert_eq!(first_age(["adult"].into_iter()), Some(false));
        assert_eq!(first_age([].into_iter()), None);
    }

    #[test]
    fn the_map_is_the_ages_then_an_ageless_one() {
        let [adult, child, temple] =
            ["FakeHill_Adult", "FakeHill_Child", "FakeTemple"].map(MapName::of);
        let maps = [adult, child];
        assert_eq!(map_for(maps.into_iter(), Some(false)), Some(adult));
        assert_eq!(map_for(maps.into_iter(), None), Some(child));
        assert_eq!(map_for([temple].into_iter(), Some(false)), Some(temple));
        assert_eq!(map_for([].into_iter(), None), None);
    }

    #[test]
    fn a_run_resumes_from_its_lines_and_a_later_line_wins() {
        let dir = scratch::dir("zootr-photo");
        std::fs::create_dir_all(&dir).unwrap();
        let line = |hash: &str, verdict| Line {
            hash: hash.into(),
            verdict,
            ..Line::default()
        };
        let text = [
            line("1", Shot::BestEffort),
            line("2", Shot::Framed),
            line("1", Shot::Framed),
        ]
        .map(|l| serde_json::to_string(&l).unwrap())
        .join("\n");
        std::fs::write(dir.join(LINES), text + "\nnot json\n").unwrap();
        let done = done(&dir);
        assert_eq!(done.len(), 2);
        assert_eq!(done[&1].verdict, Shot::Framed);
        let side = Line {
            hash: "3".into(),
            side: Some(Side::Left),
            verdict: Shot::Framed,
            ..Line::default()
        };
        let text = serde_json::to_string(&side).unwrap();
        std::fs::write(dir.join("sides.jsonl"), text).unwrap();
        assert_eq!(sides(&dir.join("sides.jsonl")), [(3, Side::Left)].into());
    }

    #[test]
    fn a_line_reads_as_the_ledgers_photo() {
        let line = Line {
            hash: "1".into(),
            side: Some(Side::Left),
            giver: Some("9".into()),
            ..Line::default()
        };
        let json = serde_json::to_value(&line).unwrap();
        assert_eq!(json["side"], "left");
        let spelt = [Shot::Framed, Shot::BestEffort, Shot::NoSpot, Shot::ByHand]
            .map(|s| serde_json::to_value(s).unwrap());
        assert_eq!(spelt, ["framed", "best effort", "no spot", "by hand"]);
        assert_eq!(line.subject(), Some(9));
    }

    #[test]
    fn hob_looks_for_what_the_holder_is() {
        needs_names!();
        let gold = format!("{}_01", actor::ENEMY_SKULLTULA_GOLD.get());
        assert_eq!(what(&gold, "Gold Skulltula"), "Gold Skulltula");
        assert_eq!(what(actor::OBJ_T_BOX_A_01, "Small Key"), "chest");
        let heart = what(item::OBJ_HEART_CONTAINER, "Heart container");
        assert_eq!(heart, "heart container");
    }

    #[test]
    fn a_shop_and_a_gift_are_shot_at_their_giver_and_a_chest_where_it_stands() {
        needs_names!();
        let [hill, shop] = ["FakeHill_Child", "FakeShop_Adult"].map(MapName::of);
        let keeper = Planned::with(Trigger::Talk {
            map: shop,
            at: [0.0; 3],
            face: [1.0; 3],
            steps: vec![],
            ready: vec!["FakeFlag".into()],
            then: None,
            give: None,
            counter: true,
            halt: None,
        });
        let row = |kind| Row {
            hash: 7,
            kind,
            holder: actor::OBJ_T_BOX_A_01.to_string(),
            ..Row::default()
        };
        let giver = (hill, [2.0; 3]);
        let of = |kind, giver, plan| {
            let s = subject(&row(kind), [hill].into_iter(), giver, plan);
            (s.at.unwrap(), s.child, s.what)
        };
        let person = |map, at, child| ((map, Spot::At(at)), Some(child), "person".to_string());
        let itself = ((hill, Spot::Placed(7)), Some(true), "chest".to_string());
        // Who gives it is told from the gift itself first, then its plan.
        let talk = Some(&keeper);
        assert_eq!(of("gift", Some(&giver), talk), person(hill, [2.0; 3], true));
        assert_eq!(of("gift", None, talk), person(shop, [1.0; 3], false));
        assert_eq!(of("shop", None, talk), person(shop, [1.0; 3], false));
        assert_eq!(of("shop", None, None), itself);
        assert_eq!(of("chest", Some(&giver), talk), itself);
        let prep = subject(&row("shop"), [].into_iter(), None, talk).prep;
        assert_eq!(prep.ready, ["FakeFlag"]);
    }
}
