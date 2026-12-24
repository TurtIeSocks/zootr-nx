//! Gold Skulltulas by day. Three things keep a night-only one in the night:
//! the night logic module deletes it by day, its graph's day branch plays
//! its despawn, and its emit timer (game code that asks the clock itself)
//! holds it twitching in place. The module's delete reads false, as the
//! all-day module's does, the day branch reads "is it dead" for the time
//! (false wherever it runs), and a do-nothing node runs for the timer.
//! Out by day, it turns on its wall as it does at night (Mac, 2026-11-19).
//!
//! ```text
//! night module:  delete = (day at load and not night) or (day, alive, leaving)
//!                (now: false)
//! own graph:     if night only and not dead and day (now: dead): leave
//!                emit timer (now: nothing)
//! ```

use anyhow::{Context, Result, ensure};
use ounce_formats::ainb::{File, Value};
use ounce_romfs::{ModBuilder, pack_file};
use roead::sarc::{Sarc, SarcWriter};

use crate::graphs::logic;
use crate::known::{actor, field, module};

/// The graph in the Gold Skulltula's pack that sends it off by day.
fn graph() -> String {
    format!("AI/{}.utility.root.ainb", actor::ENEMY_SKULLTULA_GOLD.get())
}

/// Writes the Gold Skulltula's pack with its day check and emit timer cut
/// (its size table entry resized), and the night module with no delete.
pub fn write(builder: &mut ModBuilder) -> Result<()> {
    let path = pack_file(actor::ENEMY_SKULLTULA_GOLD.get());
    let data = builder.read(&path)?;
    let pack = Sarc::new(&data)?;
    let file = graph();
    let vanilla = pack.get_data(&file).context("no Gold Skulltula graph")?;
    let (old, new) = (vanilla.len(), awake(vanilla)?);
    let len = new.len();
    let packed = SarcWriter::from_sarc(&pack)
        .with_file(file.as_str(), new)
        .to_binary();
    builder.write(&path, &packed)?;
    builder.resize(&file, old, len)?;
    let module = logic(module::GIMMICK_NIGHTTIME_SKULLTULA_GOLD_APPEAR_05A9);
    let kept = kept(&builder.read(&module)?)?;
    builder.write(&module, &kept)
}

/// The night module with the delete of its Gold Skulltula, and of each step
/// copy given a node there (`pickups::nodes`), cut to false.
fn kept(module: &[u8]) -> Result<Vec<u8>> {
    let mut f = File::parse(module)?;
    let g = f.graph()?;
    let gold = field::ACTOR_LOGIC_ENEMY_SKULLTULA_GOLD.get();
    let mut skulltulas = (0..g.nodes.len())
        .filter(|&n| g.nodes[n].name == gold)
        .peekable();
    ensure!(
        skulltulas.peek().is_some(),
        "no Gold Skulltula in the night module"
    );
    for n in skulltulas {
        f.unlink(n, field::LOGIC_DELETE.get(), &Value::Bool(false))?;
    }
    f.to_bytes()
}

/// `vanilla` with the day question read from the death query instead.
fn awake(vanilla: &[u8]) -> Result<Vec<u8>> {
    let mut f = File::parse(vanilla)?;
    let g = f.graph()?;
    let class = |name: &str| {
        (g.nodes.iter().position(|n| n.name == name)).with_context(|| format!("no {name} node"))
    };
    let (time, dead) = (
        class(field::QUERY_TIME_DIVISION.get())?,
        class(field::QUERY_DEATH_IS_DEAD.get())?,
    );
    let day = field::IS_DAY_TIME.get();
    let reader = (g.nodes.iter().enumerate())
        .find_map(|(i, n)| {
            n.inputs
                .iter()
                .find(|input| (input.sources.iter()).any(|l| l.node == time && l.output == day))
                .map(|input| (i, input.name.clone()))
        })
        .context("nothing reads the day")?;
    f.swap_source(
        reader.0,
        &reader.1,
        (time, day),
        (dead, field::IS_DEAD.get()),
    )?;
    // The emit timer asks the clock in the game's own code and holds a
    // day Skulltula in place: a do-nothing node runs in its stead.
    let (emit, idle) = (
        class(field::EXECUTE_SKULLTULA_GOLD_EMIT_TIME.get())?,
        class(field::EXECUTE_GENERIC_DUMMY_ACTION.get())?,
    );
    let parent = f.parent(emit).context("nothing runs the emit timer")?;
    f.repoint_child(parent, emit, idle)?;
    f.to_bytes()
}

#[cfg(test)]
mod tests {
    use ounce_formats::ainb::Graph;

    use super::*;
    use crate::game::{Release, dev_dump, dev_dump_of};
    use ounce_formats::ainb::check;

    /// Each input fed by `node`'s `output`, as reader and input name.
    fn readers(g: &Graph, node: usize, output: &str) -> Vec<(usize, String)> {
        let reads = |input: &&ounce_formats::ainb::Input| {
            (input.sources.iter()).any(|l| l.node == node && l.output == output)
        };
        (g.nodes.iter().enumerate())
            .flat_map(|(i, n)| {
                n.inputs
                    .iter()
                    .filter(reads)
                    .map(move |inp| (i, inp.name.clone()))
            })
            .collect()
    }

    #[test]
    fn the_day_question_reads_the_death_query() {
        for romfs in [Release::V100, Release::V111]
            .map(dev_dump_of)
            .iter()
            .flatten()
        {
            let data = romfs
                .read(&pack_file(actor::ENEMY_SKULLTULA_GOLD.get()))
                .unwrap();
            let pack = Sarc::new(&data).unwrap();
            let vanilla = pack.get_data(&graph()).unwrap();
            let bytes = awake(vanilla).unwrap();
            check(&bytes).unwrap();
            let (was, now) = (
                Graph::parse(vanilla).unwrap(),
                Graph::parse(&bytes).unwrap(),
            );
            assert_eq!(was.nodes.len(), now.nodes.len());
            let at = |g: &Graph, name: &str| g.nodes.iter().position(|n| n.name == name).unwrap();
            let (time, dead) = (
                at(&now, field::QUERY_TIME_DIVISION.get()),
                at(&now, field::QUERY_DEATH_IS_DEAD.get()),
            );
            let day = field::IS_DAY_TIME.get();
            let selector = readers(&was, time, day);
            assert_eq!(selector.len(), 1);
            assert!(readers(&now, time, day).is_empty());
            let after = readers(&now, dead, field::IS_DEAD.get());
            assert!(after.contains(&selector[0]), "{after:?}");
        }
    }

    #[test]
    fn the_night_module_never_deletes_its_skulltula() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let module = logic(module::GIMMICK_NIGHTTIME_SKULLTULA_GOLD_APPEAR_05A9);
        // A step copy's node stands beside the Skulltula's own by now.
        let mut f = File::parse(&romfs.read(&module).unwrap()).unwrap();
        let gold = field::ACTOR_LOGIC_ENEMY_SKULLTULA_GOLD.get();
        f.duplicate(f.find(gold).unwrap()).unwrap();
        let bytes = kept(&f.to_bytes().unwrap()).unwrap();
        check(&bytes).unwrap();
        let g = Graph::parse(&bytes).unwrap();
        let nodes: Vec<_> = g.nodes.iter().filter(|n| n.name == gold).collect();
        assert_eq!(nodes.len(), 2);
        for node in nodes {
            let delete = node.input(field::LOGIC_DELETE.get()).unwrap();
            assert!(delete.sources.is_empty());
            assert_eq!(delete.value, Value::Bool(false));
        }
    }
}
