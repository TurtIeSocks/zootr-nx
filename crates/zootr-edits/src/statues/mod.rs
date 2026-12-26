//! People whose souls are shuffled (NPC souls spec, 2026-12-25). Until a
//! soul is found, a gray, still, solid copy of its person stands where they
//! would ([`look`]). Found, the statue gives way to the person.
//!
//! Some are left out until then, since a statue would break the scene
//! that moves them. Someone other people's scenes need stays, and only
//! says they aren't themselves ([`mute`]). What a scene does without its
//! people is [`scenes`]' to say.
//!
//! With the setting off, nobody here is read and nothing is written.

use std::collections::HashMap;

use anyhow::{Context, Result, ensure};
use oot_api::Placement;
use ounce_formats::{Byml, Fields};
use ounce_romfs::Romfs;

use crate::actors::component_path;
use crate::checks::{self, hash_of, str_field};
use crate::gamedata::{GameData, Op};
use crate::known::{ActorName, FlagName, ItemName, actor, field};
use crate::settings::NewGame;
use crate::shows;
use crate::world::{Presence, presence_of};
use crate::{known, npcs};

mod look;
pub mod mute;
mod people;
pub mod scenes;
pub mod serenade;
#[cfg(test)]
mod tests;

pub use look::write;
use people::{MUTED, STANDING};

/// A person's placement, their soul, and what's there without it.
struct Standing {
    placement: Placement,
    soul: &'static ItemName,
    stand: Stand,
}

enum Stand {
    /// A statue, at whichever spot they'd be.
    Stone(&'static [Spot]),
    /// Nobody.
    Away,
}

/// The anchors a schedule sends a person to.
const ANCHORS: [&ActorName; 3] = [
    actor::ANCHOR_ACTION1,
    actor::ANCHOR_ACTION2,
    actor::ANCHOR_SLEEP,
];

/// Where a statue stands, and when beside the person's own gate.
struct Spot {
    /// The anchor their placement links, whose place and turn they take. The
    /// placement's own if it links none.
    anchor: &'static ActorName,
    /// One of each of these holds.
    while_all: &'static [&'static [Term]],
}

impl Spot {
    const fn first(while_all: &'static [&'static [Term]]) -> Self {
        Self {
            anchor: actor::ANCHOR_ACTION1,
            while_all,
        }
    }

    const fn second(while_all: &'static [&'static [Term]]) -> Self {
        Self {
            anchor: actor::ANCHOR_ACTION2,
            while_all,
        }
    }

    const fn asleep(while_all: &'static [&'static [Term]]) -> Self {
        Self {
            anchor: actor::ANCHOR_SLEEP,
            while_all,
        }
    }
}

enum Term {
    On(&'static FlagName),
    Off(&'static FlagName),
}

impl Term {
    fn program(&self, gd: &GameData) -> Result<Vec<Op>> {
        Ok(match self {
            Self::On(flag) => vec![Op::read(gd, flag)?],
            Self::Off(flag) => shows::not(vec![Op::read(gd, flag)?]),
        })
    }
}

/// Whether `new_game` shuffles `soul`.
fn waits(new_game: &NewGame, soul: &ItemName) -> bool {
    npcs::waiting(new_game).any(|n| n.actor == soul)
}

/// The schedule of what `actor` does and says through the day.
fn schedule(actor: &str) -> String {
    component_path(field::AI_SCHEDULE_PARAM, actor)
}

/// A placed person who's away until their soul is found.
pub struct Person {
    standing: &'static Standing,
    /// Who they are.
    actor: String,
    /// Their placement's own gate.
    own: Option<Presence>,
    /// The place and turn of each of their statue's spots.
    spots: Vec<(Byml, Option<Byml>)>,
}

impl Person {
    fn hash(&self) -> u64 {
        self.standing.placement.hash()
    }

    /// The BoolExp the person stands on.
    fn gate(&self) -> String {
        format!("Rando_SoulFound_{}", self.hash())
    }

    /// The BoolExp their statue stands on at spot `n`.
    fn stone_gate(&self, n: usize) -> String {
        format!("Rando_SoulStone_{}_{n}", self.hash())
    }
}

/// The people `new_game` puts away, as the game places them.
pub fn find(romfs: &Romfs, new_game: &NewGame) -> Result<Vec<Person>> {
    let mut wanted: HashMap<u64, &'static Standing> = (STANDING.iter())
        .filter(|s| waits(new_game, s.soul))
        .map(|s| (s.placement.hash(), s))
        .collect();
    let mut out = Vec::new();
    if wanted.is_empty() {
        return Ok(out);
    }
    for (_, doc) in checks::bancs(romfs)? {
        let doc = doc?;
        let actors = checks::actors(&doc.root)?;
        for a in actors {
            if let Some(s) = hash_of(a).and_then(|h| wanted.remove(&h)) {
                out.push(person(s, a, actors)?);
            }
        }
    }
    let lost: Vec<_> = wanted.values().map(|s| s.placement).collect();
    ensure!(lost.is_empty(), "no map places {lost:?}");
    out.sort_by_key(Person::hash);
    Ok(out)
}

fn person(standing: &'static Standing, placed: &Byml, map: &[Byml]) -> Result<Person> {
    let actor = str_field(placed, checks::GYAML).context("a person with no actor")?;
    let ends: Vec<u64> = checks::links(placed)
        .iter()
        .filter_map(checks::dst)
        .collect();
    let linked = |anchor: &ActorName| {
        (map.iter())
            .filter(|b| hash_of(b).is_some_and(|h| ends.contains(&h)))
            .find(|b| str_field(b, checks::GYAML) == Some(anchor.get()))
    };
    let spots = match standing.stand {
        Stand::Stone(spots) => spots,
        Stand::Away => &[],
    };
    let spots = (spots.iter())
        .map(|spot| {
            let at = match linked(spot.anchor) {
                Some(at) => at,
                None if !ANCHORS.into_iter().any(|a| linked(a).is_some()) => placed,
                None => anyhow::bail!("{actor} links no {}", spot.anchor),
            };
            let place = at.look(checks::TRANSLATE).context("a spot with no place")?;
            Ok((place.clone(), at.look(checks::ROTATE).cloned()))
        })
        .collect::<Result<_>>()?;
    Ok(Person {
        standing,
        actor: actor.to_owned(),
        own: presence_of(placed),
        spots,
    })
}

/// The BoolExps `people` and their statues stand on: a person's own gate
/// and the soul, and their own gate, the statue's terms and no soul.
pub fn exps(people: &[Person], gd: &GameData) -> Result<Vec<(String, Vec<Op>)>> {
    let mut out = Vec::new();
    for p in people {
        let found = shows::owned(p.standing.soul.get());
        out.push((p.gate(), shows::within(p.own.as_ref(), found.clone(), gd)?));
        let Stand::Stone(spots) = p.standing.stand else {
            continue;
        };
        for (n, spot) in spots.iter().enumerate() {
            let mut program = shows::not(found.clone());
            for any in spot.while_all {
                let terms = any.iter().map(|t| t.program(gd));
                let terms = terms.collect::<Result<Vec<_>>>()?;
                program = shows::and(program, shows::any(terms.into_iter()));
            }
            let program = shows::within(p.own.as_ref(), program, gd)?;
            out.push((p.stone_gate(n), program));
        }
    }
    Ok(out)
}

/// Gate each of `people` in `root`, a Banc file's doc, and place their
/// statues beside them. Whether it changed.
pub fn place(root: &mut Byml, people: &[Person]) -> Result<bool> {
    let mut statues = Vec::new();
    let mut changed = false;
    for placed in checks::actors_mut(root)? {
        let Some(p) = hash_of(placed).and_then(|h| people.iter().find(|p| p.hash() == h)) else {
            continue;
        };
        placed.as_mut_map()?.remove(checks::PRESENCE);
        for (n, (at, turn)) in p.spots.iter().enumerate() {
            let mut statue = placed.clone();
            checks::rehash(&mut statue, known::hash(&p.stone_gate(n)))?;
            let map = statue.as_mut_map()?;
            for key in ["Links", "Name", checks::DYNAMIC, field::MOVE_RADIUS.get()] {
                map.remove(key);
            }
            map.insert(checks::TRANSLATE.into(), at.clone());
            match turn {
                Some(turn) => map.insert(checks::ROTATE.into(), turn.clone()),
                None => map.remove(checks::ROTATE),
            };
            let gyaml = Byml::String(look::statue(&p.actor).into());
            map.insert(checks::GYAML.into(), gyaml);
            checks::gate_eager(&mut statue, &p.stone_gate(n), false)?;
            statues.push(statue);
        }
        // Eager: their map's logic makes most of them, and a lazy gate read
        // false hangs its load.
        checks::gate_eager(placed, &p.gate(), false)?;
        changed = true;
    }
    if !statues.is_empty() {
        let list = checks::actor_list(root)?.context("no actors")?;
        list.extend(statues);
    }
    Ok(changed)
}
