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

use crate::checks::{self, Cleared, Dropped, ItemCheck, hash_of};
use crate::flows::Rewrites;
use crate::foe_drops;
use crate::gamedata::{GameData, Op};
use crate::graphs::{logic, with_value};
use crate::holders::links::Links;
use crate::known::{FlagName, ItemName, field, flag, module};
use crate::pickups::foes;
use crate::pickups::seats;
use crate::pickups::steps::asks;
use crate::pickups::{
    BOSS_HEARTS, BUSHES, BUTTERFLIES, CRATES, FIELD_GRASS, FIRE_ARROWS, FLYING_POTS, FORTRESS_KEYS,
    FREESTANDING, GRASS, HIVES, Kind, LOOSE, LOOSE_KEYS, MINI_BOSSES, POTS, ROCKS, RUTOS_LETTER,
    SILVER, SKULLTULAS, SMALL, TALL_GRASS, TOUGH, TREES, WALLS,
};
use crate::world::Presence;

mod spots;

use spots::{FOE_REACH, ROAMING, ROAMING_REACH};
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
const KINDS: [&Kind; 16] = [
    &POTS,
    &FLYING_POTS,
    &CRATES,
    &ROCKS,
    &GRASS,
    &TALL_GRASS,
    &FIELD_GRASS,
    &BUSHES,
    &TREES,
    &HIVES,
    &BUTTERFLIES,
    &RUTOS_LETTER,
    &SKULLTULAS,
    &SMALL,
    &TOUGH,
    &MINI_BOSSES,
];

/// The kinds whose break, or defeat, marks the check known ([`known_flag`]).
/// With [`LYING`], every known-able check. Ruto's letter and the Gold
/// Skulltulas are out: the letter is picked up, not broken, and a
/// Skulltula's key is set by the token taken from it, not by the kill, so
/// the hook's break poll can't catch the kill. Boulders and heavy rocks
/// are out too: their item lies in a seat, not in the rock, and their
/// model covers it. The walls are in: their break is what their seat stands
/// by, as well as what shows the check.
const KNOWN_BREAK: [&Kind; 13] = [
    &POTS,
    &FLYING_POTS,
    &CRATES,
    &ROCKS,
    &GRASS,
    &TALL_GRASS,
    &FIELD_GRASS,
    &BUSHES,
    &HIVES,
    &SMALL,
    &TOUGH,
    &MINI_BOSSES,
    &WALLS,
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
    /// The gate it and its twin keep, if it has both.
    pub gate: Option<Presence>,
    /// What it and its twin wait on beside that, if it's an enemy who waits
    /// for his soul ([`crate::statues::hold`]).
    pub soul: Option<Vec<Op>>,
    /// How its room takes it away for good, if it's an enemy whose room does.
    pub cleared: Option<Cleared>,
}

impl Holder {
    /// The Bool that holds its twin back ([`held`]), if one does. Copies
    /// the two ages share go by one: either's drop may be what the hook
    /// finds taken.
    fn held(&self) -> Option<String> {
        self.twin().filter(|_| !self.stays)?;
        Some(held(if self.shared { self.check } else { self.hash }))
    }

    /// The gate its [`shown`] reads beside its key, if any.
    fn own(&self) -> Option<&Presence> {
        match &self.after {
            After::Killed(gate) => gate.as_ref(),
            After::Taken(gate) if self.shared => gate.as_ref(),
            _ => self.gate.as_ref(),
        }
    }

    /// The BoolExp it stands by, if it waits on more than its key.
    pub(crate) fn shown(&self) -> Option<String> {
        (self.soul.is_some() || self.own().is_some()).then(|| shown(self.hash))
    }

    /// Its twin's hash, if it has one.
    pub fn twin(&self) -> Option<u64> {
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
    /// Nothing, as it's a mini-boss, fought once: its room takes it away for
    /// good ([`foe_drops`]). It stands as the room has it, marked.
    Once,
    /// Nothing, as it's the item in the place of an enemy whose room takes
    /// him away for good ([`foe_drops::lying`]).
    Lain,
}

/// The seed Bool set once the drop of a holder of the check `hash` is
/// picked up.
pub fn flag(hash: u64) -> String {
    format!("Rando_Picked_{hash}")
}

/// The seed Bool set once Link reveals the check `hash` out in
/// the world: a breakable's break, an enemy's beat, a pickup lying in the
/// open's reach, or a shop's shelf standing in front of him, before he
/// collects it. Unlike [`flag`], nothing clears it but a new seed: it's an
/// ordinary Bool, so the area reset leaves it, and it follows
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

/// The flags that take Kokiri Forest's enemies away for good, once each
/// age's temple there is beaten. A marked one stays until its item is
/// taken, or Link could miss it for good. Its twin goes as the game has it.
const STORY_ENDS: [&FlagName; 2] = [
    flag::SAGE_OF_FOREST_IS_AFTER_STEP08_EXP,
    flag::KOKIRI_FOREST_DELETE_DEKUBABA,
];

/// The BoolExp every gate of the holders of the check `hash` reads: its
/// [`flag`], which the hook sets, or any of its stand-ins' taken Bools,
/// which the pickup event graph sets without the hook
/// (`pickups::taken`). Not `Rando_Got_`, which for one check has the hash of
/// an entry of the game's.
pub fn got(hash: u64) -> String {
    format!("Rando_Had_{hash}")
}

/// The BoolExp a gated Gold Skulltula, a gated pickup both ages share, or a
/// gated enemy shows by: its own gate, and its drop not picked up yet.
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
/// once each, then what lies in the place of each enemy its room takes away.
pub fn holders(pieces: &[ItemCheck], drops: &HashMap<u64, Dropped>, links: &Links) -> Vec<Holder> {
    let lying = |c: &ItemCheck| {
        let lies = LYING.iter().any(|k| k.holds(c));
        taken(lies, crate::checks::item_at(drops, c.hash, &c.item)) || lies && links.merges(c.hash)
    };
    let after = |c: &ItemCheck| match () {
        _ if seats::holds(c) => After::Seated,
        _ if MINI_BOSSES.holds(c) => After::Once,
        _ if RUTOS_LETTER.holds(c) || c.hash == crate::pickups::RUPEE_TREE => After::Deleted,
        _ if SKULLTULAS.holds(c) => After::Killed(c.presence.clone()),
        _ if lying(c) => After::Taken(c.presence.clone()),
        _ if c.presence.is_some() && !foes::holds(c) => After::Gone,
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
            let far = match () {
                _ if ROAMING.iter().any(|k| k.holds(c)) => ROAMING_REACH,
                _ if foes::holds(c) => FOE_REACH,
                _ => 0,
            };
            let holder = Holder {
                hash: c.hash,
                check: links.main(c.hash),
                shared: links.merges(c.hash),
                after: after(c),
                far,
                keyed: !BUTTERFLIES.holds(c),
                stays: TREES.holds(c),
                gate: c.presence.clone().filter(|_| foes::holds(c)),
                soul: None,
                cleared: foe_drops::cleared(c),
            };
            (c.hash, holder)
        })
        .collect();
    let lying: Vec<Holder> = (found.values())
        .filter(|h| h.cleared.is_some())
        .map(foe_drops::lying)
        .collect();
    found.into_values().chain(lying).collect()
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
/// check, then the BoolExp each gated Gold Skulltula, shared pickup and
/// enemy is [`shown`] by, then each twinned holder's [`grown`].
pub fn exps(
    holders: &[Holder],
    stand_ins: &[(u64, String)],
    gd: &GameData,
) -> Result<Vec<(String, Vec<Op>)>> {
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
    let open = |gate: &Presence| -> Result<Vec<Op>> {
        let read = Op::read(gd, &gate.flag)?;
        Ok(std::iter::once(read)
            .chain(gate.negated.then_some(Op::Not))
            .collect())
    };
    let shown_of = |(h, name): (&Holder, String)| -> Result<_> {
        let mut program = vec![Op::Exp(murmur3(got(h.check))), Op::Not];
        let ends = |gate: &&Presence| STORY_ENDS.iter().any(|end| gate.flag == end.get());
        if let Some(gate) = h.own().filter(|gate| !ends(gate)) {
            program = crate::shows::and(open(gate)?, program);
        }
        if let Some(soul) = &h.soul {
            program = crate::shows::and(soul.clone(), program);
        }
        Ok((name, program))
    };
    let gated = holders.iter().filter_map(|h| Some((h, h.shown()?)));
    out.extend(gated.map(shown_of).collect::<Result<Vec<_>>>()?);
    let grown_of = |h: &Holder| -> Result<_> {
        let mut program = vec![Op::Exp(murmur3(got(h.check)))];
        if let Some(held) = h.held() {
            program.extend([bool_of(&held), Op::Not, Op::And]);
        }
        if let Some(gate) = &h.gate {
            program = crate::shows::and(program, open(gate)?);
        }
        if let Some(soul) = &h.soul {
            program = crate::shows::and(program, soul.clone());
        }
        Ok((grown(h.hash), program))
    };
    let twinned = holders.iter().filter(|h| h.twin().is_some());
    out.extend(twinned.map(grown_of).collect::<Result<Vec<_>>>()?);
    Ok(out)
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

/// Have `actor`'s gate read `flag` instead, when the game would.
fn regate(actor: &mut Byml, flag: &str) -> Result<()> {
    let presence = actor.as_mut_map()?.get_mut("Presence");
    let presence = presence.context("it isn't gated")?.as_mut_map()?;
    presence.insert(field::FLAG_NAME.get().into(), Byml::String(flag.into()));
    presence.insert(field::IS_NEGATION.get().into(), Byml::Bool(false));
    Ok(())
}

/// Have `actor`, who waits for his soul, stand by `flag` alone. Eager: his
/// map's logic may make him, and a lazy gate read false hangs its load.
fn wait(actor: &mut Byml, flag: &str) -> Result<()> {
    actor.as_mut_map()?.remove(checks::PRESENCE);
    checks::gate_eager(actor, flag, false)
}

/// Place a twin beside each of `holders` in `root`, a Banc file's doc:
/// a copy as it is now, under the twin's hash, standing once the flag is
/// set (or once it's [`grown`], when [`held`]), read eagerly (a leafy
/// plant's lazily), while the holder stands until then, as its marked copy when it's a breakable that's marked
/// (`marks`). Run before the holder's drop
/// changes, so the twin keeps the vanilla one. A Gold Skulltula's web goes
/// with it (`pickups::webs`), and an enemy's links with him ([`foe_drops::links`]).
/// Returns how many placements it changed.
pub fn place(root: &mut Byml, holders: &[Holder]) -> Result<usize> {
    let killed = (holders.iter()).filter(|h| matches!(h.after, After::Killed(_)));
    let killed = killed.map(|h| h.hash).collect();
    let by_hash: HashMap<u64, &Holder> = holders.iter().map(|h| (h.hash, h)).collect();
    let mut linked = HashMap::new();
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
            // then), its room does (a mini-boss), or its steps' gates take its turns (`pickups::steps`).
            After::Deleted | After::Once => {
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
            After::Taken(_) | After::Seated | After::Lain => continue,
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
            After::Killed(_) if h.soul.is_some() => {
                wait(actor, &shown(hash))?;
                gated += 1;
                continue;
            }
            After::Killed(None) => {
                checks::gate(actor, &flag, true).with_context(|| format!("Skulltula {hash}"))?;
                gated += 1;
                continue;
            }
            After::Killed(Some(_)) => {
                regate(actor, &shown(hash)).with_context(|| format!("Skulltula {hash}"))?;
                gated += 1;
                continue;
            }
        };
        let mut twin = actor.clone();
        if checks::str_field(&twin, checks::GYAML).is_some_and(foes::is_foe) {
            linked.insert(hash, twin_hash);
        }
        match h.gate {
            _ if h.soul.is_some() => wait(actor, &shown(hash)),
            None => checks::gate(actor, &flag, true),
            Some(_) => regate(actor, &shown(hash)),
        }
        .with_context(|| format!("holder {hash}"))?;
        crate::marks::mark(actor)?;
        crate::checks::rehash(&mut twin, twin_hash)?;
        let read =
            match checks::str_field(&twin, checks::GYAML).is_some_and(crate::marks::lazy_only) {
                true => checks::gate,
                false => checks::gate_eager,
            };
        match h.gate {
            _ if h.soul.is_some() => wait(&mut twin, &grown(hash))?,
            None => read(&mut twin, &grown(hash), false)?,
            Some(_) => regate(&mut twin, &grown(hash))?,
        }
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
    foe_drops::links::share(root, &linked)?;
    Ok(changed)
}

#[cfg(test)]
mod tests;
