//! Fairies as checks (`fairies`, fairies spec): each fairy placed in the
//! world holds a check, given once Link touches it. Each kind ([`Family`])
//! has its own setting, so each is dealt on its own.
//!
//! 199 placements, of three actors. The 30 loose [`crate::known::item::OBJ_FAIRY`]
//! (Desert Colossus's oasis, the Graveyard's fountain) and the 113
//! [`crate::known::item::OBJ_FAIRY_SPIRIT`] (each called up by a song at a
//! Gossip Stone, a bean sprout or a song spot) are keyed: once taken, they
//! stay gone. The 56 fairies of the fairy fountains come back with every
//! load ([`RESPAWNING`]). Each brings a Fairy to the pool, the one Link gets
//! from it in the vanilla game.
//!
//! Each fairy has its `Rando_Fairy_Got` Bool ([`flags`]), which the
//! tracker reads and its placement copies stand by. A spirit a song calls
//! up rises as a loose fairy until it gives, drawing the item it's dealt
//! ([`call`]).

#[cfg(test)]
pub(crate) mod built;
pub mod call;
pub mod give;
pub(crate) mod stay;

use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result};
use ounce_romfs::Romfs;
use zootr_hook::Spot;

use crate::checks::{self, Dropped};
use crate::fish::look::{self, HOSTS, Host};
use crate::fish::{Display, Holder};
use crate::made::Items;

pub use crate::holders::fairies::*;

/// What each fairy shows: one dealt another item draws it, a step at a
/// time, until it gives, then stands plain, as a fish does. A stone's spirit
/// draws it as a loose fairy once called, its stone a clone calling it
/// ([`call`]). One keeping its Fairy stands as it is, but a spirit's take
/// tells the hook nothing: called, it's a plain loose fairy, whose does.
pub fn display(
    romfs: &Romfs,
    fairies: &[Fairy],
    drops: &HashMap<u64, Dropped>,
    items: &Items,
) -> Result<Display> {
    let mut display = Display::empty(shows);
    let calls = call::calls(fairies);
    let gd = match calls.iter().any(|c| c.fairy.soil.is_some()) {
        true => Some(crate::gamedata::GameData::load(romfs)?),
        false => None,
    };
    for c in &calls {
        let (f, at) = (c.fairy, c.fairy.called_at());
        let item = checks::item_at(drops, f.hash, VANILLA);
        let spot = |drawn: &str| {
            let spot = f.spot(drawn, *VANILLA == *drawn);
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
        let holder = Holder {
            host: &look::FAIRY,
            plain: &f.actor,
            hash: f.hash,
            item,
        };
        let flags = (f.got(), stands);
        display.called(romfs, holder, (&flags.0, flags.1), at, items, spot)?;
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
        let item = checks::item_at(drops, f.hash, VANILLA);
        let spot = |drawn: &str| f.spot(drawn, false);
        let holder = Holder {
            host: host_of(f)?,
            plain: &f.actor,
            hash: f.hash,
            item,
        };
        display.holder(romfs, holder, &f.got(), items, spot)?;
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
/// holder's, or for a fountain's fairy, which has none, `loose`: the first
/// loose fairy of the world, which stands whatever's dealt.
pub fn keyed(display: &Display, fairies: &[Fairy], loose: Option<u64>) -> Result<Vec<(u64, u64)>> {
    let respawning: HashSet<u64> = (fairies.iter())
        .filter(|f| f.respawns())
        .map(|f| f.hash)
        .collect();
    (display.copies().iter())
        .map(|&(holder, copy)| match respawning.contains(&holder) {
            true => Ok((
                loose.context("no loose fairy to key a fountain's like")?,
                copy,
            )),
            false => Ok((holder, copy)),
        })
        .collect()
}

/// Whether fairy `f` keeps its own Fairy in `drops`.
pub fn kept(drops: &HashMap<u64, Dropped>, f: &Fairy) -> bool {
    checks::item_at(drops, f.hash, VANILLA) == VANILLA.get()
}

#[cfg(test)]
mod tests {
    use ounce_formats::murmur3;

    use super::*;
    use crate::checks::{GYAML, TRANSLATE, hash_of, vec3};
    use crate::game::dev_dump;
    use crate::known::{Name, item};
    use crate::settings::{NewGame, Setting, Words};

    #[test]
    fn a_fairy_dealt_the_hookshot_draws_it_a_step_at_a_time_one_kept_stands() {
        let Some(romfs) = dev_dump() else { return };
        let fairies = find(&romfs).unwrap();
        let first = |a: &Name| fairies.iter().find(|f| f.actor == a.get()).unwrap().clone();
        let spirit = first(item::OBJ_FAIRY_SPIRIT);
        let fountain = first(item::OBJ_FAIRY_HIDING_HOLE_FAIRY_FOUNTAIN);
        let oasis = first(item::OBJ_FAIRY);
        let hookshot = || Dropped::from(item::HOOKSHOT);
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
        let pairs = keyed(&d, &some, loose_key(&some)).unwrap();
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

    /// With the loose fairies left as the game plays them, a fountain's copy
    /// still borrows a key: the first loose fairy of the world, not of the
    /// dealt.
    #[test]
    fn a_fountain_fairy_keys_like_a_loose_fairy_left_out_of_the_shuffle() {
        let Some(romfs) = dev_dump() else { return };
        let all = find(&romfs).unwrap();
        let loose = loose_key(&all).unwrap();
        let fountain = (all.iter()).find(|f| f.respawns()).unwrap().clone();
        let dealt = [fountain.clone()];
        let drops = HashMap::from([(fountain.hash, Dropped::from(item::HOOKSHOT))]);
        let game = NewGame::default();
        let items = Items::new(&game, &[]);
        let d = display(&romfs, &dealt, &drops, &items).unwrap();
        let pairs = keyed(&d, &dealt, Some(loose)).unwrap();
        assert!(!dealt.iter().any(|f| f.hash == loose), "it isn't dealt");
        assert!(!pairs.is_empty(), "the copies have keys");
        assert!(pairs.iter().all(|&(of, _)| of == loose), "{pairs:?}");
    }

    #[test]
    fn a_stone_spirit_dealt_the_hookshot_rises_as_a_loose_fairy_once_called() {
        use crate::checks::copy_hash;
        use crate::checks::{self, load_banc};
        let Some(romfs) = dev_dump() else { return };
        let fairies = find(&romfs).unwrap();
        let spirit = fairies
            .iter()
            .find(|f| f.caller.is_some_and(|c| c.actor == STONE))
            .unwrap();
        let drops = HashMap::from([(spirit.hash, Dropped::from(item::HOOKSHOT))]);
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
            let fairy = format!("{}_Rando", item::OBJ_FAIRY.get());
            assert!(gyaml(h).starts_with(&fairy), "{}", gyaml(h));
            assert_eq!(vec3(placed(h), TRANSLATE), Some(spirit.called_at()));
            let program = exp(h);
            assert!(program.contains(&crate::gamedata::Op::Bool(called)));
            assert!(program.contains(&crate::gamedata::Op::Bool(got)));
        }
        assert_ne!(
            gyaml(copy_hash(spirit.hash, 1)),
            gyaml(copy_hash(spirit.hash, 2))
        );
        // Each copy keyed like the spirit, its take setting `Touched` on the
        // spirit's own map.
        let touched = murmur3(spirit.touched());
        let map = Spot::map_hash(crate::placed::map_of(&spirit.file).as_bytes());
        for k in [1, 2] {
            let h = copy_hash(spirit.hash, k);
            assert!(d.copies().contains(&(spirit.hash, h)));
            let spot = d.spots.iter().find(|s| s.placed == h).unwrap();
            assert_eq!((spot.known, spot.open, spot.map), (touched, false, map));
        }
        // Its stone, a clone running the call.
        let calls = call::calls(&fairies);
        let c = calls.iter().find(|c| c.fairy.hash == spirit.hash).unwrap();
        assert_eq!(gyaml(spirit.caller.unwrap().hash), c.caller().unwrap());
    }

    /// Its own take is no take the hook sees, so it's never the one to tick
    /// the check.
    #[test]
    fn a_stone_spirit_keeping_its_fairy_rises_as_a_plain_loose_fairy() {
        use crate::checks::copy_hash;
        let Some(romfs) = dev_dump() else { return };
        let fairies = find(&romfs).unwrap();
        let spirit = (fairies.iter())
            .find(|f| f.caller.is_some_and(|c| c.actor == STONE))
            .unwrap();
        let new_game = NewGame::default();
        let items = Items::new(&new_game, &[]);
        let one = std::slice::from_ref(spirit);
        let d = display(&romfs, one, &HashMap::new(), &items).unwrap();
        let rises = copy_hash(spirit.hash, 1);
        assert_eq!(d.copies(), [(spirit.hash, rises)]);
        assert!(d.looks().is_empty(), "it draws nothing");
        let spot = d.spots.iter().find(|s| s.placed == rises).unwrap();
        assert_eq!(spot.name, Spot::name_hash(VANILLA.get().as_bytes()));
        assert_eq!(spot.flag, murmur3(spirit.got()));
        assert_eq!(spot.known, 0, "its heal is the give");
        let (_, stands) = d.exps.iter().find(|(n, _)| *n == shows(rises)).unwrap();
        for bool in [spirit.called(), spirit.got()] {
            assert!(stands.contains(&crate::gamedata::Op::Bool(murmur3(bool))));
        }
    }
}
