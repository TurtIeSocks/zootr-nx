//! The doors' level logic: the bars on the lobby's side stand, and the door
//! stays locked from there, while Link lacks the medallion.

use anyhow::{Context, Result};
use ounce_formats::ainb::{File, Value};
use ounce_romfs::{ModBuilder, Romfs};

use super::{BARRED, TRIALS, Trial};
use crate::asks::{Asks, BOOL};
use crate::check_point;
use crate::graphs::logic;
use crate::known::field;

/// What an unmade door set's node calls its set.
const UNMADE: &str = "ZootrPlainDoor";

pub fn write(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    let parts = Parts::load(romfs)?;
    for trial in &TRIALS {
        let rel = logic(trial.graph);
        let mut f = File::parse(&builder.read(&rel)?)?;
        parts
            .bar(&mut f, trial)
            .with_context(|| format!("barring {:?}", trial.door))?;
        builder.write(&rel, &f.to_bytes()?)?;
        trial.point.write(builder, &parts.point)?;
    }
    Ok(())
}

struct Parts {
    asks: Asks,
    point: check_point::Parts,
    /// The graph with the set that has bars, and its node there.
    barred: File,
    set: usize,
    /// That set's module.
    module: String,
}

impl Parts {
    fn load(romfs: &Romfs) -> Result<Self> {
        let light = TRIALS.iter().find(|t| t.door == BARRED);
        let light = light.context("no door has bars")?;
        let barred = File::parse(&romfs.read(&logic(light.graph))?)?;
        let module = field::DUNGEON_SWITCH_SHUTTER_WITH_LOCK_SET_3B94_LOGIC_MODULE;
        Ok(Self {
            asks: Asks::load(romfs)?,
            point: check_point::Parts::load(romfs)?,
            set: set_of(&barred, light)?,
            barred,
            module: format!("{module}.ainb"),
        })
    }

    /// Bars `trial`'s door in `f`, its graph.
    fn bar(&self, f: &mut File, trial: &Trial) -> Result<()> {
        let mut set = set_of(f, trial)?;
        if trial.door != BARRED {
            set = self.swapped(f, set)?;
        }
        let held = self.asks.held(f, trial.point.item)?;
        let lacked = self.asks.not(f, held, BOOL)?;
        f.link(set, trial.lobby.lock(), lacked, BOOL)?;
        f.set_input(set, trial.lobby.no_bars(), &Value::Bool(false))
    }

    /// The set with bars, in place of the plain one at node `at`: it takes
    /// that one's name and readers, and that one goes unmade.
    fn swapped(&self, f: &mut File, at: usize) -> Result<usize> {
        let graph = f.graph()?;
        let instance: &str = field::INSTANCE_NAME;
        let name = graph.nodes[at].str(instance).context("a nameless set")?;
        f.add_module(&self.module, "Logic")?;
        let set = f.copy_node(&self.barred, self.set)?;
        f.set_property(set, instance, &Value::String(name.into()))?;
        for lock in [field::LOCK_PLUS_Z, field::LOCK_MINUS_Z] {
            f.set_input(set, lock, &Value::Bool(false))?;
        }
        f.set_property(at, instance, &Value::String(UNMADE.into()))?;
        f.set_input(at, field::PREFAB_ALL_CREATE, &Value::Bool(false))?;
        f.reread(at, set)?;
        Ok(set)
    }
}

/// `trial`'s set's node in `f`, its graph.
fn set_of(f: &File, trial: &Trial) -> Result<usize> {
    let named = |n: &ounce_formats::ainb::Node| n.str(field::INSTANCE_NAME) == Some(trial.set);
    (f.graph()?.nodes.iter())
        .position(named)
        .with_context(|| format!("no {}", trial.set))
}
