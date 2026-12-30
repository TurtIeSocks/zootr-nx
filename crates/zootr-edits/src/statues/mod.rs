//! People whose souls are shuffled (NPC souls spec, 2026-12-25). Until a
//! soul is found, a gray, still, solid copy of its person stands where they
//! would ([`look`]). Found, the statue gives way to the person.
//!
//! Some are left out until then, since a statue would break the scene
//! that moves them. Someone other people's scenes need stays, and only
//! says they aren't themselves ([`mute`]), in gray ([`gray`]). What a scene does without its
//! people is [`scenes`]' to say.
//!
//! Enemies whose souls are shuffled wait the same way ([`foes`]).
//!
//! With the settings off, nobody here is read and nothing is written.

use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result, bail, ensure};
use oot_api::{Placement, Step};
use ounce_formats::{Byml, Fields, murmur3};
use ounce_romfs::Romfs;

use crate::actors::component_path;
use crate::checks::{self, ItemCheck, hash_of, str_field, vec3};
use crate::flags::played_flag;
use crate::gamedata::{self, GameData, Op};
use crate::hunt::piece::STANDS as PIECE_STANDS;
use crate::known::{ActorName, FlagName, FlowName, ItemName, actor, area, field, item};
use crate::picked::{After, Holder};
use crate::pickups;
use crate::settings::{NewGame, Setting};
use crate::shows;
use crate::steps;
use crate::world::{Presence, presence_of};
use crate::{known, living, marks, moat, thaw};

mod beans;
pub mod cells;
mod crowds;
pub mod doors;
mod event_box;
mod foes;
pub mod gray;
pub mod locked;
mod look;
pub mod mute;
pub mod narrow;
mod people;
pub mod scenes;
mod scrubs;
pub mod serenade;
pub mod spawns;
mod talks;
#[cfg(test)]
mod tests;
pub mod thieves;
mod townsfolk;

pub use look::write;
use people::standing;

/// A person's placement, their soul, and what's there without it.
#[derive(Clone, Copy)]
struct Standing {
    placement: Placement,
    soul: &'static ItemName,
    stand: Stand,
}

#[derive(Clone, Copy)]
enum Stand {
    /// A statue, at whichever spot they'd be.
    Stone(&'static [Spot]),
    /// The same, or nobody with this setting on.
    StoneUnless(Setting, &'static [Spot]),
    /// Nobody.
    Away,
}

/// The anchors a schedule sends a person to.
const ANCHORS: [&ActorName; 4] = [
    actor::ANCHOR_ACTION1,
    actor::ANCHOR_ACTION2,
    actor::ANCHOR_ACTION5,
    actor::ANCHOR_SLEEP,
];

/// Where someone stands who's placed on the spot, whatever brings them in.
const HERE: &[Spot] = &[Spot::first(&[])];

/// Where a statue stands, and when beside the person's own gate.
struct Spot {
    /// The anchor their placement links, whose place and turn they take. The
    /// placement's own if it links none.
    anchor: &'static ActorName,
    /// One of each of these holds.
    while_all: &'static [&'static [Term]],
}

impl Spot {
    const fn at(anchor: &'static ActorName, while_all: &'static [&'static [Term]]) -> Self {
        Self { anchor, while_all }
    }

    const fn first(while_all: &'static [&'static [Term]]) -> Self {
        Self::at(actor::ANCHOR_ACTION1, while_all)
    }

    const fn second(while_all: &'static [&'static [Term]]) -> Self {
        Self::at(actor::ANCHOR_ACTION2, while_all)
    }

    const fn asleep(while_all: &'static [&'static [Term]]) -> Self {
        Self::at(actor::ANCHOR_SLEEP, while_all)
    }
}

/// Who has a partner the map doesn't place: Honey dances with Darling, and a
/// Flare Dancer's core wears its body of fire. Their statue has nobody with
/// it, so the partner has one too, on the same spot.
const PARTNERS: [(&ActorName, &ActorName); 3] = [
    (actor::NPC_HYLIA_008_CHILD, actor::NPC_HYLIA_050_CHILD),
    (actor::NPC_HYLIA_008_ADULT, actor::NPC_HYLIA_050_ADULT),
    (
        actor::ENEMY_MIDDLE_BOSS_FLARE_DANCER,
        actor::ENEMY_MIDDLE_BOSS_FLARE_DANCER_FIRE_BODY,
    ),
];

enum Term {
    On(&'static FlagName),
    Off(&'static FlagName),
    /// The quest is past this step.
    Past(Step),
    /// This scene has played.
    Played(&'static FlowName),
    Unplayed(&'static FlowName),
    /// Link has this many Gold Skulltula Tokens.
    Tokens(i64),
    Fewer(i64),
    /// This setting is on, which the seed knows.
    Set(Setting),
}

impl Term {
    fn program(&self, gd: &GameData) -> Result<Vec<Op>> {
        let read = |flag: &str| Ok::<_, anyhow::Error>(vec![Op::read(gd, flag)?]);
        match self {
            Self::On(flag) => read(flag),
            Self::Off(flag) => Ok(shows::not(read(flag)?)),
            Self::Past(step) => read(&steps::past(*step)),
            Self::Played(scene) => read(&played_flag(scene)),
            Self::Unplayed(scene) => Ok(shows::not(read(&played_flag(scene))?)),
            Self::Tokens(n) => Ok(vec![tokens(*n)]),
            Self::Fewer(n) => Ok(shows::not(vec![tokens(*n)])),
            Self::Set(setting) => bail!("{setting:?} is no flag"),
        }
    }
}

/// Whether Link has `n` Gold Skulltula Tokens or more.
fn tokens(n: i64) -> Op {
    Op::IntAbove(murmur3(gamedata::stock_flag(item::TOKEN_GOLD)), n - 1)
}

/// What one of `terms` holding in `new_game` reads, or `None` when a setting
/// has one hold for good.
fn one_of(terms: &[Term], gd: &GameData, new_game: &NewGame) -> Result<Option<Vec<Op>>> {
    let (set, flags): (Vec<_>, Vec<_>) = (terms.iter()).partition(|t| matches!(t, Term::Set(_)));
    let on = |t: &&Term| matches!(t, Term::Set(s) if new_game.on.has(*s));
    if set.iter().any(on) {
        return Ok(None);
    }
    let read: Result<Vec<_>> = flags.iter().map(|t| t.program(gd)).collect();
    Ok(Some(shows::any(read?.into_iter())))
}

/// Whether `new_game` shuffles `soul`.
pub(crate) fn waits(new_game: &NewGame, soul: &ItemName) -> bool {
    living::waiting(new_game).any(|s| s.actor == soul)
}

/// The schedule of what `actor` does and says through the day.
fn schedule(actor: &str) -> String {
    component_path(field::AI_SCHEDULE_PARAM, actor)
}

/// What someone waits on past their soul and their placement's gate, each a
/// program that always holds when empty.
#[derive(Default)]
pub struct When {
    /// They and their statue.
    pub both: Vec<Op>,
    /// Their statue alone, where their map's logic or their own hours see to
    /// them.
    pub stone: Vec<Op>,
}

/// A place and a turn.
type At = (Byml, Option<Byml>);

/// A placed person, or enemy, who's away until their soul is found.
pub struct Person {
    hash: u64,
    soul: &'static ItemName,
    /// Their statue's spots, none if they have no statue.
    stands: &'static [Spot],
    /// Who they are.
    actor: String,
    /// Their placement's own gate.
    own: Option<Presence>,
    /// The place and turn of each of `stands`, their placement's own if none.
    spots: Vec<Option<At>>,
    /// What else they wait on.
    when: When,
    /// Whether their statue is in Link's way there. One on a [`narrow`] spot
    /// would shut him out.
    solid: bool,
    /// Where the Triforce piece floats over their statue, when they hold a
    /// check: how high its foot is, and how tall it is.
    mark: Option<(f32, f32)>,
    /// Whether what they hold gates them ([`hold`]).
    holds: bool,
}

impl Person {
    /// The `kind` of `soul` placed as `hash` by `placed`, with a statue at
    /// each of `stands`, all on their own spot.
    fn here(
        placed: &Byml,
        hash: u64,
        kind: &str,
        soul: &'static ItemName,
        stands: &'static [Spot],
    ) -> Result<Self> {
        let spots = stands.iter().map(|_| place_of(placed).map(Some));
        Ok(Self {
            hash,
            soul,
            stands,
            actor: kind.to_owned(),
            own: presence_of(placed),
            spots: spots.collect::<Result<_>>()?,
            when: When::default(),
            solid: !narrow::at(hash),
            mark: None,
            holds: false,
        })
    }

    /// Whether they're who the placement `hash` is.
    pub fn is(&self, hash: u64) -> bool {
        self.hash == hash
    }

    pub fn waiting(self, when: When) -> Self {
        Self { when, ..self }
    }

    /// Whether their soul is found, and all else they and their statue wait on.
    fn found(&self) -> Vec<Op> {
        also(shows::owned(self.soul.get()), &self.when.both)
    }

    /// The BoolExp the person stands on.
    fn gate(&self) -> String {
        format!("Rando_SoulFound_{}", self.hash)
    }

    /// The BoolExp their statue stands on at spot `n`.
    fn stone_gate(&self, n: usize) -> String {
        format!("Rando_SoulStone_{}_{n}", self.hash)
    }

    fn partner(&self) -> Option<&'static ActorName> {
        let holds = |(who, _): &&(&ActorName, _)| who.get() == self.actor;
        PARTNERS.iter().find(holds).map(|(_, partner)| *partner)
    }

    /// The Triforce piece over `statue`, theirs at spot `n`.
    fn piece(&self, statue: &Byml, n: usize, (foot, tall): (f32, f32)) -> Result<Byml> {
        let mut piece = statue.clone();
        checks::rehash(
            &mut piece,
            known::hash(&format!("{}_Mark", self.stone_gate(n))),
        )?;
        let own = vec3(statue, checks::SCALE).unwrap_or([1.0; 3])[1];
        let [x, y, z] = vec3(statue, checks::TRANSLATE).context("a statue with no place")?;
        let (low, high) = PIECE_STANDS;
        let size = own * tall / high;
        let map = piece.as_mut_map()?;
        map.insert(checks::GYAML.into(), Byml::String(look::PIECE.into()));
        let y = y + own * foot - size * low;
        map.insert(checks::TRANSLATE.into(), checks::triple([x, y, z]));
        map.insert(checks::SCALE.into(), checks::triple([size; 3]));
        Ok(piece)
    }

    /// What names their partner's statue at spot `n`.
    fn partner_stone(&self, n: usize) -> String {
        format!("{}_Partner", self.stone_gate(n))
    }
}

/// A person of `soul` placed as `hash`, if `new_game` puts them away. Any gate
/// their placement has gives way to theirs.
pub fn placed(
    new_game: &NewGame,
    hash: u64,
    (who, soul): (&ActorName, &'static ItemName),
) -> Option<Person> {
    waits(new_game, soul).then(|| Person {
        hash,
        soul,
        stands: HERE,
        actor: who.to_string(),
        own: None,
        spots: vec![None],
        when: When::default(),
        solid: true,
        mark: None,
        holds: false,
    })
}

/// Whether the Banc `rel` is one of the Dream World's.
fn dreamed(rel: &str) -> bool {
    rel.split('/').any(|dir| *dir == **area::DREAM_WORLD)
}

/// The people `new_game` puts away, as the game places them. `sold` is each
/// Business Scrub who sells once, with the Bool that says he has.
pub fn find(romfs: &Romfs, new_game: &NewGame, sold: &[(u64, String)]) -> Result<Vec<Person>> {
    let mut wanted: HashMap<u64, Standing> = standing()
        .filter(|s| waits(new_game, s.soul) && !moat::stays_away(new_game, s.placement))
        .map(|s| (s.placement.hash(), s))
        .collect();
    let mut out = Vec::new();
    let enemies = match foes::wait(new_game) {
        true => Some(foes::Foes::of(romfs, new_game)?),
        false => None,
    };
    let scrubs = scrubs::wait(new_game);
    if wanted.is_empty() && enemies.is_none() && !scrubs {
        return Ok(out);
    }
    let thawed = new_game.on.has(Setting::ZorasDomainThawed);
    for (rel, doc) in checks::bancs(romfs)? {
        let doc = doc?;
        let actors = checks::actors(&doc.root)?;
        for a in actors {
            if let Some(s) = hash_of(a).and_then(|h| wanted.remove(&h)) {
                let mut person = person(s, a, actors, new_game)?;
                if let Some(own) = person.own.as_mut().filter(|_| thawed) {
                    thaw::gate(&rel, &mut own.flag);
                }
                out.push(person);
            }
            if let Some(enemies) = &enemies {
                out.extend(enemies.find(&rel, a)?);
            }
        }
        if scrubs {
            out.extend(scrubs::find(&rel, &doc.root, sold)?);
        }
    }
    let lost: Vec<_> = wanted.values().map(|s| s.placement).collect();
    ensure!(lost.is_empty(), "no map places {lost:?}");
    out.sort_by_key(|p| p.hash);
    // Both ages' maps place some Gold Skulltulas, each on one spot.
    out.dedup_by_key(|p| p.hash);
    Ok(out)
}

fn person(standing: Standing, placed: &Byml, map: &[Byml], new_game: &NewGame) -> Result<Person> {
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
    let stands = match standing.stand {
        Stand::StoneUnless(setting, _) if new_game.on.has(setting) => &[],
        Stand::Stone(spots) | Stand::StoneUnless(_, spots) => spots,
        Stand::Away => &[],
    };
    let spots = (stands.iter())
        .map(|spot| {
            let at = match linked(spot.anchor) {
                Some(at) => at,
                None if !ANCHORS.into_iter().any(|a| linked(a).is_some()) => placed,
                None => bail!("{actor} links no {}", spot.anchor),
            };
            place_of(at).map(Some)
        })
        .collect::<Result<_>>()?;
    Ok(Person {
        hash: standing.placement.hash(),
        soul: standing.soul,
        stands,
        actor: actor.to_owned(),
        own: presence_of(placed),
        spots,
        when: When::default(),
        solid: true,
        mark: None,
        holds: false,
    })
}

/// The place and turn of `at`.
fn place_of(at: &Byml) -> Result<At> {
    let place = at.look(checks::TRANSLATE).context("a spot with no place")?;
    Ok((place.clone(), at.look(checks::ROTATE).cloned()))
}

/// The BoolExps `people` and their statues stand on: a person's own gate
/// and the soul, and their own gate, the statue's terms and no soul.
pub fn exps(
    people: &[Person],
    gd: &GameData,
    new_game: &NewGame,
) -> Result<Vec<(String, Vec<Op>)>> {
    let mut out = Vec::new();
    for p in people {
        let found = shows::owned(p.soul.get());
        let real = p.found();
        out.push((p.gate(), shows::within(p.own.as_ref(), real, gd)?));
        for (n, spot) in p.stands.iter().enumerate() {
            let mut program = also(also(shows::not(found.clone()), &p.when.both), &p.when.stone);
            for any in spot.while_all {
                if let Some(any) = one_of(any, gd, new_game)? {
                    program = shows::and(program, any);
                }
            }
            let program = shows::within(p.own.as_ref(), program, gd)?;
            out.push((p.stone_gate(n), program));
        }
    }
    Ok(out)
}

/// `program`, and `more` if there's any.
fn also(program: Vec<Op>, more: &[Op]) -> Vec<Op> {
    match more {
        [] => program,
        more => shows::and(program, more.to_vec()),
    }
}

/// Have each of `holders` who's one of `people` wait for the soul, with its
/// twin and its item's steps: one gate on the placement can't say both. A
/// mini-boss's room takes him away, so his soul is all he waits on.
pub fn hold(people: &mut [Person], holders: &mut [Holder]) {
    let mut by_hash: HashMap<u64, &mut Person> = people.iter_mut().map(|p| (p.hash, p)).collect();
    for h in holders {
        let Some(p) = by_hash.get_mut(&h.hash) else {
            continue;
        };
        match &mut h.after {
            After::Twin(_) => h.gate = p.own.clone(),
            After::Killed(own) => *own = p.own.clone(),
            _ => continue,
        }
        h.soul = Some(p.found());
        p.holds = true;
    }
}

/// Float a Triforce piece over the statue of each enemy among `people` that
/// holds one of `pieces`.
pub fn mark(romfs: &Romfs, people: &mut [Person], pieces: &[ItemCheck]) -> Result<()> {
    let held: HashSet<u64> = (pieces.iter())
        .filter(|c| pickups::foes::holds(c))
        .map(|c| c.hash)
        .collect();
    for p in people.iter_mut().filter(|p| held.contains(&p.hash)) {
        p.mark = Some(marks::foes::floats(romfs, &p.actor)?);
    }
    Ok(())
}

/// Gate each of `people` in `root`, a Banc file's doc, and place their
/// statues beside them. Whether it changed.
pub fn place(root: &mut Byml, people: &[Person]) -> Result<bool> {
    let mut statues = Vec::new();
    let mut changed = false;
    for placed in checks::actors_mut(root)? {
        let Some(p) = hash_of(placed).and_then(|h| people.iter().find(|p| p.hash == h)) else {
            continue;
        };
        for (n, spot) in p.spots.iter().enumerate() {
            let mut statue = placed.clone();
            checks::rehash(&mut statue, known::hash(&p.stone_gate(n)))?;
            let map = statue.as_mut_map()?;
            for key in [
                "Links",
                "Name",
                "Rails",
                checks::DYNAMIC,
                checks::PRESENCE,
                field::MOVE_RADIUS.get(),
            ] {
                map.remove(key);
            }
            // The carpet's seller is tied to his wares.
            let phive = map.get_mut("Phive").and_then(|p| p.as_mut_map().ok());
            phive.map(|p| p.remove("ConstraintLink"));
            if let Some((at, turn)) = spot {
                map.insert(checks::TRANSLATE.into(), at.clone());
                match turn {
                    Some(turn) => map.insert(checks::ROTATE.into(), turn.clone()),
                    None => map.remove(checks::ROTATE),
                };
            }
            let gyaml = Byml::String(look::statue(&p.actor, p.solid).into());
            map.insert(checks::GYAML.into(), gyaml);
            checks::gate_eager(&mut statue, &p.stone_gate(n), false)?;
            if let Some(partner) = p.partner() {
                let mut held = statue.clone();
                checks::rehash(&mut held, known::hash(&p.partner_stone(n)))?;
                let gyaml = Byml::String(look::statue(partner.get(), true).into());
                (held.as_mut_map()?).insert(checks::GYAML.into(), gyaml);
                statues.push(held);
            }
            if let Some(over) = p.mark {
                statues.push(p.piece(&statue, n, over)?);
            }
            statues.push(statue);
        }
        // Eager: their map's logic makes most of them, and a lazy gate read
        // false hangs its load.
        if !p.holds {
            placed.as_mut_map()?.remove(checks::PRESENCE);
            checks::gate_eager(placed, &p.gate(), false)?;
        }
        changed = true;
    }
    if !statues.is_empty() {
        let list = checks::actor_list(root)?.context("no actors")?;
        list.extend(statues);
    }
    Ok(changed)
}
