//! The Goron City spinning pot's heart piece as a check (EIE).
//!
//! The pot makes its prize as the map loads, from the heart piece slot of
//! its own holder, and drops it on the heart piece face. Its own code sets
//! the pot's Bool once that held prize is taken, and stops dropping it
//! after (`main` 0x26eec90, 0x26ee010). A world pickup in the slot drops,
//! but one whose take plays no get never sets the Bool and comes back on
//! every load (Mac, 2026-11-21). So the slot holds a stand-in built on the
//! heart piece's own actor, whose every take plays one: taken by a touch, it
//! set the Bool and stayed gone after a reload (played 2026-12-28). The drop
//! scene binds the piece by name, so it names the stand-in too.
//!
//! An item shown a step at a time has a stand-in per step. The slot names
//! the first, and the hook holds the one Link would get (`zootr-hook`'s
//! `game/pot.rs`) by the pot's keyed line ([`line`]). The drop scene can't
//! bind an actor picked as it runs, so from the piece on it has a run per
//! step, each behind its step's gate.

use std::collections::HashMap;

use anyhow::{Context, Result, bail};
use ounce_formats::{Actor, Byml, BymlDoc, EventKind, Flowchart, Value};
use ounce_romfs::{ActorPack, ModBuilder, Romfs, pack_path};
use zootr_hook::GORON_POT as NEW;

use crate::actors;
use crate::actors::Tables;
use crate::checks::{self, Dropped};
use crate::flows::{self, GAME_DATA, IS_BOOL, Model, Rewrites, string};
use crate::gamedata::Op;
use crate::heights::Role;
use crate::known::{FlowName, ItemName, entry, field, scene};
use crate::made::Items;
use crate::progressive::Lines;
use crate::standins::{self, StandIn};
use crate::{ammo, low, shows};

pub use crate::holders::goron_pot::*;

/// The scene that drops the piece, binding it by name.
const DROP: &FlowName = scene::GORON_0045;
/// A flow asking a Bool, as the scene's gates are asked.
const ASKS: &FlowName = crate::steps::BANC;
/// The pot's own parameters, and how far off the scene's spot it lays a
/// dropped prize after a load: nowhere, as its file leaves it out.
const PARAMETERS: &str = "GoronLargePotParameter";
const LAID: &str = "HeartPieceDropPosOffset";

/// The stand-in for step `k` of what the pot drops. Step 0's is the one
/// the slot names.
fn stand_in(k: usize) -> String {
    match k {
        0 => NEW.to_owned(),
        k => format!("{NEW}{k}"),
    }
}

/// The BoolExp that's true while Link would get step `k`.
fn gate(k: usize) -> String {
    format!("Rando_GoronPot_{k}")
}

/// What the pot drops when that isn't its heart piece.
fn dealt(drops: &HashMap<u64, Dropped>) -> Option<&ItemName> {
    Some(checks::item_at(drops, HASH.hash(), PIECE)).filter(|&item| item != PIECE)
}

/// Each step of what the pot drops past its first, by its number, with the
/// program that's true while Link would get it.
fn later_steps(drops: &HashMap<u64, Dropped>, lines: Lines) -> Vec<(usize, Vec<Op>)> {
    let steps = dealt(drops).and_then(|item| shows::steps(item, lines));
    let steps = steps.into_iter().flatten().enumerate().skip(1);
    steps.map(|(k, (_, program))| (k, program)).collect()
}

/// The BoolExps the drop scene picks its step by.
pub fn exps(drops: &HashMap<u64, Dropped>, lines: Lines) -> Vec<(String, Vec<Op>)> {
    let steps = later_steps(drops, lines).into_iter();
    steps.map(|(k, program)| (gate(k), program)).collect()
}

/// The hook's keyed line for what the pot drops, when that's shown a step
/// at a time: each step's stand-in, with the pouch name owning it means.
pub fn line(drops: &HashMap<u64, Dropped>, lines: Lines) -> Option<Vec<(String, String)>> {
    let item = dealt(drops)?;
    if let Some(line) = ammo::line(item, lines) {
        // The red rupee's, each supply's Link can be low on, then the
        // ammo's at every level that fires it.
        let fired = line.into_iter().skip(1).map(|(_, pouch)| pouch);
        let supplies = low::supplies(lines).map(|(_, pouch)| pouch.to_owned());
        let ammo = 1 + low::supplies(lines).count();
        let above: Vec<_> = (supplies.enumerate().map(|(i, pouch)| (i + 1, pouch)))
            .chain(fired.map(|pouch| (ammo, pouch)))
            .collect();
        let bottom = (0, above.first()?.1.clone());
        let steps = [bottom].into_iter().chain(above);
        return Some(steps.map(|(k, pouch)| (stand_in(k), pouch)).collect());
    }
    let levels = lines.climbs(item)?.iter().enumerate();
    Some(
        levels
            .map(|(k, (_, pouch))| (stand_in(k), pouch.to_string()))
            .collect(),
    )
}

/// How far each step of what the pot drops rises over the piece's spot, so
/// its lowest point meets the piece's. The scene and the pot set the prize
/// down by its origin, and the pose it lies in tips a long one into the
/// ground (the maintainer, 2026-12-17).
fn rises(romfs: &Romfs, tables: &Tables, item: &ItemName, items: &Items) -> Result<Vec<f32>> {
    let piece = ActorPack::load(romfs, PIECE)?;
    let rise = |item: &ItemName| {
        let item = items.pack(romfs, item)?;
        let pose = standins::pose(&tables.actor, &item, Role::Rest)?;
        standins::placed_rise(tables, Some(&piece), &piece, &item, Some(&pose))
    };
    shown(item, items).into_iter().map(rise).collect()
}

/// What the pot shows for `item`, a step at a time.
fn shown<'a>(item: &'a ItemName, items: &Items) -> Vec<&'a ItemName> {
    match shows::steps(item, Lines::of(items)) {
        Some(steps) => steps.into_iter().map(|(step, _)| step).collect(),
        None => vec![item],
    }
}

/// Have the pot drop what the seed deals it, as a stand-in built on the
/// heart piece, one per step of an item shown a step at a time.
pub fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    drops: &HashMap<u64, Dropped>,
    items: &Items,
) -> Result<()> {
    let Some(item) = dealt(drops) else {
        return Ok(());
    };
    for (k, shown) in shown(item, items).into_iter().enumerate() {
        StandIn {
            name: &stand_in(k),
            template: ActorPack::load(romfs, PIECE)?,
            item: items.pack(romfs, shown)?,
            glint: None,
            price: None,
            // The spots it's set down on rise, not its body ([`rises`]).
            stand: standins::Stand::Body,
            display: false,
        }
        .build(builder, tables)
        .with_context(|| format!("the Goron pot's stand-in for {shown}"))?;
    }
    // One spot for every step: the tallest's, so none sinks.
    let rise = rises(romfs, tables, item, items)?.into_iter();
    hold(romfs, builder, rise.fold(f32::MIN, f32::max))
}

/// Name the stand-ins in the drop scene, when the seed deals the pot
/// something else.
pub fn rename(rewrites: &mut Rewrites, drops: &HashMap<u64, Dropped>, items: &Items) -> Result<()> {
    let romfs = rewrites.romfs();
    let Some(item) = dealt(drops) else {
        return Ok(());
    };
    let asks = flows::timeline(romfs, ASKS)?;
    let asks = Model::first(&asks, IS_BOOL)?.asking(flows::IS_EXP);
    // The seed writes these rows only after its flows.
    let mut tables = Tables::load(romfs)?;
    items.copied_rows(&mut tables)?;
    let rises = rises(romfs, &tables, item, items)?;
    rewrites.edit(DROP, |flow| bind(flow, &asks, &rises))
}

/// Bind the stand-ins wherever `flow` binds the heart piece: its actor, and
/// the params naming it. Each step past the first gets a run of its own
/// from the piece's first event on, behind its gate, asked as `asks` does.
/// Each step's spot rises by its own of `rises`.
fn bind(flow: &mut Flowchart, asks: &Model, rises: &[f32]) -> Result<()> {
    let piece = (flow.actors.iter()).position(|a| a.name == **PIECE);
    let piece = piece.with_context(|| format!("{} has no {PIECE}", flow.name))?;
    let first = flows::only(flow, (PIECE, entry::EVENT_WARP_TO_TARGET_POS_AND_ROT))?;
    let into = flow.links_to(first);
    let mut head = first;
    if rises.len() > 1 {
        // Only one step's is there, and the scene would make the others.
        flows::only_if_there(&mut flow.actors[piece])?;
    }
    for (k, &rise) in rises.iter().enumerate().skip(1) {
        // Its own actor, with the piece's actions, which the copies name
        // by their place among them.
        let own = flow.actors.len() as u16;
        flow.actors.push(Actor {
            name: stand_in(k),
            ..flow.actors[piece].clone()
        });
        let swap = |a| if a == piece as u16 { own } else { a };
        let copies = flows::copy_run(flow, Some(first), &swap);
        for &copy in copies.values() {
            name(&mut flow.events[copy as usize].kind, &stand_in(k))?;
        }
        raise(&mut flow.events[copies[&first] as usize].kind, rise)?;
        let gate = [(GAME_DATA, string(&gate(k)))];
        head = asks.ask(flow, gate, copies[&first], head)?;
    }
    raise(&mut flow.events[first as usize].kind, rises[0])?;
    flow.actors[piece].name = NEW.into();
    for event in &mut flow.events {
        name(&mut event.kind, NEW)?;
    }
    flow.link_all(into, Some(head))
}

/// Raise the spot `warp` sets an actor down on by `by`.
fn raise(warp: &mut EventKind, by: f32) -> Result<()> {
    let EventKind::Action { params, .. } = warp else {
        bail!("{DROP} sets the piece down with no action");
    };
    match flows::held_mut(params, field::POSITION.get()) {
        Some(Value::Float(at)) if at.len() == 3 => at[1] += by,
        _ => bail!("{DROP} sets the piece down on no spot"),
    }
    Ok(())
}

/// Name `to` wherever `event` names the heart piece.
fn name(event: &mut EventKind, to: &str) -> Result<()> {
    let EventKind::Action { params, .. } = event else {
        return Ok(());
    };
    if flows::param(params, field::ACTOR_NAME.get()) == Some(PIECE) {
        flows::set(params, field::ACTOR_NAME.get(), string(to))?;
    }
    Ok(())
}

/// Name the stand-in in the pot's heart piece slot, and raise the spot the
/// pot lays it on by `rise`.
fn hold(romfs: &Romfs, builder: &mut ModBuilder, rise: f32) -> Result<()> {
    let pack = ActorPack::load(romfs, POT)?;
    let path = actors::path_of(&pack, field::ACTOR_HOLDER_REF)?;
    let old = actors::raw(&pack, &path)?;
    let new = held(&old)?;
    actors::rewrite(builder, &pack, [(path, old, new), laid(&pack, rise)?])
}

/// The pot's parameters file, laying a dropped prize `rise` over the
/// piece's spot.
fn laid(pack: &ActorPack, rise: f32) -> Result<actors::Edit> {
    let table = actors::path_of(pack, field::GAME_PARAMETER_TABLE_REF)?;
    let file = actors::component(&actors::resolved(pack, &table)?, PARAMETERS);
    let path = pack_path(&file.with_context(|| format!("{POT} has no {PARAMETERS}"))?);
    let old = actors::raw(pack, &path)?;
    let mut doc = BymlDoc::parse(&old)?;
    let off = [("X", 0.0), ("Y", rise), ("Z", 0.0)].map(|(k, v)| (k.into(), Byml::Float(v)));
    (doc.root.as_mut_map()?).insert(LAID.into(), Byml::Map(off.into_iter().collect()));
    Ok((path, old, doc.to_binary()))
}

/// The pot's holder file `old`, its heart piece slot naming the stand-in.
fn held(old: &[u8]) -> Result<Vec<u8>> {
    let mut doc = BymlDoc::parse(old)?;
    let slot = (doc.root.as_mut_map()?)
        .get_mut(&**field::ACTOR_HOLD_SETTINGS)
        .and_then(|s| s.as_mut_map().ok())
        .and_then(|s| s.get_mut(&**field::PRIZE_HEART_PIECE))
        .with_context(|| format!("{POT} has no {}", field::PRIZE_HEART_PIECE))?;
    slot.as_mut_map()?
        .insert(field::ACTOR.get().into(), actors::pouch_actor(NEW));
    Ok(doc.to_binary())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actors::row;
    use crate::foreign::{Foreign, Owner};
    use crate::game::dev_dump;
    use crate::known::item;
    use crate::settings::{NewGame, Setting, Words};

    #[test]
    fn the_slot_names_the_stand_in() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let pack = ActorPack::load(&romfs, POT).unwrap();
        let path = actors::path_of(&pack, field::ACTOR_HOLDER_REF).unwrap();
        let new = held(&actors::raw(&pack, &path).unwrap()).unwrap();
        let doc = BymlDoc::parse(&new).unwrap();
        let slot = &doc.root.as_map().unwrap()[&**field::ACTOR_HOLD_SETTINGS]
            .as_map()
            .unwrap()[&**field::PRIZE_HEART_PIECE];
        let actor = slot.as_map().unwrap()[field::ACTOR.get()]
            .as_string()
            .unwrap();
        assert!(actor.contains(&format!("/{NEW}.")), "{actor}");
    }

    #[test]
    fn the_pot_lays_the_prize_as_high_as_the_scene_does() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let pack = ActorPack::load(&romfs, POT).unwrap();
        let (path, old, new) = laid(&pack, 0.25).unwrap();
        assert!(path.contains(PARAMETERS));
        let root = |data: &[u8]| BymlDoc::parse(data).unwrap().root;
        let (old, mut new) = (root(&old), root(&new));
        let off = new.as_mut_map().unwrap().remove(LAID).unwrap();
        assert_eq!(new, old);
        let off = off.as_map().unwrap();
        let off = ["X", "Y", "Z"].map(|axis| off[axis].as_float().unwrap());
        assert_eq!(off, [0.0, 0.25, 0.0]);
    }

    #[test]
    fn the_drop_scene_binds_the_stand_in() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let flow = scene(&romfs, item::BOOMERANG);
        assert!(flow.actors.iter().any(|a| a.name == NEW));
        assert!(!flow.actors.iter().any(|a| a.name == **PIECE));
        assert!(flows::running(&flow, flows::IS_EXP).is_empty());
        assert_eq!(bound(&flow, flow.entry_points[0].main), [NEW]);
    }

    fn deal(item: &ItemName) -> HashMap<u64, Dropped> {
        HashMap::from([(HASH.hash(), Dropped::from(item))])
    }

    fn climbing() -> NewGame {
        NewGame {
            on: Words::of([Setting::ProgressiveItems]),
            ..NewGame::default()
        }
    }

    /// The drop scene of a seed that deals the pot `item`, read back.
    fn scene(romfs: &Romfs, item: &ItemName) -> Flowchart {
        let mut rewrites = Rewrites::new(romfs);
        rename(&mut rewrites, &deal(item), &Items::new(&climbing(), &[])).unwrap();
        rewrites.flow(DROP).unwrap()
    }

    /// The pieces and stand-ins the events from `start` on act on or name.
    fn bound(flow: &Flowchart, start: Option<u16>) -> Vec<String> {
        let mut names = std::collections::BTreeSet::new();
        for e in flows::runs_itself(flow, start) {
            if let EventKind::Action { actor, params, .. } = &flow.events[e as usize].kind {
                names.insert(flow.actor_of(*actor).name.clone());
                names.extend(flows::param(params, field::ACTOR_NAME.get()).map(str::to_owned));
            }
        }
        names.retain(|n| n.starts_with(NEW) || **n == **PIECE);
        names.into_iter().collect()
    }

    #[test]
    fn the_drop_scene_has_a_run_per_step_behind_its_gate() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        for (item, steps) in [
            (item::HOOKSHOT, 2),
            (item::BOMB_BAG_SMALL, 3),
            (item::T_BOX_ARROW_BUNDLE_SMALL, 2),
        ] {
            let flow = scene(&romfs, item);
            let asks = flows::running(&flow, flows::IS_EXP);
            assert_eq!(asks.len(), steps - 1, "{item}");
            let mut last = None;
            for at in asks {
                let EventKind::Switch { params, cases, .. } = &flow.events[at as usize].kind else {
                    unreachable!("a query is a switch");
                };
                let k = (1..steps).find(|&k| flows::param(params, GAME_DATA) == Some(&gate(k)));
                assert_eq!(bound(&flow, Some(cases[0].1)), [stand_in(k.unwrap())]);
                // With no gate true, the last question falls to step 0's.
                last = last.or(Some(cases[1].1));
            }
            assert_eq!(bound(&flow, last), [NEW], "{item}");
            let all: Vec<String> = (0..steps).map(stand_in).collect();
            assert_eq!(bound(&flow, flow.entry_points[0].main), all, "{item}");
            for a in flow.actors.iter().filter(|a| a.name.starts_with(NEW)) {
                let made = flows::int(&a.params, field::EVENT_MEMBER_CREATE_METHOD.get());
                assert_eq!(made, Some(flows::IF_THERE), "{}", a.name);
            }
            // Every action a copy names is one its own actor has.
            for e in &flow.events {
                if let EventKind::Action { actor, action, .. } = &e.kind {
                    assert!((*action as usize) < flow.actor_of(*actor).actions.len());
                }
            }
        }
    }

    /// The Hookshot's pose hangs it a quarter of a metre under its origin,
    /// the Boomerang's hardly at all (seen in the ground, 2026-12-17).
    #[test]
    fn a_prize_is_set_down_as_high_as_its_pose_reaches_under_it() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let heights = |flow: &Flowchart| -> Vec<f32> {
            let events = flows::runs_itself(flow, flow.entry_points[0].main).into_iter();
            let spots = events.filter_map(|e| match &flow.events[e as usize].kind {
                EventKind::Action { actor, params, .. } => {
                    let set_down = flow.actor_of(*actor).name.starts_with(NEW);
                    let spot = flows::held(params, field::POSITION.get());
                    match spot.filter(|_| set_down) {
                        Some(Value::Float(at)) => Some(at[1]),
                        _ => None,
                    }
                }
                _ => None,
            });
            let mut spots: Vec<f32> = spots.collect();
            spots.sort_by(f32::total_cmp);
            spots
        };
        let tables = Tables::load(&romfs).unwrap();
        for (item, steps) in [(item::BOOMERANG, 1), (item::HOOKSHOT, 2)] {
            let mut rises = rises(&romfs, &tables, item, &Items::new(&climbing(), &[])).unwrap();
            assert_eq!(rises.len(), steps, "{item}");
            rises.sort_by(f32::total_cmp);
            let set: Vec<f32> = rises.iter().map(|rise| 99.0 + rise).collect();
            assert_eq!(heights(&scene(&romfs, item)), set, "{item}");
        }
        let long = rises(
            &romfs,
            &tables,
            item::HOOKSHOT,
            &Items::new(&climbing(), &[]),
        )
        .unwrap();
        assert!(long.iter().all(|r| (0.2..0.3).contains(r)), "{long:?}");
        let flat = rises(
            &romfs,
            &tables,
            item::BOOMERANG,
            &Items::new(&climbing(), &[]),
        )
        .unwrap()[0];
        assert!(flat.abs() < 0.05, "{flat}");
    }

    /// Link stood on a prize with the heart piece's own body, and it stayed
    /// where it was (played 2026-12-28).
    #[test]
    fn the_prize_is_taken_as_a_heart_piece_is() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-goron-pot");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        let new_game = climbing();
        let items = Items::new(&new_game, &[]);
        let drops = deal(item::BOOMERANG);
        write(&romfs, &mut builder, &mut tables, &drops, &items).unwrap();
        standins::touch::write(&romfs, &mut builder).unwrap();
        let param = |name: &str| builder.pack(name).unwrap().param().unwrap();
        let (prize, piece) = (param(NEW), param(PIECE));
        for key in [
            field::ATTENTION_SENDER_REF,
            field::LIFTABLE_REF,
            field::AI_INFO_REF,
            field::BLACKBOARD_REF,
            actors::PHYSICS,
        ] {
            let taken = actors::component(&piece, key);
            assert_eq!(actors::component(&prize, key), taken, "{key}");
        }
    }

    /// The seed's own items too, which have no row until they're written.
    #[test]
    fn every_level_of_every_line_has_a_height_to_rise_by() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let new_game = climbing();
        let tables = Tables::load(&romfs).unwrap();
        for &(level, _) in crate::progressive::LINES.into_iter().flatten() {
            let rises = rises(&romfs, &tables, level, &Items::new(&new_game, &[]));
            let rises = rises.unwrap_or_else(|e| panic!("{level}: {e:#}"));
            assert!(
                rises.iter().all(|r| (-0.1..0.6).contains(r)),
                "{level}: {rises:?}"
            );
        }
    }

    /// A trap or another player's item has no row while the scene is
    /// written: a seed dealing the pot a trap dressed as a medallion failed.
    #[test]
    fn a_copy_of_any_item_rises_as_it_does_once_its_rows_are_written() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let new_game = climbing();
        let mut game = Tables::load(&romfs).unwrap();
        let pool = (crate::item_names::named())
            .filter(|i| *i != crate::ice_traps::POOLED && row(&game.actor, i).is_ok());
        let foreign: Vec<Foreign> = (pool.enumerate())
            .map(|(k, shows)| Foreign {
                actor: ItemName::of(&format!("FakeCopy{k}")),
                shows,
                model: None,
                owner: Owner::Player {
                    item: "Fake Item".into(),
                    player: "FakePlayer".into(),
                    progression: false,
                },
            })
            .collect();
        let items = Items::new(&new_game, &foreign);
        items.copied_rows(&mut game).unwrap();
        let dir = scratch::dir("zootr-goron-pot-copies");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut written = Tables::load(&romfs).unwrap();
        let songs = foreign.iter().map(|f| &f.shows);
        crate::notes::write(&romfs, &mut builder, &mut written, songs).unwrap();
        let modes = crate::keys::KeyModes::of(&new_game);
        crate::foreign::write(&romfs, &mut builder, &mut written, &foreign, &modes).unwrap();
        for copy in &foreign {
            let rise = |tables| rises(&romfs, tables, &copy.actor, &items);
            let scene = rise(&game).unwrap_or_else(|e| panic!("{}: {e:#}", copy.shows));
            assert_eq!(scene, rise(&written).unwrap(), "{}", copy.shows);
        }
    }

    #[test]
    fn freestanding_deals_it_and_the_tracker_knows_its_flag() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let dealt = |freestanding: bool| {
            let new_game = NewGame {
                on: Words::of(freestanding.then_some(Setting::Freestanding)),
                ..NewGame::default()
            };
            let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
            checks.iter().any(|c| c.hash == HASH)
        };
        assert!(dealt(true));
        assert!(!dealt(false));
        assert_eq!(flag_at(HASH.hash()), Some(TAKEN.to_string()));
        assert_eq!(flag_at(HASH.hash() + 1), None);
    }

    #[test]
    fn the_shuffle_takes_it_with_any_item() {
        needs_names!();
        let open = crate::narrowing::Let::of(&NewGame::default());
        assert!(crate::narrowing::shuffleable(&check(), open));
        // A key copy is what a holder may refuse.
        let copy = crate::keys::ring(crate::dungeon::Dungeon::BottomOfTheWell);
        assert!(crate::narrowing::allowed(&check(), &copy));
    }

    /// The hook holds the stand-in of the step `shows::steps` shows, and the
    /// scene has a gate for each past the first.
    #[test]
    fn each_step_has_a_level_in_the_hooks_line_and_a_gate() {
        needs_names!();
        let held = |item: &ItemName, owned: &[&str]| {
            let line = line(&deal(item), Lines::climbing()).unwrap();
            let level = line.iter().rposition(|(_, p)| owned.contains(&p.as_str()));
            let next = level.map_or(0, |i| (i + 1).min(line.len() - 1));
            line[next].0.clone()
        };
        let (hook, long) = (item::HOOKSHOT, item::LONGSHOT);
        for dealt in [hook, long] {
            assert_eq!(held(dealt, &[]), NEW);
            assert_eq!(held(dealt, &[hook]), stand_in(1));
            assert_eq!(held(dealt, &[long]), stand_in(1));
            assert_eq!(exps(&deal(dealt), Lines::climbing()).len(), 1);
        }
        let arrows = item::T_BOX_ARROW_BUNDLE_SMALL;
        assert_eq!(held(arrows, &[]), NEW);
        assert_eq!(
            held(arrows, &[&ammo::owns_exp(item::RANGE_BOW)]),
            stand_in(1)
        );
    }

    #[test]
    fn an_item_shown_one_way_needs_no_line_or_gate() {
        needs_names!();
        let single = Lines {
            progressive: false,
            ..Lines::climbing()
        };
        for (item, lines) in [
            (item::BOOMERANG, Lines::climbing()),
            (item::HOOKSHOT, single),
            (PIECE, Lines::climbing()),
        ] {
            assert_eq!(line(&deal(item), lines), None, "{item}");
            assert!(exps(&deal(item), lines).is_empty(), "{item}");
        }
    }
}
