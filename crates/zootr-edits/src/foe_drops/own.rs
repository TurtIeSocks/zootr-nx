//! A Poe beaten on foot turns its own drop off, since its lantern has one,
//! and so does a Deku Baba cut while it stands, which leaves a stick. A
//! marked one keeps its drop, and leaves no stick.
//!
//! The game loads one file for every actor that carries it, so the edit goes
//! in each one's pack and asks the enemy's name.

use anyhow::{Context, Result};
use ounce_formats::ainb::File;
use ounce_romfs::{ModBuilder, Romfs};
use roead::sarc::Sarc;

use crate::known::{ActorName, GLOBAL_AI, Name, actor, field};
use crate::marks::foes::PREFIX;
use crate::pickups::shared;

/// Each death graph, and every actor whose pack carries it.
const GRAPHS: [(&Name, &[&ActorName]); 2] = [
    (
        field::POE_ACTION_INTERRUPTDIE_MODULE,
        &[
            actor::ENEMY_POE,
            actor::ENEMY_POE_BASE,
            actor::ENEMY_POE_FLAT,
            actor::ENEMY_POE_HYRULE,
            actor::ENEMY_POE_SHARP,
        ],
    ),
    (
        field::DEKUBABA_ACTION_INTERRUPTDIE_MODULE,
        &[actor::ENEMY_DEKUBABA, actor::ENEMY_DEKUBABA_WITHERED],
    ),
];

fn path(graph: &Name) -> String {
    format!("AI/{graph}.ainb")
}

/// Edit the death graph of each of `kinds` that has one.
pub(super) fn write(romfs: &Romfs, builder: &mut ModBuilder, kinds: &[&ActorName]) -> Result<()> {
    let mut run = GRAPHS
        .iter()
        .filter(|(_, by)| by.iter().any(|a| kinds.contains(a)));
    let Some(first) = run.next() else {
        return Ok(());
    };
    let data = romfs.read(GLOBAL_AI)?;
    let pack = Sarc::new(&data)?;
    for (graph, by) in std::iter::once(first).chain(run) {
        let packs: Vec<&str> = by.iter().map(|a| a.get()).collect();
        builder.edit_param(&packs, &path(graph), |old| kept(&pack, old))?;
    }
    Ok(())
}

/// `graph` with a marked enemy's drop left on, and no stick of its.
fn kept(pack: &Sarc, graph: &[u8]) -> Result<Vec<u8>> {
    let vanilla = File::parse(graph)?;
    let mut f = vanilla.clone();
    let drop = vanilla.find(field::ONE_SHOT_DROP_SET_DROP_VALID.get());
    let drop = drop.context("it never turns its drop off")?;
    let (marked, _) = shared::starts_with(pack, &mut f, PREFIX)?;
    f.link(drop, field::IS_VALID.get(), marked, "Result")?;
    let stick = field::ONE_SHOT_ACTOR_HOLDER_TRY_CANCEL_SLEEP_ACTOR.get();
    if let Some(stick) = vanilla.find(stick) {
        let select = vanilla.find_bool_selector().context("no bool selector")?;
        let unless = f.copy_node(&vanilla, select)?;
        let nothing = shared::copy(pack, &mut f, field::ONESHOT_DO_NOTHING.get())?;
        f.link(unless, "Input", marked, "Result")?;
        f.set_child(unless, "True", nothing)?;
        f.set_child(unless, "False", stick)?;
        let parent = (0..vanilla.graph()?.nodes.len()).find(|n| {
            let children = vanilla.children(*n).unwrap_or_default();
            children.iter().any(|(_, c)| *c as usize == stick)
        });
        f.repoint_child(parent.context("nothing drops the stick")?, stick, unless)?;
    }
    f.to_bytes()
}

#[cfg(test)]
mod tests {
    use ounce_formats::ainb::{Graph, check};
    use ounce_romfs::{files_with_suffix, pack_file, pack_of};

    use super::*;
    use crate::game::dev_dump;

    #[test]
    fn only_a_marked_enemys_drop_stays_on() {
        let Some(romfs) = dev_dump() else { return };
        let data = romfs.read(GLOBAL_AI).unwrap();
        let global = Sarc::new(&data).unwrap();
        for (graph, by) in GRAPHS {
            let own = romfs.read(&pack_file(by[0])).unwrap();
            let own = Sarc::new(&own).unwrap();
            let bytes = kept(&global, own.get_data(&path(graph)).unwrap()).unwrap();
            check(&bytes).unwrap();
            let (f, g) = (File::parse(&bytes).unwrap(), Graph::parse(&bytes).unwrap());
            let at = |class: &Name| g.nodes.iter().position(|n| n.name == class.get());
            let asks = |n: usize, input: &str| {
                let from = &g.nodes[n].input(input).unwrap().sources;
                assert_eq!(g.nodes[from[0].node].str("Token"), Some(PREFIX), "{graph}");
            };
            let drop = at(field::ONE_SHOT_DROP_SET_DROP_VALID).unwrap();
            asks(drop, field::IS_VALID.get());
            let stick = at(field::ONE_SHOT_ACTOR_HOLDER_TRY_CANCEL_SLEEP_ACTOR);
            assert_eq!(stick.is_some(), by[0] == actor::ENEMY_DEKUBABA);
            let Some(stick) = stick else { continue };
            let parents: Vec<_> = (0..g.nodes.len())
                .flat_map(|n| f.children(n).unwrap().into_iter().map(move |c| (n, c)))
                .filter(|(_, (_, child))| *child as usize == stick)
                .collect();
            let [(unless, (plug, _))] = &parents[..] else {
                panic!("{parents:?}");
            };
            assert_eq!(plug, "False");
            asks(*unless, "Input");
        }
    }

    /// The game keeps whichever of two packs' files loads first.
    #[test]
    fn every_pack_with_a_death_graph_is_edited() {
        let Some(romfs) = dev_dump() else { return };
        let folder = pack_file(actor::ENEMY_POE);
        let (folder, _) = folder.rsplit_once('/').unwrap();
        let mut found: [Vec<String>; GRAPHS.len()] = Default::default();
        for file in files_with_suffix(&romfs.root().join(folder), ".pack.zs").unwrap() {
            let name = file.file_name().unwrap().to_str().unwrap();
            if !name.starts_with("Enemy_") {
                continue;
            }
            let rel = format!("{folder}/{name}");
            let data = romfs.read(&rel).unwrap();
            let pack = Sarc::new(&data).unwrap();
            for ((graph, _), found) in GRAPHS.iter().zip(&mut found) {
                if pack.get_data(&path(graph)).is_some() {
                    found.push(pack_of(&rel).unwrap().to_owned());
                }
            }
        }
        for ((_, by), mut found) in GRAPHS.into_iter().zip(found) {
            found.sort();
            assert_eq!(found, by.iter().map(|a| a.get()).collect::<Vec<_>>());
        }
    }
}
