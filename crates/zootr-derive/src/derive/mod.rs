//! `zootr logic derive`: writes the derived files from the game's data,
//! which no one edits by hand (room reach spec): each actor group's
//! `.derived.toml` under `actors/`, and each room's `*.derived.toml` at its
//! leaf under `areas/`.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use anyhow::{Context, Result};
use ounce_formats::murmur3;
use ounce_romfs::Romfs;

use crate::checks::{GYAML, actors, bancs, hash_of, str_field};
use crate::damage::{breaks, kills};
use crate::rules::kinds::{Group, Sets};
use crate::rules::quote;
// The rule words its rooms and kinds are written in, and the fold of
// every attack into one of them.
pub(crate) use crate::rules::{ALWAYS, HIT};
pub(crate) use crate::tools::words;
use crate::tools::{Tools, is_object};

pub mod rooms;

/// Enemies are kinds too: beating a room's sets the flag that clears it.
const ENEMY: &str = "Enemy_";

/// An enemy counter: a solid barrier in a doorway (its pack's door front
/// and shape) that stands until every enemy it links is beaten.
pub(crate) const ENEMY_COUNTER: &str = "EnemyCounter";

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
    // Its lock is its linked enemies' kill, which derive finds per
    // placement.
    (ENEMY_COUNTER, Sets::Opens, false),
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
/// Whether `gyaml`'s pack fires on hits through a crystal switch's sensor.
fn hit_switch(romfs: &Romfs, gyaml: &str) -> Result<bool> {
    if !romfs.root().join(ounce_romfs::pack_file(gyaml)).exists() {
        return Ok(false);
    }
    let pack = ounce_romfs::ActorPack::load(romfs, gyaml)?;
    Ok(pack.files().iter().any(|f| f.contains(SWITCH_HIT)))
}

/// The group each kind is filed in under `actors/`, by what it sets. An
/// enemy goes by its prefix alone, and a kind that sets nothing is a check
/// when some dealt check is placed on it, else scenery. A kind this can't
/// place fails derive, so the table grows on purpose.
const GROUPS: &[(Sets, Group)] = &[
    (Sets::Opens, Group::Obstacles),
    (Sets::Flag, Group::Switches),
    (Sets::TargetHookshot, Group::Terrain),
    (Sets::Platform, Group::Terrain),
    (Sets::None, Group::Scenery),
];

/// `gyaml`'s group, for a kind that `sets`, `dealt` when some dealt check
/// is placed on it.
fn group(gyaml: &str, sets: Sets, dealt: bool) -> Result<Group> {
    if gyaml.starts_with(ENEMY) {
        return Ok(Group::Enemies);
    }
    if sets == Sets::None && dealt {
        return Ok(Group::Checks);
    }
    (GROUPS.iter())
        .find(|(s, _)| *s == sets)
        .map(|(_, g)| *g)
        .with_context(|| format!("no actor group takes {gyaml}, which sets {}", sets.word()))
}

/// Every object and enemy kind placed in any map, and whether some dealt
/// check (one a checks file names) is placed on it.
fn placed_kinds(romfs: &Romfs) -> Result<BTreeMap<String, bool>> {
    let mut kinds = BTreeMap::new();
    for (_, doc) in bancs(romfs)? {
        for actor in actors(&doc?.root)? {
            let gyaml = str_field(actor, GYAML).unwrap_or_default();
            // The rest of a map's actors are people, scenery models and
            // managers.
            if is_object(gyaml) || gyaml.starts_with(ENEMY) {
                let dealt = hash_of(actor).is_some_and(|h| crate::check_names::of(h).is_some());
                *kinds.entry(gyaml.to_owned()).or_default() |= dealt;
            }
        }
    }
    Ok(kinds)
}

/// Each actor group's derived file and its text, with how many kinds and
/// guesses they hold.
pub struct KindsText {
    pub files: Vec<(Group, String)>,
    pub kinds: usize,
    pub guesses: usize,
    /// The derived ability words' file.
    pub abilities: String,
}

/// Each actor group's derived file, from the tool table's readers.
pub fn kinds_text(romfs: &Romfs) -> Result<KindsText> {
    let mut tools = Tools::new(romfs);
    let mut rows = Vec::new();
    let broken = breakables(romfs)?;
    let placed = placed_kinds(romfs)?;
    let killed = enemies(romfs, &placed)?;
    for (gyaml, dealt) in placed {
        if gyaml.starts_with(ENEMY) {
            // What kills it, as the damage model says, ships as fact,
            // but where it fights some way the model doesn't see.
            let (needs, mut why, mut guess) = match killed.kinds.get(&gyaml) {
                Some((o, need)) => (need.clone(), kills::why(o), false),
                None if let Some(why) = kills::hand(&gyaml) => (ALWAYS.into(), why.into(), true),
                None => (ALWAYS.into(), "no damage table".into(), true),
            };
            if let Some(how) = kills::mechanic(&gyaml).filter(|_| kills::hand(&gyaml).is_none()) {
                write!(why, "; {how}, which the model doesn't see")?;
                guess = true;
            }
            rows.push((
                words(&gyaml),
                murmur3(gyaml.as_bytes()),
                needs,
                Sets::Defeat,
                why,
                guess,
                group(&gyaml, Sets::Defeat, dealt)?,
            ));
            continue;
        }
        let said = tools.explain(&gyaml)?;
        let family = FAMILIES.iter().find(|(f, ..)| gyaml.contains(f));
        let (mut needs, mut why, mut guess) = match said {
            Some((rule, why, guess)) => (rule.unwrap_or_else(|| ALWAYS.into()), why, guess),
            None => (ALWAYS.into(), "no obstacle".into(), false),
        };
        if needs == ALWAYS && TORCHES.iter().any(|t| gyaml.contains(t)) {
            needs = LIGHT.into();
            write!(why, "; a torch: {LIGHT}")?;
        } else if needs == ALWAYS && hit_switch(romfs, &gyaml)? {
            needs = HIT.to_string();
            write!(why, "; a hit switch: any attack")?;
        }
        let sets = match family {
            Some((frag, sets, family_guess)) => {
                write!(why, "; name `{frag}`: {}", sets.word())?;
                guess |= family_guess;
                *sets
            }
            None if needs != ALWAYS => Sets::Opens,
            None => Sets::None,
        };
        // A breakable keeps what it sets, and needs what the damage model
        // says breaks it.
        if let Some((outcome, need)) = broken.kinds.get(&gyaml) {
            (needs, why, guess) = (need.clone(), outcome.why(), false);
        }
        rows.push((
            words(&gyaml),
            murmur3(gyaml.as_bytes()),
            needs,
            sets,
            why,
            guess,
            group(&gyaml, sets, dealt)?,
        ));
    }
    rows.sort_by_key(|r| (r.0.clone(), r.1));
    let (kinds, guesses) = (rows.len(), rows.iter().filter(|r| r.5).count());
    let mut files: Vec<(Group, String)> = (Group::ALL.into_iter())
        .map(|g| {
            let head = format!(
                "# Generated by `zootr logic derive --kinds`. Don't edit:\n\
                 # {}.toml beside it overrides it. guess = true marks a kind\n\
                 # only a live test settles.\n",
                g.word()
            );
            (g, head)
        })
        .collect();
    for (name, hash, needs, sets, why, guess, group) in rows {
        let out = &mut files.iter_mut().find(|(g, _)| *g == group).unwrap().1;
        write!(
            out,
            "\n[[kind]]\nhash = 0x{hash:08x}\nname = {}\nneeds = {}\nsets = {}\nwhy = {}\n",
            quote(&name),
            quote(&needs),
            quote(sets.word()),
            quote(&why)
        )?;
        if guess {
            out.push_str("guess = true\n");
        }
    }
    Ok(KindsText {
        files,
        kinds,
        guesses,
        abilities: {
            let mut text = breaks::text(&broken);
            breaks::entries(&killed, &mut text);
            text
        },
    })
}

/// The damage model's kill words for every placed enemy.
pub fn killers(romfs: &Romfs) -> Result<breaks::Words> {
    enemies(romfs, &placed_kinds(romfs)?)
}

/// The damage model's kill words for the placed enemies.
pub fn enemies(romfs: &Romfs, placed: &BTreeMap<String, bool>) -> Result<breaks::Words> {
    let enemies: Vec<&str> = (placed.keys())
        .map(String::as_str)
        .filter(|g| g.starts_with(ENEMY) && kills::hand(g).is_none())
        .collect();
    kills::words(romfs, &enemies)
}

/// The damage model's words for the placed breakables, and for the
/// holders a kind row doesn't name (Hyrule Field's shrubs).
pub fn breakables(romfs: &Romfs) -> Result<breaks::Words> {
    let placed = placed_kinds(romfs)?;
    let mut kinds: Vec<&str> = (placed.keys())
        .map(String::as_str)
        .filter(|g| breaks::modeled(g))
        .collect();
    for h in breaks::holders() {
        if !kinds.contains(&h.get()) {
            kinds.push(h.get());
        }
    }
    breaks::words(romfs, &kinds)
}

/// Writes each actor group's derived file under the logic folder `dir`,
/// returning how many kinds and how many guesses.
pub fn kinds(romfs: &Romfs, dir: &Path) -> Result<(usize, usize)> {
    let KindsText {
        files,
        kinds,
        guesses,
        abilities,
    } = kinds_text(romfs)?;
    std::fs::write(dir.join(breaks::FILE), abilities)?;
    for (group, text) in files {
        let path = dir.join(group.derived());
        std::fs::create_dir_all(path.parent().unwrap())?;
        std::fs::write(&path, &text)?;
    }
    Ok((kinds, guesses))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kind_is_grouped_by_what_it_sets() {
        assert_eq!(
            group("Enemy_Fake", Sets::Defeat, false).unwrap(),
            Group::Enemies
        );
        assert_eq!(
            group("Obj_FakeWeb", Sets::Opens, true).unwrap(),
            Group::Obstacles
        );
        assert_eq!(
            group("Obj_FakeEye", Sets::Flag, false).unwrap(),
            Group::Switches
        );
        assert_eq!(
            group("Obj_FakeLift", Sets::Platform, false).unwrap(),
            Group::Terrain
        );
        assert_eq!(
            group("Obj_FakeBox", Sets::None, true).unwrap(),
            Group::Checks
        );
        assert_eq!(
            group("Obj_FakeSign", Sets::None, false).unwrap(),
            Group::Scenery
        );
        let err = group("Obj_FakeFoe", Sets::Defeat, false).unwrap_err();
        assert!(err.to_string().contains("Obj_FakeFoe"), "{err}");
    }

    /// The committed actor groups match a fresh derive, like the AP
    /// export: each group's file, and no other.
    #[test]
    fn the_committed_kinds_match_a_fresh_derive() {
        if !crate::game::after_merge() {
            return;
        }
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let fresh: BTreeMap<String, String> = (kinds_text(&romfs).unwrap().files.into_iter())
            .map(|(g, text)| (g.derived(), text))
            .collect();
        let committed: BTreeMap<String, String> = (crate::rules::data::BUILT_IN.iter())
            .filter(|(p, _)| {
                p.starts_with(crate::rules::kinds::DIR) && p.ends_with(".derived.toml")
            })
            .map(|(p, t)| ((*p).to_owned(), (*t).to_owned()))
            .collect();
        assert!(
            fresh == committed,
            "actors/ is stale: run `zootr logic derive --kinds`"
        );
    }
}
