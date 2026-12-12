//! Pots, boxes, rocks, grass and hives that drop their shuffled item until Link
//! picks it up, and their vanilla drop on every break after that. Each
//! gets a vanilla twin under a new hash, placed with it. A seed Bool, set
//! by the hook at the pickup, swaps one for the other through their
//! Presence. The twin keeps a key of its own, so it stays broken until its
//! area resets, as the vanilla holder does.
//! file-size-guard: Rando_Known tracking, the reveal logic, and Flips.known
//!
//! A holder with no key (`AlwaysRespawn`: a regrowing shrub, a respawning
//! pot) leaves the take nothing to copy, so the hook also sets its twin's
//! [`held`] Bool, which the game clears on the next map load. Until then
//! the twin stays away, as the vanilla holder stays cut.
//!
//! A holder the game already takes away once it's crushed (two Ice Cavern
//! pots) gets no twin, since the vanilla one is gone after the pickup too.
//! It stands until its drop is picked up instead, so a drop left behind
//! comes back.
//!
//! Goron City's Deku Stick pot, which the city's logic module makes,
//! gets no twin either: its twin hung the map's load (issue #458). It
//! stands until its drop is picked up and then stays gone, where the
//! vanilla pot would come back. That's EIE debt, not a choice.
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

use std::collections::{BTreeMap, HashMap};

use anyhow::{Context, Result, ensure};
use ounce_formats::ainb::Patch;
use ounce_formats::{Byml, Romfs, murmur3};

use crate::checks::{self, Drop, ItemCheck, hash_of};
use crate::flows::Rewrites;
use crate::gamedata::{GameData, Op};
use crate::graphs::logic;
use crate::known::{field, flag, map};
use crate::pickups::seats;
use crate::pickups::steps::asks;
use crate::pickups::{
    BOSS_HEARTS, CRATES, FIRE_ARROWS, FLYING_POTS, FORTRESS_KEYS, FREESTANDING, GRASS, HIVES, Kind,
    LOOSE, LOOSE_KEYS, POTS, ROCKS, RUTOS_LETTER, SILVER, SKULLTULAS,
};
use crate::world::Presence;

mod spots;

use spots::FLYING_REACH;
pub use spots::{alone, entries, spots, walkups};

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
fn taken(lies: bool, item: &str) -> bool {
    lies && asks(item)
}

/// Goron City's Deku Stick pot, made by the city's logic module.
pub const GORON_STICK_POT: u64 = 16954699510563627060;

/// Holders whose twin hangs their map's load (issue #458): the pot in the
/// Gerudo Fortress's fourth cell, which the cell's logic module watches,
/// hung the fortress's load from the Haunted Wasteland. By hash, in order.
pub const NO_TWIN: [u64; 2] = [crate::carpenters::CELLS[3].pot, GORON_STICK_POT];

/// The kinds whose holders stand until picked.
const KINDS: [&Kind; 8] = [
    &POTS,
    &FLYING_POTS,
    &CRATES,
    &ROCKS,
    &GRASS,
    &HIVES,
    &RUTOS_LETTER,
    &SKULLTULAS,
];

/// The breakable kinds whose break marks the check known ([`known_flag`]).
/// With [`LYING`], every known-able check. Ruto's letter and the Gold
/// Skulltulas are out: the letter is picked up, not broken, and a
/// Skulltula's key is set by the token taken from it, not by the kill, so
/// the hook's break poll can't catch the kill. Boulders and heavy rocks
/// are out too: their item lies in a seat, not in the rock.
const KNOWN_BREAK: [&Kind; 6] = [&POTS, &FLYING_POTS, &CRATES, &ROCKS, &GRASS, &HIVES];

/// A holder of a shuffled item, standing until it's picked.
pub struct Holder {
    pub hash: u64,
    pub after: After,
    /// How it looks until picked, if it's a breakable that's marked.
    pub look: crate::marks::Look,
    /// Whether its twin waits for the next map load after the take, as
    /// it has no key to copy onto the twin ([`hold`]).
    pub held: bool,
    /// How far its drop may lie from it, in metres ([`Spot::far`](zootr_hook::Spot::far)).
    pub far: u16,
}

/// What stands in a holder's place once it's picked.
#[derive(Debug, PartialEq)]
pub enum After {
    /// Its vanilla twin, placed under this hash.
    Twin(u64),
    /// Nothing, as the game takes it away once crushed.
    Gone,
    /// Nothing, as its twin would hang its map's load ([`NO_TWIN`]).
    Alone,
    /// Nothing, as it's a Gold Skulltula. It keeps its own gate, if any.
    Killed(Option<Presence>),
    /// Nothing, as its logic module deletes it (Ruto's letter).
    Deleted,
    /// Nothing, as it's a pickup lying in place, dealt what might show a
    /// step at a time (`pickups::steps`). It keeps its own gate, if any.
    Taken(Option<Presence>),
    /// Nothing, as it's a boulder, whose item lies in its seat
    /// (`pickups::seats`). The boulder stays vanilla; the seat stands until
    /// picked.
    Seated,
}

/// The seed Bool set once the drop of the holder placed as `hash` is
/// picked up.
pub fn flag(hash: u64) -> String {
    placed_flag(crate::pickups::variants::canonical(hash))
}

fn placed_flag(hash: u64) -> String {
    format!("Rando_Picked_{hash}")
}

/// The seed Bool set once Link reveals the check placed as `hash` out in
/// the world: a breakable's break or a pickup lying in the open's reach,
/// before he collects it. Unlike [`flag`], nothing clears it but a new
/// seed: it's an ordinary Bool, so the area reset leaves it, and it follows
/// `Rando_Picked`'s path to the save.
pub fn known_flag(hash: u64) -> String {
    format!("Rando_Known_{}", crate::pickups::variants::canonical(hash))
}

/// Whether the holder named `holder` is a check Link reveals in the world:
/// a [`KNOWN_BREAK`]'s break or a [`LYING`]'s reach marks it known. The
/// tracker reads a check's [`known_flag`] by it, as [`flag_at`] reads its
/// picked flag.
pub fn known_at(holder: &str) -> bool {
    KNOWN_BREAK.iter().any(|k| k.places(holder)) || LYING.iter().any(|k| k.places(holder))
}

/// The [`known_flag`] of every known-able check among `pieces`: each
/// [`KNOWN_BREAK`]'s break and each [`LYING`]'s reach marks it known, once
/// each by its hash.
pub fn known_flags(pieces: &[ItemCheck]) -> Vec<String> {
    pieces
        .iter()
        .filter(|c| KNOWN_BREAK.iter().any(|k| k.holds(c)) || LYING.iter().any(|k| k.holds(c)))
        .map(|c| known_flag(c.hash))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// The unsaved Bool that keeps the twin of the keyless holder placed as
/// `hash` away from its take until the next map load, which clears it.
pub fn held(hash: u64) -> String {
    format!("Rando_Held_{hash}")
}

/// The BoolExp the twin of the keyless holder placed as `hash` stands by:
/// its [`got`], and not [`held`].
pub fn grown(hash: u64) -> String {
    format!("Rando_Grown_{hash}")
}

/// The BoolExp every gate of the holder placed as `hash` reads: its
/// [`flag`], which the hook sets, or any of its stand-ins' taken Bools,
/// which the pickup event graph sets without the hook
/// (`pickups::taken`).
pub fn got(hash: u64) -> String {
    let hash = crate::pickups::variants::canonical(hash);
    format!("Rando_Got_{hash}")
}

/// The BoolExp a gated Gold Skulltula shows by: its own gate, and its
/// drop not picked up yet.
pub fn shown(hash: u64) -> String {
    format!("Rando_Shown_{hash}")
}

/// A Gold Skulltula dealt its own token stays vanilla: the token sets its
/// key, which the tracker reads.
fn keeps_token(skulltula: bool, vanilla: &str, item: &str) -> bool {
    skulltula && item == vanilla
}

/// The flag a spot ticks by, when its holder stands until picked or is
/// a shop slot (`shops::sold`).
pub fn flag_at(spot: &crate::generate::Spot) -> Option<String> {
    let holder = spot.holder.as_str();
    let kept = keeps_token(SKULLTULAS.places(holder), &spot.vanilla, &spot.item);
    let lies = LYING.iter().any(|k| k.places(holder));
    let stands = KINDS.iter().any(|k| k.places(holder)) || seats::places(holder);
    let picked = stands && !kept || taken(lies, &spot.item);
    (picked || crate::shops::is_holder(holder)).then(|| placed_flag(spot.hash))
}

/// Each holder among `pieces`, dealt `drops`, that stands until picked,
/// once each.
pub fn holders(pieces: &[ItemCheck], drops: &HashMap<u64, Drop>) -> Vec<Holder> {
    let lying = |c: &ItemCheck| {
        let lies = LYING.iter().any(|k| k.holds(c));
        taken(lies, crate::gifts::item_at(drops, c.hash, &c.item))
    };
    let after = |c: &ItemCheck| match () {
        _ if seats::holds(c) => After::Seated,
        _ if RUTOS_LETTER.holds(c) => After::Deleted,
        _ if SKULLTULAS.holds(c) => After::Killed(c.presence.clone()),
        _ if lying(c) => After::Taken(c.presence.clone()),
        _ if c.presence.is_some() => After::Gone,
        _ if NO_TWIN.contains(&c.hash) => After::Alone,
        _ => After::Twin(crate::known::hash(&placed_flag(c.hash))),
    };
    let found: BTreeMap<u64, (After, crate::marks::Look, u16)> = pieces
        .iter()
        .filter(|c| KINDS.iter().any(|k| k.holds(c)) || seats::holds(c) || lying(c))
        .filter(|c| {
            let item = crate::gifts::item_at(drops, c.hash, &c.item);
            !keeps_token(SKULLTULAS.holds(c), &c.item, item)
        })
        .map(|c| {
            let look = crate::marks::look(crate::gifts::item_at(drops, c.hash, &c.item));
            let far = if FLYING_POTS.holds(c) {
                FLYING_REACH
            } else {
                0
            };
            (c.hash, (after(c), look, far))
        })
        .collect();
    let holders = found.into_iter().map(|(hash, (after, look, far))| Holder {
        hash,
        after,
        look,
        held: false,
        far,
    });
    holders.collect()
}

/// Mark each twinned one of `holders` with no key in `gd` as [`held`].
pub fn hold(holders: &mut [Holder], gd: &GameData) {
    for h in holders.iter_mut() {
        h.held = matches!(h.after, After::Twin(_)) && !gd.is_keyed(h.hash);
    }
}

/// Each held holder's [`held`] Bool.
pub fn held_flags(holders: &[Holder]) -> Vec<String> {
    holders
        .iter()
        .filter(|h| h.held)
        .map(|h| held(h.hash))
        .collect()
}

pub fn flags(holders: &[Holder]) -> Vec<String> {
    holders
        .iter()
        .map(|h| flag(h.hash))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// Each of `holders`' [`got`], from its flag and its `stand_ins`, by
/// holder, then the BoolExp each gated Gold Skulltula shows by, then each
/// held holder's [`grown`].
pub fn exps(holders: &[Holder], stand_ins: &[(u64, String)]) -> Vec<(String, Vec<Op>)> {
    let bool_of = |name: &str| Op::Bool(murmur3(name.as_bytes()));
    let got_of = |hash: u64| {
        let taken = stand_ins
            .iter()
            .filter(|(of, _)| crate::pickups::variants::canonical(*of) == hash)
            .map(|(_, actor)| vec![bool_of(&crate::pickups::taken::flag(actor))]);
        let program = std::iter::once(vec![bool_of(&flag(hash))]).chain(taken);
        (
            got(hash),
            program.reduce(crate::shows::or).unwrap_or_default(),
        )
    };
    let mut seen = std::collections::HashSet::new();
    let mut out: Vec<_> = holders
        .iter()
        .map(|h| crate::pickups::variants::canonical(h.hash))
        .filter(|&hash| seen.insert(hash))
        .map(got_of)
        .collect();
    let gated = holders.iter().filter_map(|h| match &h.after {
        After::Killed(Some(gate)) => Some((h.hash, gate)),
        _ => None,
    });
    let exps = gated.map(|(hash, gate)| {
        let mut program = vec![bool_of(&gate.flag)];
        program.extend(gate.negated.then_some(Op::Not));
        program.extend([Op::Exp(murmur3(got(hash).as_bytes())), Op::Not, Op::And]);
        (shown(hash), program)
    });
    out.extend(exps);
    let grown_of = |h: &Holder| {
        let got = Op::Exp(murmur3(got(h.hash).as_bytes()));
        (
            grown(h.hash),
            vec![got, bool_of(&held(h.hash)), Op::Not, Op::And],
        )
    };
    out.extend(holders.iter().filter(|h| h.held).map(grown_of));
    out
}

/// Each holder's hash, then its twin's.
pub fn pairs(holders: &[Holder]) -> Vec<(u64, u64)> {
    holders
        .iter()
        .filter_map(|h| match h.after {
            After::Twin(twin) => Some((h.hash, twin)),
            _ => None,
        })
        .collect()
}

/// Ruto's letter's logic module deletes what lies there once its flag is
/// set, not once Link has the letter. Nothing when it isn't among
/// `holders`.
pub fn delete_letter(romfs: &Romfs, rewrites: &mut Rewrites, holders: &[Holder]) -> Result<()> {
    let Some(letter) = holders.iter().find(|h| h.after == After::Deleted) else {
        return Ok(());
    };
    let rel = logic(map::HYRULE_FIELD_LAKE_HYLIA_CHILD_PREFAB_9E98);
    let mut patch = Patch::new(romfs.read(&rel)?)?;
    let key = (
        field::HOLD_GAME_DATA_GET_BOOL_SIMPLE,
        field::GAME_DATA_NAME_BOOL,
    );
    let got = flag::GET_STONE_OF_WATER_GET_RUTO_LETTER.get();
    let nodes = patch.graph().nodes.iter().enumerate();
    let reads: Vec<usize> = nodes
        .filter(|(_, n)| n.name == key.0 && n.str(key.1) == Some(got))
        .map(|(i, _)| i)
        .collect();
    ensure!(!reads.is_empty(), "{rel} never reads {got}");
    for i in reads {
        patch.set_str(i, key.1, &flag(letter.hash))?;
    }
    rewrites.insert(rel, patch.into_bytes());
    Ok(())
}

/// Place a twin beside each of `holders` in `root`, a Banc file's doc:
/// a copy as it is now, under the twin's hash, standing once the flag is
/// set (or once it's [`grown`], when [`held`]), while the holder stands
/// until then, as its marked copy when it's a breakable that's marked
/// (`marks`). Run before the holder's drop
/// changes, so the twin keeps the vanilla one. Returns how many holders
/// it changed.
pub fn place(root: &mut Byml, holders: &[Holder]) -> Result<usize> {
    let (mut twins, mut gated) = (Vec::new(), 0);
    for actor in checks::actors_mut(root)? {
        let Some(hash) = hash_of(actor) else {
            continue;
        };
        let Some(h) = holders.iter().find(|h| h.hash == hash) else {
            continue;
        };
        let flag = got(hash);
        let twin_hash = match h.after {
            After::Twin(twin) => twin,
            // Its steps' gates take its turns (`pickups::steps`).
            After::Deleted | After::Taken(_) | After::Seated => continue,
            After::Gone | After::Alone => {
                let gone = actor.as_mut_map()?.remove("Presence");
                let gone = gone.as_ref().and_then(|p| p.as_map().ok());
                let negated = gone.and_then(|p| p.get(field::IS_NEGATION.get()));
                ensure!(
                    h.after == After::Alone || negated == Some(&Byml::Bool(true)),
                    "holder {hash} stands only once something happens, so it can't take turns"
                );
                checks::gate(actor, &flag, true)?;
                crate::marks::mark(actor, h.look)?;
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
        crate::marks::mark(actor, h.look)?;
        crate::shows::rehash(&mut twin, twin_hash)?;
        let twin_flag = if h.held { grown(hash) } else { flag };
        checks::gate(&mut twin, &twin_flag, false)?;
        twins.push(twin);
    }
    let changed = twins.len() + gated;
    if twins.is_empty() {
        return Ok(changed);
    }
    let list = (root.as_mut_map()?)
        .get_mut("Actors")
        .context("no actors")?
        .as_mut_array()?;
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

    use ounce_formats::BymlDoc;

    use zootr_hook::Spot;

    use super::*;
    use crate::checks::GYAML;
    use crate::game::dev_dump;
    use crate::gamedata;
    use crate::generate::Spot as Row;
    use crate::known::Name;
    use crate::known::{actor, item};
    use crate::pickups;
    use crate::settings::NewGame;
    use crate::world::presence_of;

    /// Kokiri Forest's rock.
    const ROCK: u64 = 6429280567576879719;
    /// Ruto's letter.
    const LETTER: u64 = 474136620438465634;
    /// The Ice Cavern pots gone once crushed.
    const ICE_RED: u64 = 3105481948394149361;
    const ICE_BLUE: u64 = 6330430963809465220;

    /// Every one of `pieces` dealt something else than its own item.
    pub(super) fn moved(pieces: &[ItemCheck]) -> HashMap<u64, Drop> {
        let other = |_| Drop::from("Obj_FakeDrop".to_string());
        pieces.iter().map(|c| (c.hash, other(c))).collect()
    }

    fn at(holder: &Name, hash: u64) -> Row {
        Row {
            hash,
            holder: holder.get().into(),
            item: "Obj_FakeDrop".into(),
            ..Default::default()
        }
    }

    pub(super) fn pool() -> (ounce_formats::Romfs, Vec<ItemCheck>) {
        let romfs = dev_dump().unwrap();
        let mut new_game = NewGame::rings();
        new_game.pots = true;
        new_game.crates = true;
        new_game.rocks = true;
        new_game.grass = true;
        new_game.hives = true;
        new_game.skulltulas = true;
        let pieces = pickups::dealt(&romfs, &new_game).unwrap();
        (romfs, pieces)
    }

    #[test]
    fn breakables_get_twins_and_skulltulas_stand_until_picked() {
        if dev_dump().is_none() {
            return;
        }
        let (_, pieces) = pool();
        let holders = holders(&pieces, &moved(&pieces));
        let skulltulas = pickups::SKULLTULAS.checks(&dev_dump().unwrap()).unwrap();
        let skulltulas: BTreeSet<u64> = skulltulas.iter().map(|s| s.hash).collect();
        assert_eq!(skulltulas.len(), 100);
        // Every physical variant remains here. Permanently missable
        // holders are out, including the ones that never spawn.
        assert_eq!(holders.len(), 908 + 100 + 63 + 42);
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
        let alone: Vec<u64> = holders
            .iter()
            .filter(|h| h.after == After::Alone)
            .map(|h| h.hash)
            .collect();
        assert_eq!(alone, NO_TWIN);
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
        use pickups::{CRATES, FLYING_POTS, GRASS, HIVES, POTS, ROCKS};
        let Some(romfs) = dev_dump() else { return };
        for kind in [&POTS, &FLYING_POTS, &CRATES, &ROCKS, &GRASS, &HIVES] {
            let pieces = kind.checks(&romfs).unwrap();
            // One dealt, the rest of its file as if their kind were off.
            let dealt = &pieces[..1];
            let holders = holders(dealt, &moved(dealt));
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
        let hookshot = |c: &ItemCheck| (c.hash, Drop::from(item::HOOKSHOT.to_string()));
        let drops = pieces.iter().map(hookshot).collect();
        let holders = holders(&pieces, &drops);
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
        let holders = holders(&pieces, &drops);
        assert_eq!(holders.len(), 100 - 1);
        assert!(holders.iter().all(|h| h.hash != kept[0].hash));
        let token = Row {
            vanilla: kept[0].item.clone(),
            item: kept[0].item.clone(),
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

    /// Goron City's Deku Stick pot stands until picked with no twin beside
    /// it: a twin hung the city's load (issue #458).
    #[test]
    fn the_goron_city_stick_pot_stands_alone() {
        stands_alone(GORON_STICK_POT);
    }

    /// The pot in the Gerudo Fortress's fourth cell stands until picked with
    /// no twin beside it: a twin hung the fortress's load from the Haunted
    /// Wasteland.
    #[test]
    fn the_fortress_cell_pot_stands_alone() {
        stands_alone(crate::carpenters::CELLS[3].pot);
    }

    /// The pot `hash` stands until picked, gated on its own take, with no
    /// twin beside it.
    fn stands_alone(hash: u64) {
        let Some(romfs) = dev_dump() else { return };
        let pieces = pickups::POTS.checks(&romfs).unwrap();
        let holders = holders(&pieces, &moved(&pieces));
        let pot = pieces.iter().find(|c| c.hash == hash).unwrap();
        let mut doc = checks::load_banc(&romfs, &pot.file).unwrap();
        let before = checks::actors(&doc.root).unwrap().len();
        place(&mut doc.root, &holders).unwrap();
        let actors = checks::actors(&doc.root).unwrap();
        let twins = holders.iter().filter(|h| {
            let file = pieces.iter().find(|c| c.hash == h.hash).map(|c| &c.file);
            matches!(h.after, After::Twin(_)) && file == Some(&pot.file)
        });
        assert_eq!(actors.len(), before + twins.count());
        let placed = actors
            .iter()
            .find(|a| hash_of(a) == Some(pot.hash))
            .unwrap();
        let gate = presence_of(placed).unwrap();
        assert_eq!((gate.flag, gate.negated), (got(pot.hash), true));
        assert!(pairs(&holders).iter().all(|(h, _)| *h != pot.hash));
    }

    #[test]
    fn a_skulltula_stands_until_picked_and_a_bean_one_until_planted_too() {
        let Some(romfs) = dev_dump() else { return };
        let pieces = pickups::SKULLTULAS.checks(&romfs).unwrap();
        let holders = holders(&pieces, &moved(&pieces));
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
        let mut doc = BymlDoc::parse(&romfs.read(gamedata::PATH).unwrap()).unwrap();
        let taken = crate::pickups::taken::flag(stand_in);
        gamedata::add_bools(&mut doc.root, &[flag(bean.hash), taken.clone()]).unwrap();
        let (got, shown) = (exp(&got(bean.hash)), exp(&shown(bean.hash)));
        gamedata::add_exps(&mut doc.root, &[got.clone(), shown.clone()]).unwrap();
        let gd = gamedata::GameData::parse(&doc.to_binary()).unwrap();
        let name_of = |n: &str| gd.name(murmur3(n.as_bytes()));
        let picked_or_taken = format!("{} || {}", name_of(&flag(bean.hash)), name_of(&taken));
        assert_eq!(gd.expr(&got.0).unwrap(), Some(picked_or_taken));
        let expr = format!("{} && !{}", name_of(&soil.flag), name_of(&got.0));
        assert_eq!(gd.expr(&shown.0).unwrap(), Some(expr));
    }

    /// The Deku Tree's regrowing shrub in its push block room (keyless),
    /// and the plain grass beside it (keyed).
    const SHRUB: u64 = 2540384747854371104;
    const PLAIN_GRASS: u64 = 16523077681389688437;

    #[test]
    fn a_keyless_holders_twin_waits_for_the_next_load_and_a_keyed_ones_doesnt() {
        let Some(_) = dev_dump() else { return };
        let (romfs, pieces) = pool();
        let gd = GameData::load(&romfs).unwrap();
        let mut holders = holders(&pieces, &moved(&pieces));
        hold(&mut holders, &gd);
        let of = |hash| holders.iter().find(|h| h.hash == hash).unwrap();
        assert!(of(SHRUB).held);
        assert!(!of(PLAIN_GRASS).held);
        assert!(
            holders
                .iter()
                .filter(|h| h.held)
                .all(|h| matches!(h.after, After::Twin(_)))
        );
        let flags = held_flags(&holders);
        assert!(flags.contains(&held(SHRUB)) && !flags.contains(&held(PLAIN_GRASS)));
        let exps = exps(&holders, &[]);
        let grown_exp = exps.iter().find(|(n, _)| *n == grown(SHRUB)).unwrap();
        let program = vec![
            Op::Exp(murmur3(got(SHRUB).as_bytes())),
            Op::Bool(murmur3(held(SHRUB).as_bytes())),
            Op::Not,
            Op::And,
        ];
        assert_eq!(grown_exp.1, program);
        assert!(exps.iter().all(|(n, _)| *n != grown(PLAIN_GRASS)));
        for (hash, gate, word) in [
            (SHRUB, grown(SHRUB), murmur3(held(SHRUB).as_bytes())),
            (PLAIN_GRASS, got(PLAIN_GRASS), 0),
        ] {
            let file = &pieces.iter().find(|c| c.hash == hash).unwrap().file;
            let mut doc = checks::load_banc(&romfs, file).unwrap();
            place(&mut doc.root, &holders).unwrap();
            let After::Twin(twin) = of(hash).after else {
                panic!("{hash} has no twin")
            };
            let actors = checks::actors(&doc.root).unwrap();
            let placed = actors.iter().find(|a| hash_of(a) == Some(twin)).unwrap();
            let presence = presence_of(placed).unwrap();
            assert_eq!((presence.flag, presence.negated), (gate, false));
            let spots = spots(&doc.root, &holders, &[]).unwrap();
            let spot = spots.iter().find(|s| s.placed == hash).unwrap();
            assert_eq!((spot.twin, spot.held), (twin, word));
        }
    }

    #[test]
    fn a_holder_stands_until_picked_and_its_vanilla_twin_after() {
        let Some(_) = dev_dump() else { return };
        let (romfs, pieces) = pool();
        let holders = holders(&pieces, &moved(&pieces));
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
        assert_eq!((b.flag.as_str(), b.negated), (flag.as_str(), false));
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
        let holders = holders(&pieces, &moved(&pieces));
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
        let holders = holders(&pieces, &moved(&pieces));
        assert_eq!(holders.len(), 1);
        assert_eq!(
            (holders[0].hash, &holders[0].after),
            (LETTER, &After::Deleted)
        );
        let letter = at(actor::OBJ_BOTTLE_LETTER, LETTER);
        assert_eq!(flag_at(&letter), Some(flag(LETTER)));
        assert!(pairs(&holders).is_empty());
        let mut rewrites = Rewrites::new();
        delete_letter(&romfs, &mut rewrites, &holders).unwrap();
        let rel = logic(map::HYRULE_FIELD_LAKE_HYLIA_CHILD_PREFAB_9E98);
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
        let spots = spots(&doc.root, &holders, &[]).unwrap();
        assert_eq!(spots.len(), 1);
        assert_eq!(spots[0].name, Spot::name_hash(b"Obj_FakeStandIn_001"));
    }

    #[test]
    fn no_letter_no_rewrite() {
        let Some(romfs) = dev_dump() else { return };
        let mut rewrites = Rewrites::new();
        delete_letter(&romfs, &mut rewrites, &[]).unwrap();
        assert!(rewrites.is_empty());
    }

    #[test]
    fn a_known_flag_names_its_check_and_canonical_its_hash() {
        assert_eq!(known_flag(123), "Rando_Known_123");
        // A physical variant keeps its main check's flag, as `flag` does.
        let &(alternate, main) = &crate::pickups::variants::LINKED[0];
        assert_eq!(known_flag(alternate), known_flag(main));
        // It's its own Bool, not the picked one.
        assert_ne!(known_flag(main), flag(main));
    }

    #[ignore = "needs the dump: Name::get returns the hash string without one"]
    #[test]
    fn only_breakables_and_pickups_lying_in_the_open_are_known_able() {
        // A breakable's break and a pickup lying in the open's reach mark a
        // check known.
        assert!(known_at(actor::OBJ_POT_A_01.get()));
        assert!(known_at(actor::OBJ_HEART_PIECE.get()));
        assert!(known_at(actor::OBJ_RUPEE_GREEN.get()));
        // Ruto's letter, a Gold Skulltula and a boulder's seat are not.
        assert!(!known_at(actor::OBJ_BOTTLE_LETTER.get()));
        assert!(!known_at(actor::ENEMY_SKULLTULA_GOLD.get()));
        assert!(!known_at(actor::OBJ_BROKEN_ROCK_A_01.get()));
    }

    #[test]
    fn every_known_able_check_gets_one_known_bool() {
        if dev_dump().is_none() {
            return;
        }
        let (_, pieces) = pool();
        let flags = known_flags(&pieces);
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
