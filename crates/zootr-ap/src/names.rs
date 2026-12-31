//! The names the Archipelago world shows players. Ours, never the game's
//! text: the classic words where the remake's differ.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Result, bail, ensure};
use ounce_romfs::Romfs;

pub use zootr_edits::item_names::*;
use zootr_edits::{cows, gifts, goron_pot, pickups, scrubs, shops};
use zootr_game::checks::ItemCheck;
use zootr_game::known::actor;
use zootr_ids::areas::area;
pub use zootr_ids::english::same;
use zootr_logic::check_names;
use zootr_seed::generate::Spot;
use zootr_seed::places;

/// Each dedicated hint that names where an item waits, by its setting: for
/// each of its lines, both names the item may go by in a pool, its own and
/// its upgrade line's, which every level goes by with progressive items on.
/// The world finds our copy of one in the multiworld. Two who tell one hint
/// (the Ocarina of Time's) ask for it once.
pub fn asked() -> Result<BTreeMap<&'static str, Vec<BTreeSet<&'static str>>>> {
    let mut out: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for spec in zootr_seed::hints::SPECS {
        for line in spec.lines {
            let Some(wanted) = line.names.item() else {
                continue;
            };
            let names = match ring_name(&wanted) {
                // Only a door whose boss key is on a ring asks for one.
                Some(ring) => BTreeSet::from([ring]),
                None => BTreeSet::from([item(&wanted, false)?, item(&wanted, true)?]),
            };
            let lines = out.entry(spec.id.word()).or_default();
            if !lines.contains(&names) {
                lines.push(names);
            }
        }
    }
    Ok(out)
}

/// Each check's location name, by hash: its hand-written name
/// (`check_names`), else the area, then where (from `places::fill`), then
/// the vanilla item, then the holder. Names two checks would share get
/// where each stands, then a number.
pub fn locations(romfs: &Romfs, checks: &[ItemCheck]) -> Result<BTreeMap<u64, String>> {
    let mut spots = Vec::new();
    for c in checks {
        spots.push(Spot {
            hash: c.hash,
            area: c.area.to_string(),
            holder: c.holder.clone(),
            vanilla: c.item.to_string(),
            chest_name: item(&c.item, false)?.to_owned(),
            ..Default::default()
        });
    }
    places::fill(romfs, &mut spots)?;
    let mut out = BTreeMap::new();
    for (c, s) in checks.iter().zip(&spots) {
        let area = area(&c.area)?;
        let name = if let Some(name) = check_names::of(c.hash) {
            name.to_owned()
        } else if scrubs::of(c).is_some() {
            match c.holder.split_once(", ") {
                Some((_, what)) => format!("{area} Business Scrub ({})", title(what)),
                None => format!("{area} Business Scrub"),
            }
        } else if gifts::of(c).is_some() {
            format!("{area} {}", title(beside(area, &c.holder)))
        } else if c.holder == actor::OBJ_HRL_CITY_SHOP_T_BOX_A_02.get() {
            format!("{area} Treasure Chest Game Prize")
        } else if cows::is_holder(&c.holder) || shops::is_holder(&c.holder) {
            // A shop slot or cow names its own place: "Market Bazaar 1".
            format!("{area} {}", beside(area, &c.holder))
        } else if c.hash == goron_pot::HASH {
            format!("{area} Spinning Pot {}", item(&c.item, false)?)
        } else if let Some(kind) = breakable(c) {
            format!("{area} {kind}")
        } else if zootr_edits::signs::is_sign(c) {
            format!("{area} Sign")
        } else if pickups::is_pickup(c) {
            format!("{area} {}", item(&c.item, false)?)
        } else if !s.place.is_empty() {
            match s.place.rsplit_once(' ') {
                Some((at, n)) if n.parse::<u32>().is_ok() => format!("{area} {at} Chest {n}"),
                _ => format!("{area} {} Chest", s.place),
            }
        } else {
            bail!("no Archipelago name rule for check {} in {area}", c.hash);
        };
        out.insert(c.hash, name);
    }
    apart(romfs, checks, &mut out)?;
    let unique: BTreeSet<&String> = out.values().collect();
    ensure!(
        unique.len() == out.len(),
        "two checks share a location name"
    );
    Ok(out)
}

/// What breakable holds `check`, as its location names it: a pot, not
/// the drop it held in the vanilla game.
fn breakable(check: &ItemCheck) -> Option<&'static str> {
    use pickups::{
        BUSHES, BUTTERFLIES, CRATES, FIELD_GRASS, FLYING_POTS, GRASS, HIVES, POTS, ROCKS,
        TALL_GRASS, TREES,
    };
    let kinds = [
        (&POTS, "Pot"),
        (&FLYING_POTS, "Flying Pot"),
        (&CRATES, "Crate"),
        (&ROCKS, "Rock"),
        (&GRASS, "Grass"),
        (&TALL_GRASS, "Grass"),
        (&FIELD_GRASS, "Grass"),
        (&BUSHES, "Bush"),
        (&TREES, "Tree"),
        (&HIVES, "Beehive"),
        (&BUTTERFLIES, "Butterfly"),
    ];
    kinds
        .into_iter()
        .find(|(k, _)| k.holds(check))
        .map(|(_, name)| name)
}

/// Gives each check whose name another shares where it stands in its area:
/// "Hyrule Field Gold Skulltula Token" becomes "Hyrule Field Southwest Gold
/// Skulltula Token", numbered when that clashes too.
fn apart(romfs: &Romfs, checks: &[ItemCheck], names: &mut BTreeMap<u64, String>) -> Result<()> {
    let mut seen: BTreeMap<&str, u32> = BTreeMap::new();
    for n in names.values() {
        *seen.entry(n).or_default() += 1;
    }
    let shared: Vec<&ItemCheck> = (checks.iter())
        .filter(|c| seen.get(names[&c.hash].as_str()) > Some(&1))
        .collect();
    let mut spots = Vec::new();
    for c in &shared {
        let what = names[&c.hash]
            .strip_prefix(area(&c.area)?)
            .unwrap_or_default();
        spots.push(Spot {
            hash: c.hash,
            area: c.area.to_string(),
            chest_name: what.trim().to_owned(),
            ..Default::default()
        });
    }
    places::fill_any(romfs, &mut spots)?;
    for (c, s) in shared.iter().zip(&spots) {
        ensure!(
            !s.place.is_empty(),
            "{} shares its name and isn't placed",
            names[&c.hash]
        );
        names.insert(c.hash, format!("{} {}", area(&c.area)?, s.place));
    }
    Ok(())
}

/// `name` with the words that repeat `area` dropped, for a name that
/// follows it: the area's own words at its start ("Kakariko shooting
/// gallery" in Kakariko Village, "Zora Shop 1" in Zora's Domain) and an
/// "in (the) ..." or "at (the) ..." of the area's words at its end
/// ("Sheik in the Crater" in Death Mountain Crater).
fn beside<'a>(area: &str, name: &'a str) -> &'a str {
    let area: Vec<String> = area.split(' ').map(str::to_lowercase).collect();
    let words: Vec<&str> = name.split(' ').collect();
    let lead = (words.iter().zip(&area))
        .take_while(|(w, a)| a.starts_with(&w.to_lowercase()))
        .count();
    let lead = lead.min(words.len() - 1);
    let tail = match words.iter().rposition(|w| ["in", "at"].contains(w)) {
        Some(i) if i > lead => {
            let rest = &words[i + 1..];
            let rest = rest.strip_prefix(&["the"]).unwrap_or(rest);
            let joined = rest.join(" ").to_lowercase();
            let theirs = area.join(" ");
            let ours =
                !rest.is_empty() && (theirs.ends_with(&joined) || theirs.starts_with(&joined));
            if ours { words.len() - i } else { 0 }
        }
        _ => 0,
    };
    let start: usize = words[..lead].iter().map(|w| w.len() + 1).sum();
    let end = name.len()
        - words[words.len() - tail..]
            .iter()
            .map(|w| w.len() + 1)
            .sum::<usize>();
    &name[start..end.max(start)]
}

/// Each word capitalized, but the small ones inside a name.
fn title(text: &str) -> String {
    const SMALL: &[&str] = &["a", "an", "as", "at", "in", "of", "on", "the", "to"];
    let word = |(i, w): (usize, &str)| {
        if i > 0 && SMALL.contains(&w) {
            return w.to_owned();
        }
        let mut cs = w.chars();
        cs.next()
            .map(|c| c.to_uppercase().chain(cs).collect())
            .unwrap_or_default()
    };
    text.split(' ')
        .enumerate()
        .map(word)
        .collect::<Vec<String>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_ids::settings::Setting;

    /// Every breakable reads as what holds it, never its drop: "Kakariko
    /// Village East Pot 3".
    #[test]
    fn a_breakable_is_named_by_its_kind() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let on = [
            Setting::Pots,
            Setting::Crates,
            Setting::Rocks,
            Setting::Grass,
            Setting::TallGrass,
            Setting::FieldGrass,
            Setting::Bushes,
            Setting::Trees,
            Setting::Hives,
        ];
        let settings = on.map(|id| (id, true.into())).into();
        let new_game = zootr_edits::start_edits::new_game(&settings).unwrap();
        let mut checks = zootr_logic::holders::roster::dealt(&romfs, &new_game).unwrap();
        checks.retain(|c| breakable(c).is_some());
        let names = locations(&romfs, &checks).unwrap();
        for c in &checks {
            let (kind, name) = (breakable(c).unwrap(), &names[&c.hash]);
            let bare = name.trim_end_matches(|ch: char| ch.is_ascii_digit() || ch == ' ');
            assert!(bare.ends_with(kind), "{name} isn't a {kind}");
        }
        assert!(checks.len() > 850, "{} breakables", checks.len());
    }

    /// A gift reads as its giver, without the area twice.
    #[test]
    fn a_name_beside_its_area_drops_the_area_s_words() {
        let cases = [
            (
                "Kakariko Village",
                "Kakariko shooting gallery",
                "Kakariko Village Shooting Gallery",
            ),
            ("Lost Woods", "Lost Woods target", "Lost Woods Target"),
            ("Ice Cavern", "Sheik in the Ice Cavern", "Ice Cavern Sheik"),
            (
                "Death Mountain Crater",
                "Sheik in the Crater",
                "Death Mountain Crater Sheik",
            ),
            (
                "Kakariko Village",
                "Sheik in Kakariko",
                "Kakariko Village Sheik",
            ),
            (
                "Desert Colossus",
                "Sheik at the Colossus",
                "Desert Colossus Sheik",
            ),
            ("Zora's Domain", "Zora Shop 8", "Zora's Domain Shop 8"),
            (
                "Market",
                "Sheik at the Temple of Time",
                "Market Sheik at the Temple of Time",
            ),
            (
                "Zora's Fountain",
                "Great Fairy of Farore",
                "Zora's Fountain Great Fairy of Farore",
            ),
            ("Hyrule Field", "Zelda's song", "Hyrule Field Zelda's Song"),
            ("Market", "Market", "Market Market"),
        ];
        for (area, giver, want) in cases {
            assert_eq!(format!("{area} {}", title(beside(area, giver))), want);
        }
    }

    #[test]
    fn each_dedicated_hint_asks_for_its_item_by_every_name_a_pool_gives_it() {
        let asked = super::asked().unwrap();
        // All but the token rewards, which name what their own check holds.
        assert_eq!(asked.len(), 9);
        let names = |hint: Setting| match &asked[hint.word()][..] {
            [names] => names.clone(),
            more => panic!("{hint:?} asks for {more:?}"),
        };
        let diary = names(Setting::DampesDiary);
        assert_eq!(diary, ["Hookshot", "Progressive Hookshot"].into());
        // The Fairy Ocarina answers by the line's name alone: under its own
        // it's another item.
        let ocarina = names(Setting::OcarinaOfTimeHint);
        assert_eq!(ocarina, ["Ocarina of Time", "Progressive Ocarina"].into());
        assert_eq!(asked[Setting::SheikLightArrowsHint.word()].len(), 1);
        // Zelda and the soldier.
        assert_eq!(asked[Setting::OcarinaOfTimeHint.word()].len(), 1);
        assert_eq!(asked[Setting::AltarHint.word()].len(), 10);
        // The stone bird's eight hours all ask for the Sun's Song: one ask.
        assert_eq!(asked[Setting::StoneBirdHint.word()].len(), 1);
        // A boss key and the ring it may be on, apart: a ring may not hold it.
        let doors = &asked[Setting::BossDoorHints.word()];
        assert_eq!(doors.len(), 12);
        assert_eq!(doors[0], ["Forest Temple Boss Key"].into());
        assert_eq!(doors[1], ["Forest Temple Key Ring"].into());
    }
}
