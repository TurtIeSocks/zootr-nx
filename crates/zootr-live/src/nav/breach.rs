//! A wall a bomb breaks, standing where Link would use what he walks to:
//! the Dodongo's Cavern chest inside its crack. No route leads into it and
//! a warp lands him in the rock, so `go` with `warp` opens it first, with
//! a bomb of his own.

use std::fmt;
use std::thread::sleep;
use std::time::Duration;

use anyhow::{Result, ensure};
use oot_api::Ability;
use ounce_romfs::Romfs;
use serde::Serialize;

use super::act::{self, footed};
use super::drive::Drive;
use crate::dev::{Dev, evidence, poll, stand};
use crate::gear;
use crate::live::Memory;
use crate::play::Input;
use zootr_derive::nav::clear::{own, standing_in};
use zootr_derive::nav::graph::Graph;
use zootr_derive::nav::kinds;
use zootr_game::gamedata::GameData;
use zootr_game::known::{MapName, item};
use zootr_game::placed::Placement;
use zootr_game::warp::Side;

/// The bomb's name in the ZR item's Enum ([`gear::on_zr`]).
const ON_ZR: &str = "Bomb";
/// The rule's words a bomb answers.
const BOMBS: [Ability; 3] = [Ability::Smash, Ability::Explosives, Ability::Bombs];

/// How long a wall has to load once Link lands by it. Still not live after
/// that, it's broken.
const LOADS: Duration = Duration::from_secs(2);
/// How long Link takes to raise a bomb over his head. ZR then throws it,
/// where A would only set it down at his feet.
const RAISED: Duration = Duration::from_secs(1);
/// The bomb on ZR raised, then thrown.
const THROWN: &[(&str, Duration)] = &[("ZR", RAISED), ("ZR", Duration::ZERO)];
/// The bomb on ZR raised, then set down at Link's feet.
pub(crate) const SET_DOWN: &[(&str, Duration)] = &[("ZR", RAISED), ("A", Duration::ZERO)];
/// How long a thrown bomb has to break the wall: the crack was gone 2 s
/// after the throw.
const BLAST: Duration = Duration::from_secs(8);
/// How long the blast takes to clear before Link walks into it.
const CLEARS: Duration = Duration::from_secs(1);
/// How often the wall is looked for.
const POLL: Duration = Duration::from_millis(250);

/// How long a breach takes at most: about 22 s in Dodongo's Cavern, the
/// warp and the menu putting the bombs on included.
pub const BUDGET: Duration = Duration::from_secs(30);

/// A wall in the way, as the map places it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Wall {
    pub name: String,
    pub hash: u64,
}

/// What came of a wall in the way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Came {
    /// Link's bomb broke it.
    Broken,
    /// It was broken before he got there.
    Open,
    /// He holds no bomb to break it with.
    NoBombs,
    /// He threw one and it still stands.
    Stands,
}

said!(Came {
    Broken => "broken",
    Open => "open",
    NoBombs => "no bombs",
    Stands => "stands",
});

/// A wall `go` met, and what came of it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Breach {
    #[serde(flatten)]
    pub wall: Wall,
    pub came: Came,
}

impl Breach {
    /// Whether Link can walk through where it stood.
    pub fn through(&self) -> bool {
        matches!(self.came, Came::Broken | Came::Open)
    }
}

impl fmt::Display for Breach {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let Wall { name, hash } = &self.wall;
        match self.came {
            Came::Broken => write!(f, "broke {name} {hash} in the way with a bomb"),
            Came::Open => write!(f, "{name} {hash} in the way was broken already"),
            Came::NoBombs => write!(
                f,
                "in the way: {name} {hash}, which a bomb breaks, and Link holds none"
            ),
            Came::Stands => write!(
                f,
                "in the way: {name} {hash}, still standing after Link's bomb"
            ),
        }
    }
}

/// Whether a bomb answers `rule`, any one of its `or`s.
fn bombed(rule: &str) -> bool {
    (rule.split(" or ")).any(|word| BOMBS.iter().any(|b| b.word() == word))
}

/// The wall every spot Link could use `placed` from is lost to, one of
/// them inside it: `None` while a spot has floor and stands clear. `rule`
/// says what gets past an actor.
fn found(
    graph: &Graph,
    placed: &Placement,
    mut rule: impl FnMut(&str) -> Result<Option<String>>,
) -> Result<Option<Wall>> {
    let at = placed.pose.at;
    let act = kinds::kind_of(&placed.name).and_then(|k| k.act);
    let mut spots: Vec<[f32; 3]> = (act.into_iter())
        .flat_map(|a| act::use_spots(placed, a, Side::Front, &[]))
        .map(|(_, p)| p)
        .collect();
    if spots.is_empty() {
        spots.push(at);
    }
    let mut wall = None;
    for p in spots {
        match standing_in(graph, p, own(placed)) {
            None if footed(graph, at[1], p) => return Ok(None),
            Some(s) if wall.is_none() => {
                if let Some(hash) = s.hash
                    && rule(&s.name)?.is_some_and(|r| bombed(&r))
                {
                    let name = s.name.clone();
                    wall = Some(Wall { name, hash });
                }
            }
            _ => {}
        }
    }
    Ok(wall)
}

/// Look until `live` answers `want`, for at most `long`. An actor that
/// isn't live says nothing until `settled`: Link may be loading, or in
/// another map.
fn looked(
    want: bool,
    long: Duration,
    mut live: impl FnMut() -> Result<bool>,
    mut settled: impl FnMut() -> Result<bool>,
) -> Result<bool> {
    let mut is = false;
    let seen = poll(long, POLL, || {
        is = live()?;
        Ok(is == want && (is || settled()?))
    })?;
    if !seen {
        ensure!(
            is || settled()?,
            "the wall can't be seen: Link is loading, or left its map"
        );
    }
    Ok(seen)
}

/// [`looked`] for `wall`'s actor, Link standing by it in `map`.
fn watched<M: Memory>(
    dev: &Dev<M>,
    wall: &Wall,
    map: &MapName,
    want: bool,
    long: Duration,
) -> Result<bool> {
    let live = || Ok(evidence::live(dev, wall.hash)?.is_some());
    let settled = || {
        let state = dev.state()?;
        Ok(!state.loading && state.map == *map)
    };
    looked(want, long, live, settled)
}

/// Open the wall that keeps Link from `placed`, if one a bomb breaks does:
/// warp him before it, put his bombs on ZR and throw one. He's given
/// nothing: with no bombs it stays.
pub fn open<M: Memory, I: Input>(
    dev: &Dev<M>,
    input: &mut I,
    romfs: &Romfs,
    graph: &Graph,
    placed: &Placement,
) -> Result<Option<Breach>> {
    let mut tools = zootr_logic::tools::Tools::new(romfs);
    let Some(wall) = found(graph, placed, |name| tools.of_actor(name))? else {
        return Ok(None);
    };
    stand::warp(dev, romfs, &wall.hash.into(), Default::default())?;
    let map = dev.map()?;
    let came = match watched(dev, &wall, &map, true, LOADS)? {
        false => Came::Open,
        true => bomb(dev, input, romfs, (&wall, &map))?,
    };
    Ok(Some(Breach { wall, came }))
}

/// Throw one of Link's bombs at `wall`, which he stands before in `map`.
fn bomb<M: Memory, I: Input>(
    dev: &Dev<M>,
    input: &mut I,
    romfs: &Romfs,
    (wall, map): (&Wall, &MapName),
) -> Result<Came> {
    let gd = GameData::load(romfs)?;
    let bombs = item::BOMB;
    if gear::count(dev, &gd, bombs)?.is_none_or(|n| n < 1) {
        return Ok(Came::NoBombs);
    }
    let on = gear::equip_held(dev, &gd, input, bombs, &[*bombs])?.zr;
    ensure!(
        on.as_deref() == Some(ON_ZR),
        "the menu put {} on ZR, not a bomb",
        on.as_deref().unwrap_or("nothing")
    );
    blow(dev, input, wall, map, THROWN)
}

/// Break `wall`, which Link stands before in `map`, with `presses`, each
/// with how long after it to wait.
pub(crate) fn blow<M: Memory, I: Input>(
    dev: &Dev<M>,
    input: &mut I,
    wall: &Wall,
    map: &MapName,
    presses: &[(&str, Duration)],
) -> Result<Came> {
    if let Some(live) = evidence::live(dev, wall.hash)? {
        Drive::new(dev, input).face(live.pos)?;
    }
    for &(button, wait) in presses {
        input.press(button)?;
        sleep(wait);
    }
    if !watched(dev, wall, map, false, BLAST)? {
        return Ok(Came::Stands);
    }
    sleep(CLEARS);
    Ok(Came::Broken)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_derive::nav::Level;
    use zootr_derive::nav::fixture::{mesh, placed, quad};
    use zootr_derive::nav::shape::Solid;
    use zootr_game::known::actor;

    /// A solid 3 m high over the square from `lo` to `hi`.
    fn solid(name: &str, hash: Option<u64>, lo: f32, hi: f32) -> Solid {
        Solid {
            name: name.into(),
            hash,
            ring: vec![[lo, lo], [hi, lo], [hi, hi], [lo, hi]],
            low: 0.0,
            high: 3.0,
        }
    }

    /// The wall found by a chest at the origin among `solids`, a crack
    /// giving to `rule`.
    fn by_a_chest(solids: Vec<Solid>, rule: &str) -> Option<Wall> {
        let chest = placed(actor::OBJ_T_BOX_A_01, Some(1), [0.0; 3]);
        let floor = mesh(&[quad(-4.0, -4.0, 4.0, 4.0, 0.0)]);
        let mut level = Level::new(&MapName::of("FakeMap"), floor, vec![chest.clone()]);
        level.solids = solids;
        let rules = |name: &str| Ok(name.contains("Crack").then(|| rule.to_owned()));
        found(&level.graph(), &chest, rules).unwrap()
    }

    #[test]
    fn a_wall_not_live_during_a_load_is_neither_broken_nor_open() {
        let now = Duration::ZERO;
        let unseen = |want| looked(want, now, || Ok(false), || Ok(false));
        assert!(unseen(false).is_err(), "not broken");
        assert!(unseen(true).is_err(), "not open already");
        assert!(looked(false, now, || Ok(false), || Ok(true)).unwrap());
        assert!(!looked(true, now, || Ok(false), || Ok(true)).unwrap());
    }

    #[test]
    fn a_chest_inside_a_crack_has_it_in_the_way() {
        needs_names!();
        let crack = || solid("FakeCrack", Some(9), -2.0, 2.0);
        let wall = by_a_chest(vec![crack()], "smash").unwrap();
        assert_eq!((wall.name.as_str(), wall.hash), ("FakeCrack", 9));
        assert_eq!(
            by_a_chest(vec![crack()], "hammer"),
            None,
            "no bomb opens it"
        );
        let unnamed = solid("FakeCrack", None, -2.0, 2.0);
        assert_eq!(by_a_chest(vec![unnamed], "smash"), None);
        assert_eq!(by_a_chest(vec![], "smash"), None);
    }

    #[test]
    fn a_chest_with_a_side_clear_of_the_crack_has_none_in_the_way() {
        needs_names!();
        // Over the chest's right side and back only.
        let beside = solid("FakeCrack", Some(9), 0.3, 2.0);
        assert_eq!(by_a_chest(vec![beside], "smash"), None);
        // The chest's own footprint is no wall.
        let own = solid(actor::OBJ_T_BOX_A_01, Some(1), -2.0, 2.0);
        assert_eq!(by_a_chest(vec![own], "smash"), None);
    }

    #[test]
    fn a_bomb_answers_any_of_a_rule_s_words() {
        for rule in ["smash", "explosives or fire", "melee or smash or shoot"] {
            assert!(bombed(rule), "{rule}");
        }
        for rule in ["hammer", "song-of-time", "bombchus", "gold-gauntlets"] {
            assert!(!bombed(rule), "{rule}");
        }
    }

    #[test]
    fn a_breach_says_what_was_in_the_way_and_what_came_of_it() {
        let breach = |came| Breach {
            wall: Wall {
                name: "FakeCrack".into(),
                hash: 9,
            },
            came,
        };
        let said = [
            (
                Came::Broken,
                true,
                "broke FakeCrack 9 in the way with a bomb",
            ),
            (
                Came::Open,
                true,
                "FakeCrack 9 in the way was broken already",
            ),
            (
                Came::NoBombs,
                false,
                "in the way: FakeCrack 9, which a bomb breaks, and Link holds none",
            ),
            (
                Came::Stands,
                false,
                "in the way: FakeCrack 9, still standing after Link's bomb",
            ),
        ];
        for (came, through, line) in said {
            assert_eq!(breach(came).through(), through, "{line}");
            assert_eq!(breach(came).to_string(), line);
        }
        let json = serde_json::to_value(breach(Came::NoBombs)).unwrap();
        assert_eq!(
            json,
            serde_json::json!({ "name": "FakeCrack", "hash": 9, "came": "no bombs" })
        );
    }
}
