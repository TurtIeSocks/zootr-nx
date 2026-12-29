//! The report of what a seed placed.

use serde::{Deserialize, Serialize};
use zootr_ids::dogs::Spots;

use crate::entrances::{Spawns, Warps};
use crate::game::Release;
use crate::known::ItemName;
use crate::spots::{Door, Spot, u64_text};

/// What `write_mod` changed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Written {
    /// GameData edits as `name: old -> new`.
    pub defaults: Vec<String>,
    /// Placements changed, child and adult copies counted apart.
    pub actors: usize,
    pub files: usize,
    /// Each stand-in built for one holder, by the holder
    /// (`pickups::stand_ins`), for its spot's [`Spot::taken`].
    #[serde(skip)]
    #[cfg_attr(feature = "specta", specta(skip))]
    pub stand_ins: Vec<(u64, String)>,
    /// The build of the game the mod was made for. Seeds from before it
    /// was kept were all made for 1.1.1, the default.
    #[serde(default)]
    pub release: Release,
    /// What each mod lost to the seed or a higher mod, and the colors a
    /// mod's file couldn't take, one line each.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub custom_files: Vec<crate::overlay::ModNote>,
}

impl std::fmt::Display for Written {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        for line in &self.defaults {
            writeln!(f, "default {line}")?;
        }
        write!(f, "{} placement(s), {} file(s)", self.actors, self.files)
    }
}

/// An item Link gets outside the shuffle, in the round that collects it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct RoundEvent {
    pub round: u16,
    pub name: String,
}

/// The spoiler a seed writes beside its mod.
pub const SPOILER: &str = "spoiler.txt";

/// The spoiler's heading over the checks left vanilla as impossible.
pub const IMPOSSIBLE: &str = "Left vanilla: impossible on this seed";

/// How a spoiler starts, before its seed.
const SEED_LINE: &str = "seed ";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Report {
    #[serde(with = "u64_text")]
    #[cfg_attr(feature = "specta", specta(type = String))]
    pub seed: u64,
    /// Sorted by area name, then spot name, then hash.
    pub spots: Vec<Spot>,
    #[serde(flatten)]
    pub written: Written,
    /// The sources each round of a playthrough collects.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<RoundEvent>,
    /// Seeds from before the spots kept their round and hero: the Way of
    /// the Hero as `Area: place -> item`, by area. New seeds leave it empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub way: Vec<String>,
    /// Seeds from before the spots kept their round: what each round
    /// collected. New seeds leave it empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub playthrough: Vec<Vec<String>>,
    /// Checks logic can't show a way into yet, as `Area: place`. They hold
    /// filler.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unprovable: Vec<String>,
    /// The checks the exclusion list kept to filler on this seed, by name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub excluded: Vec<String>,
    /// The exclusion list's names no check has, dropped from this seed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unknown_excluded: Vec<String>,
    /// What logic starts Link with. Empty for seeds from before it was kept.
    #[serde(default, skip_serializing_if = "Start::is_empty")]
    pub start: Start,
    /// Each shuffled dungeon door. Empty while doors stay put.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entrances: Vec<Door>,
    /// Each dungeon whose small keys come as one ring, by name. Empty when
    /// none do.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub key_rings: Vec<String>,
    /// Each silver rupee puzzle whose rupees come as one pouch, by the pouch's
    /// name. Empty when none do.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub silver_pouches: Vec<String>,
    /// Each gossip stone's hint, in the order the stones take them. Empty
    /// with hints off, and for seeds from before they were kept.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stones: Vec<StoneHint>,
    /// Each teller of a dedicated hint and what it says. Empty with none on,
    /// and for seeds from before they were kept.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub special: Vec<SpecialHint>,
    /// Where Return to Start lands each age, as `(age, place)`. Empty for
    /// seeds from before it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub return_to: Vec<(String, String)>,
    /// Where each age starts, which the tracker's logic reads. Vanilla for
    /// seeds from before spawns shuffled.
    #[serde(default, skip_serializing_if = "Spawns::is_vanilla")]
    #[cfg_attr(feature = "specta", specta(skip))]
    pub spawns: Spawns,
    /// Where each warp song and owl lands. Vanilla for seeds from before
    /// they shuffled.
    #[serde(default, skip_serializing_if = "Warps::is_vanilla")]
    #[cfg_attr(feature = "specta", specta(skip))]
    pub warps: Warps,
    /// Each moved dog's spot. Empty while they stay where the game has them,
    /// and for seeds from before they moved.
    #[serde(default, skip_serializing_if = "Spots::is_empty")]
    #[cfg_attr(feature = "specta", specta(skip))]
    pub dogs: Spots,
    /// Each gate's goal, Random's as rolled. Empty when no gate waits on
    /// one, and for seeds from before goals.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub goals: Vec<crate::goals::SeedGoal>,
}

/// A gossip stone and the hint it reads.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct StoneHint {
    /// What the stone says. A report from before kinds reads as `Item`.
    #[serde(default, skip_serializing_if = "crate::hints::Kind::is_item")]
    pub kind: crate::hints::Kind,
    /// The stone's instance name.
    pub name: String,
    /// The hinted area, by the pause map's key (`hints::area`), or another
    /// slot's check in words. Older seeds' item hints keep their Banc
    /// folder, as [`Spot::area`].
    pub area: String,
    pub area_name: String,
    /// The check's own name there, when the seed's hints say it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub place: String,
    /// The dog's word for a dog hint, whose name is `item_name`. Both are
    /// empty for a barren one.
    pub item: String,
    pub item_name: String,
    /// The hinted spot, for whether Link holds its item yet. None for
    /// another slot's check.
    #[serde(default, with = "u64_text::maybe")]
    #[cfg_attr(feature = "specta", specta(type = Option<String>))]
    pub hash: Option<u64>,
    /// The way an entrance hint tells of, which stands in `area`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub way: Option<StoneWay>,
}

/// A teller of a dedicated hint (`hints::Teller`) and what it says.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct SpecialHint {
    /// The key of its read Bool and of the seed's history.
    pub name: String,
    /// What the player calls it.
    pub title: String,
    /// Each item it names: the altar names several.
    pub says: Vec<Told>,
}

/// One item a dedicated hint names, and where it is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Told {
    /// The item's area, as [`Spot::area`], or another slot's check in words.
    pub area: String,
    pub area_name: String,
    /// The check holding it, by name, when the hint says which.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub place: String,
    pub item: String,
    pub item_name: String,
    /// The spot holding it. None for another slot's check.
    #[serde(default, with = "u64_text::maybe")]
    #[cfg_attr(feature = "specta", specta(type = Option<String>))]
    pub hash: Option<u64>,
}

/// The way a stone tells of, with the two other areas it names.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct StoneWay {
    pub way: crate::hints::door::Way,
    /// Where it led in the game, by name.
    pub vanilla_name: String,
    /// Where it leads in this seed, by name.
    pub to_name: String,
}

/// What logic counts Link as having before round 1.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Start {
    /// Starting items and what presets hand over, by name.
    pub items: Vec<Held>,
    /// The settings logic's rules read that are on, by label, a choice with
    /// its pick.
    pub settings: Vec<String>,
}

impl Start {
    fn is_empty(&self) -> bool {
        self.items.is_empty() && self.settings.is_empty()
    }

    /// What the spoiler lists: without the drops a preset only marks picked
    /// up, whose texts it skips. Link holds none of them.
    pub fn listed(mut self) -> Self {
        (self.items)
            .retain(|h| !h.from.is_empty() || !crate::presets::is_pickup(&ItemName::of(&h.item)));
        self
    }
}

/// An item Link starts with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Held {
    pub item: String,
    pub name: String,
    pub count: u32,
    /// The checks, by hash, whose pool slots its copies left.
    #[serde(default, with = "u64_text::many")]
    #[cfg_attr(feature = "specta", specta(type = Vec<String>))]
    pub from: Vec<u64>,
    /// Where the copies no check gave came from (a preset's label, the
    /// starting inventory), when there are any.
    #[serde(default)]
    pub via: Option<String>,
}

impl Report {
    pub fn changed(&self) -> usize {
        self.spots.iter().filter(|s| s.item != s.vanilla).count()
    }

    /// How many spots hold their own item without a shuffle ([`Spot::kept`]).
    pub fn kept(&self) -> usize {
        self.spots.iter().filter(|s| s.kept).count()
    }

    /// The seed a spoiler names on its first line.
    pub fn spoiler_seed(spoiler: &str) -> Option<u64> {
        let line = spoiler.lines().next()?;
        line.strip_prefix(SEED_LINE)?.trim().parse().ok()
    }

    /// The spoiler's text: the header, what was rolled, each check by area,
    /// then the Way of the Hero, the playthrough and what's out of logic.
    pub fn spoiler(&self, icons: &[String]) -> String {
        let width = self.spots.iter().map(|s| s.name().chars().count());
        let width = width.max().unwrap_or(0);
        let mut out = format!("{SEED_LINE}{}\nicons {}\n", self.seed, icons.join(" · "));
        let release = self.written.release;
        out += &format!("game {}\n", release.name());
        if let Some(notice) = release.notice() {
            out += &format!("{notice}\n");
        }
        // Each shuffled exit, then each rolled start, as `(from, to)`.
        let doors = (self.entrances.iter()).map(|d| (d.name(), d.dungeon_name.clone()));
        let spawns = (!self.spawns.is_vanilla())
            .then_some([
                ("Child spawn", &self.spawns.child),
                ("Adult spawn", &self.spawns.adult),
            ])
            .into_iter()
            .flatten()
            .map(|(from, to)| (from.to_owned(), to.name.clone()));
        let rows: Vec<(String, String)> = doors.chain(spawns).chain(self.warps.rows()).collect();
        if !rows.is_empty() {
            let width = rows.iter().map(|(from, _)| from.chars().count());
            let width = width.max().unwrap_or(0);
            out += "\nEntrances\n";
            for (from, to) in &rows {
                out += &format!("  {from:<width$}  -> {to}\n");
            }
        }
        if !self.return_to.is_empty() {
            out += "\nWarp (N64)\n";
            for (age, place) in &self.return_to {
                out += &format!("  {age}  -> {place}\n");
            }
        }
        if !self.dogs.is_empty() {
            out += "\nDogs\n";
            let width = self.dogs.keys().map(|d| d.name().len()).max();
            let width = width.unwrap_or(0);
            for (dog, spot) in &self.dogs {
                out += &format!("  {:<width$}  -> {}\n", dog.name(), spot.area);
            }
        }
        for (title, names) in [
            ("Key rings", &self.key_rings),
            ("Silver rupee pouches", &self.silver_pouches),
        ] {
            if !names.is_empty() {
                out += &format!("\n{title}\n");
                names.iter().for_each(|n| out += &format!("  {n}\n"));
            }
        }
        if !self.excluded.is_empty() {
            out += &format!("\nExcluded (filler only): {}\n", self.excluded.join(", "));
        }
        let mut area = None;
        for s in &self.spots {
            if area != Some(&s.area_name) {
                area = Some(&s.area_name);
                out += &format!("\n{}\n", s.area_name);
            }
            out += &format!("  {:<width$}  -> {}\n", s.name(), s.got());
        }
        let way = self.way();
        if !way.is_empty() {
            out += "\nWay of the Hero\n";
            way.iter().for_each(|w| out += &format!("  {w}\n"));
        }
        let playthrough = self.playthrough();
        if !playthrough.is_empty() {
            out += "\nPlaythrough\n";
        }
        for (i, round) in playthrough.iter().enumerate() {
            out += &format!("  Round {}\n", i + 1);
            round.iter().for_each(|got| out += &format!("    {got}\n"));
        }
        let impossible: Vec<&Spot> = self.spots.iter().filter(|s| s.impossible).collect();
        if !impossible.is_empty() {
            out += &format!("\n{IMPOSSIBLE}\n");
            (impossible.iter()).for_each(|s| out += &format!("  {}\n", s.line()));
        }
        if !self.unprovable.is_empty() {
            out += "\nFiller only, until logic can show a way in\n";
            self.unprovable
                .iter()
                .for_each(|u| out += &format!("  {u}\n"));
        }
        out
    }

    /// The Way of the Hero as `Area: place -> item`, by area.
    fn way(&self) -> Vec<String> {
        match self.spots.iter().any(|s| s.hero) {
            true => self
                .spots
                .iter()
                .filter(|s| s.hero)
                .map(Spot::line)
                .collect(),
            false => self.way.clone(),
        }
    }

    /// What each round collects: its checks by area, then its sources.
    fn playthrough(&self) -> Vec<Vec<String>> {
        let spots = self.spots.iter().filter_map(|s| Some((s.round?, s.line())));
        let events = self.events.iter().map(|e| (e.round, e.name.clone()));
        let got: Vec<(u16, String)> = spots.chain(events).collect();
        let Some(last) = got.iter().map(|g| g.0).max() else {
            return self.playthrough.clone();
        };
        let round = |r: u16| got.iter().filter(move |g| g.0 == r).map(|g| g.1.clone());
        (1..=last).map(|r| round(r).collect()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::{actor, item};

    /// The fixture's report, with numbers past what JSON keeps.
    fn report() -> Report {
        let mut report = crate::generate::fixture::report(u64::MAX);
        report.spots[0].hash = u64::MAX - 1;
        report
    }

    #[test]
    fn big_numbers_survive_json_as_strings() {
        let json = serde_json::to_value(report()).unwrap();
        assert_eq!(json["seed"], u64::MAX.to_string());
        assert_eq!(json["files"], 2);
        assert_eq!(serde_json::from_value::<Report>(json).unwrap(), report());
    }

    #[test]
    fn stone_hints_round_trip_and_an_old_report_has_none() {
        let stone = |hash| StoneHint {
            kind: crate::hints::Kind::Item,
            name: "FakeStone_01".into(),
            area: "FakeField".into(),
            area_name: "Fake Field".into(),
            place: String::new(),
            item: "Item_FakeHook".into(),
            item_name: "Fake Hook".into(),
            hash,
            way: None,
        };
        let hinted = Report {
            stones: vec![stone(Some(u64::MAX)), stone(None)],
            ..report()
        };
        let json = serde_json::to_value(&hinted).unwrap();
        assert_eq!(json["stones"][0]["hash"], u64::MAX.to_string());
        assert_eq!(
            serde_json::from_value::<Report>(json.clone()).unwrap(),
            hinted
        );
        let mut old = json;
        old.as_object_mut().unwrap().remove("stones");
        let old: Report = serde_json::from_value(old).unwrap();
        assert!(old.stones.is_empty());
    }

    #[test]
    fn special_hints_round_trip_and_an_old_report_has_none() {
        let told = |hash| Told {
            area: "FakeField".into(),
            area_name: "Fake Field".into(),
            place: String::new(),
            item: "Item_FakeHook".into(),
            item_name: "Fake Hook".into(),
            hash,
        };
        let hinted = Report {
            special: vec![SpecialHint {
                name: "fake-altar".into(),
                title: "Fake altar".into(),
                says: vec![told(Some(u64::MAX)), told(None)],
            }],
            ..report()
        };
        let json = serde_json::to_value(&hinted).unwrap();
        assert_eq!(json["special"][0]["says"][0]["hash"], u64::MAX.to_string());
        assert_eq!(serde_json::from_value::<Report>(json).unwrap(), hinted);
        let old = serde_json::to_value(report()).unwrap();
        assert!(old.get("special").is_none());
        assert!(
            serde_json::from_value::<Report>(old)
                .unwrap()
                .special
                .is_empty()
        );
    }

    #[test]
    fn a_report_without_a_kind_loads_as_item() {
        use crate::hints::Kind;
        let stone = |kind| StoneHint {
            kind,
            name: "FakeStone_01".into(),
            area: "FakeField".into(),
            area_name: "Fake Field".into(),
            place: String::new(),
            item: String::new(),
            item_name: String::new(),
            hash: None,
            way: None,
        };
        let json = serde_json::to_value(stone(Kind::Item)).unwrap();
        for key in ["kind", "place", "way"] {
            assert!(
                json.get(key).is_none(),
                "{key}: an item hint reads as it did"
            );
        }
        let old: StoneHint = serde_json::from_value(json).unwrap();
        assert_eq!(old, stone(Kind::Item));
        let json = serde_json::to_value(stone(Kind::Barren)).unwrap();
        assert_eq!(json["kind"], "barren");
        let back: StoneHint = serde_json::from_value(json).unwrap();
        assert_eq!(back.kind, Kind::Barren);
    }

    #[test]
    fn a_seed_says_its_build_and_only_the_base_game_warns() {
        let update = Report {
            spots: vec![],
            ..report()
        };
        let json = serde_json::to_value(&update).unwrap();
        assert_eq!(json["release"], "1.1.1");
        assert_eq!(
            serde_json::from_value::<Report>(json.clone()).unwrap(),
            update
        );
        let mut old = json;
        old.as_object_mut().unwrap().remove("release");
        let old: Report = serde_json::from_value(old).unwrap();
        assert_eq!(
            old.written.release,
            Release::V111,
            "an older seed was 1.1.1's"
        );
        assert_eq!(
            update.spoiler(&[]),
            format!("seed {}\nicons \ngame 1.1.1\n", u64::MAX)
        );
        let mut base = update.clone();
        base.written.release = Release::V100;
        let json = serde_json::to_value(&base).unwrap();
        assert_eq!(json["release"], "1.0.0");
        assert_eq!(serde_json::from_value::<Report>(json).unwrap(), base);
        assert_eq!(
            base.spoiler(&[]),
            format!(
                "seed {}\nicons \ngame 1.0.0\n\
                 Base game (1.0.0) support is experimental and not verified in game\n",
                u64::MAX
            )
        );
    }

    #[test]
    fn spoiler_lists_each_shuffled_door_first() {
        let door = |area: &str, vanilla: &str, dungeon: &str| Door {
            id: String::new(),
            area: area.into(),
            vanilla: vanilla.into(),
            dungeon: String::new(),
            dungeon_name: dungeon.into(),
            ..Default::default()
        };
        let report = Report {
            seed: 7,
            spots: vec![],
            entrances: vec![
                door("Kokiri Forest", "Deku Tree", "Fire Temple"),
                door("Death Mountain Crater", "Fire Temple", "Deku Tree"),
            ],
            ..report()
        };
        assert_eq!(
            report.spoiler(&[]),
            "seed 7\nicons \ngame 1.1.1\n\nEntrances\n  Kokiri Forest, Deku Tree door            -> Fire Temple\n  Death Mountain Crater, Fire Temple door  -> Deku Tree\n"
        );
    }

    #[test]
    fn a_start_item_keeps_its_checks_as_text_and_loads_from_before_them() {
        let held = Held {
            item: "Item_A".into(),
            name: "A".into(),
            count: 1,
            from: vec![u64::MAX],
            via: None,
        };
        let json = serde_json::to_value(&held).unwrap();
        assert_eq!(json["from"], serde_json::json!([u64::MAX.to_string()]));
        assert_eq!(serde_json::from_value::<Held>(json).unwrap(), held);
        let old = serde_json::json!({ "item": "Item_A", "name": "A", "count": 1 });
        let old = serde_json::from_value::<Held>(old).unwrap();
        assert!(old.from.is_empty() && old.via.is_none());
    }

    #[test]
    fn the_spoilers_start_leaves_out_drops_only_marked_picked_up() {
        use crate::known::item;
        let held = |item: &str, from: &[u64]| Held {
            item: item.into(),
            name: item.into(),
            count: 1,
            from: from.into(),
            via: None,
        };
        let sword = held(item::SWORD_KOKIRI.get(), &[]);
        let given = held(item::OBJ_RUPEE_RED.get(), &[7]);
        let start = Start {
            items: vec![
                held(item::OBJ_HEART.get(), &[]),
                sword.clone(),
                given.clone(),
            ],
            settings: vec!["Open Forest".into()],
        };
        let listed = start.listed();
        assert_eq!(listed.items, [sword, given]);
        assert_eq!(listed.settings, ["Open Forest"]);
    }

    #[test]
    fn the_spoiler_lists_the_excluded_checks_on_one_line() {
        let listed = Report {
            seed: 7,
            spots: vec![],
            excluded: vec!["KF Fake Chest".into(), "LW Fake Pot".into()],
            ..report()
        };
        assert_eq!(
            listed.spoiler(&[]),
            "seed 7\nicons \ngame 1.1.1\n\nExcluded (filler only): KF Fake Chest, LW Fake Pot\n"
        );
        assert!(
            !report().spoiler(&[]).contains("Excluded"),
            "no list, no line"
        );
    }

    #[test]
    fn a_report_from_before_entrances_loads_with_none() {
        let mut json = serde_json::to_value(report()).unwrap();
        json.as_object_mut().unwrap().remove("entrances");
        assert!(
            serde_json::from_value::<Report>(json)
                .unwrap()
                .entrances
                .is_empty()
        );
    }

    #[test]
    fn spoiler_groups_chests_by_area() {
        let spot = |area: &str, chest: &str, item: &str| Spot {
            area_name: area.into(),
            chest_name: chest.into(),
            item_name: item.into(),
            ..Default::default()
        };
        let report = Report {
            seed: 7,
            spots: vec![
                spot("Field", "Sword", "Bow"),
                Spot {
                    place: "North Bow (big)".into(),
                    ..spot("Field", "Bow (big)", "Sword")
                },
                Spot {
                    given: true,
                    ..spot("Lake", "Map", "Map")
                },
            ],
            ..report()
        };
        assert_eq!(
            report.spoiler(&["Sun".into(), "Moon".into()]),
            "seed 7\nicons Sun · Moon\ngame 1.1.1\n\nField\n  Sword            -> Bow\n  North Bow (big)  -> Sword\n\nLake\n  Map              -> Map (given at start)\n"
        );
    }

    #[test]
    fn the_way_of_the_hero_and_the_rounds_come_from_the_spots() {
        let spot = |chest: &str, item: &str, round: Option<u16>, hero: bool| Spot {
            area_name: "Field".into(),
            chest_name: chest.into(),
            item_name: item.into(),
            round,
            hero,
            ..Default::default()
        };
        let report = Report {
            seed: 7,
            spots: vec![
                spot("Bow", "Sword", Some(2), false),
                spot("Map", "Rupee", None, false),
                spot("Sword", "Bow", Some(1), true),
            ],
            events: vec![
                RoundEvent {
                    round: 2,
                    name: "Beat Gohma".into(),
                },
                RoundEvent {
                    round: 1,
                    name: "Deku Shield".into(),
                },
            ],
            ..report()
        };
        let text = report.spoiler(&[]);
        let tail = &text[text.find("\nWay").unwrap()..];
        assert_eq!(
            tail,
            "\nWay of the Hero\n  Field: Sword -> Bow\n\nPlaythrough\n  Round 1\n    Field: Sword -> Bow\n    Deku Shield\n  Round 2\n    Field: Bow -> Sword\n    Beat Gohma\n"
        );
    }

    #[test]
    fn the_logic_fields_survive_json() {
        let report = Report {
            spots: vec![Spot {
                round: Some(3),
                hero: true,
                need: "Item_A or child".into(),
                need_items: vec!["Item_A".into()],
                ..report().spots[0].clone()
            }],
            events: vec![RoundEvent {
                round: 1,
                name: "Deku Shield".into(),
            }],
            ..report()
        };
        let json = serde_json::to_value(&report).unwrap();
        assert!(json.get("way").is_none() && json.get("playthrough").is_none());
        assert_eq!(serde_json::from_value::<Report>(json).unwrap(), report);
    }

    #[test]
    fn an_old_entry_keeps_its_way_and_playthrough_lines() {
        let json = r#"{"seed":"7","spots":[],"defaults":[],"actors":0,"files":0,
            "way":["Field: Sword -> Bow"],"playthrough":[["Field: Sword -> Bow"]]}"#;
        let report: Report = serde_json::from_str(json).unwrap();
        assert!(report.events.is_empty());
        assert_eq!(
            report.spoiler(&[]),
            "seed 7\nicons \ngame 1.1.1\n\nWay of the Hero\n  Field: Sword -> Bow\n\nPlaythrough\n  Round 1\n    Field: Sword -> Bow\n"
        );
    }

    #[test]
    fn spots_saved_before_names_get_readable_ids() {
        needs_names!();
        let json = &format!(
            r#"{{"hash":"1","area":"OpenField","holder":"{}","vanilla":"{}","item":"Item_A"}}"#,
            actor::OBJ_T_BOX_A_02,
            item::T_BOX_RUPEE_BLUE
        );
        let mut spot: Spot = serde_json::from_str(json).unwrap();
        spot.fill_names();
        let names = [spot.area_name, spot.chest_name, spot.item_name];
        assert_eq!(names, ["Open Field", "Rupee Blue (big)", "A"]);
    }
}
