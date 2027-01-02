//! The Kakariko gate open while Link holds Zelda's Letter, shown to its
//! guard or not (the `kakariko-gate-letter` preset).
//!
//! The gate's shutters are made by what the seed counts as the gate open:
//! [`SHOWN`], or the letter itself with that preset. Left to the game they
//! read the Stone of Fire quest's step, which moves on the moment Link
//! reaches the Death Mountain Trail by any way — the summit owl, a warp — so
//! the gate stood open with no letter shown.
//!
//! Showing the letter sets [`SHOWN`], moves the quest on, and opens the Mask
//! Shop. With the preset a new game starts that quest past the gate, as
//! Kakariko Gate Open does, and all that read either read [`letter`]: the
//! guards, the market and the Mask Shop. Showing it still works, and changes
//! nothing more.

use anyhow::{Context, Result, ensure};
use ounce_formats::Byml;
use ounce_formats::ainb::{File, Node, Value};
use ounce_romfs::{ModBuilder, Romfs};

use crate::flows::{self, Rewrites};
use crate::gamedata::{self, got_flag};
use crate::graphs::{link_from, logic, node, with_value};
use crate::known::{FlagName, FlowName, ModuleName, Name, actor, field, flag, flow, item, module};
use crate::settings::{Setting, Words};

/// Set once the guard has seen the letter.
const SHOWN: &FlagName = flag::NPC_HYLIA_SOLDIER_003_GATE_OPEN;

/// The gate's two shutters, each with the output of the quest's step that
/// makes it, and whether Link has the letter while it stands: the raised
/// one with it, the shut one without.
const SHUTTERS: [(&ModuleName, &Name, bool); 2] = [
    (
        module::KAKARIKO_VILLAGE_CHILD_GATE_CLOSE_PREFAB_6B8B,
        field::IS_AFTER,
        true,
    ),
    (
        module::KAKARIKO_VILLAGE_CHILD_OPEN_GATE_PREFAB_1FCC,
        field::IS_BEFORE,
        false,
    ),
];

/// The market's graphs that read [`SHOWN`].
const GRAPHS: [&ModuleName; 5] = [
    module::HRL_MARKET_CHILD_DOG_PREFAB_7574,
    module::MARKET_CHILD_PREFAB_0A39,
    module::MARKET_CHILD_PREFAB_7C39,
    module::MARKET_CHILD_PREFAB_7DCB,
    module::MARKET_CHILD_PREFAB_F3A2,
];

/// The one the shutters' new nodes are copied from: a Bool, and the node that
/// turns one round.
const MODEL: &ModuleName = module::MARKET_CHILD_PREFAB_7C39;

/// The flows that ask for [`SHOWN`].
const FLOWS: [&FlowName; 6] = [
    flow::DISPLAY_SHOP,
    flow::GET_STONE_OF_FIRE,
    actor::NPC_HYLIA_018_SHOP_CHILD.flow(),
    actor::NPC_HYLIA_031_CHILD.flow(),
    actor::NPC_HYLIA_SOLDIER_002.flow(),
    actor::NPC_HYLIA_SOLDIER_003.flow(),
];

const HOLDS: &Name = field::HOLD_GAME_DATA_GET_BOOL_SIMPLE;
const HOLDS_NAME: &Name = field::GAME_DATA_NAME_BOOL;
const BOOL: &str = "Bool";

/// Set once Link has the letter, and still after he hands it over.
fn letter() -> String {
    got_flag(item::ZELDA_LETTER)
}

/// Whether the letter decides the gate: with Kakariko Gate Open on as well
/// it stands open from the start.
pub fn decides(on: &Words) -> bool {
    on.has(Setting::KakarikoGateLetter) && !on.has(Setting::KakarikoGate)
}

/// What the game reads for the gate being open.
pub fn opens(on: &Words) -> String {
    match decides(on) {
        true => letter(),
        false => SHOWN.to_string(),
    }
}

/// Every BoolExp on [`SHOWN`] reads the letter: the Mask Shop's.
pub fn game_data(root: &mut Byml) -> Result<()> {
    let read = gamedata::read_instead(root, SHOWN, &letter())?;
    ensure!(read > 0, "no BoolExp reads {SHOWN}");
    Ok(())
}

/// Each of [`FLOWS`] asks for the letter.
pub fn flows(rewrites: &mut Rewrites) -> Result<()> {
    (FLOWS.iter()).try_for_each(|name| {
        rewrites.edit(name, |flow| flows::read_instead(flow, SHOWN, &letter()))
    })
}

/// The gate's shutters, in any randomized seed, and with the letter preset the
/// market's graphs too.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder, on: &Words) -> Result<()> {
    shutters(romfs, builder, on)?;
    if decides(on) {
        market(builder)?;
    }
    Ok(())
}

/// The shutters: made by what the seed counts as the gate open ([`opens`])
/// instead of by the Stone of Fire quest's step, which the trail's arrival
/// moves on whatever way Link got there.
fn shutters(romfs: &Romfs, builder: &mut ModBuilder, on: &Words) -> Result<()> {
    let (model, asks) = (romfs.read(&logic(MODEL))?, opens(on));
    for (name, step, held) in SHUTTERS {
        let rel = logic(name);
        let new = shutter(&builder.read(&rel)?, &model, step, held, &asks)
            .with_context(|| rel.clone())?;
        builder.write(&rel, &new)?;
    }
    Ok(())
}

/// The market's graphs read the letter.
fn market(builder: &mut ModBuilder) -> Result<()> {
    for name in GRAPHS {
        let rel = logic(name);
        let new = reads_the_letter(&builder.read(&rel)?).with_context(|| rel.clone())?;
        builder.write(&rel, &new)?;
    }
    Ok(())
}

/// `module`'s shutter made while `asks` holds (`held`) or while it doesn't,
/// where the quest's `step` output made it. The nodes come from `model`,
/// [`MODEL`]'s graph. It holds an `InvBool` module too, which never ran as a
/// copy: a graph loads only the modules it lists.
fn shutter(module: &[u8], model: &[u8], step: &str, held: bool, asks: &str) -> Result<Vec<u8>> {
    let mut f = File::parse(module)?;
    let g = f.graph()?;
    let quest = (g.nodes.iter())
        .position(|n| n.name == field::HOLD_CHALLENGE_CURRENT_STEP_CHECK_ORDER)
        .context("no quest step is read")?;
    let (made, input, _) = link_from(&g, quest, step)?;
    let model = File::parse(model)?;
    let from = model.graph()?;
    let shown = node(&from, (HOLDS, HOLDS_NAME), SHOWN)?;
    let holds = f.copy_node(&model, shown)?;
    f.set_input(holds, HOLDS_NAME, &Value::String(asks.into()))?;
    let made_by = match held {
        true => holds,
        false => {
            let turns = (from.nodes.iter())
                .position(|n| n.name == field::OPERATE_INVERT_BOOL)
                .context("nothing turns a Bool round")?;
            let not = f.copy_node(&model, turns)?;
            f.link(not, BOOL, holds, BOOL)?;
            not
        }
    };
    f.unlink(made, &input, &Value::Bool(false))?;
    f.link(made, &input, made_by, BOOL)?;
    f.to_bytes()
}

/// `module` with every Bool on [`SHOWN`] on the letter instead.
fn reads_the_letter(module: &[u8]) -> Result<Vec<u8>> {
    let asks = |n: &Node| n.name == HOLDS && n.str(HOLDS_NAME) == Some(SHOWN.get());
    let (new, reads) = with_value(module, HOLDS_NAME, &letter(), asks)?;
    ensure!(reads > 0, "nothing reads {SHOWN}");
    Ok(new)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use ounce_formats::ainb::Graph;
    use ounce_formats::par_map;
    use ounce_romfs::files_with_suffix;

    use super::*;
    use crate::game::dev_dump;
    use crate::gamedata::GameData;

    /// Each shutter stands while `asks` holds and not while it doesn't, and
    /// neither asks the quest.
    fn stands_on(romfs: &Romfs, asks: &str) {
        let model = romfs.read(&logic(MODEL)).unwrap();
        for (name, step, held) in SHUTTERS {
            let module = romfs.read(&logic(name)).unwrap();
            let g = Graph::parse(&shutter(&module, &model, step, held, asks).unwrap()).unwrap();
            let holds = node(&g, (HOLDS, HOLDS_NAME), asks).unwrap();
            let read = link_from(&g, holds, BOOL).unwrap();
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

    /// With the letter preset the raised shutter stands with the letter in
    /// hand and the shut one without.
    #[test]
    fn the_letter_picks_the_shutter() {
        let Some(romfs) = dev_dump() else { return };
        stands_on(&romfs, &letter());
    }

    /// With neither preset they stand on the guard having seen the letter, so
    /// reaching the trail another way leaves the gate shut.
    #[test]
    fn the_guard_decides_the_shutter() {
        let Some(romfs) = dev_dump() else { return };
        let none: [Setting; 0] = [];
        stands_on(&romfs, &opens(&Words::of(none.iter().copied())));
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
            (flows::read_instead(&mut flow, SHOWN, &letter()).is_ok()).then(|| name.clone())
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
