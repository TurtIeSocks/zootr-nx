//! `zootr logic derive`: writes `logic/baseline/` from the game's data,
//! which no one edits by hand (room reach spec).

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::Path;

use anyhow::Result;
use ounce_formats::{Romfs, murmur3};

use crate::checks::{GYAML, actors, bancs, str_field};
use crate::rules::kinds::{FILE, Sets};
use crate::rules::quote;
use crate::tools::{PREFIXES, Tools, hurts, is_object};

pub mod rooms;

/// The needs that cost nothing, as `rules` parses and prints them.
pub(crate) const ALWAYS: &str = "always";

/// Enemies are kinds too: beating a room's sets the flag that clears it.
const ENEMY: &str = "Enemy_";

/// Name families that say what a kind does when its pack doesn't, first
/// match wins, and whether that's a guess a live test should settle.
const FAMILIES: &[(&str, Sets, bool)] = &[
    // A shutter opens when its placement's flag is set, which derive
    // finds per placement.
    ("SwitchShutter", Sets::Opens, false),
    ("HookShotTarget", Sets::TargetHookshot, false),
    // Pierre stands at the marker once the Scarecrow's Song calls him,
    // and the hookshot catches him as it does a target.
    ("ScarecrowMarker", Sets::TargetHookshot, true),
    // Its pack's AI fires on hits, and its placement's logic reads that.
    ("EyeSwitch", Sets::Flag, false),
    ("Switch", Sets::Flag, true),
    ("switch", Sets::Flag, true),
    ("CandleStick", Sets::Flag, true),
    ("CandleStand", Sets::Flag, true),
    ("RupeeToken", Sets::Flag, true),
    ("EnemyCounter", Sets::Flag, true),
    ("MoveFloor", Sets::Platform, true),
    ("RiseFloor", Sets::Platform, true),
    ("SinkFloor", Sets::Platform, true),
    ("FloatFloor", Sets::Platform, true),
    ("HangingFloor", Sets::Platform, true),
    ("ElevatedFloor", Sets::Platform, true),
    ("PivotedFloor", Sets::Platform, true),
    ("RotateFloor", Sets::Platform, true),
    ("SwayingFloor", Sets::Platform, true),
    ("GimmickFloor", Sets::Platform, true),
    ("Elevator", Sets::Platform, true),
    ("ExtendingPlatform", Sets::Platform, true),
    ("PaddleShip", Sets::Platform, true),
    ("MoveClimbWall", Sets::Platform, true),
    ("SpiralStaircase", Sets::Platform, true),
    ("WaterPlaneDynamic", Sets::Platform, true),
    // Last, so a hidden switch keeps its own family. A fake wall or
    // hole stays out of the floor, even when Link passes it lensless.
    ("GlassTruth", Sets::Opens, false),
];

/// Torches, lit by a stick carried from a burning one or by magic fire,
/// when their pack names no damage that lights them.
pub(crate) const TORCHES: &[&str] = &["CandleStick", "CandleStand"];
const LIGHT: &str = "sticks or fire";

/// The sensor a crystal switch fires from: every attack but the one type
/// its blacklist names, so it needs an attack, not nothing.
const SWITCH_HIT: &str = "SensorHitParam/SwitchHit.";
/// Every attack Link has, the way an enemy's damage table lists them:
/// the `damage` word's rule (`logic/abilities.toml`).
pub(crate) const ATTACKS: [&str; 8] = [
    "melee",
    "explosives",
    "hammer",
    "slingshot",
    "bow",
    "boomerang",
    "hookshot",
    "fire",
];
/// The word for any of [`ATTACKS`].
pub(crate) const HIT: &str = "damage";

/// `words` joined with `or`, or [`HIT`] when they're every attack.
pub(crate) fn any_attack(words: &[&str]) -> String {
    match ATTACKS.iter().all(|a| words.contains(a)) && words.len() == ATTACKS.len() {
        true => HIT.into(),
        false => words.join(" or "),
    }
}

/// Whether `gyaml`'s pack fires on hits through a crystal switch's sensor.
fn hit_switch(romfs: &Romfs, gyaml: &str) -> Result<bool> {
    if !romfs.root().join(ounce_formats::pack_file(gyaml)).exists() {
        return Ok(false);
    }
    let pack = ounce_formats::ActorPack::load(romfs, gyaml)?;
    Ok(pack.files().iter().any(|f| f.contains(SWITCH_HIT)))
}

/// Every object and enemy kind placed in any map.
fn placed_kinds(romfs: &Romfs) -> Result<BTreeSet<String>> {
    let mut kinds = BTreeSet::new();
    for (_, doc) in bancs(romfs)? {
        for actor in actors(&doc?.root)? {
            let gyaml = str_field(actor, GYAML).unwrap_or_default();
            // The rest of a map's actors are people, scenery models and
            // managers.
            if is_object(gyaml) || gyaml.starts_with(ENEMY) {
                kinds.insert(gyaml.to_owned());
            }
        }
    }
    Ok(kinds)
}

/// An actor's name in words: its parts and their capitals split apart.
pub(crate) fn words(gyaml: &str) -> String {
    let rest = PREFIXES
        .iter()
        .find_map(|p| gyaml.strip_prefix(p))
        .unwrap_or(gyaml);
    let mut out = String::new();
    for part in rest.split('_').filter(|p| !p.is_empty()) {
        let mut prev_lower = false;
        for (i, c) in part.chars().enumerate() {
            if (i == 0 && !out.is_empty()) || (c.is_ascii_uppercase() && prev_lower) {
                out.push(' ');
            }
            out.push(if i == 0 { c.to_ascii_uppercase() } else { c });
            prev_lower = c.is_ascii_lowercase() || c.is_ascii_digit();
        }
    }
    out
}

/// `baseline/kinds.toml`'s text, with how many kinds and guesses it holds.
pub struct KindsText {
    pub text: String,
    pub kinds: usize,
    pub guesses: usize,
}

/// `baseline/kinds.toml`, from the tool table's readers.
pub fn kinds_text(romfs: &Romfs) -> Result<KindsText> {
    let mut tools = Tools::new(romfs);
    let mut rows = Vec::new();
    for gyaml in placed_kinds(romfs)? {
        if gyaml.starts_with(ENEMY) {
            let (uses, why) =
                hurts(romfs, &gyaml)?.unwrap_or_else(|| (ALWAYS.into(), "no damage table".into()));
            let why = format!("{why}; how it fights isn't traced");
            rows.push((
                words(&gyaml),
                murmur3(gyaml.as_bytes()),
                uses,
                Sets::Defeat,
                why,
                true,
            ));
            continue;
        }
        let said = tools.explain(&gyaml)?;
        let family = FAMILIES.iter().find(|(f, ..)| gyaml.contains(f));
        let (mut uses, mut why, mut guess) = match said {
            Some((rule, why, guess)) => (rule.unwrap_or_else(|| ALWAYS.into()), why, guess),
            None => (ALWAYS.into(), "no obstacle".into(), false),
        };
        if uses == ALWAYS && TORCHES.iter().any(|t| gyaml.contains(t)) {
            uses = LIGHT.into();
            write!(why, "; a torch: {LIGHT}")?;
        } else if uses == ALWAYS && hit_switch(romfs, &gyaml)? {
            uses = HIT.into();
            write!(why, "; a hit switch: any attack")?;
        }
        let sets = match family {
            Some((frag, sets, family_guess)) => {
                write!(why, "; name `{frag}`: {}", sets.word())?;
                guess |= family_guess;
                *sets
            }
            None if uses != ALWAYS => Sets::Opens,
            None => Sets::None,
        };
        rows.push((
            words(&gyaml),
            murmur3(gyaml.as_bytes()),
            uses,
            sets,
            why,
            guess,
        ));
    }
    rows.sort_by_key(|r| (r.0.clone(), r.1));
    let (kinds, guesses) = (rows.len(), rows.iter().filter(|r| r.5).count());
    let mut out = format!(
        "# Generated by `zootr logic derive --kinds`. Don't edit:\n\
         # confirmed/{FILE} overrides it. guess = true marks a kind only a\n\
         # live test settles.\n"
    );
    for (name, hash, uses, sets, why, guess) in rows {
        write!(
            out,
            "\n[[kind]]\nhash = 0x{hash:08x}\nname = {}\nuses = {}\nsets = {}\nwhy = {}\n",
            quote(&name),
            quote(&uses),
            quote(sets.word()),
            quote(&why)
        )?;
        if guess {
            out += "guess = true\n";
        }
    }
    Ok(KindsText {
        text: out,
        kinds,
        guesses,
    })
}

/// Writes `baseline/kinds.toml` under the logic folder `dir`, returning
/// how many kinds and how many guesses.
pub fn kinds(romfs: &Romfs, dir: &Path) -> Result<(usize, usize)> {
    let KindsText {
        text,
        kinds,
        guesses,
    } = kinds_text(romfs)?;
    let path = dir.join("baseline").join(FILE);
    std::fs::create_dir_all(path.parent().unwrap())?;
    std::fs::write(&path, &text)?;
    Ok((kinds, guesses))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_in_words() {
        assert_eq!(
            words("Obj_FakeTemple_SpiderWeb_A_02"),
            "Fake Temple Spider Web A 02"
        );
        assert_eq!(words("FldObj_fakeRupeeCounter_03"), "Fake Rupee Counter 03");
    }

    #[test]
    fn every_attack_folds_into_the_damage_word() {
        assert_eq!(any_attack(&ATTACKS), HIT);
        let mut shuffled = ATTACKS;
        shuffled.reverse();
        assert_eq!(any_attack(&shuffled), HIT);
        assert_eq!(any_attack(&ATTACKS[..7]), ATTACKS[..7].join(" or "));
        assert_eq!(
            any_attack(&["explosives", "hammer"]),
            "explosives or hammer"
        );
        // The book names dungeons, which only the dump resolves.
        if crate::game::dev_dump().is_none() {
            return;
        }
        let book = crate::rules::Book::load().unwrap();
        let ctx = crate::rules::Ctx::new(&Default::default());
        assert_eq!(
            book.resolve(HIT, &ctx).unwrap(),
            book.resolve(&ATTACKS.join(" or "), &ctx).unwrap(),
            "abilities.toml's damage is every attack"
        );
    }

    /// The committed baseline matches a fresh derive, like the AP export.
    #[test]
    fn the_committed_kinds_match_a_fresh_derive() {
        if !crate::game::after_merge() {
            return;
        }
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let committed = include_str!("../logic/baseline/kinds.toml");
        assert!(
            kinds_text(&romfs).unwrap().text == committed,
            "baseline/kinds.toml is stale: run `zootr logic derive --kinds`"
        );
    }
}
