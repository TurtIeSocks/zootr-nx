//! The tab's data, as lines of our message file (znx menu spec, Data):
//! each area's name, the `Areas` label (each area's check count) and the
//! `Flags` label (each check's flags, area by area), and the numbers the
//! counts show. Areas are the app's Checks tab's: by name, A to Z,
//! impossible checks left out.

use std::collections::{BTreeMap, HashMap};

use anyhow::Result;
use zootr_hook::ui::znx::{self, Flag, Label, MAX_AREAS};

use crate::dungeon::Dungeon;
use crate::gamedata::GameData;
use crate::generate::Spot;
use crate::keys::KeyModes;
use crate::known::AreaName;
use crate::settings::{DungeonKeys, KeyRings};
use crate::text::{Color, Line};
use crate::tracker::{self, Tracker};

/// The highest number a count shows.
const MOST: u32 = 999;

/// Our message file's data lines for a seed's `spots`, their stand-ins'
/// taken flags already on them. Done things show green: an area whose
/// checks are all done, and a done check's item.
pub fn lines(gd: &GameData, spots: &[Spot]) -> Result<Vec<Line>> {
    let tracker = Tracker::new(gd, spots)?;
    let mut lines: Vec<Line> = vec![];
    let (mut counts, mut flags) = (vec![], String::new());
    let checks = (areas(spots).into_iter().enumerate()).flat_map(|(i, (name, checks))| {
        lines.push((Label::area(i).text().into(), name.into()).into());
        let done = (Label::area_done(i).text().into(), name.into());
        lines.push(Line::from(done).colored(Color::Green));
        counts.push(checks.len() as u16);
        checks
    });
    // Each check's name, and the item Link gets from it for once it's
    // done, numbered over every area's checks (the check view's rows).
    let mut named = vec![];
    for (i, check) in checks.enumerate() {
        let ticks: Vec<Flag> = tracker.ticks(check.hash).map(hook_flag).collect();
        znx::encode_check(&mut flags, &ticks);
        let label = |prefix| Label::new(prefix, i as u32, 1).text().to_owned();
        named.push((label(znx::CHECK_NAME), check.name().to_owned()).into());
        let item = (label(znx::CHECK_ITEM), check.item_name.clone());
        named.push(Line::from(item).colored(Color::Green));
    }
    lines.extend(named);
    lines.push((label(znx::AREAS), znx::encode_areas(&counts)).into());
    lines.push((label(znx::FLAGS), flags).into());
    let numbers = (0..=MOST).map(|n| (Label::number(n).text().into(), n.to_string()));
    lines.extend(numbers.map(Line::from));
    // The panel's small key counts, each after its slash: up to the
    // most any seed deals a dungeon, a spare counted.
    let spared = KeyModes::roll(DungeonKeys::Anywhere, KeyRings::Off, 0).with_spare(true);
    let most_keys = Dungeon::ALL
        .iter()
        .map(|&d| spared.pool(d))
        .max()
        .unwrap_or(0);
    let of = (0..=most_keys).map(|n| (Label::new(znx::OF, n, 1).text().into(), format!("/{n}")));
    lines.extend(of.map(Line::from));
    Ok(lines)
}

/// The areas the page lists, A to Z, each with its checks, A to Z.
fn areas(spots: &[Spot]) -> Vec<(&str, Vec<&Spot>)> {
    let mut areas: BTreeMap<&str, Vec<&Spot>> = BTreeMap::new();
    for s in spots.iter().filter(|s| !s.impossible) {
        areas.entry(area_of(s)).or_default().push(s);
    }
    (areas.into_iter().take(MAX_AREAS))
        .map(|(area, mut checks)| {
            checks.sort_by_key(|s| s.name());
            (area, checks)
        })
        .collect()
}

/// Each listed check's area, by its index in the page, by the check's
/// hash.
pub(super) fn spot_areas(spots: &[Spot]) -> HashMap<u64, usize> {
    (areas(spots).into_iter().enumerate())
        .flat_map(|(i, (_, checks))| checks.into_iter().map(move |s| (s.hash, i)))
        .collect()
}

/// Each Banc folder's area, by its index in the page: the one most of
/// its checks are in, the first A to Z on a tie. Also how many areas.
pub fn folders(spots: &[Spot]) -> (HashMap<AreaName, usize>, usize) {
    let areas = areas(spots);
    let mut counts: BTreeMap<&str, BTreeMap<usize, usize>> = BTreeMap::new();
    for (i, (_, checks)) in areas.iter().enumerate() {
        for s in checks {
            *counts.entry(&s.area).or_default().entry(i).or_default() += 1;
        }
    }
    let folders = (counts.into_iter())
        .filter_map(|(folder, by)| {
            let most = by.values().max()?;
            let (&a, _) = by.iter().find(|(_, n)| *n == most)?;
            Some((AreaName::of(folder), a))
        })
        .collect();
    (folders, areas.len())
}

/// A spot's area, as the app's Checks tab names it.
fn area_of(s: &Spot) -> &str {
    match s.area_name.as_str() {
        "" => &s.area,
        name => name,
    }
}

pub(super) fn hook_flag(f: tracker::Flag) -> Flag {
    match f {
        tracker::Flag::Bool(h) => Flag::Bool(h),
        tracker::Flag::Key(k) => Flag::Key(k),
    }
}

/// A data label without its nul.
pub(super) fn label(l: &[u8]) -> String {
    String::from_utf8_lossy(&l[..l.len() - 1]).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use zootr_hook::ui::znx::Digits;

    fn spot(hash: u64, area: &str) -> Spot {
        Spot {
            hash,
            area_name: area.into(),
            ..Spot::default()
        }
    }

    #[test]
    fn areas_go_a_to_z_with_their_checks_flags_and_names() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let mut gone = spot(5, "Fake Hill");
        gone.impossible = true;
        let mut taken = spot(4, "Fake Hill");
        taken.taken.push("FakeStandIn".into());
        let named = |hash, name: &str, item: &str| Spot {
            custom: name.into(),
            item_name: item.into(),
            ..spot(hash, "Fake Woods")
        };
        let spots = [
            named(1, "Fake Stump", "Fake Bow"),
            gone,
            taken,
            named(3, "Fake Bush", "Fake Bombs"),
        ];
        let lines = lines(&gd, &spots).unwrap();
        let color = |label: &str| lines.iter().find(|l| l.label == label).unwrap().color;
        assert_eq!((color("A1"), color("D1")), (None, Some(Color::Green)));
        assert_eq!((color("C1"), color("I1")), (None, Some(Color::Green)));
        let lines: BTreeMap<String, String> =
            (lines.into_iter()).map(|l| (l.label, l.text)).collect();
        assert_eq!(lines["A0"], "Fake Hill");
        assert_eq!(lines["D1"], "Fake Woods");
        assert_eq!(lines["A1"], "Fake Woods");
        assert!(!lines.contains_key("A2"));
        // Checks numbered over every area's, each area's A to Z.
        let names = ["C0", "C1", "C2", "I1", "I2"].map(|l| lines[l].as_str());
        assert_eq!(
            names,
            ["", "Fake Bush", "Fake Stump", "Fake Bombs", "Fake Bow"]
        );
        assert!(!lines.contains_key("C3"));
        assert_eq!(lines["0"], "0");
        assert_eq!(lines["999"], "999");
        // The Training Ground's 9 keys are the most.
        assert_eq!([&lines["Of0"], &lines["Of9"]], ["/0", "/9"]);
        assert!(!lines.contains_key("Of10"));

        let mut d = Digits::new(lines["Areas"].as_bytes());
        assert_eq!((d.areas(), d.count(), d.count()), (2, Some(1), Some(2)));
        // The hill's one check is ticked by its stand-in's taken Bool alone.
        let mut d = Digits::new(lines["Flags"].as_bytes());
        let stand_in = Flag::Bool(ounce_formats::murmur3(b"FakeStandIn"));
        assert_eq!(d.done(|f| f == stand_in), Some(true));
        assert_eq!(
            d.done(|_| true),
            Some(false),
            "no flag ticks a made-up chest"
        );
        assert_eq!(d.done(|_| true), Some(false));
        assert_eq!(d.done(|_| true), None);
    }

    #[test]
    fn a_folder_takes_the_area_most_of_its_checks_are_in() {
        let mut spots = [
            spot(1, "Fake Woods"),
            spot(2, "Fake Hill"),
            spot(3, "Fake Hill"),
            spot(4, "Fake Woods"),
        ];
        let folders = ["FakeHill", "FakeHill", "FakeHill", "FakeWoods"];
        spots
            .iter_mut()
            .zip(folders)
            .for_each(|(s, f)| s.area = f.into());
        let (by, n) = super::folders(&spots);
        let by = |folder| by[&AreaName::of(folder)];
        assert_eq!((by("FakeHill"), by("FakeWoods"), n), (0, 1, 2));
    }
}
