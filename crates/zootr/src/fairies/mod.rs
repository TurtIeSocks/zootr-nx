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
//! tracker reads and its placement copies stand by. A spirit a song calls
//! up, dealt another item, rises as a loose fairy drawing it ([`call`]).

pub mod call;
pub(crate) mod give;

use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result};
use ounce_formats::murmur3;
use ounce_formats::vec3::flat;
use ounce_romfs::Romfs;
use zootr_hook::Spot;

use crate::checks::{
    Drop, GYAML, ItemCheck, actors, area_of, banc_files, each_banc, hash_of, room_of, str_field,
    vec3,
};
use crate::fish::Display;
use crate::fish::look::{self, HOSTS, Host};
use crate::gifts;
use crate::known::{Name, actor, field};
use crate::made::Items;
use crate::per_dump::PerDump;
use crate::shows::NAME;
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
/// How far a called fairy stands from its spirit toward where Link plays,
/// out of the stone.
const TOWARD_LINK: f32 = 0.6;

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
    /// What a song calls a spirit up at: the Gossip Stone it hovers over,
    /// 1.2 m up, or the song spot it stands on. It's reached there.
    pub caller: Option<Caller>,
    /// The soft soil a bean spirit hovers over: Song of Storms at its
    /// sprout calls it up.
    pub soil: Option<u64>,
    /// Where Link stands to play at a stone's spirit's stone.
    pub player: Option<[f32; 3]>,
}

/// A placement a song calls a spirit up at, and its actor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Caller {
    pub hash: u64,
    pub actor: &'static Name,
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
    ///
    /// A copy's take sets its own key (a copy keyed like its holder,
    /// [`Display::copies`]), and the known poll sets `Touched` by it: the
    /// take runs no event, and with the first pickup texts off no window.
    pub fn spot(&self, drawn: &str, kept: bool) -> Spot {
        let flag = murmur3(
            match kept {
                true => self.got(),
                false => self.touched(),
            }
            .as_bytes(),
        );
        Spot {
            flag,
            name: Spot::name_hash(drawn.as_bytes()),
            at: self.pos.map(|v| v.round() as i16),
            placed: self.hash,
            twin: 0,
            held: 0,
            far: 0,
            follows: false,
            known: if kept { 0 } else { flag },
            map: 0,
        }
    }

    /// The Bool its song sets until it gives ([`call`]).
    pub fn called(&self) -> String {
        format!("Rando_Fairy_Called_{}", self.hash)
    }

    /// Where a spirit stands once called: out of its stone, toward where
    /// Link plays, at its height, or where it is.
    pub fn called_at(&self) -> [f32; 3] {
        let Some(to) = self.player else {
            return self.pos;
        };
        let toward = |i: usize| self.pos[i] + (to[i] - self.pos[i]) * TOWARD_LINK;
        [toward(0), self.pos[1], toward(2)]
    }

    /// Whether it comes back with every load.
    pub fn respawns(&self) -> bool {
        is_respawning(&self.actor)
    }

    /// Whether a song calls it up.
    pub fn is_called(&self) -> bool {
        self.caller.is_some() || self.soil.is_some()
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
        let (mut callers, mut soils, mut players) = (Vec::new(), Vec::new(), Vec::new());
        for a in actors(&doc.root)? {
            let pos = vec3(a, "Translate").unwrap_or_default();
            let caller = |actor: Option<_>| {
                Some((
                    Caller {
                        hash: hash_of(a)?,
                        actor: actor?,
                    },
                    pos,
                ))
            };
            match str_field(a, GYAML) {
                Some(g) if call::caller(g).is_some() => callers.extend(caller(call::caller(g))),
                Some(g) if call::is_soil(g) => soils.extend(hash_of(a).map(|h| (h, pos))),
                Some(g)
                    if *field::DESTINATION_ANCHOR == *g
                        && str_field(a, NAME).is_some_and(|n| *field::PLAYER_POS == *n) =>
                {
                    players.extend(presence_of(a).map(|p| (p.flag, pos)));
                }
                Some(g) if is_holder(g) => out.push(Fairy {
                    actor: g.to_owned(),
                    file: file.to_owned(),
                    hash: hash_of(a).context("a fairy without a hash")?,
                    pos,
                    presence: presence_of(a),
                    room: room_of(a),
                    caller: None,
                    soil: None,
                    player: None,
                }),
                _ => {}
            }
        }
        for f in out
            .iter_mut()
            .filter(|f| *actor::OBJ_FAIRY_SPIRIT == *f.actor)
        {
            let over = |s: &[f32; 3]| flat(*s, f.pos) < STONE_NEAR;
            f.caller = callers.iter().find(|(_, s)| over(s)).map(|(c, _)| *c);
            f.soil = soils.iter().find(|(_, s)| over(s)).map(|(h, _)| *h);
            // The stone's anchors share its gate with the spirit.
            let gate = f.presence.as_ref().map(|p| &p.flag);
            let stone = f.caller.is_some_and(|c| c.actor == call::STONE);
            f.player = (players.iter())
                .find(|(flag, _)| stone && Some(flag) == gate)
                .map(|(_, at)| *at);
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
        .filter_map(|f| Some((f.hash, f.caller?)))
        .filter(|(_, c)| c.actor == call::STONE)
        .map(|(h, c)| (h, c.hash))
        .collect())
}

/// The fairy checks a new game deals: all of them with the setting on.
pub fn dealt(romfs: &Romfs, on: bool) -> Result<Vec<ItemCheck>> {
    match on {
        true => Ok(checks(&find(romfs)?)),
        false => Ok(Vec::new()),
    }
}

/// The Bools the fairies add: two each, and a called spirit's `Called`.
pub fn flags(fairies: &[Fairy]) -> Vec<String> {
    (fairies.iter())
        .flat_map(|f| {
            let called = f.is_called().then(|| f.called());
            [f.touched(), f.got()].into_iter().chain(called)
        })
        .collect()
}

/// The Bool set once the fairy at check `hash`, held by `holder`, gives
/// its item.
pub fn flag_at(holder: &str, hash: u64) -> Option<String> {
    is_holder(holder).then(|| got(hash))
}

/// What each fairy shows: one dealt another item draws it, a step at a
/// time, until it gives, then stands plain, as a fish does. A stone's spirit
/// draws it as a loose fairy once called, its stone a clone calling it
/// ([`call`]). One keeping its Fairy stands as it is.
pub fn display(
    romfs: &Romfs,
    fairies: &[Fairy],
    drops: &HashMap<u64, Drop>,
    items: &Items,
) -> Result<Display> {
    let mut display = Display::empty(shows);
    let calls = call::calls(fairies, drops);
    let gd = match calls.iter().any(|c| c.fairy.soil.is_some()) {
        true => Some(crate::gamedata::GameData::load(romfs)?),
        false => None,
    };
    for c in &calls {
        let (f, at) = (c.fairy, c.fairy.called_at());
        let item = gifts::item_at(drops, f.hash, VANILLA);
        let spot = |drawn: &str| {
            let spot = f.spot(drawn, false);
            match drawn == f.actor {
                true => spot,
                false => Spot {
                    at: at.map(|v| v.round() as i16),
                    ..spot
                },
            }
        };
        let stands = match &gd {
            Some(gd) => c.stands(gd, items.plant_beans)?,
            None => crate::shows::by_name(&f.called(), crate::gamedata::Op::Bool),
        };
        let host = (&look::FAIRY, f.actor.as_str());
        let flags = (f.got(), stands);
        display.called(
            romfs,
            host,
            f.hash,
            item,
            (&flags.0, flags.1),
            at,
            items,
            spot,
        )?;
        if let (Some(caller), Some(clone)) = (f.caller, c.caller()) {
            display.draw(caller.hash, clone);
        }
    }
    let called: HashSet<u64> = calls.iter().map(|c| c.fairy.hash).collect();
    for f in fairies.iter().filter(|f| !called.contains(&f.hash)) {
        if kept(drops, f) {
            display.spots.push(f.spot(&f.actor, true));
            continue;
        }
        let item = gifts::item_at(drops, f.hash, VANILLA);
        let spot = |drawn: &str| f.spot(drawn, false);
        let host = (host_of(f)?, f.actor.as_str());
        display.holder(romfs, host, f.hash, item, &f.got(), items, spot)?;
    }
    Ok(display)
}

/// The BoolExp a fairy's placement stands by.
fn shows(placement: u64) -> String {
    format!("Rando_Fairy_Shows_{placement}")
}

/// The host drawing fairy `f`'s item: its own actor's, but a fountain's
/// fairy draws as a loose fairy, whose take sets a key.
fn host_of(f: &Fairy) -> Result<&'static Host> {
    if f.respawns() {
        return Ok(&look::FAIRY);
    }
    (HOSTS.iter().copied())
        .find(|h| f.actor == h.actor.get())
        .with_context(|| format!("no look draws {}", f.actor))
}

/// Each copy in `display`, by the placement whose key it copies: its
/// holder's, or for a fountain's fairy, which has none, the first loose
/// fairy's.
pub fn keyed(display: &Display, fairies: &[Fairy]) -> Result<Vec<(u64, u64)>> {
    let respawning: HashSet<u64> = (fairies.iter())
        .filter(|f| f.respawns())
        .map(|f| f.hash)
        .collect();
    let mut loose = (fairies.iter()).filter(|f| *actor::OBJ_FAIRY == *f.actor);
    let like = loose.next().map(|f| f.hash);
    (display.copies().iter())
        .map(|&(holder, copy)| match respawning.contains(&holder) {
            true => Ok((
                like.context("no loose fairy to key a fountain's like")?,
                copy,
            )),
            false => Ok((holder, copy)),
        })
        .collect()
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
    use crate::settings::{NewGame, Setting, Words};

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
            on: Words::of([Setting::ProgressiveItems]),
            ..Default::default()
        };
        let some = [spirit.clone(), fountain.clone(), oasis.clone()];
        let d = display(&romfs, &some, &drops, &Items::new(&new_game, &[])).unwrap();
        // The Hookshot, the Longshot, then plain: each a gate and a spot
        // ticking `Touched`, named for the actor drawn. Every spirit is
        // called ([`call`]), drawn as its own test shows.
        assert_eq!(d.exps.len(), 6);
        let flag = murmur3(fountain.touched());
        let names: Vec<_> = (d.spots.iter())
            .filter(|s| s.flag == flag)
            .map(|s| s.name)
            .collect();
        assert_eq!(names.len(), 3, "{}", fountain.actor);
        assert_eq!(names[2], Spot::name_hash(fountain.actor.as_bytes()));
        assert!(names[..2].iter().all(|n| *n != names[2]));
        // A fountain's fairy draws as a loose fairy, keyed like one: its own
        // placement has no key.
        assert!(std::ptr::eq(host_of(&fountain).unwrap(), &look::FAIRY));
        let pairs = keyed(&d, &some).unwrap();
        for k in [1, 2] {
            let h = crate::checks::copy_hash(fountain.hash, k);
            assert!(pairs.contains(&(oasis.hash, h)));
            let h = crate::checks::copy_hash(spirit.hash, k);
            assert!(pairs.contains(&(spirit.hash, h)));
        }
        // One keeping its Fairy: its own placement, ticking `Got`.
        let kept: Vec<_> = d.spots.iter().filter(|s| s.placed == oasis.hash).collect();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].flag, murmur3(oasis.got()));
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

    #[test]
    fn a_stone_spirit_dealt_the_hookshot_rises_as_a_loose_fairy_once_called() {
        use crate::checks::copy_hash;
        use crate::checks::{self, load_banc};
        let Some(romfs) = dev_dump() else { return };
        let fairies = find(&romfs).unwrap();
        let spirit = fairies
            .iter()
            .find(|f| f.caller.is_some_and(|c| c.actor == call::STONE))
            .unwrap();
        let drops = HashMap::from([(spirit.hash, Drop::from(item::HOOKSHOT.get().to_string()))]);
        let new_game = NewGame {
            on: Words::of([Setting::ProgressiveItems]),
            ..Default::default()
        };
        let d = display(&romfs, &fairies, &drops, &Items::new(&new_game, &[])).unwrap();
        let exp = |h: u64| &d.exps.iter().find(|(n, _)| *n == shows(h)).unwrap().1;
        let got = murmur3(spirit.got());
        let called = murmur3(spirit.called());
        // The spirit itself once it has given, as the plain song calls it.
        assert_eq!(exp(spirit.hash), &[crate::gamedata::Op::Bool(got)]);
        let mut doc = load_banc(&romfs, &spirit.file).unwrap();
        assert!(d.place_in(&mut doc.root).unwrap());
        let actors = checks::actors(&doc.root).unwrap();
        let placed = |h: u64| actors.iter().find(|a| hash_of(a) == Some(h)).unwrap();
        let gyaml = |h: u64| checks::str_field(placed(h), GYAML).unwrap().to_owned();
        assert_eq!(gyaml(spirit.hash), spirit.actor);
        // Before: the Hookshot, then the Longshot, each a loose fairy out of
        // the stone, standing once called.
        for k in [1, 2] {
            let h = copy_hash(spirit.hash, k);
            let fairy = format!("{}_Rando", actor::OBJ_FAIRY.get());
            assert!(gyaml(h).starts_with(&fairy), "{}", gyaml(h));
            assert_eq!(vec3(placed(h), "Translate"), Some(spirit.called_at()));
            let program = exp(h);
            assert!(program.contains(&crate::gamedata::Op::Bool(called)));
            assert!(program.contains(&crate::gamedata::Op::Bool(got)));
        }
        assert_ne!(
            gyaml(copy_hash(spirit.hash, 1)),
            gyaml(copy_hash(spirit.hash, 2))
        );
        // Each copy keyed like the spirit, its take setting `Touched`.
        let touched = murmur3(spirit.touched());
        for k in [1, 2] {
            let h = copy_hash(spirit.hash, k);
            assert!(d.copies().contains(&(spirit.hash, h)));
            let spot = d.spots.iter().find(|s| s.placed == h).unwrap();
            assert_eq!((spot.known, spot.map), (touched, 0));
        }
        // Its stone, a clone running the call.
        let c = &call::calls(&fairies, &drops)[0];
        assert_eq!(gyaml(spirit.caller.unwrap().hash), c.caller().unwrap());
    }

    /// Every stone spirit's stone has where Link stands to play, and a
    /// called fairy stands clear of the stone.
    #[test]
    fn each_stone_spirit_is_called_out_of_its_stone() {
        let Some(romfs) = dev_dump() else { return };
        let fairies = find(&romfs).unwrap();
        for f in fairies
            .iter()
            .filter(|f| f.caller.is_some_and(|c| c.actor == call::STONE))
        {
            assert!(f.player.is_some(), "{} {}", f.file, f.hash);
            let out = flat(f.pos, f.called_at());
            assert!((0.8..2.5).contains(&out), "{} {}: {out}", f.file, f.hash);
        }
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
