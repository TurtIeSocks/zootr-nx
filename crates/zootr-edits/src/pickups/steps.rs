//! A pickup dealt a line's level or ammo shows what Link would get
//! ([`crate::shows`]), as a shop slot does: a placement per step on the
//! holder's spot, each with its own stand-in, standing while that step is
//! the one the holder gives and its drop isn't picked up yet. The holder is
//! step 0, each step past it a copy. The gates are eager, so a pot standing
//! in a loaded map swaps once Link levels up, and a step stays through its
//! own get. A leafy plant ([`crate::marks::lazy_only`]) takes lazy ones,
//! and its get can't take it away: it's broken by then. A drop
//! already lying removes itself ([`super::stale`]).
//!
//! A tree stands once, whatever the step, since a copy of one never drops
//! ([`super::trees`]): its first step's drop goes stale at once and leaves
//! the next, up to the one Link gets. So does an enemy.
//!
//! A logic module that makes or watches a holder (`ItemCheck::watched`)
//! gets its nodes copied for each step ([`super::groups`],
//! [`super::nodes`]). A thief's call names each step's key in turn
//! (`carpenters::keys::give`).

use std::collections::HashMap;

use anyhow::{Context, Result};
use oot_api::Check;
use ounce_formats::Byml;

use super::{moved, stale};
use crate::checks::copy_hash;
use crate::checks::{Dropped, ItemCheck};
use crate::gamedata::{GameData, Op};
use crate::holder_steps;
use crate::holders::links::Links;
use crate::known::ItemName;
use crate::picked::{self, After, Holder};
use crate::shows::{self, and, by_name, not};
use crate::world::Presence;

/// Which step of its holder's a placement is.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// The holder's placement.
    pub of: u64,
    pub k: usize,
    /// True while it's the one the holder gives.
    program: Vec<Op>,
}

/// Each step of a holder placed as `of` dealt `item`: its placement, what
/// it shows, and which step it is. `None` when it always gives `item`. In
/// the Hall of Fallen Foes (`hall`), each step asks what Link's own pouch
/// holds ([`crate::dream::own`]).
pub(crate) fn of(
    of: u64,
    item: &ItemName,
    progressive: crate::progressive::Lines,
    hall: bool,
) -> Option<Vec<(u64, &'static ItemName, Step)>> {
    let steps = shows::steps(item, progressive)?.into_iter().enumerate();
    let step = |(k, (shows, mut program))| {
        if hall {
            program = crate::dream::own(program, progressive);
        }
        (copy_hash(of, k), shows, Step { of, k, program })
    };
    Some(steps.map(step).collect())
}

/// The step whose placement would name its BoolExp like one of the game's
/// own entries: GameData knows a name only by its 32-bit hash.
const TAKEN: u64 = copy_hash(Check::LWGSAboveTheater.hash(), 2);

/// The BoolExp a step's placement stands by, true while it's the step its
/// holder gives and isn't picked.
pub(crate) fn gate(placement: u64) -> String {
    match placement {
        TAKEN => format!("Rando_Step_{placement}_"),
        _ => format!("Rando_Step_{placement}"),
    }
}

/// The BoolExp a thief's key step's placement stands by: its [`gate`], once
/// she has fallen.
pub(crate) fn fallen(placement: u64) -> String {
    format!("Rando_Step_{placement}_Fallen")
}

impl Step {
    /// The Bools its program asks, by hash.
    pub(crate) fn asks(&self) -> impl Iterator<Item = u32> {
        self.program.iter().filter_map(|op| match op {
            Op::Bool(hash) => Some(*hash),
            _ => None,
        })
    }
}

/// Whether a pickup dealt `item` might show it a step at a time: ammo, or
/// a line's level once progressive items are on. A lying pickup dealt one
/// stands until picked whatever the setting (`picked::After::Taken`), so
/// the tracker can tell by the spot alone.
pub(crate) fn asks(item: &ItemName) -> bool {
    crate::gifts::levels::asks(item, crate::progressive::Lines::widest(true))
}

/// Every stepped holder's placements: each copy, and the BoolExp each
/// stands by.
pub struct Steps {
    /// Each step's placement past a holder's own, by the placement it
    /// copies.
    pub copies: Vec<(u64, u64)>,
    /// Each tree's or enemy's step past the first, by the holder: the actor that lies
    /// there once the step before it goes stale.
    pub chained: Vec<(u64, String)>,
    /// Each step's placement's BoolExp, by its hash.
    gates: HashMap<u64, String>,
    /// Each step past a thief's key, by its placement's hash: its own
    /// instance name, so her call can name it apart from the key's.
    named: HashMap<u64, usize>,
    /// Each step of a thief's key's placement's BoolExp, by its hash, read
    /// by her vanilla presence in place of her flag ([`fallen`]).
    fallen: HashMap<u64, String>,
    /// Each placement's BoolExp, then each step stand-in's own.
    pub exps: Vec<(String, Vec<Op>)>,
    /// The drop graph's branches the stand-ins need.
    pub need: stale::Branches,
}

impl Steps {
    /// `module` is each holder whose step copies stand by their module's own
    /// gate instead of a duplicated node (`super::nodes::gates`): the program
    /// each step waits on beside its rung and the not-picked term.
    pub fn new(
        checks: &[ItemCheck],
        drops: &HashMap<u64, Dropped>,
        progressive: crate::progressive::Lines,
        holders: &[Holder],
        gd: &GameData,
        module: &HashMap<u64, Vec<Op>>,
        links: &Links,
    ) -> Result<Self> {
        let mut steps = Self {
            copies: Vec::new(),
            chained: Vec::new(),
            gates: HashMap::new(),
            named: HashMap::new(),
            fallen: HashMap::new(),
            exps: Vec::new(),
            need: stale::Branches::default(),
        };
        for m in moved(checks, drops, progressive, links) {
            steps.need.hovering |= m.hovering;
            let Some(step) = &m.step else {
                continue;
            };
            if m.built() {
                (steps.exps).push((stale::exp(&m.actor), step.program.clone()));
                steps.need.steps = true;
            }
            if m.chained() {
                steps.chained.push((m.of, m.actor.clone()));
                continue;
            }
            let holder = holders.iter().find(|h| h.hash == step.of);
            let holder = holder.with_context(|| format!("holder {} isn't picked", step.of))?;
            // One that stands by its room alone takes no gate.
            if holder.after == After::Once {
                continue;
            }
            // A Gold Skulltula on bean soil, or a heart piece that shows
            // once something happens, keeps its own gate.
            // A gold rock's seats wait for its lift.
            let shown = holder.shown();
            let own = match &holder.after {
                _ if shown.is_some() => None,
                After::Taken(gate) => gate.clone(),
                After::Seated => super::seats::own_gate(step.of),
                _ => None,
            };
            // An enemy's soul, or its own gate, is in the gate it shows by.
            let unpicked = match shown {
                Some(shown) => by_name(&shown, Op::Exp),
                None => not(by_name(&picked::got(holder.check), Op::Exp)),
            };
            let standing = match super::in_turn(m.holder) {
                true => unpicked,
                false => and(step.program.clone(), unpicked),
            };
            let program = shows::within(own.as_ref(), standing, gd)?;
            // A cracked wall's seat stands only once the wall is broken.
            let broken = super::seats::broken(checks, m.holder, step.of, holder.check, gd)?;
            let program = match broken {
                Some(broken) => and(broken, program),
                None => program,
            };
            // A copy the module can't be handed a node for stands while the
            // module itself would have made its holder (`super::nodes::gates`),
            // so its gate says when the holder may appear at all: Gohma's
            // heart container dealt 10 Arrows stood in her room while she was
            // alive, before this (Mac, 2026-11-26).
            let program = match module.get(&step.of) {
                Some(awaits) => and(awaits.clone(), program),
                None => program,
            };
            let gate = gate(m.hash);
            steps.exps.push((gate.clone(), program.clone()));
            // A thief's key keeps her vanilla presence, eager, so the step her
            // call picks by its BoolExp (`carpenters::keys::give`) exists as
            // she falls. Every step lies where she falls, so the presence
            // reads her flag and the step: on hers alone, a bomb showed over
            // the Red Rupee given in its place (2026-11-28).
            // Her call finds the key by its instance name, so each step goes
            // by its own: sharing one, her warp moved a step that wasn't the
            // one shown (Mac, 2026-11-19).
            let thief = checks
                .iter()
                .find(|c| c.hash == step.of && super::is_named(c));
            match thief {
                None => {
                    steps.gates.insert(m.hash, gate);
                }
                Some(c) => {
                    let cell = crate::carpenters::cell_of_key(m.vanilla);
                    let cell = cell.with_context(|| format!("{} is no thief's key", c.hash))?;
                    let her = Presence {
                        flag: cell.beaten.to_string(),
                        negated: false,
                    };
                    let shown = shows::within(Some(&her), program, gd)?;
                    steps.exps.push((fallen(m.hash), shown));
                    steps.fallen.insert(m.hash, fallen(m.hash));
                    if step.k > 0 {
                        steps.named.insert(m.hash, step.k);
                    }
                }
            }
            // A boulder's seats are placed with the seats (`seats`).
            if step.k > 0 && m.hash == copy_hash(step.of, step.k) {
                steps.copies.push((step.of, m.hash));
            }
        }
        Ok(steps)
    }

    /// Copy in each step's placement past a holder's own, then gate every
    /// step's on its BoolExp. Run after `picked::place`, so each copy is
    /// one of a holder standing until picked, and before the fields, which
    /// give each step its stand-in. Whether `root`, a map's doc, changed.
    pub fn place(&self, root: &mut Byml) -> Result<bool> {
        let copied = holder_steps::copy_in(root, &self.copies)?;
        let named = holder_steps::name_apart(root, &self.named)?;
        let fallen = holder_steps::repoint(root, &self.fallen)?;
        let gated = holder_steps::gate(root, &self.gates, crate::marks::lazy_only)?;
        Ok(gated || copied || named || fallen)
    }
}

#[cfg(test)]
pub(super) mod tests {
    use oot_api::Placement;
    use ounce_formats::murmur3;

    use super::*;
    use crate::checks::{self, hash_of};
    use crate::game::{Release, dev_dump, dev_dump_of};
    use crate::known::{MapName, field, flag, item};
    use crate::pickups::seats::{Seats, seat};
    use crate::pickups::taken;
    use crate::pickups::{BUSHES, FORTRESS_KEYS, FREESTANDING, Kind, POTS, ROCKS, SKULLTULAS};
    use crate::progressive::Lines;
    use crate::world::presence_of;

    /// A Kokiri Forest pot, and the Death Mountain Crater heart piece.
    const POT: u64 = Check::KFNearKnowItAllHouseChildPot1.hash();
    const PIECE: u64 = Check::DMCWallFreestandingPoH.hash();

    /// As `placed_at`, with the holder standing at a module nothing can read.
    fn placed(kind: &Kind, hash: u64, item: &ItemName) -> (Steps, Byml, Vec<Spot>) {
        placed_at(kind, hash, item, &HashMap::new())
    }

    /// `kind`'s check placed as `hash`, dealt `item`, each step waiting on
    /// `module` beside its own rung: the steps, the map and its spots.
    fn placed_at(
        kind: &Kind,
        hash: u64,
        item: &ItemName,
        module: &HashMap<u64, Vec<Op>>,
    ) -> (Steps, Byml, Vec<Spot>) {
        let drops = HashMap::from([(hash, Dropped::from(item))]);
        in_map(kind, hash, &drops, Lines::climbing(), module, None)
    }

    /// `kind`'s check placed as `hash`, dealt `drops`, its map edited in the
    /// order the seed edits it, with `field` after the stand-ins: the steps,
    /// the map and the hook's spots in it.
    pub(in crate::pickups) fn in_map(
        kind: &Kind,
        hash: u64,
        drops: &HashMap<u64, Dropped>,
        lines: Lines,
        module: &HashMap<u64, Vec<Op>>,
        field: Option<String>,
    ) -> (Steps, Byml, Vec<Spot>) {
        let romfs = dev_dump().unwrap();
        let gd = GameData::load(&romfs).unwrap();
        let checks: Vec<ItemCheck> = (kind.checks(&romfs).unwrap().into_iter())
            .filter(|c| c.hash == hash)
            .collect();
        let holders = picked::holders(&checks, drops, Links::apart());
        let steps =
            Steps::new(&checks, drops, lines, &holders, &gd, module, Links::apart()).unwrap();
        let seats = Seats::new(&checks, drops, lines, &gd, Links::apart()).unwrap();
        let mut doc = checks::load_banc(&romfs, &checks[0].file).unwrap();
        picked::place(&mut doc.root, &holders).unwrap();
        let seated = seats.place(&mut doc.root).unwrap();
        let stepped = steps.place(&mut doc.root).unwrap();
        assert!(seated || stepped, "{hash} placed nothing");
        let fields: Vec<String> = (moved(&checks, drops, lines, Links::apart()).iter())
            .map(|m| format!("{}.{}={}", m.hash, m.field, m.actor))
            .chain(field)
            .collect();
        checks::set_fields(&mut doc.root, &fields).unwrap();
        let copies = [steps.copies.as_slice(), &seats.pairs].concat();
        let spots =
            picked::spots(&MapName::of("FakeHill_Child"), &doc.root, &holders, &copies).unwrap();
        (steps, doc.root, spots)
    }

    use zootr_hook::Spot;

    /// Each step's placement in `root`: its gate and what it gives.
    fn at(root: &Byml, hash: u64, field: &str) -> (String, String) {
        let actors = checks::actors(root).unwrap();
        let mut found = actors.iter().filter(|a| hash_of(a) == Some(hash));
        let a = found
            .next()
            .unwrap_or_else(|| panic!("no placement {hash}"));
        assert!(found.next().is_none(), "{hash} placed twice");
        let gate = presence_of(a).unwrap();
        assert!(!gate.negated);
        let path: Vec<&str> = field.split('.').collect();
        let gives = match path[..] {
            [one] => checks::str_field(a, one),
            [outer, inner] => checks::str_field(&a.as_map().unwrap()[outer], inner),
            _ => None,
        };
        (gate.flag, gives.unwrap().to_owned())
    }

    /// Whether placement `a`'s Presence is read lazily.
    fn lazy(a: &Byml) -> bool {
        let presence = a.as_map().unwrap()["Presence"].as_map().unwrap();
        presence[field::IS_CHECK_LAZY.get()].as_bool().unwrap()
    }

    fn exp<'a>(steps: &'a Steps, name: &str) -> &'a [Op] {
        let e = steps.exps.iter().find(|(n, _)| n == name);
        &e.unwrap_or_else(|| panic!("no BoolExp {name}")).1
    }

    /// GameData keys an entry by its name's 32-bit hash, so a name of ours
    /// can land on one of the game's, and a seed that needs it can't be made.
    #[test]
    fn no_name_a_step_goes_by_is_taken_by_the_game() {
        let lines = Lines::widest(true);
        let dealt = (lines.all().map(|line| line[0].0)).chain(crate::ammo::NEEDS.map(|n| n.0));
        let longest = (dealt.filter_map(|item| shows::steps(item, lines)))
            .map(|steps| steps.len())
            .max()
            .unwrap();
        let mut names = Vec::new();
        for (n, check) in Check::ALL.iter().enumerate() {
            for k in 0..longest {
                let copies = [copy_hash(check.hash(), k), seat(check.hash(), k)];
                names.extend(copies.map(gate));
                for prefix in [stale::STEP, stale::HOVER_STEP] {
                    let stand_in = format!("{prefix}{n:03}_{k}");
                    names.extend([stale::exp(&stand_in), taken::flag(&stand_in)]);
                }
            }
        }
        for romfs in [Release::V100, Release::V111]
            .iter()
            .filter_map(|&r| dev_dump_of(r))
        {
            let gd = GameData::load(&romfs).unwrap();
            let clash: Vec<_> = names
                .iter()
                .filter(|n| gd.entry(murmur3(n)).is_some())
                .collect();
            assert!(clash.is_empty(), "{clash:?}");
        }
    }

    /// An eager gate on one that's off as Kokiri Forest loads crashes it.
    #[test]
    fn a_leafy_plants_steps_are_gated_lazily_and_a_ferns_eagerly() {
        if dev_dump().is_none() {
            return;
        }
        let plant = Check::KFNearHouseOfTwinsChildBush3.hash();
        let fern = Check::KFWeedingYardChildBush3.hash();
        for (bush, read_lazily) in [(plant, true), (fern, false)] {
            let (_, root, _) = placed(&BUSHES, bush, item::HOOKSHOT);
            let actors = checks::actors(&root).unwrap();
            for hash in [bush, copy_hash(bush, 1)] {
                let a = actors.iter().find(|a| hash_of(a) == Some(hash)).unwrap();
                assert_eq!(lazy(a), read_lazily, "{hash}");
            }
        }
    }

    #[test]
    fn a_pot_dealt_the_hookshot_drops_each_level_from_a_placement_of_its_own() {
        if dev_dump().is_none() {
            return;
        }
        let (steps, root, spots) = placed(&POTS, POT, item::HOOKSHOT);
        let copy = copy_hash(POT, 1);
        assert_eq!(steps.copies, [(POT, copy)]);
        let drop = "Dynamic.Drop__DropActor";
        let (gate, hookshot) = at(&root, POT, drop);
        let (copy_gate, longshot) = at(&root, copy, drop);
        assert_eq!(gate, format!("Rando_Step_{POT}"));
        assert_eq!(copy_gate, format!("Rando_Step_{copy}"));
        assert!(hookshot.starts_with(stale::STEP) && hookshot.ends_with("_0"));
        assert_eq!(
            longshot,
            format!("{}1", hookshot.strip_suffix('0').unwrap())
        );
        // Each stands only until the pot's drop is picked up.
        let picked = Op::Exp(murmur3(picked::got(POT)));
        for gate in [&gate, &copy_gate] {
            assert!(exp(&steps, gate).ends_with(&[picked, Op::Not, Op::And]));
        }
        // Each stand-in's drop stays only while it's the one the pot gives.
        let shows = |level: usize| {
            shows::steps(item::HOOKSHOT, crate::progressive::Lines::climbing()).unwrap()[level]
                .1
                .clone()
        };
        assert_eq!(exp(&steps, &stale::exp(&hookshot)), shows(0));
        assert_eq!(exp(&steps, &stale::exp(&longshot)), shows(1));
        assert!(steps.need.steps);
        // A take of either drop ticks the pot's flag.
        assert_eq!(spots.len(), 2);
        assert!(spots.iter().all(|s| s.flag == murmur3(picked::flag(POT))));
        assert_ne!(spots[0].name, spots[1].name);
        assert_eq!(spots[0].at, spots[1].at);
    }

    #[test]
    fn a_thiefs_key_steps_stand_by_their_step_once_she_falls() {
        let Some(romfs) = dev_dump() else { return };
        let key = FORTRESS_KEYS.checks(&romfs).unwrap()[0].clone();
        let vanilla = checks::load_banc(&romfs, &key.file).unwrap();
        let actors = checks::actors(&vanilla.root).unwrap();
        let holder = actors.iter().find(|a| hash_of(a) == Some(key.hash));
        let own = presence_of(holder.unwrap()).unwrap().flag;
        let (steps, root, _) = placed(&FORTRESS_KEYS, key.hash, item::HOOKSHOT);
        for hash in [key.hash, copy_hash(key.hash, 1)] {
            let actors = checks::actors(&root).unwrap();
            let a = actors.iter().find(|a| hash_of(a) == Some(hash)).unwrap();
            // Every step lies where she falls, so each stands only while
            // it's the step given, and only once she has fallen.
            assert_eq!(presence_of(a).unwrap().flag, fallen(hash), "{hash}");
            assert!(!lazy(a), "{hash} isn't watched live");
            let own = Op::Bool(murmur3(&own));
            let shown = exp(&steps, &fallen(hash));
            assert!(shown.contains(&own), "{hash} stands before she falls");
            let step = exp(&steps, &gate(hash));
            assert!(
                step.iter().all(|op| shown.contains(op)),
                "{hash} stands on another step"
            );
            // Her call reads the step's BoolExp before she falls.
            assert!(!step.contains(&own), "{hash} waits on her fall");
        }
        // Each step goes by its own name, which her call names it by.
        let name = |root: &Byml, hash| {
            let actors = checks::actors(root).unwrap();
            let a = actors.iter().find(|a| hash_of(a) == Some(hash)).unwrap();
            checks::str_field(a, "Name").unwrap().to_owned()
        };
        let key_name = name(&vanilla.root, key.hash);
        assert_eq!(name(&root, key.hash), key_name);
        let copy = copy_hash(key.hash, 1);
        assert_eq!(name(&root, copy), shows::instance(&key_name, 1));
    }

    #[test]
    fn ammo_drops_a_floor_rupee_until_link_owns_what_fires_it() {
        if dev_dump().is_none() {
            return;
        }
        let arrows = crate::ammo::NEEDS[1].0;
        let (steps, root, _) = placed(&POTS, POT, arrows);
        let drop = "Dynamic.Drop__DropActor";
        let (_, rupee) = at(&root, POT, drop);
        let (_, bundle) = at(&root, copy_hash(POT, 1), drop);
        assert_eq!(rupee, crate::known::item::OBJ_RUPEE_RED.get());
        assert!(bundle.starts_with(stale::STEP));
        // Only a built stand-in reads a BoolExp of its own.
        assert!(!steps.exps.iter().any(|(n, _)| *n == stale::exp(&rupee)));
        exp(&steps, &stale::exp(&bundle));
    }

    #[test]
    fn a_gold_skulltula_holding_loose_arrows_shows_a_red_rupee_until_link_has_a_bow() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        // A Gold Skulltula in the Deku Tree.
        let skulltula = Check::DekuTreeB1GSBasementBackRoom.hash();
        let arrows = item::OBJ_ARROW_BUNDLE_SMALL;
        let checks: Vec<ItemCheck> = (SKULLTULAS.checks(&romfs).unwrap().into_iter())
            .filter(|c| c.hash == skulltula)
            .collect();
        let drops = HashMap::from([(skulltula, Dropped::from(arrows))]);
        let moved = moved(
            &checks,
            &drops,
            crate::progressive::Lines::climbing(),
            Links::apart(),
        );
        let shown: Vec<_> = moved.iter().map(|m| m.item).collect();
        assert_eq!(shown, [crate::ammo::without(Default::default()), arrows]);
        // Each step hovers, as the token does.
        assert!(moved.iter().all(|m| m.actor.starts_with(stale::HOVER_STEP)));
    }

    #[test]
    fn a_rock_holding_one_bomb_drops_a_red_rupee_until_link_has_a_bomb_bag() {
        if dev_dump().is_none() {
            return;
        }
        // A shuffled rock outside Mido's house and a rock that holds a Bomb
        // in the unshuffled game, on Death Mountain Trail.
        for rock in [
            Check::KFRockCircleChildRock3.hash(),
            Placement::DMTAboveSignpostsLateRock2.hash(),
        ] {
            let (_, root, _) = placed(&ROCKS, rock, item::OBJ_BOMB);
            let (_, rupee) = at(&root, rock, super::super::DROP);
            let (_, bomb) = at(&root, copy_hash(rock, 1), super::super::DROP);
            assert_eq!(rupee, item::OBJ_RUPEE_RED.get());
            assert_eq!(bomb, item::OBJ_BOMB.get());
        }
    }

    #[test]
    fn a_lying_heart_piece_dealt_a_level_stands_until_picked() {
        if dev_dump().is_none() {
            return;
        }
        let (steps, root, spots) = placed(&FREESTANDING, PIECE, item::HOOKSHOT);
        let (gate, hookshot) = at(&root, PIECE, "Gyaml");
        let (_, longshot) = at(&root, copy_hash(PIECE, 1), "Gyaml");
        assert_eq!(gate, format!("Rando_Step_{PIECE}"));
        assert_ne!(hookshot, longshot);
        // Its get turns its own gate off: read lazily, that took the
        // piece away mid-get and froze Link (#1769).
        let actors = checks::actors(&root).unwrap();
        for hash in [PIECE, copy_hash(PIECE, 1)] {
            let a = actors.iter().find(|a| hash_of(a) == Some(hash)).unwrap();
            assert!(!lazy(a), "{hash} is read lazily");
        }
        let picked = Op::Exp(murmur3(picked::got(PIECE)));
        assert!(exp(&steps, &gate).ends_with(&[picked, Op::Not, Op::And]));
        assert_eq!(spots.len(), 2);
        let row = crate::spots::Spot {
            hash: PIECE,
            holder: crate::known::item::OBJ_HEART_PIECE.get().into(),
            item: item::HOOKSHOT.get().into(),
            ..Default::default()
        };
        assert_eq!(picked::flag_at(&row), Some(picked::flag(PIECE)));
    }

    /// A copy the module can't be handed a node for stands while the module
    /// itself would have made its holder, beside its rung and the not-picked
    /// term. A holder with no such gate gains nothing.
    #[test]
    fn a_step_at_a_module_made_holder_waits_on_the_module_too() {
        if dev_dump().is_none() {
            return;
        }
        // What Gohma's room's module waits on, as `super::nodes::gates` reads
        // it for her heart container.
        let awaits = vec![Op::Bool(murmur3(flag::GOHMA_DEFEAT_BOSS))];
        let module = HashMap::from([(PIECE, awaits.clone())]);
        let (steps, _, _) = placed_at(&FREESTANDING, PIECE, item::HOOKSHOT, &module);
        let picked = Op::Exp(murmur3(picked::got(PIECE)));
        for hash in [PIECE, copy_hash(PIECE, 1)] {
            let read = exp(&steps, &gate(hash));
            assert_eq!(&read[..awaits.len()], awaits.as_slice(), "{hash}");
            // Its rung and the not-picked term stand behind the module's,
            // joined to it by the And the module's term adds.
            assert!(
                read.ends_with(&[picked, Op::Not, Op::And, Op::And]),
                "{hash}"
            );
        }
        // Nothing unreadable, nothing gained: the same steps without a module.
        let (bare, _, _) = placed(&FREESTANDING, PIECE, item::HOOKSHOT);
        let bare = exp(&bare, &gate(PIECE));
        let gained = exp(&steps, &gate(PIECE)).len() - bare.len();
        assert_eq!(gained, awaits.len() + 1, "the term and the And joining it");
        assert!(!bare.contains(&awaits[0]));
    }
}
