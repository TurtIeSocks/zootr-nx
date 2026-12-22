//! The Kakariko gate open while Link holds Zelda's Letter, shown to its
//! guard or not (the `kakariko-gate-letter` preset).
//!
//! Showing the letter sets [`SHOWN`], moves the Stone of Fire quest on, which
//! is what the gate itself reads, and opens the Mask Shop. Here a new game
//! starts that quest past the gate, as Open Kakariko Gate does, and all
//! that read either read [`letter`]: the gate, the guards, the market and
//! the Mask Shop. Showing it still works, and changes nothing more.

use anyhow::{Context, Result, ensure};
use ounce_formats::ainb::{File, Graph, Value};
use ounce_formats::{Byml, Flowchart};
use ounce_romfs::{ModBuilder, Romfs};

use crate::flows::{self, Rewrites};
use crate::gamedata::{self, IS_GET};
use crate::graphs::{link_from, logic, node};
use crate::known::{Name, field, flag, flow, item, map};
use crate::settings::{Setting, Words};

/// Set once the guard has seen the letter.
const SHOWN: &Name = flag::NPC_HYLIA_SOLDIER_003_GATE_OPEN;

/// The gate's two shutters, each with the output of the quest's step that
/// makes it, and whether Link has the letter while it stands: the raised
/// one with it, the shut one without.
const SHUTTERS: [(&Name, &Name, bool); 2] = [
    (
        map::KAKARIKO_VILLAGE_CHILD_GATE_CLOSE_PREFAB_6B8B,
        flag::IS_AFTER,
        true,
    ),
    (
        map::KAKARIKO_VILLAGE_CHILD_OPEN_GATE_PREFAB_1FCC,
        field::IS_BEFORE,
        false,
    ),
];

/// The market's graphs that read [`SHOWN`].
const GRAPHS: [&Name; 5] = [
    map::HRL_MARKET_CHILD_DOG_PREFAB_7574,
    map::MARKET_CHILD_PREFAB_0A39,
    map::MARKET_CHILD_PREFAB_7C39,
    map::MARKET_CHILD_PREFAB_7DCB,
    map::MARKET_CHILD_PREFAB_F3A2,
];

/// The one the shutters' new nodes are copied from: a Bool, and the node that
/// turns one round.
const MODEL: &Name = map::MARKET_CHILD_PREFAB_7C39;

/// The flows that ask for [`SHOWN`].
const FLOWS: [&Name; 6] = [
    flow::DISPLAY_SHOP,
    flow::GET_STONE_OF_FIRE,
    flow::NPC_HYLIA_018_SHOP_CHILD,
    flow::NPC_HYLIA_031_CHILD,
    flow::NPC_HYLIA_SOLDIER_002,
    flow::NPC_HYLIA_SOLDIER_003,
];

const ASKS: (&Name, &Name) = (field::GAME_DATA_ACTOR, flow::EVENT_QUERY_IS_GAME_DATA_BOOL);
const HOLDS: &Name = field::HOLD_GAME_DATA_GET_BOOL_SIMPLE;
const HOLDS_NAME: &Name = field::GAME_DATA_NAME_BOOL;
const BOOL: &str = "Bool";

/// Set once Link has the letter, and still after he hands it over.
fn letter() -> String {
    format!("{IS_GET}.{}", item::ZELDA_LETTER)
}

/// Whether the letter decides the gate: with Open Kakariko Gate on as well
/// it stands open from the start.
pub fn decides(on: &Words) -> bool {
    on.has(Setting::KakarikoGateLetter) && !on.has(Setting::KakarikoGate)
}

/// Every BoolExp on [`SHOWN`] reads the letter: the Mask Shop's.
pub fn game_data(root: &mut Byml) -> Result<()> {
    let read = gamedata::read_instead(root, SHOWN, &letter())?;
    ensure!(read > 0, "no BoolExp reads {SHOWN}");
    Ok(())
}

/// Each of [`FLOWS`] asks for the letter.
pub fn flows(romfs: &Romfs, rewrites: &mut Rewrites) -> Result<()> {
    (FLOWS.iter()).try_for_each(|name| flows::edit(romfs, rewrites, name, asks_for_the_letter))
}

fn asks_for_the_letter(flow: &mut Flowchart) -> Result<()> {
    let asks: Vec<u16> = (flows::events(flow, ASKS).into_iter())
        .filter(|(_, params)| flows::param(params, field::GAME_DATA_NAME) == Some(SHOWN.get()))
        .map(|(e, _)| e)
        .collect();
    ensure!(!asks.is_empty(), "nothing asks for {SHOWN}");
    for e in asks {
        let params = flows::params_mut(&mut flow.events[e as usize].kind);
        flows::set(params, field::GAME_DATA_NAME, flows::string(&letter()))?;
    }
    Ok(())
}

/// The gate's shutters and the market's graphs read the letter.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    let model = romfs.read(&logic(MODEL))?;
    for (name, step, held) in SHUTTERS {
        let rel = logic(name);
        let new = shutter(&builder.read(&rel)?, &model, step, held).with_context(|| rel.clone())?;
        builder.write(&rel, &new)?;
    }
    for name in GRAPHS {
        let rel = logic(name);
        let new = reads_the_letter(&builder.read(&rel)?).with_context(|| rel.clone())?;
        builder.write(&rel, &new)?;
    }
    Ok(())
}

/// `module`'s shutter made while Link has the letter (`held`) or while he
/// hasn't, where the quest's `step` output made it. The nodes come from
/// `model`, [`MODEL`]'s graph. It holds an `InvBool` module too, which never
/// ran as a copy: a graph loads only the modules it lists.
fn shutter(module: &[u8], model: &[u8], step: &str, held: bool) -> Result<Vec<u8>> {
    let g = Graph::parse(module)?;
    let quest = (g.nodes.iter())
        .position(|n| n.name == field::HOLD_CHALLENGE_CURRENT_STEP_CHECK_ORDER)
        .context("no quest step is read")?;
    let (made, input, _) = link_from(&g, quest, step)?;
    let from = Graph::parse(model)?;
    let shown = node(&from, (HOLDS, HOLDS_NAME), SHOWN)?;
    let model = File::parse(model)?;
    let mut f = File::parse(module)?;
    let letter = f.copy_node(&model, shown)?;
    f.set_input(letter, HOLDS_NAME, &Value::String(self::letter()))?;
    let asks = match held {
        true => letter,
        false => {
            let turns = (from.nodes.iter())
                .position(|n| n.name == field::OPERATE_INVERT_BOOL)
                .context("nothing turns a Bool round")?;
            let not = f.copy_node(&model, turns)?;
            f.link(not, BOOL, letter, BOOL)?;
            not
        }
    };
    f.unlink(made, &input, &Value::Bool(false))?;
    f.link(made, &input, asks, BOOL)?;
    f.to_bytes()
}

/// `module` with every Bool on [`SHOWN`] on the letter instead.
fn reads_the_letter(module: &[u8]) -> Result<Vec<u8>> {
    let on_shown: Vec<usize> = (0..)
        .zip(&Graph::parse(module)?.nodes)
        .filter(|(_, n)| n.name == HOLDS && n.str(HOLDS_NAME) == Some(SHOWN.get()))
        .map(|(i, _)| i)
        .collect();
    ensure!(!on_shown.is_empty(), "nothing reads {SHOWN}");
    let mut f = File::parse(module)?;
    for n in on_shown {
        f.set_input(n, HOLDS_NAME, &Value::String(letter()))?;
    }
    f.to_bytes()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use ounce_formats::par_map;
    use ounce_romfs::files_with_suffix;

    use super::*;
    use crate::game::dev_dump;
    use crate::gamedata::GameData;

    /// The raised shutter stands with the letter and the shut one without,
    /// and neither asks the quest.
    #[test]
    fn the_letter_picks_the_shutter() {
        let Some(romfs) = dev_dump() else { return };
        let model = romfs.read(&logic(MODEL)).unwrap();
        for (name, step, held) in SHUTTERS {
            let module = romfs.read(&logic(name)).unwrap();
            let g = Graph::parse(&shutter(&module, &model, step, held).unwrap()).unwrap();
            let on_letter = node(&g, (HOLDS, HOLDS_NAME), &letter()).unwrap();
            let read = link_from(&g, on_letter, BOOL).unwrap();
            let (made, input, _) = match held {
                true => read,
                false => {
                    assert_eq!(g.nodes[read.0].name, field::OPERATE_INVERT_BOOL);
                    link_from(&g, read.0, BOOL).unwrap()
                }
            };
            assert_eq!(g.nodes[made].name, field::ACTOR_LOGIC_ATTACK_BOOT_UP_ACTOR);
            assert_eq!(input, field::LOGIC_CREATE.get());
            let quest = (g.nodes.iter())
                .position(|n| n.name == field::HOLD_CHALLENGE_CURRENT_STEP_CHECK_ORDER)
                .unwrap();
            assert!(link_from(&g, quest, step).is_err(), "{name} asks the quest");
            // Neither lists a module, so one here would never run.
            assert!(g.nodes.iter().all(|n| !n.module), "{name} calls a module");
        }
    }

    /// The lists hold every graph and flow in the game that reads [`SHOWN`],
    /// so none is left waiting for the guard.
    #[test]
    fn every_reader_is_listed() {
        let Some(romfs) = dev_dump() else { return };
        let graphs = files_with_suffix(&romfs.root().join("Logic"), ".logic.module.ainb").unwrap();
        let read = par_map(&graphs, |path| {
            let rel = romfs.rel(path).unwrap();
            let edits = reads_the_letter(&romfs.read(&rel).unwrap()).is_ok();
            edits.then_some(rel)
        });
        let read: BTreeSet<String> = read.into_iter().flatten().collect();
        assert_eq!(read, GRAPHS.iter().map(|n| logic(n)).collect());

        let names = flows::names(&romfs).unwrap();
        let read = par_map(&names, |name| {
            let mut flow = flows::load(&romfs, name).unwrap()?;
            asks_for_the_letter(&mut flow).is_ok().then(|| name.clone())
        });
        let read: BTreeSet<String> = read.into_iter().flatten().collect();
        assert_eq!(read, FLOWS.iter().map(ToString::to_string).collect());
    }

    #[test]
    fn the_mask_shop_opens_on_the_letter() {
        let Some(romfs) = dev_dump() else { return };
        let mut gd = GameData::edited(&romfs, game_data).unwrap();
        gd.learn(&letter());
        let keaton = gd.expr(flag::HAPPY_MASK_SHOP_APPEAR_MASK_KEATON).unwrap();
        assert_eq!(keaton, Some(letter()));
    }

    #[test]
    fn an_open_gate_waits_for_no_letter() {
        let on = |names: &[Setting]| decides(&Words::of(names.iter().copied()));
        assert!(on(&[Setting::KakarikoGateLetter]));
        assert!(!on(&[Setting::KakarikoGateLetter, Setting::KakarikoGate]));
        assert!(!on(&[]));
    }
}
