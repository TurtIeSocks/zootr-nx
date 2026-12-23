//! The names the Archipelago world shows players. Ours, never the game's
//! text: the classic words where the remake's differ.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use anyhow::{Context, Result, bail, ensure};
use ounce_romfs::Romfs;

use crate::areas::area;
use crate::checks::ItemCheck;
pub use crate::english::same;
use crate::generate::Spot;
use crate::keys::{KeyModes, KeyPlace, copies};
use crate::known::{Name, actor, item};
use crate::progressive::{Level, Lines};
use crate::settings::DungeonKeys;
use crate::settings::KeyMode;
use crate::{
    check_names, cows, english, gifts, goron_pot, ice_traps, key_tints, pickups, places, scrubs,
    shops, silver,
};

/// The level whose id each upgrade line's name keeps with progressive items
/// on: its first before the starter bags and the Magic Meter's setting
/// joined AP. The name is the line's label ([`crate::progressive::NAMED`]).
const PROGRESSIVE: &[&Name] = &[
    item::HOOKSHOT,
    item::GAUNTLET_GORON,
    item::OCARINA_FAIRY,
    item::SCALE_SILVER,
    item::WALLET_MEDIUM,
    item::BOMB_BAG_SMALL,
    item::RANGE_BOW,
    item::RANGE_SLING_SHOT,
    item::STICK_BAG_MEDIUM,
    item::NUT_BAG_MEDIUM,
    crate::bombchu_bags::SMALL,
    crate::magic::meter::METER,
];

/// The label of the line [`PROGRESSIVE`] keys by `id`.
fn line_label(id: &str) -> Option<&'static str> {
    let key = PROGRESSIVE.iter().find(|n| n.get() == id)?;
    crate::progressive::named(*key).map(|l| l.label)
}

/// Each copy the hook credits (a dungeon's map, compass, small key or
/// boss key, a Fortress key, a puzzle's silver rupee or pouch), by its
/// actor, named for its dungeon.
static COPIES: LazyLock<BTreeMap<String, String>> = LazyLock::new(|| {
    let mut out = BTreeMap::new();
    for copy in crate::map_copies::copies() {
        let name = crate::map_copies::copy_name(&copy, |f| area(f).unwrap_or(f).to_owned());
        out.insert(copy, name.expect("a map copy names itself"));
    }
    out.extend(key_copies(false).map(|(copy, _, name)| (copy, name)));
    for (nn, _) in silver::numbered() {
        for copy in [silver::rupee(nn), silver::pouch(nn)] {
            let name = silver::english_name(&copy);
            out.insert(copy, name.expect("a silver copy names itself"));
        }
    }
    out
});

/// Each ring copy's name where its keys come as a ring, by its actor, with
/// whose keys they are: one at a time it's a Small Key ([`COPIES`]). Each
/// name has its own id, both giving the same actor.
static RINGS: LazyLock<BTreeMap<String, (KeyPlace, String)>> = LazyLock::new(|| {
    let differs = |(copy, _, name): &(String, KeyPlace, String)| COPIES.get(copy) != Some(name);
    (key_copies(true).filter(differs))
        .map(|(copy, place, name)| (copy, (place, name)))
        .collect()
});

/// Each key copy with whose it is and its name, with `rings` its
/// ring copy as a ring, else as a single small key.
fn key_copies(rings: bool) -> impl Iterator<Item = (String, KeyPlace, String)> {
    let keys = match rings {
        true => DungeonKeys::Rings,
        false => DungeonKeys::Singles,
    };
    let modes = KeyModes::roll(keys, 0);
    let fortress = match rings {
        true => "Gerudo's Fortress Key Ring",
        false => "Gerudo's Fortress Small Key",
    };
    let area = |f: &str| area(f).unwrap_or(f).to_owned();
    key_tints::made(true, true.into(), true)
        .into_iter()
        .map(move |(copy, _, place)| {
            let name = match place {
                // Its area isn't a folder.
                KeyPlace::Fortress => fortress.to_owned(),
                _ => copies::copy_name(&copy, area, &modes).expect("a key copy names itself"),
            };
            (copy, place, name)
        })
}

/// The name ring copy `actor` goes by where its keys come as a ring.
pub fn ring_name(actor: &str) -> Option<&'static str> {
    RINGS.get(actor).map(|(_, name)| name.as_str())
}

/// The item's name as a seed with `modes` deals it ([`item`]): a ring copy
/// dealt as a ring goes by its ring's name.
pub fn dealt(actor: &str, progressive: bool, modes: &KeyModes) -> Result<&'static str> {
    let actor = same(actor);
    match RINGS.get(actor) {
        Some((place, name)) if modes.mode(*place) == KeyMode::Rings => Ok(name),
        _ => item(actor, progressive),
    }
}

/// Every actor the world names: any of ours another slot's seed can hold.
pub fn named() -> impl Iterator<Item = &'static str> {
    let tables = english::ITEMS.iter().map(|(n, _)| n.get());
    let tables = tables.chain(PROGRESSIVE.iter().map(|n| n.get()));
    let tables = tables.chain(crate::buildings::NAMES);
    let trap = std::iter::once(ice_traps::POOLED);
    tables.chain(COPIES.keys().map(String::as_str)).chain(trap)
}

/// The item's name: with progressive items on, its line's at any level,
/// else its own.
pub fn item(actor: &str, progressive: bool) -> Result<&'static str> {
    let actor = same(actor);
    if let Some(name) = COPIES.get(actor) {
        return Ok(name);
    }
    if actor == ice_traps::POOLED {
        // Not a [`Name`]: no dump holds it.
        return Ok(ice_traps::NAME);
    }
    let name = match progressive.then(|| key(actor)).flatten() {
        Some(key) => line_label(key),
        None => english::item(actor),
    };
    name.with_context(|| format!("no Archipelago name for item {actor}"))
}

/// The level [`PROGRESSIVE`] names the line `actor` is any level of by,
/// if it climbs.
fn key(actor: &str) -> Option<&'static str> {
    let line = lines().find(|l| l.iter().any(|level| level.0.get() == actor))?;
    let mut levels = line.iter().map(|level| level.0.get());
    levels.find(|a| line_label(a).is_some())
}

/// The upgrade lines AP names, at their longest: both starter bags, the
/// Bombchu Bags and the Magic Meter. One name stands for a line at every
/// level, and a seed keeps the levels its settings do (`pool.json`
/// `levels`, each with its `when`).
fn lines() -> impl Iterator<Item = &'static [Level]> {
    Lines::widest(false).all().filter(|l| l.len() > 1)
}

/// A line's name and its levels, lowest first: each level's actor and own
/// name.
pub type Levels = (&'static str, Vec<(&'static str, &'static str)>);

/// Each line's [`Levels`].
pub fn levels() -> Result<Vec<Levels>> {
    let named = |l: &[Level]| -> Result<_> {
        let steps = l
            .iter()
            .map(|level| Ok((level.0.get(), item(level.0.get(), false)?)));
        Ok((item(l[0].0.get(), true)?, steps.collect::<Result<_>>()?))
    };
    lines().map(named).collect()
}

/// The name of the line `actor` is any level of, if it climbs, and the
/// level whose id the name keeps: with progressive items on, the world
/// gives the line's name to each check's own item, which the pool names.
pub fn line(actor: &str) -> Result<Option<(&'static str, &'static str)>> {
    let key = key(same(actor));
    key.map(|k| Ok((item(k, true)?, k))).transpose()
}

/// Each dedicated hint that names where an item waits, by its setting: for
/// each of its lines, every name the item may go by in a pool (its own,
/// its line's levels', and the line's). The world finds our copy of one
/// in the multiworld.
pub fn asked() -> Result<BTreeMap<&'static str, Vec<BTreeSet<&'static str>>>> {
    let mut out = BTreeMap::new();
    for spec in crate::hints::SPECS {
        let mut lines = Vec::new();
        for line in spec.lines {
            let crate::hints::Names::Where(wanted) = line.names else {
                continue;
            };
            let levels = crate::hints::levels(wanted).iter().map(|l| l.0);
            let mut names = BTreeSet::new();
            for actor in std::iter::once(wanted).chain(levels) {
                names.insert(item(actor.get(), false)?);
                names.insert(item(actor.get(), true)?);
            }
            if !lines.contains(&names) {
                lines.push(names);
            }
        }
        if !lines.is_empty() {
            out.insert(spec.id.word(), lines);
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
            area: c.area.clone(),
            holder: c.holder.clone(),
            vanilla: c.item.clone(),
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
        } else if crate::signs::is_sign(c) {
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
    let unique: std::collections::BTreeSet<&String> = out.values().collect();
    ensure!(
        unique.len() == out.len(),
        "two checks share a location name"
    );
    Ok(out)
}

/// What breakable holds `check`, as its location names it: a pot, not
/// the drop it held in the vanilla game.
fn breakable(check: &ItemCheck) -> Option<&'static str> {
    use pickups::{BUSHES, BUTTERFLIES, CRATES, FLYING_POTS, GRASS, HIVES, POTS, ROCKS, TREES};
    let kinds = [
        (&POTS, "Pot"),
        (&FLYING_POTS, "Flying Pot"),
        (&CRATES, "Crate"),
        (&ROCKS, "Rock"),
        (&GRASS, "Grass"),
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
            area: c.area.clone(),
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
    use crate::dungeon::Dungeon;
    use crate::settings::Setting;

    /// Every breakable reads as what holds it, never its drop: "Kakariko
    /// Village East Pot 3".
    #[test]
    fn a_breakable_is_named_by_its_kind() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let on = [
            Setting::Pots,
            Setting::Crates,
            Setting::Rocks,
            Setting::Grass,
            Setting::Bushes,
            Setting::Trees,
            Setting::Hives,
        ];
        let settings = on.map(|id| (id, true.into())).into();
        let new_game = crate::start_edits::new_game(&settings).unwrap();
        let mut checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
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

    /// The starter bags and the Magic Meter included, so a level a
    /// setting adds never goes by a name of its own.
    #[test]
    fn a_line_goes_by_one_name_at_every_level() {
        for l in lines() {
            let name = item(l[0].0.get(), true).unwrap();
            assert!(name.starts_with("Progressive "), "{name}");
            for level in l {
                assert_eq!(item(level.0.get(), true).unwrap(), name);
            }
        }
        let nuts = item(item::NUT_BAG_SMALL.get(), true).unwrap();
        assert_eq!(nuts, "Progressive Deku Nut Bag");
    }

    #[test]
    fn a_ring_copy_goes_by_its_ring_s_name_only_where_its_keys_come_as_a_ring() {
        needs_names!();
        let forest = Dungeon::ForestTemple;
        let (ring, boss) = (crate::keys::ring(forest), crate::keys::boss(forest));
        let dealt = |a: &str, keys| dealt(a, false, &KeyModes::fixed(keys)).unwrap();
        assert_eq!(dealt(&ring, DungeonKeys::Rings), "Forest Temple Key Ring");
        assert_eq!(
            dealt(&ring, DungeonKeys::Singles),
            "Forest Temple Small Key"
        );
        assert_eq!(item(&ring, false).unwrap(), "Forest Temple Small Key");
        // A boss key goes by one name either way.
        assert_eq!(ring_name(&boss), None);
        assert_eq!(dealt(&boss, DungeonKeys::Rings), "Forest Temple Boss Key");
        let fortress = crate::keys::fortress();
        assert_eq!(
            item(&fortress, false).unwrap(),
            "Gerudo's Fortress Small Key"
        );
        assert_eq!(ring_name(&fortress), Some("Gerudo's Fortress Key Ring"));
    }

    #[test]
    fn each_puzzle_s_silver_rupee_and_pouch_go_by_its_dungeon_and_name() {
        let names: std::collections::BTreeSet<&str> = (silver::numbered())
            .flat_map(|(nn, _)| [silver::rupee(nn), silver::pouch(nn)])
            .map(|copy| item(&copy, false).unwrap())
            .collect();
        assert_eq!(names.len(), 2 * silver::PUZZLES.len());
        let (nn, puzzle) = silver::numbered().next().unwrap();
        let dungeon = area(puzzle.map).unwrap();
        assert_eq!(
            item(&silver::pouch(nn), false).unwrap(),
            format!("{dungeon} Silver Rupee Pouch ({})", puzzle.name)
        );
    }

    #[test]
    fn the_running_man_s_purple_rupee_is_a_chest_s_to_ap() {
        let race = item(actor::OBJ_RUPEE_PURPLE, false).unwrap();
        assert_eq!(race, item(actor::T_BOX_RUPEE_PURPLE, false).unwrap());
        assert_eq!(
            same(actor::OBJ_RUPEE_PURPLE),
            actor::T_BOX_RUPEE_PURPLE.get()
        );
    }

    #[test]
    fn each_dedicated_hint_asks_for_its_item_by_every_name_a_pool_gives_it() {
        let asked = super::asked().unwrap();
        // All but the token rewards, which name what their own check holds.
        assert_eq!(asked.len(), 8);
        let diary = &asked[Setting::DampesDiary.word()];
        assert_eq!(diary.len(), 1);
        assert!(diary[0].contains("Hookshot") && diary[0].contains("Progressive Hookshot"));
        // Zelda's two lines both ask for the Light Arrows: one ask.
        assert_eq!(asked[Setting::ZeldaLightArrowsHint.word()].len(), 1);
        assert_eq!(asked[Setting::AltarHint.word()].len(), 5);
        // The stone bird's eight hours all ask for the Sun's Song: one ask.
        assert_eq!(asked[Setting::StoneBirdHint.word()].len(), 1);
    }
}
