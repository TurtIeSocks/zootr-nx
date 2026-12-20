//! Fairies as checks (`fairies`, fairies spec): each fairy placed in the
//! world holds a check, given once Link touches it.
//!
//! 199 placements, of three actors. The 30 [`actor::OBJ_FAIRY`] (Desert
//! Colossus's oasis, the Graveyard's fountain) and the 113
//! [`actor::OBJ_FAIRY_SPIRIT`] (each called up by a song at a Gossip
//! Stone, a bean sprout or a song spot) are keyed: once taken, they stay
//! gone. The 56 fairies of the fairy fountains come back with every load
//! ([`RESPAWNING`]). Each brings a Fairy to the pool, the one Link gets
//! from it in the vanilla game.
//!
//! Each fairy has its `Rando_Fairy_Got` Bool ([`flags`]), which the
//! tracker reads and its placement copies stand by.

use std::collections::HashMap;

use anyhow::{Context, Result};
use ounce_formats::{Romfs, murmur3};
use zootr_hook::Spot;

use crate::checks::{
    Drop, GYAML, ItemCheck, actors, area_of, banc_files, each_banc, hash_of, room_of, str_field,
    vec3,
};
use crate::fish::Display;
use crate::fish::look::{HOSTS, Host};
use crate::gifts;
use crate::known::{Name, actor};
use crate::per_dump::PerDump;
use crate::settings::NewGame;
use crate::world::{Presence, presence_of};

/// What each fairy brings to the pool: the fairy itself.
pub const VANILLA: &Name = actor::OBJ_FAIRY;
/// The fairies taken once.
pub const KEYED: [&Name; 2] = [actor::OBJ_FAIRY, actor::OBJ_FAIRY_SPIRIT];
/// The fairy fountains' fairies, back with every load.
pub const RESPAWNING: [&Name; 1] = [actor::OBJ_FAIRY_HIDING_HOLE_FAIRY_FOUNTAIN];

/// How far flat from its stone a stone's spirit hovers: right over it,
/// or 0.1 m off in the adult Market.
const STONE_NEAR: f32 = 0.5;

/// One fairy's placement.
#[derive(Clone, Debug, PartialEq)]
pub struct Fairy {
    pub actor: String,
    /// The Banc file it's placed in.
    pub file: String,
    /// Its placement's hash, which is the check's.
    pub hash: u64,
    pub pos: [f32; 3],
    pub presence: Option<Presence>,
    pub room: Option<u32>,
    /// The Gossip Stone a stone's spirit hovers over, 1.2 m up: a song
    /// at the stone calls it, so it's reached where the stone stands.
    pub stone: Option<u64>,
}

impl Fairy {
    /// The Bool set once it gives its item.
    pub fn got(&self) -> String {
        got(self.hash)
    }

    /// The Bool the hook sets as Link touches it, before its event gives.
    pub fn touched(&self) -> String {
        touched(self.hash)
    }

    /// The flag the hook ticks as Link takes the placement drawn as
    /// `drawn`: `Got`, when it keeps its Fairy, as its heal is the give.
    /// Its name is the actor drawn, and its placement finds it among
    /// fairies alike.
    pub fn spot(&self, drawn: &str, kept: bool) -> Spot {
        let flag = match kept {
            true => self.got(),
            false => self.touched(),
        };
        Spot {
            flag: murmur3(flag.as_bytes()),
            name: Spot::name_hash(drawn.as_bytes()),
            at: self.pos.map(|v| v.round() as i16),
            placed: self.hash,
            twin: 0,
            held: 0,
            far: 0,
            follows: false,
            known: 0,
            map: 0,
        }
    }

    /// Whether it comes back with every load.
    pub fn respawns(&self) -> bool {
        is_respawning(&self.actor)
    }
}

fn got(hash: u64) -> String {
    format!("Rando_Fairy_Got_{hash}")
}

fn touched(hash: u64) -> String {
    format!("Rando_Fairy_Touched_{hash}")
}

/// Whether `actor` is a fairy fountain's.
fn is_respawning(actor: &str) -> bool {
    RESPAWNING.iter().any(|n| **n == *actor)
}

/// Whether `holder` is a fairy's.
pub fn is_holder(holder: &str) -> bool {
    KEYED.iter().chain(&RESPAWNING).any(|n| **n == *holder)
}

pub fn is_fairy(check: &ItemCheck) -> bool {
    is_holder(&check.holder)
}

/// Every fairy placed in the story's maps, in file order. Kept per dump:
/// finding them reads every map.
pub fn find(romfs: &Romfs) -> Result<Vec<Fairy>> {
    static KEPT: PerDump<Vec<Fairy>> = PerDump::new();
    KEPT.get(romfs, || read(romfs))
}

fn read(romfs: &Romfs) -> Result<Vec<Fairy>> {
    let files: Vec<_> = (banc_files(romfs)?.into_iter())
        .filter(|f| !f.starts_with(crate::pickups::REMIX))
        .collect();
    let per_file = each_banc(romfs, &files, |file, doc| {
        let mut out = Vec::new();
        let mut stones = Vec::new();
        for a in actors(&doc.root)? {
            let pos = vec3(a, "Translate").unwrap_or_default();
            match str_field(a, GYAML) {
                Some(g) if *actor::OBJ_GOSSIP_STONE_A_01 == *g => stones.push((hash_of(a), pos)),
                Some(g) if is_holder(g) => out.push(Fairy {
                    actor: g.to_owned(),
                    file: file.to_owned(),
                    hash: hash_of(a).context("a fairy without a hash")?,
                    pos,
                    presence: presence_of(a),
                    room: room_of(a),
                    stone: None,
                }),
                _ => {}
            }
        }
        for f in out
            .iter_mut()
            .filter(|f| *actor::OBJ_FAIRY_SPIRIT == *f.actor)
        {
            let over = |s: &[f32; 3]| (s[0] - f.pos[0]).hypot(s[2] - f.pos[2]) < STONE_NEAR;
            f.stone = stones.iter().find(|(_, s)| over(s)).and_then(|(h, _)| *h);
        }
        Ok(out)
    })?;
    Ok(per_file.into_iter().flatten().collect())
}

/// One check per fairy.
pub fn checks(fairies: &[Fairy]) -> Vec<ItemCheck> {
    (fairies.iter())
        .map(|f| {
            let mut check = gifts::check(
                f.file.clone(),
                area_of(&f.file),
                f.hash,
                f.actor.clone(),
                VANILLA,
            );
            check.presence = f.presence.clone();
            check.room = f.room;
            check
        })
        .collect()
}

/// The Gossip Stone each stone's spirit hovers over, by the spirit's hash.
pub fn stones(romfs: &Romfs) -> Result<HashMap<u64, u64>> {
    Ok((find(romfs)?.iter())
        .filter_map(|f| Some((f.hash, f.stone?)))
        .collect())
}

/// The fairy checks a new game deals: all of them with the setting on.
pub fn dealt(romfs: &Romfs, on: bool) -> Result<Vec<ItemCheck>> {
    match on {
        true => Ok(checks(&find(romfs)?)),
        false => Ok(Vec::new()),
    }
}

/// The Bools the fairies add, two each.
pub fn flags(fairies: &[Fairy]) -> Vec<String> {
    (fairies.iter())
        .flat_map(|f| [f.touched(), f.got()])
        .collect()
}

/// The Bool set once the fairy at check `hash`, held by `holder`, gives
/// its item.
pub fn flag_at(holder: &str, hash: u64) -> Option<String> {
    is_holder(holder).then(|| got(hash))
}

/// What each fairy shows: one dealt another item draws it, a step at a
/// time, until it gives, then stands plain, as a fish does. One keeping its
/// Fairy stands as it is.
pub fn display(
    romfs: &Romfs,
    fairies: &[Fairy],
    drops: &HashMap<u64, Drop>,
    new_game: &NewGame,
) -> Result<Display> {
    let mut display = Display::empty(shows);
    for f in fairies {
        if kept(drops, f) {
            display.spots.push(f.spot(&f.actor, true));
            continue;
        }
        let item = gifts::item_at(drops, f.hash, VANILLA);
        let spot = |drawn: &str| f.spot(drawn, false);
        display.holder(romfs, host_of(f)?, f.hash, item, &f.got(), new_game, spot)?;
    }
    Ok(display)
}

/// The BoolExp a fairy's placement stands by.
fn shows(placement: u64) -> String {
    format!("Rando_Fairy_Shows_{placement}")
}

fn host_of(f: &Fairy) -> Result<&'static Host> {
    (HOSTS.iter().copied())
        .find(|h| f.actor == h.actor.get())
        .with_context(|| format!("no look draws {}", f.actor))
}

/// Whether fairy `f` keeps its own Fairy in `drops`.
pub fn kept(drops: &HashMap<u64, Drop>, f: &Fairy) -> bool {
    gifts::item_at(drops, f.hash, VANILLA) == VANILLA.get()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::known::item;

    #[test]
    fn a_fairy_dealt_the_hookshot_draws_it_a_step_at_a_time_one_kept_stands() {
        let Some(romfs) = dev_dump() else { return };
        let fairies = find(&romfs).unwrap();
        let first = |a: &Name| fairies.iter().find(|f| f.actor == a.get()).unwrap().clone();
        let spirit = first(actor::OBJ_FAIRY_SPIRIT);
        let fountain = first(actor::OBJ_FAIRY_HIDING_HOLE_FAIRY_FOUNTAIN);
        let oasis = first(actor::OBJ_FAIRY);
        let hookshot = || Drop::from(item::HOOKSHOT.get().to_string());
        let drops = HashMap::from([(spirit.hash, hookshot()), (fountain.hash, hookshot())]);
        let new_game = NewGame {
            progressive: true,
            ..Default::default()
        };
        let some = [spirit.clone(), fountain.clone(), oasis.clone()];
        let d = display(&romfs, &some, &drops, &new_game).unwrap();
        // The Hookshot, the Longshot, then plain: each a gate and a spot
        // ticking `Touched`, named for the actor drawn.
        assert_eq!(d.exps.len(), 6);
        for f in [&spirit, &fountain] {
            let flag = murmur3(f.touched().as_bytes());
            let names: Vec<_> = (d.spots.iter())
                .filter(|s| s.flag == flag)
                .map(|s| s.name)
                .collect();
            assert_eq!(names.len(), 3, "{}", f.actor);
            assert_eq!(names[2], Spot::name_hash(f.actor.as_bytes()));
            assert!(names[..2].iter().all(|n| *n != names[2]));
        }
        // One keeping its Fairy: its own placement, ticking `Got`.
        let kept: Vec<_> = d.spots.iter().filter(|s| s.placed == oasis.hash).collect();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].flag, murmur3(oasis.got().as_bytes()));
    }

    #[test]
    fn the_story_places_199_fairies_143_of_them_keyed() {
        let Some(romfs) = dev_dump() else { return };
        let fairies = find(&romfs).unwrap();
        assert_eq!(fairies.len(), 199);
        let respawning = fairies.iter().filter(|f| f.respawns()).count();
        assert_eq!(respawning, 56);
        let checks = checks(&fairies);
        assert!(
            checks
                .iter()
                .all(|c| c.item == VANILLA.get() && is_fairy(c))
        );
    }

    /// The step 0 count: 81 spirits come out of a Gossip Stone, each right
    /// over its own.
    #[test]
    fn each_of_the_81_stone_spirits_hovers_over_its_stone() {
        let Some(romfs) = dev_dump() else { return };
        let stones = stones(&romfs).unwrap();
        assert_eq!(stones.len(), 81);
        let distinct: std::collections::HashSet<_> = stones.values().collect();
        assert_eq!(distinct.len(), 81);
    }
}
