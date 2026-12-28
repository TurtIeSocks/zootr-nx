//! Pots, boxes, rocks, grass and hives that drop their shuffled item until Link
//! picks it up, and their vanilla drop on every break after that. Each
//! gets a vanilla twin under a new hash, placed with it. A seed Bool, set
//! by the hook at the pickup, swaps one for the other through their
//! Presence, from the next map load on: the hook also sets the twin's
//! [`held`] Bool, which the game clears on each load. Until then nothing
//! stands where Link broke the holder. A tree isn't broken by its drop, so
//! its twin stands from the take on.
//!
//! The twin has a key of its own, like its holder's, and the hook breaks it
//! at the take. So it comes back when a broken breakable does: once its
//! area's timer runs out, or on the next map load with Breakables Respawn
//! on. A holder with no key (`AlwaysRespawn`: a regrowing shrub, a
//! respawning pot) has nothing to copy, and its twin stands from the next
//! load, as the vanilla holder does.
//!
//! A holder the game already takes away once it's crushed (two Ice Cavern
//! pots) gets no twin, since the vanilla one is gone after the pickup too.
//! It stands until its drop is picked up instead, so a drop left behind
//! comes back.
//!
//! A twin's gate is read eagerly ([`checks::gate_eager`]): a logic module's
//! group names it beside its holder ([`crate::pickups::nodes`]), and a lazy
//! gate read false at load hung the map's load with Link nearby (issue
//! #458: Goron City's Deku Stick pot, the Gerudo Fortress's fourth cell pot,
//! Bottom of the Well's camera wall pot, Forest Temple's Pot 1 and Kokiri
//! Forest's rock circle).
//!
//! A leafy plant's twin is the exception ([`crate::marks::lazy_only`]),
//! gated lazily, and no group names one.
//!
//! A Gold Skulltula gets no twin either, as a vanilla one never comes
//! back. Its key is set only by a token or a heart piece taken from it,
//! so one dropping anything else would stand again after a reset. It stands
//! until its drop is picked up instead. One that shows once beans are
//! planted keeps that gate, read with the flag through a BoolExp. One
//! dealt its own token is left vanilla: the token sets its key, which the
//! tracker reads.
//!
//! Ruto's letter, a pickup its logic module deletes once Link has the
//! letter, is deleted by the flag instead: Link getting the letter
//! elsewhere would take away what lies there, and getting what lies
//! there wouldn't.
//!
//! A dropped pickup doesn't know its holder, so the hook's table lists each
//! holder's [`Spot`](zootr_hook::Spot): its flag, what it drops and where it stands. A take
//! sets the nearest unpicked one dropping that name.

use std::collections::{BTreeMap, HashMap, HashSet};

use anyhow::{Context, Result, ensure};
use oot_api::Check;
use ounce_formats::ainb::Node;
use ounce_formats::{Byml, murmur3};

use crate::checks::{self, Dropped, ItemCheck, hash_of};
use crate::flows::Rewrites;
use crate::gamedata::Op;
use crate::graphs::{logic, with_value};
use crate::holders::links::Links;
use crate::known::{ItemName, field, flag, module};
use crate::pickups::seats;
use crate::pickups::steps::asks;
use crate::pickups::{
    BOSS_HEARTS, BUSHES, BUTTERFLIES, CRATES, FIRE_ARROWS, FLYING_POTS, FORTRESS_KEYS,
    FREESTANDING, GRASS, HIVES, Kind, LOOSE, LOOSE_KEYS, POTS, ROCKS, RUTOS_LETTER, SILVER,
    SKULLTULAS, TREES,
};
use crate::world::Presence;

mod spots;

use spots::FLYING_REACH;
pub use spots::{alone, chain, entries, spots, walkups};

/// Pickups lying in place, which stand until picked only when dealt what
/// might show a step at a time. Their key tracks the rest.
const LYING: [&Kind; 7] = [
    &FREESTANDING,
    &SILVER,
    &LOOSE,
    &BOSS_HEARTS,
    &FIRE_ARROWS,
    &LOOSE_KEYS,
    &FORTRESS_KEYS,
];

/// Whether a holder that `lies` in place, dealt `item`, stands until
/// picked.
fn taken(lies: bool, item: &ItemName) -> bool {
    lies && asks(item)
}

/// The kinds whose holders stand until picked.
const KINDS: [&Kind; 11] = [
    &POTS,
    &FLYING_POTS,
    &CRATES,
    &ROCKS,
    &GRASS,
    &BUSHES,
    &TREES,
    &HIVES,
    &BUTTERFLIES,
    &RUTOS_LETTER,
    &SKULLTULAS,
];

/// The breakable kinds whose break marks the check known ([`known_flag`]).
/// With [`LYING`], every known-able check. Ruto's letter and the Gold
/// Skulltulas are out: the letter is picked up, not broken, and a
/// Skulltula's key is set by the token taken from it, not by the kill, so
/// the hook's break poll can't catch the kill. Boulders and heavy rocks
/// are out too: their item lies in a seat, not in the rock.
const KNOWN_BREAK: [&Kind; 7] = [
    &POTS,
    &FLYING_POTS,
    &CRATES,
    &ROCKS,
    &GRASS,
    &BUSHES,
    &HIVES,
];

/// A holder of a shuffled item, standing until it's picked.
pub struct Holder {
    pub hash: u64,
    /// The check it counts as, whose [`flag`] its drop sets ([`Links::main`]).
    pub check: u64,
    /// Whether the other age has a copy of it that's the same check
    /// ([`Links::merges`]).
    pub shared: bool,
    pub after: After,
    /// How far its drop may lie from it, in metres ([`Spot::far`](zootr_hook::Spot::far)).
    pub far: u16,
    /// Whether it sets its key as it drops. A butterfly turns without.
    pub keyed: bool,
    /// Whether it still stands once it has dropped, as a tree does: its twin
    /// takes its place at the take, not at the next load.
    pub stays: bool,
}

impl Holder {
    /// The Bool that holds its twin back ([`held`]), if one does. Copies
    /// the two ages share go by one: either's drop may be what the hook
    /// finds taken.
    fn held(&self) -> Option<String> {
        self.twin().filter(|_| !self.stays)?;
        Some(held(if self.shared { self.check } else { self.hash }))
    }

    /// Its twin's hash, if it has one.
    fn twin(&self) -> Option<u64> {
        match self.after {
            After::Twin(twin) => Some(twin),
            _ => None,
        }
    }
}

/// What stands in a holder's place once it's picked.
#[derive(Debug, PartialEq)]
pub enum After {
    /// Its vanilla twin, placed under this hash.
    Twin(u64),
    /// Nothing, as the game takes it away once crushed.
    Gone,
    /// Nothing, as it's a Gold Skulltula. It keeps its own gate, if any.
    Killed(Option<Presence>),
    /// Nothing, as its logic module deletes it (Ruto's letter, and the
    /// Blue Rupee tree, which its module swaps for a plain one).
    Deleted,
    /// Nothing, as it's a pickup lying in place, dealt what might show a
    /// step at a time (`pickups::steps`), or one both ages share, whose
    /// key tells only its own take. It keeps its own gate, if any.
    Taken(Option<Presence>),
    /// Nothing, as it's a boulder, whose item lies in its seat
    /// (`pickups::seats`). The boulder stays vanilla; the seat stands until
    /// picked.
    Seated,
}

/// The seed Bool set once the drop of a holder of the check `hash` is
/// picked up.
pub fn flag(hash: u64) -> String {
    format!("Rando_Picked_{hash}")
}

/// The seed Bool set once Link reveals the check `hash` out in
/// the world: a breakable's break or a pickup lying in the open's reach,
/// before he collects it. Unlike [`flag`], nothing clears it but a new
/// seed: it's an ordinary Bool, so the area reset leaves it, and it follows
/// `Rando_Picked`'s path to the save.
pub fn known_flag(hash: u64) -> String {
    format!("Rando_Known_{hash}")
}

/// Whether the holder named `holder` is a check Link reveals in the world:
/// a [`KNOWN_BREAK`]'s break or a [`LYING`]'s reach marks it known. The
/// tracker reads a check's [`known_flag`] by it, as [`flag_at`] reads its
/// picked flag.
pub fn known_at(holder: &str) -> bool {
    KNOWN_BREAK.iter().any(|k| k.places(holder)) || LYING.iter().any(|k| k.places(holder))
}

/// The [`known_flag`] of every known-able check among `pieces`, once each:
/// each [`KNOWN_BREAK`] and each [`LYING`]. A piece that only appears later
/// (a boss's heart) is among them, and Link coming near its spot marks it
/// known before it's there.
pub fn known_flags(pieces: &[ItemCheck], links: &Links) -> Vec<String> {
    pieces
        .iter()
        .filter(|c| KNOWN_BREAK.iter().any(|k| k.holds(c)) || LYING.iter().any(|k| k.holds(c)))
        .map(|c| known_flag(links.main(c.hash)))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// The unsaved Bool that keeps the twin of the holder placed as
/// `hash` away from its take until the next map load, which clears it.
pub fn held(hash: u64) -> String {
    format!("Rando_Held_{hash}")
}

/// The BoolExp the twin of the holder placed as `hash` stands by:
/// its [`got`], and not [`held`] unless the holder [stays](Holder::stays).
pub fn grown(hash: u64) -> String {
    format!("Rando_Grown_{hash}")
}

/// The BoolExp every gate of the holders of the check `hash` reads: its
/// [`flag`], which the hook sets, or any of its stand-ins' taken Bools,
/// which the pickup event graph sets without the hook
/// (`pickups::taken`).
pub fn got(hash: u64) -> String {
    format!("Rando_Got_{hash}")
}

/// The BoolExp a gated Gold Skulltula, or a gated pickup both ages share,
/// shows by: its own gate, and its drop not picked up yet.
pub fn shown(hash: u64) -> String {
    format!("Rando_Shown_{hash}")
}

/// A Gold Skulltula dealt its own token stays vanilla: the token sets its
/// key, which the tracker reads.
fn keeps_token(skulltula: bool, vanilla: &ItemName, item: &ItemName) -> bool {
    skulltula && item == vanilla
}

/// The flag a spot ticks by, when its holder stands until picked or is
/// a shop slot (`shops::sold`).
pub fn flag_at(spot: &crate::spots::Spot) -> Option<String> {
    let holder = spot.holder.as_str();
    let item = ItemName::of(&spot.item);
    let kept = keeps_token(
        SKULLTULAS.places(holder),
        &ItemName::of(&spot.vanilla),
        &item,
    );
    let lies = LYING.iter().any(|k| k.places(holder));
    let stands = KINDS.iter().any(|k| k.places(holder)) || seats::places(holder);
    let picked = stands && !kept || taken(lies, &item) || lies && spot.shared;
    (picked || crate::shops::is_holder(holder)).then(|| flag(spot.hash))
}

/// Each holder among `pieces`, dealt `drops`, that stands until picked,
/// once each.
pub fn holders(pieces: &[ItemCheck], drops: &HashMap<u64, Dropped>, links: &Links) -> Vec<Holder> {
    let lying = |c: &ItemCheck| {
        let lies = LYING.iter().any(|k| k.holds(c));
        taken(lies, crate::checks::item_at(drops, c.hash, &c.item)) || lies && links.merges(c.hash)
    };
    let after = |c: &ItemCheck| match () {
        _ if seats::holds(c) => After::Seated,
        _ if RUTOS_LETTER.holds(c) || c.hash == crate::pickups::RUPEE_TREE => After::Deleted,
        _ if SKULLTULAS.holds(c) => After::Killed(c.presence.clone()),
        _ if lying(c) => After::Taken(c.presence.clone()),
        _ if c.presence.is_some() => After::Gone,
        _ => After::Twin(crate::known::hash(&flag(c.hash))),
    };
    let found: BTreeMap<u64, Holder> = pieces
        .iter()
        .filter(|c| KINDS.iter().any(|k| k.holds(c)) || seats::holds(c) || lying(c))
        .filter(|c| {
            let item = crate::checks::item_at(drops, c.hash, &c.item);
            !keeps_token(SKULLTULAS.holds(c), &c.item, item)
        })
        .map(|c| {
            let far = if FLYING_POTS.holds(c) {
                FLYING_REACH
            } else {
                0
            };
            let holder = Holder {
                hash: c.hash,
                check: links.main(c.hash),
                shared: links.merges(c.hash),
                after: after(c),
                far,
                keyed: !BUTTERFLIES.holds(c),
                stays: TREES.holds(c),
            };
            (c.hash, holder)
        })
        .collect();
    found.into_values().collect()
}

/// Each [`held`] Bool, once each.
pub fn held_flags(holders: &[Holder]) -> Vec<String> {
    let mut seen = HashSet::new();
    (holders.iter())
        .filter_map(Holder::held)
        .filter(|name| seen.insert(name.clone()))
        .collect()
}

pub fn flags(holders: &[Holder]) -> Vec<String> {
    holders
        .iter()
        .map(|h| flag(h.check))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// Each of `holders`' [`got`], from its flag and its `stand_ins`, by
/// check, then the BoolExp each gated Gold Skulltula and shared pickup
/// [`shown`] by one, then each twinned holder's [`grown`].
pub fn exps(holders: &[Holder], stand_ins: &[(u64, String)]) -> Vec<(String, Vec<Op>)> {
    let bool_of = |name: &str| Op::Bool(murmur3(name));
    let got_of = |hash: u64| {
        let taken = stand_ins
            .iter()
            .filter(|(of, _)| *of == hash)
            .map(|(_, actor)| vec![bool_of(&crate::pickups::taken::flag(actor))]);
        let program = std::iter::once(vec![bool_of(&flag(hash))]).chain(taken);
        (
            got(hash),
            program.reduce(crate::shows::or).unwrap_or_default(),
        )
    };
    let mut seen = HashSet::new();
    let mut out: Vec<_> = holders
        .iter()
        .map(|h| h.check)
        .filter(|&hash| seen.insert(hash))
        .map(got_of)
        .collect();
    let gated = holders.iter().filter_map(|h| match &h.after {
        After::Killed(Some(gate)) => Some((h, gate)),
        After::Taken(Some(gate)) if h.shared => Some((h, gate)),
        _ => None,
    });
    let exps = gated.map(|(h, gate)| {
        let mut program = vec![bool_of(&gate.flag)];
        program.extend(gate.negated.then_some(Op::Not));
        program.extend([Op::Exp(murmur3(got(h.check))), Op::Not, Op::And]);
        (shown(h.hash), program)
    });
    out.extend(exps);
    let grown_of = |h: &Holder| {
        let mut program = vec![Op::Exp(murmur3(got(h.check)))];
        if let Some(held) = h.held() {
            program.extend([bool_of(&held), Op::Not, Op::And]);
        }
        (grown(h.hash), program)
    };
    out.extend(holders.iter().filter(|h| h.twin().is_some()).map(grown_of));
    out
}

/// Each holder's hash, then its twin's.
pub fn pairs(holders: &[Holder]) -> Vec<(u64, u64)> {
    (holders.iter())
        .filter_map(|h| Some((h.hash, h.twin()?)))
        .collect()
}

/// Ruto's letter's logic module deletes what lies there once its flag is
/// set, not once Link has the letter. Nothing when it isn't among
/// `holders`.
pub fn delete_letter(rewrites: &mut Rewrites, holders: &[Holder]) -> Result<()> {
    let letter = Check::LHUnderwaterItem.hash();
    if !holders.iter().any(|h| h.hash == letter) {
        return Ok(());
    }
    let rel = logic(module::HYRULE_FIELD_LAKE_HYLIA_CHILD_PREFAB_9E98);
    let key = field::GAME_DATA_NAME_BOOL;
    let got = flag::GET_STONE_OF_WATER_GET_RUTO_LETTER.get();
    let asks =
        |n: &Node| n.name == field::HOLD_GAME_DATA_GET_BOOL_SIMPLE.get() && n.str(key) == Some(got);
    let (new, reads) = with_value(&rewrites.romfs().read(&rel)?, key, &flag(letter), asks)?;
    ensure!(reads > 0, "{rel} never reads {got}");
    rewrites.insert(rel, new);
    Ok(())
}

/// Place a twin beside each of `holders` in `root`, a Banc file's doc:
/// a copy as it is now, under the twin's hash, standing once the flag is
/// set (or once it's [`grown`], when [`held`]), read eagerly (a leafy
/// plant's lazily), while the holder stands until then, as its marked copy when it's a breakable that's marked
/// (`marks`). Run before the holder's drop
/// changes, so the twin keeps the vanilla one. A Gold Skulltula's web goes
/// with it (`pickups::webs`). Returns how many placements it changed.
pub fn place(root: &mut Byml, holders: &[Holder]) -> Result<usize> {
    let killed = (holders.iter()).filter(|h| matches!(h.after, After::Killed(_)));
    let killed = killed.map(|h| h.hash).collect();
    let by_hash: HashMap<u64, &Holder> = holders.iter().map(|h| (h.hash, h)).collect();
    let (mut twins, mut gated) = (Vec::new(), crate::pickups::webs::clear(root, &killed)?);
    for actor in checks::actors_mut(root)? {
        let Some(hash) = hash_of(actor) else {
            continue;
        };
        let Some(h) = by_hash.get(&hash) else {
            continue;
        };
        let flag = got(h.check);
        let twin_hash = match &h.after {
            After::Twin(twin) => *twin,
            // Its module takes it away (the Blue Rupee tree is marked till
            // then), or its steps' gates take its turns (`pickups::steps`).
            After::Deleted => {
                crate::marks::mark(actor)?;
                continue;
            }
            // Its own key tells only its own take, so it goes by the check's.
            // Its steps' gates replace this one. Eager, as theirs are: a
            // lazy one took a stand-in away in the middle of its get.
            After::Taken(own) if h.shared => {
                match own {
                    None => checks::gate_eager(actor, &flag, true)?,
                    Some(_) => checks::gate_eager(actor, &shown(hash), false)?,
                }
                gated += 1;
                continue;
            }
            After::Taken(_) | After::Seated => continue,
            After::Gone => {
                let gone = actor.as_mut_map()?.remove("Presence");
                let gone = gone.as_ref().and_then(|p| p.as_map().ok());
                let negated = gone.and_then(|p| p.get(field::IS_NEGATION.get()));
                ensure!(
                    negated == Some(&Byml::Bool(true)),
                    "holder {hash} stands only once something happens, so it can't take turns"
                );
                checks::gate(actor, &flag, true)?;
                crate::marks::mark(actor)?;
                gated += 1;
                continue;
            }
            After::Killed(None) => {
                checks::gate(actor, &flag, true).with_context(|| format!("Skulltula {hash}"))?;
                gated += 1;
                continue;
            }
            After::Killed(Some(_)) => {
                let presence = actor.as_mut_map()?.get_mut("Presence");
                let presence = presence.with_context(|| format!("Skulltula {hash} isn't gated"))?;
                let presence = presence.as_mut_map()?;
                presence.insert(
                    field::FLAG_NAME.get().into(),
                    Byml::String(shown(hash).into()),
                );
                presence.insert(field::IS_NEGATION.get().into(), Byml::Bool(false));
                gated += 1;
                continue;
            }
        };
        let mut twin = actor.clone();
        checks::gate(actor, &flag, true).with_context(|| format!("holder {hash}"))?;
        crate::marks::mark(actor)?;
        crate::checks::rehash(&mut twin, twin_hash)?;
        let read =
            match checks::str_field(&twin, checks::GYAML).is_some_and(crate::marks::lazy_only) {
                true => checks::gate,
                false => checks::gate_eager,
            };
        read(&mut twin, &grown(hash), false)?;
        twins.push(twin);
    }
    let changed = twins.len() + gated;
    if twins.is_empty() {
        return Ok(changed);
    }
    let list = checks::actor_list(root)?.context("no actors")?;
    for twin in &twins {
        let hash = hash_of(twin).context("twin without Hash")?;
        ensure!(
            !list.iter().any(|a| hash_of(a) == Some(hash)),
            "twin {hash} is already placed"
        );
    }
    list.extend(twins);
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use zootr_hook::Spot;

    use super::*;
    use crate::checks::GYAML;
    use crate::game::dev_dump;
    use crate::gamedata;
    use crate::known::{ActorName, MapName, actor, item};
    use crate::pickups;
    use crate::settings::{NewGame, Setting, Words};
    use crate::spots::Spot as Row;
    use crate::world::presence_of;

    /// Kokiri Forest's rock.
    const ROCK: u64 = Check::KFRockCircleChildRock4.hash();
    /// Ruto's letter.
    const LETTER: u64 = Check::LHUnderwaterItem.hash();
    /// The Ice Cavern pots gone once crushed.
    const ICE_RED: u64 = Check::IceCavernMapRoomPot4.hash();
    const ICE_BLUE: u64 = Check::IceCavernFreezardCorridorPot1.hash();

    /// Every one of `pieces` dealt something else than its own item.
    pub(super) fn moved(pieces: &[ItemCheck]) -> HashMap<u64, Dropped> {
        let other = |_| Dropped::from(ItemName::of("Obj_FakeDrop"));
        pieces.iter().map(|c| (c.hash, other(c))).collect()
    }

    fn at(holder: &ActorName, hash: u64) -> Row {
        Row {
            hash,
            holder: holder.get().into(),
            item: "Obj_FakeDrop".into(),
            ..Default::default()
        }
    }

    pub(super) fn pool() -> (ounce_romfs::Romfs, Vec<ItemCheck>) {
        let romfs = dev_dump().unwrap();
        let mut new_game = NewGame::rings();
        new_game.on = Words::of([
            Setting::Pots,
            Setting::Crates,
            Setting::Rocks,
            Setting::Grass,
            Setting::Bushes,
            Setting::Hives,
            Setting::GoldSkulltulas,
        ]);
        let pieces = pickups::dealt(&romfs, &new_game).unwrap();
        (romfs, pieces)
    }

    #[test]
    fn breakables_get_twins_and_skulltulas_stand_until_picked() {
        if dev_dump().is_none() {
            return;
        }
        let (_, pieces) = pool();
        let holders = holders(&pieces, &moved(&pieces), Links::apart());
        let skulltulas = pickups::SKULLTULAS.checks(&dev_dump().unwrap()).unwrap();
        let skulltulas: BTreeSet<u64> = skulltulas.iter().map(|s| s.hash).collect();
        assert_eq!(skulltulas.len(), 100);
        // Every physical variant remains here. Permanently missable
        // holders are out, including the ones that never spawn.
        // The bushes, 160, and the gold rocks, 5.
        assert_eq!(holders.len(), 904 + 160 + 100 + 63 + 42 + 5);
        let killed = |h: &&Holder| matches!(h.after, After::Killed(_));
        let killed: BTreeSet<u64> = holders.iter().filter(killed).map(|h| h.hash).collect();
        assert_eq!(killed, skulltulas);
        // The bean soil ones keep their gate.
        let gated = holders
            .iter()
            .filter(|h| matches!(h.after, After::Killed(Some(_))));
        assert_eq!(gated.count(), 10);
        assert!(
            holders
                .iter()
                .all(|h| h.after != After::Twin(h.hash) && h.after != After::Twin(0))
        );
        let gone: Vec<u64> = holders
            .iter()
            .filter(|h| h.after == After::Gone)
            .map(|h| h.hash)
            .collect();
        assert_eq!(gone, [ICE_RED, ICE_BLUE]);
        assert!(holders.iter().all(|h| h.after != After::Deleted));
        assert_eq!(
            flag_at(&at(actor::OBJ_LIFT_ROCK_A_01, ROCK)),
            Some(flag(ROCK))
        );
        let skulltula = *skulltulas.first().unwrap();
        let spot = at(actor::ENEMY_SKULLTULA_GOLD, skulltula);
        assert_eq!(flag_at(&spot), Some(flag(skulltula)));
    }

    #[test]
    fn a_dealt_breakable_stands_marked_and_its_twin_and_the_undealt_stay_vanilla() {
        use pickups::{BUSHES, CRATES, FLYING_POTS, GRASS, HIVES, POTS, ROCKS};
        let Some(romfs) = dev_dump() else { return };
        for kind in [
            &POTS,
            &FLYING_POTS,
            &CRATES,
            &ROCKS,
            &GRASS,
            &BUSHES,
            &HIVES,
        ] {
            let pieces = kind.checks(&romfs).unwrap();
            // One dealt, the rest of its file as if their kind were off.
            let dealt = &pieces[..1];
            let holders = holders(dealt, &moved(dealt), Links::apart());
            let mut doc = checks::load_banc(&romfs, &dealt[0].file).unwrap();
            place(&mut doc.root, &holders).unwrap();
            let actors = checks::actors(&doc.root).unwrap();
            let gyaml = |hash: u64| {
                let a = actors.iter().find(|a| hash_of(a) == Some(hash)).unwrap();
                checks::str_field(a, checks::GYAML).unwrap().to_owned()
            };
            let host = &dealt[0].holder;
            assert_eq!(gyaml(dealt[0].hash), crate::marks::marked(host).unwrap());
            if let After::Twin(twin) = holders[0].after {
                assert_eq!(&gyaml(twin), host);
            }
            let undealt = pieces[1..].iter().filter(|c| c.file == dealt[0].file);
            for other in undealt {
                assert_eq!(gyaml(other.hash), other.holder, "{}", other.hash);
            }
        }
    }

    #[test]
    fn a_key_lying_in_place_dealt_a_line_stands_until_picked() {
        let Some(romfs) = dev_dump() else { return };
        let mut pieces = pickups::LOOSE_KEYS.checks(&romfs).unwrap();
        pieces.extend(pickups::FORTRESS_KEYS.checks(&romfs).unwrap());
        let hookshot = |c: &ItemCheck| (c.hash, Dropped::from(item::HOOKSHOT));
        let drops = pieces.iter().map(hookshot).collect();
        let holders = holders(&pieces, &drops, Links::apart());
        assert_eq!(holders.len(), 2 + 4);
        assert!(
            holders
                .iter()
                .all(|h| matches!(h.after, After::Taken(None)))
        );
    }

    #[test]
    fn a_skulltula_keeping_its_token_stays_vanilla() {
        let Some(romfs) = dev_dump() else { return };
        let pieces = pickups::SKULLTULAS.checks(&romfs).unwrap();
        let kept = &pieces[..1];
        let mut drops = moved(&pieces);
        drops.remove(&kept[0].hash);
        let holders = holders(&pieces, &drops, Links::apart());
        assert_eq!(holders.len(), 100 - 1);
        assert!(holders.iter().all(|h| h.hash != kept[0].hash));
        let token = Row {
            vanilla: kept[0].item.to_string(),
            item: kept[0].item.to_string(),
            ..at(actor::ENEMY_SKULLTULA_GOLD, kept[0].hash)
        };
        assert_eq!(flag_at(&token), None);
        // Its placement keeps its vanilla gate, if any.
        let mut doc = checks::load_banc(&romfs, &kept[0].file).unwrap();
        let before = doc.root.clone();
        place(&mut doc.root, &holders).unwrap();
        let find = |root: &Byml| {
            let actors = checks::actors(root).unwrap();
            let a = actors.iter().find(|a| hash_of(a) == Some(kept[0].hash));
            a.map(|a| presence_of(a).map(|p| (p.flag, p.negated)))
        };
        assert_eq!(find(&doc.root), find(&before));
    }

    /// Holders a logic module's group names at the top, whose twin, named
    /// beside them, hung their map's load while its gate was read lazily
    /// (issue #458): each now stands with a twin read eagerly.
    #[test]
    fn a_module_named_holder_stands_with_an_eager_twin_from_the_next_load() {
        let pots = [
            Check::GCLowerStaircaseChildPot2.hash(), // Goron City's Deku Stick pot
            crate::carpenters::CELLS[3].pot.hash(),
            Check::BotWB1GibdoRoomPot2.hash(), // Bottom of the Well's camera wall pot
            Check::ForestTemple2FUpperStalfosPot1.hash(),
        ];
        for pot in pots {
            twinned(&pickups::POTS, pot);
        }
        // The Kokiri Forest rock circle's Rock 13, child.
        twinned(&pickups::ROCKS, Check::KFRockCircleChildRock13.hash());
    }

    /// A leafy plant's twin on an eager gate crashed Kokiri Forest's load.
    #[test]
    fn a_leafy_plants_twin_is_gated_lazily_and_a_ferns_eagerly() {
        let plant = Check::KFNearHouseOfTwinsChildBush3.hash();
        let fern = Check::KFWeedingYardChildBush3.hash();
        gates(&pickups::BUSHES, plant, true);
        gates(&pickups::BUSHES, fern, false);
    }

    /// The holder `hash` of `kind` stands until picked on a lazy gate, and
    /// its twin from the next map load on, on an eager one.
    fn twinned(kind: &Kind, hash: u64) {
        gates(kind, hash, false);
    }

    /// [`twinned`], the twin's gate as lazy as `lazy` says.
    fn gates(kind: &Kind, hash: u64, twin_lazy: bool) {
        let Some(romfs) = dev_dump() else { return };
        let pieces = kind.checks(&romfs).unwrap();
        let holders = holders(&pieces, &moved(&pieces), Links::apart());
        let piece = pieces.iter().find(|c| c.hash == hash).unwrap();
        let holder = holders.iter().find(|h| h.hash == hash).unwrap();
        let After::Twin(twin) = holder.after else {
            panic!("{hash} has no twin: {:?}", holder.after)
        };
        let mut doc = checks::load_banc(&romfs, &piece.file).unwrap();
        place(&mut doc.root, &holders).unwrap();
        let actors = checks::actors(&doc.root).unwrap();
        let gate = |hash: u64| {
            let a = actors.iter().find(|a| hash_of(a) == Some(hash)).unwrap();
            let p = presence_of(a).unwrap();
            let lazy = a.as_map().unwrap()["Presence"].as_map().unwrap()
                [field::IS_CHECK_LAZY.get()]
            .as_bool()
            .unwrap();
            (p.flag, p.negated, lazy)
        };
        assert_eq!(gate(hash), (got(hash), true, true), "{hash}");
        assert_eq!(gate(twin), (grown(hash), false, twin_lazy), "{hash}");
    }

    #[test]
    fn a_skulltula_stands_until_picked_and_a_bean_one_until_planted_too() {
        let Some(romfs) = dev_dump() else { return };
        let pieces = pickups::SKULLTULAS.checks(&romfs).unwrap();
        let holders = holders(&pieces, &moved(&pieces), Links::apart());
        let bean = holders
            .iter()
            .find(|h| matches!(h.after, After::Killed(Some(_))))
            .unwrap();
        let After::Killed(Some(soil)) = &bean.after else {
            unreachable!()
        };
        let plain = holders
            .iter()
            .find(|h| h.after == After::Killed(None))
            .unwrap();
        for h in [bean, plain] {
            let piece = pieces.iter().find(|c| c.hash == h.hash).unwrap();
            let mut doc = checks::load_banc(&romfs, &piece.file).unwrap();
            let before = checks::actors(&doc.root).unwrap().len();
            assert!(place(&mut doc.root, &holders).unwrap() > 0);
            let actors = checks::actors(&doc.root).unwrap();
            assert_eq!(actors.len(), before, "no twins");
            let placed = actors.iter().find(|a| hash_of(a) == Some(h.hash)).unwrap();
            let gate = presence_of(placed).unwrap();
            match h.hash == plain.hash {
                true => assert_eq!((gate.flag, gate.negated), (got(h.hash), true)),
                false => assert_eq!((gate.flag, gate.negated), (shown(h.hash), false)),
            }
        }
        let stand_in = "Obj_FakeStandIn_001";
        let exps = exps(&holders, &[(bean.hash, stand_in.into())]);
        assert_eq!(exps.len(), holders.len() + 10);
        let exp = |name: &str| exps.iter().find(|(n, _)| *n == name).unwrap().clone();
        let taken = crate::pickups::taken::flag(stand_in);
        let (got, shown) = (exp(&got(bean.hash)), exp(&shown(bean.hash)));
        let gd = gamedata::GameData::edited(&romfs, |root| {
            gamedata::add_bools(root, &[flag(bean.hash), taken.clone()])?;
            gamedata::add_exps(root, &[got.clone(), shown.clone()])
        })
        .unwrap();
        let name_of = |n: &str| gd.name(murmur3(n));
        let picked_or_taken = format!("{} || {}", name_of(&flag(bean.hash)), name_of(&taken));
        assert_eq!(gd.expr(&got.0).unwrap(), Some(picked_or_taken));
        let expr = format!("{} && !{}", name_of(&soil.flag), name_of(&got.0));
        assert_eq!(gd.expr(&shown.0).unwrap(), Some(expr));
    }

    /// The Deku Tree's regrowing shrub in its push block room (keyless),
    /// and the plain grass beside it (keyed).
    const SHRUB: u64 = Check::DekuTreeB1PushBlockRoomGrass1.hash();
    const PLAIN_GRASS: u64 = Check::DekuTreeB1PushBlockRoomGrass2.hash();

    #[test]
    fn every_holders_twin_waits_for_the_next_load_keyed_or_not() {
        let Some(_) = dev_dump() else { return };
        let (romfs, pieces) = pool();
        let holders = holders(&pieces, &moved(&pieces), Links::apart());
        let of = |hash| holders.iter().find(|h| h.hash == hash).unwrap();
        let flags = held_flags(&holders);
        assert_eq!(flags.len(), pairs(&holders).len());
        let exps = exps(&holders, &[]);
        for hash in [SHRUB, PLAIN_GRASS] {
            assert!(flags.contains(&held(hash)));
            let grown_exp = exps.iter().find(|(n, _)| *n == grown(hash)).unwrap();
            let program = vec![
                Op::Exp(murmur3(got(hash))),
                Op::Bool(murmur3(held(hash))),
                Op::Not,
                Op::And,
            ];
            assert_eq!(grown_exp.1, program);
            let file = &pieces.iter().find(|c| c.hash == hash).unwrap().file;
            let mut doc = checks::load_banc(&romfs, file).unwrap();
            place(&mut doc.root, &holders).unwrap();
            let After::Twin(twin) = of(hash).after else {
                panic!("{hash} has no twin")
            };
            let actors = checks::actors(&doc.root).unwrap();
            let placed = actors.iter().find(|a| hash_of(a) == Some(twin)).unwrap();
            let presence = presence_of(placed).unwrap();
            assert_eq!((presence.flag, presence.negated), (grown(hash), false));
            let spots = spots(&MapName::of("FakeHill_Child"), &doc.root, &holders, &[]).unwrap();
            let spot = spots.iter().find(|s| s.placed == hash).unwrap();
            let held = murmur3(held(hash));
            assert_eq!((spot.twin, spot.held), (twin, held));
        }
    }

    #[test]
    fn a_holder_stands_until_picked_and_its_vanilla_twin_after() {
        let Some(_) = dev_dump() else { return };
        let (romfs, pieces) = pool();
        let holders = holders(&pieces, &moved(&pieces), Links::apart());
        let rock = pieces.iter().find(|c| ROCKS.holds(c)).unwrap();
        let rock_hash = rock.hash;
        let mut doc = checks::load_banc(&romfs, &rock.file).unwrap();
        let before = checks::actors(&doc.root).unwrap().len();
        // A boulder stays as it is: its seat stands until picked (`seats`).
        let mine = pieces
            .iter()
            .filter(|c| c.file == rock.file && !seats::holds(c))
            .filter(|c| holders.iter().any(|h| h.hash == c.hash))
            .map(|c| c.hash)
            .collect::<std::collections::BTreeSet<_>>()
            .len();
        assert_eq!(place(&mut doc.root, &holders).unwrap(), mine);
        let actors = checks::actors(&doc.root).unwrap();
        let twins = (holders.iter())
            .filter(|h| matches!(h.after, After::Twin(_)))
            .filter(|h| {
                pieces
                    .iter()
                    .any(|c| c.hash == h.hash && c.file == rock.file)
            })
            .count();
        assert_eq!(actors.len(), before + twins);
        let After::Twin(twin) = holders.iter().find(|h| h.hash == rock_hash).unwrap().after else {
            panic!("the rock has no twin");
        };
        let find = |hash| actors.iter().find(|a| hash_of(a) == Some(hash)).unwrap();
        let (held, copy) = (find(rock_hash), find(twin));
        let gate = |a| presence_of(a).unwrap();
        let (a, b) = (gate(held), gate(copy));
        let flag = got(rock_hash);
        assert_eq!((a.flag.as_str(), a.negated), (flag.as_str(), true));
        assert_eq!((b.flag, b.negated), (grown(rock_hash), false));
        // Its drop or its drop table, whichever it's placed with.
        let dynamic = |a: &Byml| a.as_map().unwrap()[crate::checks::DYNAMIC].clone();
        assert_eq!(dynamic(held), dynamic(copy));
        let id = |a: &Byml| a.as_map().unwrap()["Phive"].as_map().unwrap()["Placement"].clone();
        assert_eq!(id(copy).as_map().unwrap()["ID"], Byml::U64(twin));
    }

    #[test]
    fn a_pot_gone_once_crushed_stands_until_picked_instead() {
        let Some(_) = dev_dump() else { return };
        let (romfs, pieces) = pool();
        let holders = holders(&pieces, &moved(&pieces), Links::apart());
        let pot = pieces.iter().find(|c| c.hash == ICE_RED).unwrap();
        let mut doc = checks::load_banc(&romfs, &pot.file).unwrap();
        let before = checks::actors(&doc.root).unwrap().len();
        let twins = holders
            .iter()
            .filter(|h| matches!(h.after, After::Twin(_)))
            .filter(|h| {
                pieces
                    .iter()
                    .any(|c| c.hash == h.hash && c.file == pot.file)
            })
            .count();
        place(&mut doc.root, &holders).unwrap();
        let actors = checks::actors(&doc.root).unwrap();
        assert_eq!(actors.len(), before + twins);
        for hash in [ICE_RED, ICE_BLUE] {
            let pot = actors.iter().find(|a| hash_of(a) == Some(hash)).unwrap();
            let gate = presence_of(pot).unwrap();
            assert_eq!((gate.flag, gate.negated), (got(hash), true));
        }
    }

    #[test]
    fn rutos_letter_goes_once_picked_not_once_link_has_the_letter() {
        let Some(romfs) = dev_dump() else { return };
        let pieces = RUTOS_LETTER.checks(&romfs).unwrap();
        let holders = holders(&pieces, &moved(&pieces), Links::apart());
        assert_eq!(holders.len(), 1);
        assert_eq!(
            (holders[0].hash, &holders[0].after),
            (LETTER, &After::Deleted)
        );
        let letter = at(item::OBJ_BOTTLE_LETTER.actor(), LETTER);
        assert_eq!(flag_at(&letter), Some(flag(LETTER)));
        assert!(pairs(&holders).is_empty());
        let mut rewrites = Rewrites::new(&romfs);
        delete_letter(&mut rewrites, &holders).unwrap();
        let rel = logic(module::HYRULE_FIELD_LAKE_HYLIA_CHILD_PREFAB_9E98);
        let graph = ounce_formats::ainb::Graph::parse(&rewrites[&rel]).unwrap();
        let reads = |name: &str| {
            let nodes = graph.nodes.iter();
            nodes
                .filter(|n| n.str(field::GAME_DATA_NAME_BOOL) == Some(name))
                .count()
        };
        assert_eq!(reads(&flag(LETTER)), 2);
        assert_eq!(reads(flag::GET_STONE_OF_WATER_GET_RUTO_LETTER), 0);
        // No twin, and it lists by what it is, as it drops nothing.
        let mut doc = checks::load_banc(&romfs, &pieces[0].file).unwrap();
        assert_eq!(place(&mut doc.root, &holders).unwrap(), 0);
        let field = format!("{LETTER}.{GYAML}=Obj_FakeStandIn_001");
        checks::set_fields(&mut doc.root, &[field]).unwrap();
        let spots = spots(&MapName::of("FakeHill_Child"), &doc.root, &holders, &[]).unwrap();
        assert_eq!(spots.len(), 1);
        assert_eq!(spots[0].name, Spot::name_hash(b"Obj_FakeStandIn_001"));
    }

    /// The Blue Rupee tree goes by its own module too, and leaves the
    /// letter's alone.
    #[test]
    fn no_letter_no_rewrite() {
        let Some(romfs) = dev_dump() else { return };
        let trees = crate::pickups::TREES.checks(&romfs).unwrap();
        let tree: Vec<Holder> = (holders(&trees, &moved(&trees), Links::apart()).into_iter())
            .filter(|h| h.after == After::Deleted)
            .collect();
        assert_eq!(tree.len(), 1);
        for holders in [&[][..], &tree] {
            let mut rewrites = Rewrites::new(&romfs);
            delete_letter(&mut rewrites, holders).unwrap();
            assert!(rewrites.is_empty());
        }
    }

    #[test]
    fn a_known_flag_names_its_check_and_is_not_the_picked_one() {
        assert_eq!(known_flag(123), "Rando_Known_123");
        assert_ne!(known_flag(123), flag(123));
    }

    #[test]
    fn only_breakables_and_pickups_lying_in_the_open_are_known_able() {
        // Without the dump the names stay hashes.
        if dev_dump().is_none() {
            return;
        }
        // A breakable's break and a pickup lying in the open's reach mark a
        // check known.
        assert!(known_at(actor::OBJ_POT_A_01.get()));
        assert!(known_at(item::OBJ_HEART_PIECE.get()));
        assert!(known_at(item::OBJ_RUPEE_GREEN.get()));
        // Ruto's letter, a Gold Skulltula and a boulder's seat are not.
        assert!(!known_at(item::OBJ_BOTTLE_LETTER.get()));
        assert!(!known_at(actor::ENEMY_SKULLTULA_GOLD.get()));
        assert!(!known_at(actor::OBJ_BROKEN_ROCK_A_01.get()));
    }

    #[test]
    fn every_known_able_check_gets_one_known_bool() {
        if dev_dump().is_none() {
            return;
        }
        let (_, pieces) = pool();
        let flags = known_flags(&pieces, Links::apart());
        // Once each by its hash, and every one a `Rando_Known_` Bool.
        let unique: BTreeSet<_> = flags.iter().cloned().collect();
        assert_eq!(flags.len(), unique.len());
        assert!(flags.iter().all(|f| f.starts_with("Rando_Known_")));
        // A dealt pot is in; the pool's Skulltulas are not.
        let pot = pieces.iter().find(|c| POTS.holds(c)).unwrap();
        assert!(flags.contains(&known_flag(pot.hash)));
        let skulltula = pieces.iter().find(|c| SKULLTULAS.holds(c)).unwrap();
        assert!(!flags.contains(&known_flag(skulltula.hash)));
    }
}
